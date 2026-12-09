# The films on the website

`index.html` in this folder is the source of the 35-second film at the top of
<https://murillomaia.github.io/clipcraft/>, and `whats-new/index.html` the source of the 46-second
film about 0.14 (AI tools through MCP, and what else shipped since 0.8) in the "New in 0.14" section.
Each is a [HyperFrames](https://github.com/heygen-com/hyperframes)
composition: plain HTML and CSS, plus a script that draws any moment of the film from its time
alone.

HyperFrames (by HeyGen, Apache-2.0) is a renderer, not something the website loads. It opens the
composition in headless Chrome, seeks it frame by frame, and encodes the frames with FFmpeg. Only
the finished files are published:

| File | What |
| --- | --- |
| `site/media/clipcraft-film.mp4` | H.264, 1920×1080, 30 fps, 35 s, no sound |
| `site/media/clipcraft-film-poster.jpg` | the frame at 12 s (the pop-up with a search typed in), shown before the film plays |
| `site/media/clipcraft-film.<tag>.vtt` | text descriptions of the scenes, one file per language of the site (written by hand) |
| `site/media/clipcraft-whats-new.mp4`, `-poster.jpg`, `.<tag>.vtt` | the same for the 0.14 film (46 s; poster at 2.4 s) |

## Render it again

```sh
cd site/video
npm ci            # HyperFrames, at the exact version in package-lock.json
./render.sh             # lint, render, compress, write site/media/
./render.sh whats-new   # the same for the 0.14 film
```

You need Node (the version in `.nvmrc`), FFmpeg, and Chrome (HyperFrames uses an installed one, or
`npx hyperframes browser` downloads one). On an Apple M2 Max the whole script takes about a
minute. `./render.sh --check` only lints, both films.

`render.sh` copies the Inter fonts and the icon from the repository's `assets/` into
`site/video/assets/` and `site/video/whats-new/assets/` (ignored by git), so nothing is stored
twice. It turns off HyperFrames' usage reports and update check.

## Why the rendered film is committed

The Pages workflow publishes the site, so it is kept as small as possible: `site/build.sh` copies
files and `site/check.py` checks them, with nothing but Bash and Python. Rendering there would add
an npm install of about 110 MB, a Chrome download and FFmpeg to the job that deploys, and the
frames would depend on the runner's Chrome and fonts. The film changes rarely and is about 2.3 MB,
so it is rendered on a developer's machine and committed with its source. The workflow still lints
the source with the pinned HyperFrames on every pull request (the `film` job in
`.github/workflows/pages.yml`), and `site/check.py` fails if the film grows past 5 MB.

## Change the film

- Everything is in `index.html`: the styles, the scenes (an HTML recreation of ClipCraft's dark
  theme, with the sample items of `docs/images/history-dark.png` and `popup.png`), and at the
  bottom the `draw(t)` function that sets every moving property for the time `t` in seconds.
- There is no animation library and no timer. HyperFrames sends an `hf-seek` event for each frame
  and `draw` handles it, which is why two renders give the same frames. Keep it that way: no
  `Date.now()`, no `Math.random()`, no CSS transitions.
- To look at one moment without rendering, run `./render.sh --check` once (it copies the assets),
  then open `index.html?t=12.5` in a browser, or run
  `npx hyperframes snapshot . --at 5.2,12.6,26`.
- When the scenes or their times change, update the description under "Read what the film shows"
  (`film.s1` to `film.s7` in every `site/locales/<tag>.toml`) and the cues in every
  `site/media/clipcraft-film.<tag>.vtt`; `site/check.py` fails when their times differ. For the
  0.14 film these are `whatsnew.s1` to `whatsnew.s8` and `clipcraft-whats-new.<tag>.vtt`.
- The 0.14 film's ClipCraft screens use the wording of the real app: render them with
  `--screenshot` and the `CLIPCRAFT_AI_TOOLS`, `CLIPCRAFT_AI_SNIPPETS` and `CLIPCRAFT_AI_CONFIRM`
  hooks (docs/dev/testing.md) before changing them. Its AI tool is a made-up "Assistant", not any
  real product.
