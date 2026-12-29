# Flathub and the Snap Store: an evaluation (#305)

Linux packages today: the `.deb`, the `.rpm` and the AppImage from each release, and the AUR's
`clipcraft-bin` ([packaging.md](packaging.md#linux)). This page asks whether ClipCraft should
also be on Flathub and in the Snap Store: what a sandbox would let a clipboard manager do, what
would have to change, and a recommendation. Written on 2026-12-25 from ClipCraft's code at
0.24.0 and the stores' public documentation; nothing here was built or submitted. The decision
is the owner's: both stores are published from the owner's own account.

## What ClipCraft needs from Linux, and how it does it today

| Feature | How (crate) | Display server |
| --- | --- | --- |
| Read the clipboard in the background | `arboard` on X11; `wl-clipboard-rs` (the data-control protocol) on Wayland | X11; Wayland only where the compositor offers data-control (KDE, wlroots; not GNOME) |
| Global shortcuts | `global-hotkey` (an X11 key grab) | X11, or XWayland where the desktop passes keys on |
| Paste for you | `enigo` (X11 XTest) | X11 |
| Which app is in front | `x11rb`, `_NET_ACTIVE_WINDOW` (`x11_front.rs`) | X11 only |
| Tray icon | `tray-icon` with `ksni` (StatusNotifierItem on the session bus) | either |
| Secrets | `keyring` (the Secret Service on the session bus) | either |
| Notifications | `zbus` to `org.freedesktop.Notifications` (#364) | either |
| Open at login | `auto_launch`: a file in `~/.config/autostart` that starts the program's own path | either |
| Updates | `update_install.rs`: installs only for the AppImage and a dpkg-installed `.deb`; anything else gets the notice and a link | either |

The Wayland limits in the README apply to every package: a sandbox cannot give an app more
than the display server does.

## Flathub

**What the sandbox allows.** Every feature in the table runs through two things a Flatpak can
be given: the display server's socket and names on the session bus.

- **X11:** `--socket=x11` with `--share=ipc`. X11 does not separate one client from another, so
  the background clipboard, the key grab, XTest and `_NET_ACTIVE_WINDOW` work as they do
  outside the sandbox.
- **Wayland:** `--socket=wayland` behaves like a native app on Wayland, with the same limits.
  `x11` and `wayland` are both basic permissions, free to use on Flathub
  ([Sandbox Permissions](https://docs.flatpak.org/en/latest/sandbox-permissions.html)).
- **Tray:** `--talk-name=org.kde.StatusNotifierWatcher`.
- **Secrets:** `--talk-name=org.freedesktop.secrets`. Without it, `keyring` cannot reach the
  keyring.
- **Notifications:** `--talk-name=org.freedesktop.Notifications` works, but Flathub marks an app
  that talks to the notification server directly as "potentially unsafe" and asks apps to use
  the Notification portal
  ([forum thread](https://discourse.flathub.org/t/why-did-adding-notification-support-in-my-app-label-it-potentially-unsafe/11121)).

With these permissions, Flathub would show ClipCraft with a low safety rating, because of X11
and the session-bus names. That is honest: a clipboard manager on X11 sees every window's
clipboard.

**What would have to change in ClipCraft** (each its own PR; none changes the other packages):

1. **Open at login** inside a Flatpak goes through the Background portal (`RequestBackground`
   with `autostart`). Today's `~/.config/autostart` file would land in the sandbox's own folder,
   and its path (`/app/bin/clipcraft`) means nothing outside.
2. **Notifications** through the Notification portal when sandboxed (or for everyone on Linux).
3. **Updates:** inside a Flatpak (`/.flatpak-info` exists), say that Flathub updates ClipCraft
   and show no download link. Flathub leaves the update policy to the user's store, and an app
   that checks by itself would duplicate it
   ([Updates](https://docs.flathub.org/docs/for-app-authors/updates)).
4. **New files:** an AppStream metainfo file (`io.github.murillomaia.clipcraft.metainfo.xml`,
   with screenshots and a content rating), and a desktop entry and icons named after the app ID.
   cargo-packager names them `clipcraft`.
5. **The manifest:** built from source with the crates vendored (`flatpak-cargo-generator`),
   because Flathub builds offline. Flathub expects a source build for open-source apps,
   although repackaged binaries have been accepted
   ([forum](https://discourse.flathub.org/t/flatpaks-of-precompiled-binaries-allowed/5830)).
   ClipCraft has only crates.io dependencies, so vendoring is mechanical.

**Data:** a Flatpak keeps its data in `~/.var/app/io.github.murillomaia.clipcraft/`, so a
Flathub copy starts with its own empty history. Moving from the `.deb` would go through Backup.

**Recommendation: go**, after changes 1 to 3. Flathub is the one store every desktop
distribution can use (Fedora Silverblue, Steam Deck, Linux Mint, elementary), with updates the
user's store installs. Nothing a clipboard manager needs is denied; the cost is the work above
and a `flathub/io.github.murillomaia.clipcraft` repository to keep up to date, opened by the
owner's submission.

## Snap Store

**What strict confinement allows.** Classic confinement is not available for a clipboard manager.
Snap reviewers told a clipboard manager that asked for it that fitting one of classic's
categories is a hard requirement, and pointed to the `x11`, `wayland`, `desktop` and `unity7`
interfaces instead
([forum thread](https://forum.snapcraft.io/t/classic-confinement-request-for-floatboard/52091)).
Under strict confinement:

- `x11` gives what it gives a Flatpak: the background clipboard, the key grab, XTest and the
  active window. `wayland` gives the native Wayland behaviour.
- **Secrets:** `password-manager-service` is not connected by default. Without an auto-connection
  granted by the store, Secrets do not work until the user runs `snap connect`.
- **Tray:** `unity7` or `desktop` are expected to cover StatusNotifierItem; confirm in a test
  build.
- **Open at login:** snapcraft's `autostart` key, with the desktop file in
  `$SNAP_USER_DATA/.config/autostart`. That is a different path from today's, so it needs code,
  as for Flathub.
- **Updates:** snapd refreshes the snap, so the same change as Flathub's 3.

**Recommendation: no-go for now.** Snaps are mostly used on Ubuntu, which already has the `.deb`.
A snap would add a second store and name for the owner to keep, a review for the Secrets
auto-connection, and an autostart path of its own, for few new users. Revisit if people ask for
it. The Flathub changes (1 to 3) would carry over.

## Next step

If the owner agrees, open an issue for Flathub with changes 1 to 5. #305's remaining boxes
become this page (both decisions) and the AUR push.
