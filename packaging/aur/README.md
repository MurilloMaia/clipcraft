# AUR package: `clipcraft-bin` (#305)

`clipcraft-bin/PKGBUILD` repackages the release's `.deb` for Arch Linux and the distributions
based on it. The package has the same two programs, desktop entry and icons as the `.deb`, plus
the two licence files. `makepkg` checks every download against the SHA-256 in the `PKGBUILD`.
The `.deb`'s value is the one in the release's signed `SHA256SUMS.txt`. Nothing is compiled.

The [AUR](https://aur.archlinux.org/) keeps its own git repository per package. These files are
the copy kept here, so a change can be reviewed and tested before it is pushed there.

## Updating it for a release

1. In `PKGBUILD`, set `pkgver` to the new version and `pkgrel=1`.
2. Replace the first `sha256sums` value with the line for `clipcraft_<version>_amd64.deb` from
   that release's `SHA256SUMS.txt`. Check the file's minisign signature first
   ([updates.md](../../docs/user/updates.md#release-signing-keys)).
3. The other two values are the licence files at the new tag. They change only if the licence
   text changes. `sha256sum` the files at
   `https://raw.githubusercontent.com/MurilloMaia/clipcraft/v<version>/LICENSE-MIT` (and
   `LICENSE-APACHE`) to be sure.
4. Regenerate `.SRCINFO`: `makepkg --printsrcinfo > .SRCINFO` (on Arch, or in the container
   below).
5. Test it, then commit both files here and push them to the AUR repository.

A packaging-only fix to the same version raises `pkgrel` instead of `pkgver`.

## Testing it

Run this from the repository root. It needs Docker, about 3 GB of disk and the `linux/amd64`
platform (emulated on an Arm Mac). It builds the package as a normal user, runs `namcap`,
installs it, prints `clipcraft-cli --version`, and renders the app once with `--screenshot` on
sample data under Xvfb. The data folder and `HOME` are fresh temporary folders:

```sh
docker run --rm --init --platform linux/amd64 --label clipcraft=1 --name clipcraft-aur-1 \
  -v "$PWD/packaging/aur/clipcraft-bin:/in:ro" -v "$(mktemp -d):/out" archlinux:latest bash -c '
  set -euo pipefail
  sed -i "s/^\[options\]/[options]\nDisableSandbox/" /etc/pacman.conf  # pacman sandbox fails under emulation
  pacman -Syu --noconfirm --needed base-devel namcap xorg-server-xvfb mesa >/dev/null
  pacman -S --noconfirm --needed $(bash -c "source /in/PKGBUILD; echo \${depends[@]}") >/dev/null
  useradd -m builder && install -d -o builder /home/builder/pkg && cp /in/PKGBUILD /home/builder/pkg/
  cd /home/builder/pkg && su builder -c "makepkg -f --noconfirm"
  namcap PKGBUILD clipcraft-bin-*.pkg.tar.zst || true
  pacman -U --noconfirm clipcraft-bin-*.pkg.tar.zst && clipcraft-cli --version
  d=$(mktemp -d) h=$(mktemp -d)
  HOME=$h XDG_CONFIG_HOME=$h XDG_DATA_HOME=$h CLIPCRAFT_DATA_DIR=$d \
    timeout 120 xvfb-run -a clipcraft --screenshot /out/shot.png'
docker image rm archlinux:latest   # if nothing else of yours uses it
```

Expect a few `namcap` warnings. One is "Dependency included, but may not be needed" for the X11,
Wayland, OpenGL, D-Bus and fontconfig libraries: winit and eframe open those at run time, so
namcap cannot see them, but without them the window does not open. The other is "Unused shared
library ld-linux".

## Updates in the app

The in-app updater (`apps/clipcraft/src/update_install.rs`, `kind_for`) knows the AppImage and
the `.deb` on Linux. A copy installed by pacman is neither, so the updater treats it like a copy
built from source: it tells you that a new version is out, and downloads nothing. The update
comes with the next `pacman -Syu` (or the AUR helper's update) once the package is bumped.

## Publishing (owner)

The AUR package belongs to the AUR account that first pushes it. It needs an account at
aur.archlinux.org with an SSH key. Then:

```sh
git clone ssh://aur@aur.archlinux.org/clipcraft-bin.git
cp packaging/aur/clipcraft-bin/{PKGBUILD,.SRCINFO} clipcraft-bin/
cd clipcraft-bin && git add PKGBUILD .SRCINFO && git commit -m "clipcraft-bin 0.24.0-1" && git push
```
