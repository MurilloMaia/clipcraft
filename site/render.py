#!/usr/bin/env python3
"""Write the website's pages in every language, with nothing but the Python standard library.

    python3 site/render.py <out-dir>        # called by site/build.sh

One source, `site/src/index.html`, and one file of texts per language, `site/locales/<tag>.toml`,
give one page per language: English at the root of the site and every other language in a
folder named after its tag (`pt-BR/`, `es/`, `de/`, `fr/`). `site/src/404.html` is written once,
because GitHub Pages serves a single 404 page; it carries every language. `sitemap.xml` lists
every page with its alternates. Nothing is translated in the browser.

What a source page may contain:

    {{key}}           the text `key` of the page's language, as HTML (it may hold <a>, <kbd>, ...)
    {{key|text}}      the same as plain text, escaped: for attributes, <title> and <meta>
    {{de:key}}        the text `key` of one named language (the language hint, the 404 page)
    {{@lang}}         the page's language tag, as in <html lang>
    {{@code}}         its short form for the language button ("PT" for pt-BR)
    {{@root}}         the way from the page to the files every language shares ("" or "../")
    {{@url}}          the page's own address (canonical)
    {{@alternates}}   the <link rel="alternate" hreflang> lines, x-default included
    {{@og_locale}}    the language for Open Graph ("pt_BR")
    {{@track_en}}     on a translated page, the film's English text track as a fallback
    {{@track_en_new}} the same for the 0.14 film
    {{@dl_mac}}       the direct link to the latest release's installer for macOS
                      (releases/latest/download/, so it never changes); also {{@dl_windows}},
                      {{@dl_deb}} and {{@dl_appimage}}
    {{@file_mac}}     that installer's file name; also {{@file_windows}}, {{@file_deb}}, {{@file_appimage}}
    {{@jsonld}}       the page's structured data (schema.org SoftwareApplication), as a JSON-LD block
    {{@home:de}}      the way from the page to the home page of one language
    {{@current:de}}   ` aria-current="page"` when that language is the page's own

A text may itself use a {{@...}} variable. The build stops when a language lacks a key another one has,
has a key no page uses, or uses a key that does not exist; `site/check.py` checks the result.
"""

import json
import pathlib
import re
import sys

try:
    import tomllib
except ImportError:  # Python older than 3.11
    sys.exit("site/render.py needs Python 3.11 or later (for tomllib).")

SITE = pathlib.Path(__file__).resolve().parent
SITE_URL = "https://murillomaia.github.io/clipcraft/"
REPO_URL = "https://github.com/MurilloMaia/clipcraft"
# The installers under the names without a version that every release also carries
# (scripts/release-assets.sh), so a link to releases/latest/download/<name> always works.
INSTALLERS = {
    "mac": "Install-ClipCraft-macOS.dmg",
    "windows": "Install-ClipCraft-Windows-x64.exe",
    "deb": "Install-ClipCraft-Linux-amd64.deb",
    "appimage": "Install-ClipCraft-Linux-x86_64.AppImage",
}
# The first language is the one at the root of the site and the x-default. To add a language:
# add its tag here and in OG_LOCALE, write site/locales/<tag>.toml and
# site/media/clipcraft-film.<tag>.vtt, and add its line to the language lists in site/src/.
LANGS = ["en", "pt-BR", "es", "de", "fr"]
OG_LOCALE = {"en": "en_US", "pt-BR": "pt_BR", "es": "es_ES", "de": "de_DE", "fr": "fr_FR"}
PER_LANGUAGE = ["index.html"]
# Written once: 404.html carries every language; the Mac App Store privacy policy is English
# only (site/check.py lists such pages in ENGLISH_ONLY).
ONCE = ["404.html", "mac-app-store-privacy.html"]

TEXT = re.compile(r"\{\{(?:([A-Za-z-]+):)?([a-z0-9_.]+)(\|text)?\}\}")
VARIABLE = re.compile(r"\{\{@([a-z_]+)(?::([A-Za-z-]+))?\}\}")
BARE_AMPERSAND = re.compile(r"&(?!(?:[A-Za-z]+|#[0-9]+);)")


def flatten(table, prefix=""):
    flat = {}
    for name, value in table.items():
        if isinstance(value, dict):
            flat.update(flatten(value, f"{prefix}{name}."))
        else:
            flat[f"{prefix}{name}"] = value
    return flat


def load_texts(lang):
    with open(SITE / "locales" / f"{lang}.toml", "rb") as file:
        return flatten(tomllib.load(file))


def download_links():
    """The installers' links and file names. They name no version, so the site needs no change
    for a release."""
    variables = {}
    for system, name in INSTALLERS.items():
        variables[f"dl_{system}"] = f"{REPO_URL}/releases/latest/download/{name}"
        variables[f"file_{system}"] = name
    return variables


def json_ld(lang, texts, downloads):
    """The structured data of a page. It is data, not a script: the page's CSP lets it be."""
    data = {
        "@context": "https://schema.org",
        "@type": "SoftwareApplication",
        "name": "ClipCraft",
        "description": texts[lang]["meta.description"],
        "url": page_url(lang),
        "inLanguage": lang,
        "image": f"{SITE_URL}images/social-preview.png",
        "applicationCategory": "UtilitiesApplication",
        "operatingSystem": "macOS 11 or later, Windows (64-bit), Linux (x86-64)",
        "downloadUrl": [downloads[f"dl_{system}"] for system in INSTALLERS],
        "releaseNotes": f"{REPO_URL}/blob/main/CHANGELOG.md",
        "license": ["https://spdx.org/licenses/MIT.html", "https://spdx.org/licenses/Apache-2.0.html"],
        "isAccessibleForFree": True,
        "offers": {"@type": "Offer", "price": "0", "priceCurrency": "USD"},
        "sameAs": REPO_URL,
    }
    # "</" and "<!--" must not appear inside a <script> element.
    body = json.dumps(data, ensure_ascii=False, indent=2).replace("<", "\\u003c")
    return '<script type="application/ld+json">\n' + body + "\n  </script>"


def page_url(lang):
    return SITE_URL if lang == LANGS[0] else f"{SITE_URL}{lang}/"


def home(page_lang, target):
    """The relative link from one language's page to another language's home page."""
    if page_lang == target:
        return "./"
    up = "" if page_lang == LANGS[0] else "../"
    return up if target == LANGS[0] and up else f"{up}{target}/"


def plain(value):
    return value.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace('"', "&quot;")


def render(source, name, lang, texts, errors, downloads):
    used = set()

    def text(match):
        other, key, as_text = match.groups()
        used.add(key)
        table = texts.get(other or lang)
        if table is None:
            errors.append(f"{name}: {match.group(0)} names a language that has no file")
            return ""
        value = table.get(key)
        if not isinstance(value, str) or not value.strip():
            errors.append(f"{name}: {other or lang}.toml has no text for {key!r}")
            return ""
        if as_text:
            if "<" in value or "&" in value:
                errors.append(f"{name}: {key!r} in {other or lang}.toml is used as plain text but holds markup")
            return plain(value)
        if BARE_AMPERSAND.search(value):
            errors.append(f"{name}: {key!r} in {other or lang}.toml has a bare & (write &amp;)")
        return value

    root = "" if lang == LANGS[0] else "../"

    def english_track(film, key):
        # On a translated page, a film's English text track as a fallback.
        if lang == LANGS[0]:
            return ""
        return '\n              <track kind="descriptions" src="{}media/{}.{}.vtt" srclang="{}" label="{} (English)">'.format(
            root, film, LANGS[0], LANGS[0], plain(texts[LANGS[0]].get(key, ""))
        )

    variables = {
        "lang": lang,
        "code": lang.split("-")[0].upper(),
        "root": root,
        "url": page_url(lang),
        "og_locale": OG_LOCALE[lang],
        "alternates": "\n  ".join(
            [f'<link rel="alternate" hreflang="{tag}" href="{page_url(tag)}">' for tag in LANGS]
            + [f'<link rel="alternate" hreflang="x-default" href="{page_url(LANGS[0])}">']
        ),
        "track_en": english_track("clipcraft-film", "film.track"),
        "track_en_new": english_track("clipcraft-whats-new", "whatsnew.track"),
        "jsonld": json_ld(lang, texts, downloads),
        **downloads,
    }

    def variable(match):
        variable_name, argument = match.groups()
        if variable_name == "home" and argument in LANGS:
            return home(lang, argument)
        if variable_name == "current" and argument in LANGS:
            return ' aria-current="page"' if argument == lang else ""
        if argument is None and variable_name in variables:
            return variables[variable_name]
        errors.append(f"{name}: unknown {match.group(0)}")
        return ""

    out = VARIABLE.sub(variable, TEXT.sub(text, source))
    if "{{" in out:
        errors.append(f"{name}: a {{{{...}}}} that is neither a text nor a variable is left in the page")
    return out, used


def sitemap():
    lines = [
        '<?xml version="1.0" encoding="UTF-8"?>',
        '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">',
    ]
    for lang in LANGS:
        lines += ["  <url>", f"    <loc>{page_url(lang)}</loc>"]
        lines += [f'    <xhtml:link rel="alternate" hreflang="{tag}" href="{page_url(tag)}"/>' for tag in LANGS]
        lines += [f'    <xhtml:link rel="alternate" hreflang="x-default" href="{page_url(LANGS[0])}"/>', "  </url>"]
    return "\n".join(lines + ["</urlset>", ""])


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    out = pathlib.Path(sys.argv[1])
    texts = {lang: load_texts(lang) for lang in LANGS}
    downloads = download_links()
    errors = []

    reference = set(texts[LANGS[0]])
    for lang in LANGS[1:]:
        for key in sorted(reference - set(texts[lang])):
            errors.append(f"{lang}.toml lacks {key!r}")
        for key in sorted(set(texts[lang]) - reference):
            errors.append(f"{lang}.toml has {key!r}, which {LANGS[0]}.toml does not")

    used = set()
    for name in PER_LANGUAGE:
        source = (SITE / "src" / name).read_text(encoding="utf-8")
        for lang in LANGS:
            folder = out if lang == LANGS[0] else out / lang
            folder.mkdir(parents=True, exist_ok=True)
            page, keys = render(source, name, lang, texts, errors, downloads)
            used |= keys
            (folder / name).write_text(page, encoding="utf-8")
    for name in ONCE:
        source = (SITE / "src" / name).read_text(encoding="utf-8")
        page, keys = render(source, name, LANGS[0], texts, errors, downloads)
        used |= keys
        (out / name).write_text(page, encoding="utf-8")
    (out / "sitemap.xml").write_text(sitemap(), encoding="utf-8")

    for key in sorted(reference - used):
        errors.append(f"no page uses the text {key!r}")
    if errors:
        for error in dict.fromkeys(errors):
            print(f"error: {error}", file=sys.stderr)
        sys.exit(f"{len(dict.fromkeys(errors))} problem(s) in the pages or their texts.")


if __name__ == "__main__":
    main()
