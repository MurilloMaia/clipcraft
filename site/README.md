# The website

The source of <https://murillomaia.github.io/clipcraft/>. It is not part of the app.

- `src/`: the page, hand-written HTML, CSS and JavaScript.
- `media/`: the rendered film, its poster and its text track.
- [`video/`](video/README.md): the film's source and how to render it again.
- `build.sh`: copies the page, the pictures from `docs/images/`, and the icons and fonts from
  `assets/` into one folder. `check.py`: checks that folder offline (links, anchors, links into
  this repository, the Content-Security-Policy rules, sizes).

```sh
site/build.sh _site
python3 site/check.py _site
```

Then open `_site/index.html` in a browser. `.github/workflows/pages.yml` runs the same two
commands on every pull request that touches the site and deploys on a push to `main`.
