# The website

The source of <https://murillomaia.github.io/clipcraft/>. It is not part of the app.

- `src/`: the page, hand-written HTML, CSS and JavaScript. `index.html` and `404.html` hold
  `{{key}}` where a text goes.
  `mac-app-store-privacy.html` is the privacy policy of the Mac App Store edition (its address
  is in App Store Connect, so do not rename it). It is English only, with its text in the page.
- `locales/`: the texts, one file per language (`en`, `pt-BR`, `es`, `de`, `fr`), all with the
  same keys. English is the source.
- `media/`: the rendered films, their posters and their text tracks in each language; and the
  site's own lighter copies of the screenshots (`images/*.webp`, from `docs/images/`) and of
  Inter (`fonts/*.woff2`, from `assets/fonts/`). `assets.sh` makes those copies (it needs `cwebp`
  and Python's `fontTools` with `brotli`); run it after a screenshot or a font changes and
  commit the result. `media/SOURCES.sha256` records what each copy was made from.
- The download links point at `releases/latest/download/<name>`, with the installers' names
  without a version that every release carries (`scripts/release-assets.sh`), so the site needs
  no change and no deploy for a release.
- [`video/`](video/README.md): the films' source and how to render them again.
- `build.sh`: writes the page in every language (`render.py`) and copies those files, the
  link-preview picture from `docs/images/` and the icons from `assets/` into one folder.
  `check.py`: checks that folder offline (links, anchors, links into this repository, the
  Content-Security-Policy rules, sizes, the copies against their sources, the installer names, and
  the languages: keys, `lang`, canonical and `hreflang` links, the sitemap).

```sh
site/build.sh _site
python3 site/check.py _site
```

Both need Python 3.11 or later and nothing else. Then look at it with
`python3 -m http.server -d _site` (stop it when you are done) or open `_site/index.html` in a
browser. `.github/workflows/pages.yml` runs the same two commands on every pull request that
touches the site and deploys on a push to `main`.

## Languages

English is at the root of the site and every other language in a folder named after its tag:
`/`, `/pt-BR/`, `/es/`, `/de/`, `/fr/`. The pages are written at build time; nothing is
translated in the browser and nothing is fetched. Styles, scripts, pictures, fonts and the
film are shared, at the root.

- Every page names its language (`<html lang>`), its own address (canonical) and the same page
  in the other languages (`hreflang`, with English as `x-default`); `sitemap.xml` lists them all.
- The language menu in the header and the list in the footer are plain links, each language
  named in itself. The page never changes language by itself. When the browser asks for
  another language the site has, one line above the header offers it; closing it, or picking a
  language, is remembered in this browser (`localStorage`, no cookie).
- GitHub Pages serves one `404.html` for every missing address, so that page says the same
  thing in every language.
- The film's words are on screen in English. Its description is translated: on the page
  ("Read what the film shows") and as a text track, `media/clipcraft-film.<tag>.vtt`, with the
  English track as a second choice.

The texts follow the app's translations (`crates/clipcraft-i18n/locales/`) and
[the glossary](../crates/clipcraft-i18n/i18n/GLOSSARY.md), so a feature has the same name on
the site and in the app; "Snippets" and "Secrets" stay in English. A text may hold `<a>`,
`<strong>`, `<kbd>` and `<code>`: translate the words and leave the rest, which `check.py`
compares with the English page. Change the English text first, then every other language in
the same change; the build stops when a key is missing, left over or unused.

To add a language: add its tag to `LANGS` and `OG_LOCALE` in `render.py`, write
`locales/<tag>.toml` and `media/clipcraft-film.<tag>.vtt` (same cue times as the English
one), and add its line to the three language lists in `src/index.html` and to `src/404.html`.
