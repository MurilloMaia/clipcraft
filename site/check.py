#!/usr/bin/env python3
"""Check the built website offline, with nothing but the Python standard library.

    python3 site/check.py [site-dir]        # default: _site at the repository root

It fails (exit 1) on:
- a link, image, stylesheet or script inside the site whose file is missing, or a #fragment
  that no element on the target page has;
- a link to a file in this repository on GitHub (`.../blob/main/<path>` or `.../tree/main/<path>`)
  whose path does not exist in the checkout, or whose Markdown #fragment matches no heading;
- anything the page's Content-Security-Policy would block: inline scripts (a JSON-LD data block
  is not one), `style` attributes,
  `on*` event attributes, or a script, stylesheet, image or font from another site;
- an <img> without an alt attribute, or a page without `lang`, a <title> or exactly one <h1>;
- a <video> that could start with sound or download itself with the page (it must have
  `controls`, `muted`, `playsinline`, `preload="none"` and a `poster`, and no `autoplay`
  attribute), or one without a text track;
- a language whose file of texts (`site/locales/<tag>.toml`) lacks a key the English one has, or
  has one it does not, a text no page uses, or a `{{...}}` left in a built page;
- a page whose `<html lang>` is not the language of its folder, or a `lang` or `hreflang` that
  names no language of the site;
- a page without its canonical link, or without the `hreflang` alternate of every language and
  `x-default`, and a `sitemap.xml` that does not list every language with the same alternates;
- a link into another language. Only a link that says so with `hreflang` may cross (the
  language menu, the language hint and the 404 page), and it must go to that language's home;
- a translated page that differs from the English one in what is not text: its element ids, its
  outside links, its `<code>` and its `<kbd>` keys;
- a film without the text track of the page's language (and, on a translated page, the English
  one as a fallback), or a track whose cues are not timed like the English ones;
- a copy in `site/media/` (a WebP screenshot, a WOFF2 font) that is missing or behind the file it
  was made from (`site/media/SOURCES.sha256`, written by `site/assets.sh`);
- a `site/release.toml` whose installer names do not carry its version. When it is behind the
  version in `Cargo.toml` the check says so and passes: the site is updated after a release;
- structured data in `<head>` that is not JSON;
- a first load over the budget: everything the page fetches before any scrolling (the HTML, its
  stylesheets, scripts, preloaded fonts, video posters and images that are not lazy) must stay
  under 1.5 MB, and a video under 5 MB.

Other outside links are listed but not fetched, so the check never needs the network.
"""

import hashlib
import html.parser
import json
import pathlib
import re
import sys
import urllib.parse
import xml.etree.ElementTree

try:
    import tomllib
except ImportError:  # Python older than 3.11
    sys.exit("site/check.py needs Python 3.11 or later (for tomllib).")

ROOT = pathlib.Path(__file__).resolve().parent.parent
FIRST_LOAD_BUDGET = 1_500_000  # bytes, without the video
VIDEO_BUDGET = 5_000_000  # bytes, each video file
SITE_URL = "https://murillomaia.github.io/clipcraft/"
SITE_PATH = "/clipcraft/"
REPO_URL = "https://github.com/MurilloMaia/clipcraft"
DEFAULT_LANG = "en"  # the language at the root of the site; every other one has its folder


class Page(html.parser.HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.ids = set()
        self.refs = []  # (tag, attribute, value)
        self.errors = []
        self.h1 = 0
        self.title = False
        self.lang = None  # <html lang>
        self.inner_langs = []  # (tag, value) of every other lang attribute
        self.canonical = []
        self.alternates = {}  # hreflang -> href, from <link rel="alternate">
        self.og_url = None
        self.noindex = False
        self.code = []  # the text of each <code> outside <pre>, and of each <kbd>
        self.kbd = []
        self._collect = None
        self._in_pre = False
        self._in_script = False
        self._json_ld = None  # the text of a JSON-LD data block while it is being read
        self.eager = []  # what the page fetches before any scrolling
        self.videos = []  # one dict per <video>: its attributes and whether it has a <track>

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        if "id" in a:
            self.ids.add(a["id"])
        if tag == "html":
            self.lang = a.get("lang")
        elif "lang" in a:
            self.inner_langs.append((tag, a["lang"]))
        if tag == "link" and a.get("rel") == "canonical":
            self.canonical.append(a.get("href"))
        if tag == "link" and a.get("rel") == "alternate" and a.get("hreflang"):
            if a["hreflang"] in self.alternates:
                self.errors.append(f"two alternates for hreflang {a['hreflang']!r}")
            self.alternates[a["hreflang"]] = a.get("href")
        if tag == "meta" and a.get("property") == "og:url":
            self.og_url = a.get("content")
        if tag == "meta" and a.get("name") == "robots" and "noindex" in a.get("content", ""):
            self.noindex = True
        if tag == "pre":
            self._in_pre = True
        if tag == "kbd" or (tag == "code" and not self._in_pre):
            self._collect = []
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
            if a.get("type") == "application/ld+json" and not a.get("src"):
                self._json_ld = []  # data, not a script: the CSP does not apply to it
            elif not a.get("src"):
                self._in_script = True
            else:
                self.refs.append((tag, "src", a["src"], a))
        for attr in ("href", "src", "poster"):
            if attr in a and tag != "script":
                self.refs.append((tag, attr, a[attr], a))
        if tag == "video":
            self.videos.append({"attrs": a, "track": False, "tracks": [], "sources": []})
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
            self.videos[-1]["tracks"].append((a.get("srclang"), a.get("src", "")))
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
                self.refs.append((tag, "srcset", candidate.strip().split()[0], a))
        if tag == "meta" and a.get("property", a.get("name", "")) in (
            "og:image",
            "og:url",
            "twitter:image",
        ):
            self.refs.append((tag, "content", a.get("content", ""), a))

    def handle_data(self, data):
        if self._json_ld is not None:
            self._json_ld.append(data)
        if self._in_script and data.strip():
            self.errors.append("inline <script> (blocked by the CSP)")
        if self._collect is not None:
            self._collect.append(data)

    def handle_endtag(self, tag):
        if tag == "script":
            self._in_script = False
            if self._json_ld is not None:
                try:
                    json.loads("".join(self._json_ld))
                except ValueError as error:
                    self.errors.append(f"the JSON-LD block is not JSON: {error}")
                self._json_ld = None
        if tag == "pre":
            self._in_pre = False
        if tag in ("code", "kbd") and self._collect is not None:
            (self.kbd if tag == "kbd" else self.code).append("".join(self._collect))
            self._collect = None


def flatten(table, prefix=""):
    flat = {}
    for name, value in table.items():
        if isinstance(value, dict):
            flat.update(flatten(value, f"{prefix}{name}."))
        else:
            flat[f"{prefix}{name}"] = value
    return flat


def check_texts():
    """The files of texts: the languages of the site, and what is wrong with their keys."""
    errors = []
    texts = {}
    for path in sorted((ROOT / "site" / "locales").glob("*.toml")):
        try:
            with open(path, "rb") as file:
                texts[path.stem] = flatten(tomllib.load(file))
        except tomllib.TOMLDecodeError as error:
            errors.append(f"site/locales/{path.name}: {error}")
            texts[path.stem] = {}
    if DEFAULT_LANG not in texts:
        return [DEFAULT_LANG], [f"site/locales/{DEFAULT_LANG}.toml is missing"]
    reference = texts[DEFAULT_LANG]
    for lang, table in texts.items():
        name = f"site/locales/{lang}.toml"
        errors += [f"{name}: lacks {key!r}" for key in sorted(set(reference) - set(table))]
        errors += [f"{name}: has {key!r}, which {DEFAULT_LANG}.toml does not" for key in sorted(set(table) - set(reference))]
        errors += [f"{name}: {key!r} is empty" for key, value in sorted(table.items()) if not isinstance(value, str) or not value.strip()]
    used = set()
    for source in sorted((ROOT / "site" / "src").glob("*.html")):
        used |= set(re.findall(r"\{\{(?:[A-Za-z-]+:)?([a-z0-9_.]+)(?:\|text)?\}\}", source.read_text(encoding="utf-8")))
    errors += [f"site/locales: no page uses the text {key!r}" for key in sorted(set(reference) - used)]
    errors += [f"site/src: a page uses the text {key!r}, which {DEFAULT_LANG}.toml does not have" for key in sorted(used - set(reference))]
    return [DEFAULT_LANG] + sorted(lang for lang in texts if lang != DEFAULT_LANG), errors


def check_copies():
    """The site's own copies of screenshots and fonts: each must be there and match its source."""
    listing = ROOT / "site" / "media" / "SOURCES.sha256"
    if not listing.is_file():
        return ["site/media/SOURCES.sha256 is missing; run site/assets.sh"]
    errors = []
    for line in listing.read_text(encoding="utf-8").splitlines():
        digest, source, copy = line.split()
        if not (ROOT / copy).is_file():
            errors.append(f"{copy} is missing; run site/assets.sh")
        elif not (ROOT / source).is_file():
            errors.append(f"{source}, the source of {copy}, is missing")
        elif hashlib.sha256((ROOT / source).read_bytes()).hexdigest() != digest:
            errors.append(f"{copy} is behind {source}; run site/assets.sh and commit the result")
    return errors


def check_release():
    """site/release.toml: the installers carry the version; a note when Cargo.toml is ahead."""
    path = ROOT / "site" / "release.toml"
    try:
        with open(path, "rb") as file:
            release = tomllib.load(file)
        version = release["version"]
        files = release["files"]
    except (OSError, KeyError, tomllib.TOMLDecodeError) as error:
        return [f"site/release.toml: {error!r}"]
    errors = []
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        errors.append(f"site/release.toml: version {version!r} is not like 1.2.3")
    if not re.fullmatch(r"\d{4}-\d\d-\d\d", str(release.get("date", ""))):
        errors.append("site/release.toml: date is not like 2026-12-09")
    for system in ("mac", "windows", "deb", "appimage"):
        installer = files.get(system, {})
        if f"_{version}_" not in installer.get("name", "") or not isinstance(installer.get("bytes"), int):
            errors.append(f"site/release.toml: files.{system} needs a name with _{version}_ in it and its size in bytes")
    with open(ROOT / "Cargo.toml", "rb") as file:
        current = tomllib.load(file)["workspace"]["package"]["version"]
    if current != version:
        print(f"note: the site offers {version} and Cargo.toml is at {current}; update site/release.toml once {current} is published")
    return errors


def language_url(lang):
    return SITE_URL if lang == DEFAULT_LANG else f"{SITE_URL}{lang}/"


def cue_times(path):
    return re.findall(r"^(\d\d:\d\d:\d\d\.\d{3} --> \d\d:\d\d:\d\d\.\d{3})", path.read_text(encoding="utf-8"), flags=re.M)


def check_sitemap(site, languages):
    path = site / "sitemap.xml"
    if not path.is_file():
        return ["sitemap.xml is missing"]
    spaces = {"s": "http://www.sitemaps.org/schemas/sitemap/0.9", "x": "http://www.w3.org/1999/xhtml"}
    expected = {lang: language_url(lang) for lang in languages} | {"x-default": language_url(DEFAULT_LANG)}
    errors = []
    listed = {}
    for url in xml.etree.ElementTree.parse(path).getroot().findall("s:url", spaces):
        loc = url.findtext("s:loc", "", spaces)
        listed[loc] = {link.get("hreflang"): link.get("href") for link in url.findall("x:link", spaces)}
    for lang in languages:
        if language_url(lang) not in listed:
            errors.append(f"sitemap.xml: does not list {language_url(lang)}")
        elif listed[language_url(lang)] != expected:
            errors.append(f"sitemap.xml: the alternates of {language_url(lang)} are not every language and x-default")
    errors += [f"sitemap.xml: lists {loc}, which is no language's page" for loc in sorted(set(listed) - set(expected.values()))]
    return errors


def github_slug(heading):
    """The anchor GitHub gives a Markdown heading."""
    # A link in a heading keeps its text, not its target; other brackets keep their words:
    # "Connect an AI tool (MCP)" is #connect-an-ai-tool-mcp.
    text = re.sub(r"\]\(.*?\)", "", heading)
    text = re.sub(r"[`*_\[\]]", "", text).strip().lower()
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

    languages, errors = check_texts()
    errors += check_copies() + check_release()

    def language_of(path):
        """The language a page must be in: the one its folder is named after, else English."""
        parts = path.relative_to(site).parts
        return parts[0] if len(parts) > 1 and parts[0] in languages else DEFAULT_LANG

    def home_of(lang):
        return (site / "index.html" if lang == DEFAULT_LANG else site / lang / "index.html").resolve()

    pages = {}
    for path in sorted(site.rglob("*.html")):
        page = Page()
        text = path.read_text(encoding="utf-8")
        page.feed(text)
        if "{{" in text:
            page.errors.append("a {{...}} of the source is left in the page")
        pages[path] = page
    for lang in languages:
        if home_of(lang) not in pages:
            errors.append(f"the page in {lang!r} is missing ({home_of(lang).relative_to(site)})")
    errors += check_sitemap(site, languages)

    for film in ("clipcraft-film", "clipcraft-whats-new"):
        times = {}
        for lang in languages:
            track = site / "media" / f"{film}.{lang}.vtt"
            if track.is_file():
                times[lang] = cue_times(track)
                if not track.read_text(encoding="utf-8").startswith("WEBVTT"):
                    errors.append(f"media/{track.name}: does not start with WEBVTT")
                if times[lang] != times.get(DEFAULT_LANG, times[lang]) or not times[lang]:
                    errors.append(f"media/{track.name}: its cues are not timed like the English ones")

    outside = set()
    not_text = {}  # per page: what a translation must leave as it is
    for path, page in pages.items():
        rel = path.relative_to(site)
        lang = language_of(path)
        errors += [f"{rel}: {e}" for e in page.errors]
        if not page.lang:
            errors.append(f"{rel}: <html> has no lang")
        elif page.lang != lang:
            errors.append(f"{rel}: <html lang={page.lang!r}>, expected {lang!r}")
        for tag, value in page.inner_langs:
            if value not in languages:
                errors.append(f"{rel}: <{tag} lang={value!r}> is not a language of the site")
        if not page.noindex:
            own = language_url(lang) + ("" if path.name == "index.html" else path.name)
            if page.canonical != [own]:
                errors.append(f"{rel}: canonical is {page.canonical}, expected one link to {own}")
            if page.og_url != own:
                errors.append(f"{rel}: og:url is {page.og_url!r}, expected {own}")
            expected = {tag: language_url(tag) for tag in languages} | {"x-default": language_url(DEFAULT_LANG)}
            for tag, href in expected.items():
                if page.alternates.get(tag) != href:
                    errors.append(f"{rel}: no <link rel=\"alternate\" hreflang={tag!r}> to {href}")
            for tag in sorted(set(page.alternates) - set(expected)):
                errors.append(f"{rel}: an alternate for {tag!r}, which is not a language of the site")
        links = []
        if not page.title:
            errors.append(f"{rel}: no <title>")
        if page.h1 != 1:
            errors.append(f"{rel}: {page.h1} <h1> elements, expected 1")

        for tag, attr, value, attrs in page.refs:
            where = f"{rel}: <{tag} {attr}={value!r}>"
            url = urllib.parse.urlsplit(value)
            local = None
            crossing = attrs.get("hreflang") if tag == "a" else None
            if crossing is not None and crossing not in languages:
                errors.append(f"{where}: hreflang {crossing!r} is not a language of the site")
            if tag == "a" and attr == "href" and (url.scheme or value.startswith("//")):
                links.append(value)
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
            # A page stays in its language. Only a link that says where it goes (hreflang) may
            # cross, and then it goes to that language's home page. The <link> elements in
            # <head> and og:url are checked above.
            if target in pages and tag == "a":
                if crossing in languages:
                    if target != home_of(crossing):
                        errors.append(f"{where}: hreflang {crossing!r} but it does not go to that language's home page")
                elif language_of(target) != lang:
                    errors.append(f"{where}: goes into {language_of(target)!r} from a page in {lang!r} (only the language menu may)")
        not_text[path] = {
            "element ids": sorted(page.ids),
            "outside links": sorted(links),
            "<code> texts": sorted(page.code),
            "<kbd> keys": sorted(page.kbd),
        }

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
                continue
            wanted = [lang] if lang == DEFAULT_LANG else [lang, DEFAULT_LANG]
            if [srclang for srclang, _ in video["tracks"]] != wanted:
                errors.append(f"{rel}: the <track> languages are {[t[0] for t in video['tracks']]}, expected {wanted}")
            for srclang, src in video["tracks"]:
                if not src.endswith(f".{srclang}.vtt"):
                    errors.append(f"{rel}: <track srclang={srclang!r}> points at {src!r}")
            for src in video["sources"]:
                file = local_file(src)
                if file.is_file() and file.stat().st_size > VIDEO_BUDGET:
                    errors.append(f"{rel}: {src} is {file.stat().st_size} bytes, over the {VIDEO_BUDGET} budget")

    # A translation changes the text and nothing else.
    for lang in languages[1:]:
        english, translated = not_text.get(home_of(DEFAULT_LANG)), not_text.get(home_of(lang))
        for what in english or {}:
            if translated and translated[what] != english[what]:
                differing = sorted(set(translated[what]) ^ set(english[what]))
                errors.append(f"{lang}/index.html: its {what} differ from the English page's: {differing or 'a different count'}")

    for error in errors:
        print(f"error: {error}")
    print(f"Checked {len(pages)} pages in {len(languages)} languages ({', '.join(languages)}); {len(outside)} outside links not fetched:")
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
