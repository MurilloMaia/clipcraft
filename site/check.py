#!/usr/bin/env python3
"""Check the built website offline, with nothing but the Python standard library.

    python3 site/check.py [site-dir]        # default: _site at the repository root

It fails (exit 1) on:
- a link, image, stylesheet or script inside the site whose file is missing, or a #fragment
  that no element on the target page has;
- a link to a file in this repository on GitHub (`.../blob/main/<path>` or `.../tree/main/<path>`)
  whose path does not exist in the checkout, or whose Markdown #fragment matches no heading;
- anything the page's Content-Security-Policy would block: inline scripts, `style` attributes,
  `on*` event attributes, or a script, stylesheet, image or font from another site;
- an <img> without an alt attribute, or a page without `lang`, a <title> or exactly one <h1>;
- a <video> that could start with sound or download itself with the page (it must have
  `controls`, `muted`, `playsinline`, `preload="none"` and a `poster`, and no `autoplay`
  attribute), or one without a text track;
- a first load over the budget: everything the page fetches before any scrolling (the HTML, its
  stylesheets, scripts, preloaded fonts, video posters and images that are not lazy) must stay
  under 1.5 MB, and a video under 5 MB.

Other outside links are listed but not fetched, so the check never needs the network.
"""

import html.parser
import pathlib
import re
import sys
import urllib.parse

ROOT = pathlib.Path(__file__).resolve().parent.parent
FIRST_LOAD_BUDGET = 1_500_000  # bytes, without the video
VIDEO_BUDGET = 5_000_000  # bytes, each video file
SITE_URL = "https://murillomaia.github.io/clipcraft/"
SITE_PATH = "/clipcraft/"
REPO_URL = "https://github.com/MurilloMaia/clipcraft"


class Page(html.parser.HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.ids = set()
        self.refs = []  # (tag, attribute, value)
        self.errors = []
        self.h1 = 0
        self.title = False
        self.lang = False
        self._in_script = False
        self.eager = []  # what the page fetches before any scrolling
        self.videos = []  # one dict per <video>: its attributes and whether it has a <track>

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        if "id" in a:
            self.ids.add(a["id"])
        if tag == "html" and a.get("lang"):
            self.lang = True
        if tag == "h1":
            self.h1 += 1
        if tag == "title":
            self.title = True
        if "style" in a:
            self.errors.append(f"<{tag}> has a style attribute (blocked by the CSP)")
        for name in a:
            if name.startswith("on"):
                self.errors.append(f"<{tag}> has an {name} attribute (blocked by the CSP)")
        if tag == "img" and "alt" not in a:
            self.errors.append(f"<img src={a.get('src')!r}> has no alt attribute")
        if tag == "script":
            if not a.get("src"):
                self._in_script = True
            else:
                self.refs.append((tag, "src", a["src"]))
        for attr in ("href", "src", "poster"):
            if attr in a and tag != "script":
                self.refs.append((tag, attr, a[attr]))
        if tag == "video":
            self.videos.append({"attrs": a, "track": False, "sources": []})
            for name in ("controls", "muted", "playsinline", "poster"):
                if name not in a:
                    self.errors.append(f"<video> has no {name} attribute")
            if a.get("preload") != "none":
                self.errors.append('<video> must have preload="none" (it is not part of the first load)')
            if "autoplay" in a:
                self.errors.append("<video> has an autoplay attribute (main.js starts it, and only with motion allowed)")
            if a.get("poster"):
                self.eager.append(a["poster"])
        if tag == "track" and self.videos:
            self.videos[-1]["track"] = True
        if tag == "source" and self.videos and a.get("src"):
            self.videos[-1]["sources"].append(a["src"])
        if tag == "script" and a.get("src"):
            self.eager.append(a["src"])
        if tag == "img" and a.get("src") and a.get("loading") != "lazy":
            self.eager.append(a["src"])
        if tag == "link" and a.get("href") and a.get("rel") in ("stylesheet", "preload"):
            self.eager.append(a["href"])
        if "srcset" in a:
            for candidate in a["srcset"].split(","):
                self.refs.append((tag, "srcset", candidate.strip().split()[0]))
        if tag == "meta" and a.get("property", a.get("name", "")) in (
            "og:image",
            "og:url",
            "twitter:image",
        ):
            self.refs.append((tag, "content", a.get("content", "")))

    def handle_data(self, data):
        if self._in_script and data.strip():
            self.errors.append("inline <script> (blocked by the CSP)")

    def handle_endtag(self, tag):
        if tag == "script":
            self._in_script = False


def github_slug(heading):
    """The anchor GitHub gives a Markdown heading."""
    text = re.sub(r"[`*_\[\]]|\(.*?\)", "", heading).strip().lower()
    text = re.sub(r"[^\w\- ]", "", text)
    return text.replace(" ", "-")


def markdown_anchors(path):
    anchors = set()
    for line in path.read_text(encoding="utf-8").splitlines():
        match = re.match(r"#{1,6}\s+(.*)", line)
        if match:
            anchors.add(github_slug(match.group(1)))
    return anchors


def main():
    site = pathlib.Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / "_site"
    if not (site / "index.html").is_file():
        sys.exit(f"No index.html in {site}; run site/build.sh first.")

    pages = {}
    for path in sorted(site.rglob("*.html")):
        page = Page()
        page.feed(path.read_text(encoding="utf-8"))
        pages[path] = page

    errors = []
    outside = set()
    for path, page in pages.items():
        rel = path.relative_to(site)
        errors += [f"{rel}: {e}" for e in page.errors]
        if not page.lang:
            errors.append(f"{rel}: <html> has no lang")
        if not page.title:
            errors.append(f"{rel}: no <title>")
        if page.h1 != 1:
            errors.append(f"{rel}: {page.h1} <h1> elements, expected 1")

        for tag, attr, value in page.refs:
            where = f"{rel}: <{tag} {attr}={value!r}>"
            url = urllib.parse.urlsplit(value)
            local = None
            if url.scheme in ("http", "https"):
                if value.startswith(SITE_URL):
                    local = url.path[len(SITE_PATH) :]
                elif value.startswith(REPO_URL):
                    errors += check_repo_link(where, url)
                    continue
                else:
                    if tag in ("script", "img", "source", "link"):
                        errors.append(f"{where}: loads from another site (blocked by the CSP)")
                    outside.add(value)
                    continue
            elif url.scheme:
                outside.add(value)
                continue
            elif url.path.startswith("/"):
                if not url.path.startswith(SITE_PATH):
                    errors.append(f"{where}: absolute path outside {SITE_PATH}")
                    continue
                local = url.path[len(SITE_PATH) :]
            else:
                local = None

            if local is None:
                target = (path.parent / url.path).resolve() if url.path else path
            else:
                target = (site / local).resolve()
            if target.is_dir():
                target = target / "index.html"
            if not target.is_file():
                errors.append(f"{where}: {target.relative_to(site) if target.is_relative_to(site) else target} is missing")
                continue
            if url.fragment and target in pages and url.fragment not in pages[target].ids:
                errors.append(f"{where}: no element with id {url.fragment!r}")

        # Budgets. Fonts named in the stylesheet but not preloaded are counted too: the first
        # screen uses them.
        def local_file(value):
            path_part = urllib.parse.urlsplit(value).path
            if path_part.startswith(SITE_PATH):
                return site / path_part[len(SITE_PATH) :]
            return path.parent / path_part

        first = {path}
        for value in page.eager:
            if not urllib.parse.urlsplit(value).scheme:
                first.add(local_file(value).resolve())
        for sheet in [f for f in first if f.suffix == ".css" and f.is_file()]:
            for font in re.findall(r"url\([\"']?([^)\"']+)[\"']?\)", sheet.read_text(encoding="utf-8")):
                first.add((sheet.parent / font).resolve())
        size = sum(f.stat().st_size for f in first if f.is_file())
        print(f"{rel}: first load {size / 1000:.0f} kB in {len(first)} files (budget {FIRST_LOAD_BUDGET / 1000:.0f} kB)")
        if size > FIRST_LOAD_BUDGET:
            errors.append(f"{rel}: first load is {size} bytes, over the {FIRST_LOAD_BUDGET} budget")
        for video in page.videos:
            if not video["track"]:
                errors.append(f"{rel}: <video> has no <track> with a text alternative")
            for src in video["sources"]:
                file = local_file(src)
                if file.is_file() and file.stat().st_size > VIDEO_BUDGET:
                    errors.append(f"{rel}: {src} is {file.stat().st_size} bytes, over the {VIDEO_BUDGET} budget")

    for error in errors:
        print(f"error: {error}")
    print(f"Checked {len(pages)} pages; {len(outside)} outside links not fetched:")
    for value in sorted(outside):
        print(f"  {value}")
    if errors:
        sys.exit(f"{len(errors)} problem(s) found.")
    print("No problems found.")


def check_repo_link(where, url):
    """Links into this repository on GitHub: the file and heading must exist in the checkout."""
    parts = url.path.split("/")[3:]  # after /MurilloMaia/clipcraft
    if len(parts) >= 3 and parts[0] in ("blob", "tree") and parts[1] == "main":
        target = ROOT.joinpath(*parts[2:])
        if not target.exists():
            return [f"{where}: {'/'.join(parts[2:])} does not exist in the repository"]
        if url.fragment and target.suffix == ".md" and url.fragment not in markdown_anchors(target):
            return [f"{where}: no heading #{url.fragment} in {'/'.join(parts[2:])}"]
    elif not parts or parts == [""]:
        if url.fragment and url.fragment != "readme" and url.fragment not in markdown_anchors(ROOT / "README.md"):
            return [f"{where}: no heading #{url.fragment} in README.md"]
    return []


if __name__ == "__main__":
    main()
