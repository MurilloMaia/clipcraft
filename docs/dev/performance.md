# Performance: idle CPU and memory

How to measure ClipCraft's CPU and memory while it sits in the background, what the
measurements of December 2026 found, and what has already been tried. A clipboard manager runs
all day, so what it costs while nobody uses it matters more than what it costs while it is in
use.

Open work: [#346](https://github.com/MurilloMaia/clipcraft/issues/346) (idle CPU) and
[#348](https://github.com/MurilloMaia/clipcraft/issues/348) (baseline memory).

## How to measure (macOS)

Never measure with the real data folder. Run the build under test with a fresh one, and stop
it when you are done:

```sh
CLIPCRAFT_DATA_DIR=$(mktemp -d) /Applications/ClipCraft.app/Contents/MacOS/clipcraft
```

The same works for a local release build (`target/release/clipcraft`). A release build has no
data guard (`guard.rs`), so `CLIPCRAFT_DATA_DIR` is what keeps it away from your history.

- **Memory:** `footprint -p <pid>`. Its "Footprint" is the phys footprint, the number Activity
  Monitor's "Memory" column shows and the one macOS uses under memory pressure. RSS from `ps`
  is misleading here: it counts shared framework pages and leaves compressed memory out.
  `footprint` also breaks the footprint down by kind (`Malloc Small`, `IOSurface`, `CG Image`,
  graphics).
- **CPU:** `ps -o %cpu= -p <pid>`, sampled every 15 s for two minutes, or the CPU time
  `ps -o time=` before and after a 10 s window.
- **Where the CPU goes:** `sample <pid> 10 -file out.txt`, then read "Sort by top of stack".
- **Where the memory goes:** build a release with symbols, run it with
  `MallocStackLogging=1`, and read the live allocations with
  `malloc_history <pid> -callTree -collapseRecursion`. To keep the symbols:

  ```sh
  CARGO_PROFILE_RELEASE_STRIP=none CARGO_PROFILE_RELEASE_DEBUG=line-tables-only \
    cargo build --release --locked -p clipcraft --target-dir target/memprof
  ```

  `malloc_history` adds about 16 MB of its own ("Performance Tool Data"). Leave that out of
  the numbers.
- **A/B runs:** the footprint moves by a few MB from run to run. Compare two builds in turns,
  three runs each, 30 s after start-up, each with its own empty data folder.
- **Equal histories:** a new data folder starts with `max_history = 50`. To compare with
  another app, set the same limit in both (`settings.json` of the temporary folder), then copy
  the same items into both while both run. The 2026 runs copied 140 texts (short words, links,
  code, paragraphs up to 2.5 KB) and 10 PNGs, one copy a second, twice.

## What the 2026-12-08 runs found

ClipCraft 0.12.1 against two native AppKit clipboard managers, all with the window hidden:

| Moment | AppKit app A | AppKit app B | ClipCraft |
| --- | --- | --- | --- |
| Empty, idle | 21 MB | 30 MB | 42–65 MB |
| Relaunched with 150 items | 30 MB | 55 MB | 66–74 MB |
| Peak while copying up to 200 items | 259 MB | 223 MB | 65–103 MB |
| Settled, 200 items | 111 MB | 146 MB | 56–65 MB |
| Idle CPU | 0.0 % | 0.0 % | 0.2–3 % |

The other two keep every item, pictures included, in memory. ClipCraft keeps the history in
SQLite and the pictures on disk, so its memory barely moves as the history grows. It loses on
the fixed cost, and on idle CPU.

### Idle CPU ([#346](https://github.com/MurilloMaia/clipcraft/issues/346))

Two `sample` runs of 10 s each, with the window hidden:

| On the clipboard | Idle CPU | Hot in the sample |
| --- | --- | --- |
| Short text | ~0.2–0.8 % | reading the text, `NSWorkspace frontmostApplication` |
| A PNG picture | ~3 % (0.29 s in 10 s) | PNG decoding (`png_read_filter_row_paeth3_apple`) |

- **The window is not the cause:** while hidden it does not repaint. The main thread stays
  blocked in the run loop for the whole sample.
- **Neither are the other threads:** the OCR thread wakes every 3 s when idle (`IDLE_WAIT`),
  the update scheduler sleeps for long stretches, and the save thread wakes only when there is
  something to write.
- **The cost is the clipboard watcher** (`monitor.rs`). Every 500 ms it reads the file list,
  then the whole text, and when there is no text it calls `get_image()`, which decodes the
  picture into RGBA. It hashes what it read and compares the hash with the last copy, and it
  does all this even when nothing changed. The system's change counter
  (`platform::clipboard_generation()`) is already read for the formatting check (#327), but it
  is not used to skip the pass.

### The fix for the clipboard watcher (#346)

The watcher now takes the change counter at the start of each pass and skips the clipboard
read, the picture decode and the hashing when the counter is the one it saw after its last
complete read (`monitor.rs`, `Gate`). It reads again, as before, when:

- the counter differs (compared for equality, so a wrap-around is a change like any other);
- the system has no counter (Linux), or this is the first pass after start-up;
- something else the pass depends on changed: pause, "Save images", "Save files", "Keep
  formatting", or the seen hash (a paste or a wiped secret resets it);
- the last read failed for a reason other than "nothing of that kind on the clipboard", or
  found nothing at all to read (on macOS the change count moves when an app clears the
  pasteboard, not when it then writes to it, so an empty read may fall in between; reading an
  empty clipboard is cheap);
- the last read is 30 s old (`COUNTER_TRUST`), as a guard against a counter that wrapped onto
  its old value or an owner that changes the clipboard without bumping it.

The counter is read before the clipboard, so a copy that lands during a read shows as a change
on the next pass. What still runs every 500 ms: the store housekeeping (expiry, save) and the
query for the front app, which `prev_front` and the recent-apps list need on every pass. The
front-app query is the rest of the "short text" cost above.

Not measured: the run needs the real system clipboard (a PNG has to be copied for the
"after" number, and the app would take whatever the user has copied into its history), and
other sessions use this machine's clipboard at the same time. Repeat the two `sample` runs
above, short text and a PNG on the clipboard, with the build before and after this change
and a fresh `CLIPCRAFT_DATA_DIR`: the PNG case should fall from ~3 % to the level of the text
case or below, since `png_read_filter_row_paeth3_apple` should no longer appear.

### Baseline memory ([#348](https://github.com/MurilloMaia/clipcraft/issues/348))

Measured with a release build of `main` (5d97426) with symbols and an empty data folder:
about 42 MB.

| Origin | Memory |
| --- | --- |
| Malloc in use, mostly AppKit, CoreAnimation and Metal objects | ~20 MB |
| `CAMetalLayer` drawables (IOSurface) | 4.4 MB |
| Other GPU memory (textures, buffers) | ~3.6 MB |
| The Dock icon built at run time from `with_icon` (`CG Image`) | ~2.5 MB |
| NSWindow and CoreAnimation | ~3.5 MB |
| Binary and library statics, stacks, page tables | the rest |

ClipCraft's own code holds little of this: the egui context about 1 MB, the app code about
0.5 MB, the system font scan (fontique) 0.4 MB, the store 0.3 MB, the tray 0.2 MB, SQLite
0.1 MB. The GPU memory stays the same with the window shown, hidden, or started with
`--hidden`.

## Letting go of memory while the window is hidden (#348)

eframe 0.37 keeps calling `App::logic` for a hidden window but runs no egui pass and paints
nothing, so the lists' `ui` code does not run. `Media` (`views.rs`) notes the time of the last
drawn frame on a real monotonic clock (`std::time::Instant`: egui's own `input.time` only moves in
a drawn pass, and `Context::run_logic` leaves it alone, so it stands still while the window is
hidden); 30 s (`EVICT_AFTER_HIDDEN_SECS`) after it, `ShelfApp::evict_media_while_hidden`
drops every picture texture and app icon, and frees them on the GPU at once through
`Frame::wgpu_render_state()` (egui would free them only in the next painted frame, which a hidden
window does not have). They load again, a few per frame, when the window is shown. `hide_window`
asks for a wake-up after the timeout so the eviction does not wait for another event.
The eviction only runs where a hidden window gets `logic` without a `ui` pass, which is how
eframe 0.37 treats a hidden window on macOS. If a window hidden to the tray on Windows or Linux
still gets full `ui` passes, it counts as drawn and nothing is evicted there; this has not been
checked on those systems.

What stays: the font atlas and the egui texture of the interface, and the wgpu surface with its
`CAMetalLayer` drawables. eframe does not hand the app its `egui_wgpu::winit::Painter`, whose
`set_window(id, None)` is the only call that drops surfaces (it is not reachable from `App`, and
`eframe` re-creates the surface on the next redraw), so the 4.4 MB of drawables cannot be
released without dropping and recreating the window. That is the part of #348 still open.

To measure this: empty data folder, window hidden, `footprint -p <pid>` at 20 s (before the
timeout) and at 60 s (after it), three runs each, on a build with and without the change. With
an empty history there are no pictures, so little changes; fill the history with a few dozen
PNGs and scroll the list (app icons on) before hiding to see the difference.

## Options for the GPU surface (0.18.0 measurements)

Measured on 2026-12-11 for [#348](https://github.com/MurilloMaia/clipcraft/issues/348), on an
Apple M2 Max, with release builds, `--hidden`, an empty `CLIPCRAFT_DATA_DIR` per run, `footprint -p`
(`-j`, in bytes) at 20 s (before the 30 s eviction) and 60 s (after it), three runs per variant,
variants interleaved. The decision for 0.18.0 was to measure and document, with no change in
behaviour; every variant is a throwaway branch, none merged.

**Read this first: the surface itself could not be measured.** The Mac was at the lock screen with
both displays asleep (`CGSSessionScreenIsLocked`). In that state the window never reaches the
screen: winit sends no `Occluded` events (`ViewportInfo::occluded` stays `None`), so eframe takes
the window as visible and runs a `ui` pass every second even after `NSApplication.hide` (the
"logic without `ui`" path of the section above never engages), `footprint` shows no `IOSurface`
at all, and a window of 3000x1800 points had the same footprint as one of 900x600. So the
`CAMetalLayer` drawables (4.4 MB in the issue) are not in these numbers, and variants 2a and 2b,
which only act on them, show no gain here. What the numbers below do tell: the baseline in this
state (about 34 MB, against the issue's 42 MB), what costs memory that is not the drawables, and
the CPU-side cost of opening. **Repeat the runs on an unlocked Mac before choosing** (the method
is the one above; the prototypes print `proto ...` lines to stderr, see "Prototype branches").
"Open" below is the time from the request (`clipcraft-cli show`) to the first `ui` pass and to the
`logic` call after it (the frame before it has been painted), logged by the prototypes; it leaves
out the compositor, which the lock screen does not run.

| Variant | 20 s (MB): mean, runs | 60 s (MB): mean, runs | Saved at 60 s | Open (first ui / first frame) | To ship |
| --- | --- | --- | --- | --- | --- |
| **Baseline** (0.18.0, window hidden from the start) | 34.6: 34.7, 34.8, 34.2 | 34.1: 34.4, 34.2, 33.6 | | | |
| Baseline after one show and hide (pop-up mode, hidden after 3 s) | 34.3: 33.9, 34.7, 34.3 | 31.6: 31.3, 31.9, 31.7 | | 0.1 ms / 17 ms (the window already counts as visible, see above) | |
| Baseline after one show and hide (window mode) | 34.8: 34.6, 34.8, 35.0 | 31.5: 31.9, 31.4, 31.3 | | 4.6 ms / 7.8 ms | |
| 1. Recreate the window, hidden from the start (`wip/348-recreate-038`) | 30.4: 30.3, 30.6, 30.3 | 30.4: 30.3, 30.6, 30.4 | 3.7 | | see below |
| 1. Recreate, after one show and hide (window mode) | 33.2: 33.0, 33.3, 33.3 | 33.2: 33.0, 33.4, 33.3 | -1.7 against the baseline after a cycle (the eviction no longer runs) | 12 ms / 36 ms (+8 / +28 ms) | |
| 2a. Shrink the window to 1x1 before hiding (`wip/348-shrink`) | 34.9: 34.5, 34.6, 35.6 | 34.5: 34.1, 34.2, 35.1 | 0 (not measurable here) | same as the baseline | small, see below |
| 2a. Shrink, after one show and hide (pop-up mode) | 36.9: 36.8, 37.6, 36.4 | 34.7: 34.4, 35.1, 34.5 | -3.1 (worse) | same as the baseline | |
| 2b. `CAMetalLayer.drawableSize` or surface drop through public API | not built | not built | | | not reachable, see below |
| 3. eframe/egui 0.38.0 (`wip/348-eframe-038`), hidden from the start | 34.6: 34.4, 34.7, 34.8 | 34.2: 34.0, 34.1, 34.4 | 0 | | 7 source lines, see below |
| 3. eframe 0.38.0, after one show and hide (pop-up mode) | 34.8: 35.1, 34.7, 34.6 | 31.6: 31.5, 31.8, 31.6 | 0 | same as the baseline | |
| 4. Dock icon inside an ad-hoc signed `.app`, as shipped (`with_icon`) | 34.4: 34.3, 34.7, 34.2 | 33.9: 33.8, 34.2, 33.7 | | | |
| 4. Same bundle, icon handed back to AppKit 3 s after start (`wip/348-dock-icon`) | 31.6: 32.0, 31.8, 31.2 | 28.6: 28.9, 28.7, 28.3 | **5.3** | none | about 8 lines of `unsafe` in `platform.rs` |

### 1. Recreate the window

eframe 0.37 has no way to close and recreate the root window: the root viewport and its
`wgpu` surface live as long as the app, and `Painter::set_window(id, None)`, the only call that
drops a surface, is reached only for a viewport that eframe itself recreates or removes. What
eframe does support is a child viewport that exists only while the parent keeps asking for it:
`Context::show_viewport_immediate` in each `ui` pass, and a window that is not asked for in a
pass is destroyed together with its surface (`gc_viewports`). The prototype makes the root a 1x1
transparent window that stays on screen, runs the whole interface (`ui` renamed `main_ui`) in
that child, closes the child when the window hides (after `NSApplication.hide` has been held for
3 frames) and asks for it again in `platform::show`.

- **eframe 0.37 cannot do it.** The first `show_viewport_immediate` panics (`egui backend is
  implemented incorrectly - the user callback was never called`, `egui` `context.rs`). eframe
  0.38.0 fixes it ("Fix panic when using immediate viewports", egui #8832), so this needs the
  update of variant 3.
- **Memory:** 3.7 MB less with the window never opened, which is the NSWindow, its views, the
  Core Animation layers and the surface of the main window, with the screen locked. After a show
  and hide it is 33.2 MB against 31.5 for the baseline: the baseline's eviction of pictures and
  icons (the drop between 20 s and 60 s) does not run in the prototype, because the pictures were
  never drawn by the root. A shipped version would drop them when it closes the child.
- **Open:** 12 ms to the first `ui` pass and 36 ms to the first painted frame, against 4.6 and
  7.8 ms, so about 30 ms more for creating the window and surface (CPU side, without the
  compositor). That is below one visible frame at 30 Hz, but it is on the path of the hotkey.
- **What it would take:** a restructure of `app.rs` and `window.rs` (the window's own state, such
  as its size, position, focus and close request, moves from the root viewport to a child, and
  every `ctx.send_viewport_cmd` that targets the window must name it); a root window that must
  stay on screen and unoccluded (a 1x1 transparent click-through window), because eframe runs no
  `ui` for a root that is hidden or occluded and the child is created from that pass; the
  pop-up, `--screenshot` and the tray flows re-checked; no Windows or Linux measurement. The
  prototype handles only `show` from `clipcraft-cli`, the auto-hide and the close button. It is
  a large, risky change: roughly 300 lines moved or touched plus tests, and a new minor of
  eframe.

### 2. Release the drawables without dropping the window

- **Public API only reaches the render state.** `Frame::wgpu_render_state()` gives the
  `RenderState` (adapter, device, queue, renderer). The `wgpu::Surface` and the
  `CAMetalLayer` are in `egui_wgpu::winit::Painter`, which eframe keeps private. `Painter::set_window`
  and `gc_viewports` cannot be called, and `NativeOptions::wgpu_options.surface.desired_maximum_frame_latency`
  was already tried (no change). eframe 0.37 and 0.38 add `Frame::set_wgpu_surface_config`, which
  takes only the present mode and the frame latency, not a size.
- **2a, shrink the window to 1x1 before hiding it** (public API: `ViewportCommand::InnerSize` and
  `MinInnerSize`). eframe forwards `Resized` to `Painter::on_window_resized`, so the surface is
  reconfigured at one pixel and its drawables should become one pixel each. The window has to be
  painted at that size before `NSApplication.hide` (the prototype waits 4 passes), so the person
  sees the window collapse for about 60 ms. A macOS title bar keeps the window 33 points high
  (measured: 1x33). The pop-up path undoes it, because `dismiss_popup` calls `hide_window` and
  then `restore_full_layout`, which sends the full size; the layout would have to be restored on
  show instead. Not measurable here (see the warning above); after one show and hide the
  prototype was 3 MB worse, from the pop-up sizes it sets while shrunk. About 50 lines.
- **2b, set `CAMetalLayer.drawableSize` directly.** `eframe::Frame` implements
  `HasWindowHandle`, so the `NSView` and its layer are reachable with `objc2` (`unsafe` stays in
  `platform.rs`). It was not built: the surface keeps painting at its configured size while the
  layer's drawable is one pixel, which wgpu rejects (a scissor outside the target), and it could
  only be tested with an unlocked screen. It stays an idea.

### 3. A newer eframe and egui

crates.io has eframe 0.38.0 (2026-12-01); 0.37.0 is in `Cargo.lock`. None of the changelogs of
`eframe`, `egui-wgpu` and `egui-winit` mention hidden viewports, surfaces or memory. `egui-wgpu`
0.38 only adds `Painter::set_transparent` and `set_present_with_transaction` (for the new
`EmbeddedView`). Neither version lets the app drop a surface. What 0.38 does give: the immediate
viewport fix variant 1 needs, and `egui::ViewportInfo` unchanged for hidden windows.

The footprint is the same as 0.37 (34.2 MB hidden, 31.6 MB after a cycle) and the open time is
the same. **The update takes** `eframe = "0.38.0"` in `apps/clipcraft/Cargo.toml`, `Cargo.lock`
(93 lines: new `fearless_simd`, `fearless_simd_macros`, newer `fontique`, `skrifa`, `harfrust`,
`vello_cpu` and others, whose licences `cargo deny` has not been run on), and seven source
lines: `ColorImage::size()` and `.pixels` are now `resolution()` and `pixels()` in
`screenshot.rs`; `Visuals::code_bg_color` is `v.code.bg_color` in `theme.rs`;
`TextureHandle::size_vec2()` is `resolution_vec2()` (6 places, deprecated, which `-D warnings`
turns into errors). With those, `cargo check --all-targets` passes and the release build runs.
`cargo test`, `clippy`, `cargo deny` and the Windows and Linux checks were not run.

### 4. The Dock icon inside the `.app`

The issue's idea was to skip `with_icon` and let the bundle's `CFBundleIconFile` serve the Dock.
That does not work as written: eframe 0.37 always sets the Dock icon with
`setApplicationIconImage`, from `with_icon` or, when there is none, from its own default egui
icon (`epi_integration.rs`). Inside the bundle the cost is the same as outside it (34 MB with
`with_icon`, bundle built with `cargo packager` as `scripts/package-macos.sh` does and signed
ad hoc, never with the release identity). What works is to let eframe set it and hand the image
back once it is done: `NSApplication.setApplicationIconImage(nil)` makes AppKit use the bundle's
icon again and frees the bitmap (`CG Image`, 2.1 MB). Measured in the bundle: 31.6 MB at 20 s and
28.6 MB at 60 s against 34.4 and 33.9, so **2.8 MB at 20 s and 5.3 MB at 60 s** (the part past
2.1 MB is not explained; it may be memory AppKit kept for the bitmap). Not checked: that the
Dock then shows the bundle's icon (no one looked at the Dock), that it also works with
"hide the Dock icon in the tray" (the Accessory policy), and a run outside a bundle, where the
reset would leave the generic icon and cost 8 MB (see "Already tried"), so it must only run when
`NSBundle.mainBundle().bundlePath` ends in `.app`. About 8 lines.

#### Shipped in 0.19.0

Item 4 shipped as the owner decided (2026-12-12): `platform::hand_dock_icon_to_bundle`
(`platform.rs`, the one `unsafe` call, `setApplicationIconImage(nil)`), called once from
`ShelfApp::logic` on the main thread, after eframe's first frame.

- **Only in a bundle.** `is_app_bundle_exe` tests the path of the running program
  (`Foo.app/Contents/MacOS/foo`, unit-tested without a bundle). Outside one, a bare binary, `cargo
  run` and the tests, nothing is done, because the Dock would show the generic icon. Windows and
  Linux have a function that returns `false`. `--screenshot` never runs it (the check is in the
  caller, and a picture is not taken from a bundle anyway).
- **After eframe, and eframe does not undo it.** eframe's `AppTitleIconSetter` runs in
  `pre_update`, before `logic` in the same pass, and stops as soon as it has set the icon (status
  `Set`); nothing in eframe 0.37 or winit calls `setApplicationIconImage` again, not on show, hide
  or resize. So the reset runs in the first `logic` call and is never re-applied by eframe. A
  hidden start gets a `logic` call too, about 0.2 to 0.5 s after launch.
- **The icon in use.** A diagnostic build (not kept) printed `NSApp.applicationIconImage` after the
  call: an image with one representation of 128 x 128 points, which is the bundle's `clipcraft.icns`
  (eframe's bitmap is the 2 MB `CG Image`). `CLIPCRAFT_STARTUP_TIMING=1` prints "Dock icon handed
  back to the bundle". The Mac was locked, so nobody looked at the Dock, and "Hide the Dock icon
  while hidden" (the Accessory policy, `platform::hide` and `show`) was not seen working either: it
  changes the activation policy and does not touch the icon image, so the bundle's icon comes
  back with the Dock tile, but check both by eye on an unlocked Mac.
- **Measured** (ad-hoc signed `.app` from the same release build with and without the call, `--hidden`,
  empty data folder, `footprint` at 20 s and 60 s):

  | Build | 20 s (MB): runs | 60 s (MB): runs |
  | --- | --- | --- |
  | Without the call | 33.0 (31.8, 33.5, 33.7) | 33.2 (33.2, 33.1, 33.3); six runs: 32.7 |
  | With the call, first frame (shipped) | 30.3 (29.3, 30.7, 30.8) | 30.4 (30.5, 30.3, 30.3) |

  **Saved: about 2.7 MB at 20 s and 2.3 to 2.8 MB at 60 s**, not the 5.3 MB of the 0.18.0 numbers. The
  `CG Image` of 2.1 MB is gone in every run. The rest of the 0.18.0 saving did not come back: that
  prototype, run again on this Mac, saved 4.3 MB (32.7 to 28.4), so the runs of this tree
  start 1 to 2 MB lower after the call than the prototype's, and the spread between runs of one
  build is up to 2 MB (31.2 to 33.3 without the call). A variant that waits 3 s before the call (the
  prototype's timing) measured 29.9 over six runs, a gain inside that spread, and was not kept.
  The saving does not need a window: it is the same hidden or shown.

### Recommendation

1. **Do item 4 first.** It is the only change here that saves memory in the measured state
   (about 5 MB at 60 s, an eighth of the 42 MB), costs no opening time and is small. Verify the
   Dock icon and the Accessory policy by eye, and run it only from a bundle.
2. **Do not recreate the window in 0.18.0.** It saved 3.7 MB here but needs eframe 0.38, a
   restructure of the window code, a permanent 1x1 root window and costs about 30 ms to open,
   and what it frees (the window and surface) is the part that cannot be seen on a locked
   screen. Reconsider it after measuring on an unlocked Mac, where the drawables are in the
   numbers.
3. **Measure the surface (2a, 2b, 1) on an unlocked Mac** with the prototype branches before any
   decision on them. If the drawables are 4 MB there, 2a is the cheapest to try (50 lines, public
   API) but its collapse is visible and the pop-up path has to change.
4. **Update to eframe 0.38 on its own merits**, not for this issue: no memory gain, seven source
   lines, a new set of dependencies to check with `cargo deny`.

### Prototype branches (local, not pushed, not merged)

All of them start from `release/0.18.0` (23cec6f) and the commit `wip/348-instrument`, which logs
`proto show-request`, `show-to-first-ui` and `show-to-next-logic` to stderr and has two
environment variables for measuring only: `CLIPCRAFT_PROTO_AUTOHIDE=<s>` (hide again that many
seconds after the first drawn frame, through the app's own `hide_window`) and
`CLIPCRAFT_PROTO_UILOG`, `CLIPCRAFT_PROTO_SIZE=WxH`.

| Branch | Head | What |
| --- | --- | --- |
| `wip/348-instrument` | c6c265e | the timing marks and hooks above |
| `wip/348-shrink` | 159cebe | variant 2a |
| `wip/348-recreate` | 7c07037 | variant 1 on eframe 0.37 (panics at the first show) |
| `wip/348-recreate-038` | d101501 | variant 1 on eframe 0.38 |
| `wip/348-eframe-038` | 4e1629e | variant 3 |
| `wip/348-dock-icon` | 23a0d3d | variant 4 (`CLIPCRAFT_PROTO_RESET_ICON=1` turns it on) |

### How it was run

Per run: `timeout 75 <binary> --hidden` with `CLIPCRAFT_DATA_DIR=$(mktemp -d)`; for the show
and hide cycle, `clipcraft-cli show` (with the same `CLIPCRAFT_DATA_DIR`) at 8 s and the
auto-hide 3 s after the first drawn frame; `footprint -p <pid> -j` at 20 s and 60 s; the process
killed by its own PID and the folder deleted. "Window mode" is a `settings.json` with
`{"open_mode":"Window"}`; the other runs use the default pop-up. The measurements were
taken one app at a time, with nothing else of ClipCraft's running but the other sessions'
`clipcraft-cli mcp` servers. A caveat on the open times: they come from one machine with a locked
screen, so only their differences between variants mean something.

### GPU surface, measured with the screen unlocked (0.20.0)

Measured on 2026-12-13 for [#348](https://github.com/MurilloMaia/clipcraft/issues/348), the repeat
the 0.18.0 section asked for. This time the screen was unlocked (`CGSessionCopyCurrentDictionary`:
`CGSSessionScreenIsLocked` absent) and the window reached the screen: `footprint` shows an
`IOSurface` category (4.3 MB at rest, 8 to 19 regions), and a screenshot of the window's own region
(`screencapture -l <window id>`) showed it drawn. So the surface options can be judged. Nothing in
the app changed; every variant is a throwaway branch.

**Method.** Release builds of each prototype, packed in an ad-hoc signed `.app` copied from the
0.19.0 measurement (so every variant has the shipped Dock-icon change and runs as a bundle), start
with `--hidden`, an empty `CLIPCRAFT_DATA_DIR` per run, `open_mode` Window. `clipcraft-cli show` at
8 s, the prototype's auto-hide 3 s after the first drawn frame (through the app's own `hide_window`),
`footprint -p -j` 1.5 s after the show, then 2, 20 and 60 s after the hide. Three runs per variant,
interleaved (base, shrink, recreate, eframe 0.38, round by round), one app at a time. The pop-up
mode (the default) was **not** measured in this round. The prototypes sit on `release/0.20.0` plus
the three instrument commits of 0.18.0 (cherry-picked; one trivial conflict in `logic`).

| Variant | Hidden from the start | Window shown | 20 s after hide (MB): mean (runs) | 60 s after hide (MB): mean (runs) | `IOSurface` at 60 s (MB, per run) | Saved at 60 s | Open: first `ui` / painted (ms, median, range) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| **Baseline** (0.20.0 + instrument) | 40.9 | 45.9 | 39.3 (39.0, 39.6, 39.2) | 38.7 (38.4, 39.6, 38.2) | 4.3, 4.3, 8.6 | | 5.5 (3.0 to 35.6) / 25.1 (4.5 to 36.8) |
| 2a. Shrink to 1x1 before hiding (`wip/348b-shrink`) | 34.7 | 47.9 | 37.2 (38.5, 37.1, 36.1) | 34.7 (34.5, 35.2, 34.3) | 0.0, 0.0, 0.1 | **4.0** | 38.9 (34.4 to 40.8) / 46.2 (36.7 to 57.0) |
| 1. Recreate the window, eframe 0.38 (`wip/348b-recreate-038`) | 31.9 | 57.2 (52.0, 67.2, 52.6) | 41.1 (42.1, 40.0, 41.1) | 39.1 (41.6, 39.7, 36.1) | 4.3, 0.1, 0.0 | none (-0.4) | 52.4 (51.6 to 56.7) / 97.7 (77.7 to 97.8) |
| 3. eframe 0.38 alone (`wip/348b-eframe-038`) | 40.2 | 46.0 | 39.8 (38.9, 41.9, 38.4) | 39.4 (37.8, 41.9, 38.4) | 4.3, 4.3, 4.3 | none (-0.7) | 12.4 (6.6 to 45.7) / 34.4 (31.6 to 47.0) |
| 2b. `CAMetalLayer.drawableSize` only (`wip/348b-drawable`, `=size`) | 44.7 | 49.6 | 39.0 (35.8, 36.5, 44.9) | 39.2 (35.8, 36.7, 45.1) | 2.2, 2.2, 16.8 | none on the mean, 2.0 on the median | 9.4 (5.4 to 9.5) / 26.1 (11.4 to 32.2) |
| 2b. Same, then take one drawable so the pool is rebuilt (`=alloc`) | 48.4 | 53.9 | 36.4 (35.9, 37.2, 36.1) | 36.3 (35.6, 37.3, 36.1) | 2.2, 0.0, 0.0 | **2.4** | 5.8 (4.5 to 8.7) / 27.0 (5.6 to 33.8) |

**Reading the numbers.** The spread of one build is 1 to 3 MB (and the `IOSurface` figure of a
run is 4.3, 8.6 or 16.8 MB depending on how the window was backed that run), so the means are good
to about 1.5 MB and the open times are noisy (the first run of a build is often the slowest; a
single show on a cold window). What is solid:

- **The drawables are real: 4.3 MB at rest** (two drawables), more when the window sits on a
  Retina backing (8.6 or 16.8 MB seen). Nothing releases them in the baseline or with eframe 0.38:
  `IOSurface` is the same after 60 s hidden.
- **Shrink (2a) frees all of it**: `IOSurface` falls to 0.0 in every run and the footprint to
  34.7 MB, 4.0 MB under the baseline, the same as the surface itself. The cost is visible and on the
  open path: the window collapses to 1x1 (a macOS title bar keeps it 33 points high) for about
  4 frames before `NSApplication.hide`, and opening grows from 5 / 25 ms to about 39 / 46 ms
  (about 20 ms more to the first painted frame by the medians, and the window is resized back). The pop-up path
  was shown in 0.18.0 to undo the shrink (`dismiss_popup` restores the full size before the
  hide completes) and was not repeated here. No screenshot after a cycle showed a broken layout.
- **Recreating the window (1) saves nothing once the window has been shown**: a hidden start is
  the lowest (31.9 MB), but a cycle puts it back at 39.1 MB, the surface was freed in two of three
  runs (`IOSurface` 4.3, 0.1, 0.0), the window while shown peaks higher (57 MB, one run 16.8 MB of
  `IOSurface`), and opening takes 52 ms to the first pass and about 98 ms to a painted frame, 70 ms
  more than the baseline. It also needs eframe 0.38 and a restructure of the window code
  (see "1. Recreate the window" above). The screenshot after the cycle was right.
- **eframe 0.38 alone changes nothing** (39.4 against 38.7 MB; its open times are within the
  noise).
- **2b is reachable, cheaply.** `NSApplication.windows` -> `contentView.layer` -> the `CAMetalLayer`
  (wgpu hangs it as a sublayer; found by `isKindOfClass:` over the layer tree), then
  `setDrawableSize:` with plain `msg_send!` on `AnyObject`, so no new crate and no eframe change:
  76 lines in `platform.rs`, called before `NSApplication.hide` and undone before `unhide`. The
  `unsafe` stays in `platform.rs`. Setting the size alone halves `IOSurface` (4.3 to 2.2 MB; why one half stays is not known) but one run kept 16.8 MB, so the mean is unchanged; also taking one
  drawable (`nextDrawable`, dropped at once) rebuilds the pool at 1x1 and gave 2.2, 0.0, 0.0 MB,
  36.3 MB, **2.4 MB under the baseline**, with no visible change (the window is not resized, the
  screenshot after the cycle was right) and no extra opening time (5.8 / 27.0 ms, the same as the
  baseline). It is not as complete as 2a (the footprint saved is 2.4 against 4.0 MB and run to run
  it was less steady), it is an undocumented use of a Core Animation property behind wgpu's back
  (wgpu's `Surface::configure` sets the same property and could race with it if a resize arrives
  while hidden), and a window dragged to a screen of another scale while hidden would come back
  at the old size until the next resize. A test would have to be a unit test of the layer search
  only: the saving cannot be asserted without a window.

**What each option frees.** The `IOSurface` category, 4.3 MB in the common case (8.6 or more on a
Retina backing). Recreating the window also frees the `NSWindow`, its views and layers (the
0.18.0 figure, about 3.7 MB with the window never shown), which a cycle does not keep: after the
first show the recreate prototype is no lighter than the baseline.

**What shipping would take.**

| Option | Work | Risk |
| --- | --- | --- |
| 2b (`alloc`) | about 80 lines of `unsafe` in `platform.rs`, behind `cfg(target_os = "macos")`; the window must be hidden through `platform::hide` and shown through `platform::show` (they are); a layer-search unit test; screenshots of the window on a 1x and a 2x screen after a hide and show; check Windows and Linux are untouched | an undocumented interaction with wgpu's surface; a resize while hidden; one test run with a surprise 16.8 MB, not explained |
| 2a (shrink) | the pop-up and window layouts restored on show instead of on hide, one frame painted at 1x1 before hiding, the collapse hidden from the person (for instance by hiding first and shrinking while hidden, which would need a repaint of a hidden window that eframe does not run) | visible collapse, about 20 ms slower to open, the hotkey path |
| 1 (recreate) | eframe 0.38 (`cargo deny` not run), a permanent 1x1 root window, about 300 lines moved in `app.rs` and `window.rs` | largest change, slowest to open, no saving after a cycle |
| 3 (eframe 0.38) | 7 source lines and a lockfile of 93 lines | none for #348 |

**Recommendation.** Do nothing for the surface in 0.20.0, as decided. For a later version, **2b is
the only option worth building**: it recovers about 2 to 4 MB (5 to 10 % of the baseline), costs no
opening time and shows no change on screen; **2a would save more (4.0 MB) but its collapse is
visible and it slows the hotkey**, and **recreating the window and updating eframe alone are not
worth it for #348**. Before building 2b (answered in the next section, 0.21.0: it was the screen scale, and 2b did not hold), find out why one run kept 16.8 MB, measure the pop-up
mode and an external screen of another scale, and decide with the owner whether 2 to 4 MB, of a
baseline of about 39 MB in the bundle, is worth an `unsafe` block that depends on how wgpu uses
`CAMetalLayer`.

**Not measured.** The pop-up (default) mode; the hotkey and the tray as the trigger (the control
channel's `show` was used, as in 0.18.0); the moment of the collapse of 2a on screen (not
captured); Windows and Linux; a window on a screen of another scale (one run's window backed 16.8
MB, why is unknown); the history with many pictures; the Accessory activation policy. No
`cargo test`, `clippy` or `cargo deny` was run on any prototype.

**Prototype branches** (local, not pushed, not merged; they are the 0.18.0 ones re-applied on
`origin/release/0.20.0`, plus 2b):

| Branch | Head | What |
| --- | --- | --- |
| `wip/348b-base` | 6daf7c2 | `release/0.20.0` + the three instrument commits (timing marks, `CLIPCRAFT_PROTO_AUTOHIDE`) |
| `wip/348b-shrink` | 6b8e48d | variant 2a |
| `wip/348b-recreate-038` | 68a8fd4 | variant 1 on eframe 0.38 |
| `wip/348b-eframe-038` | 7c4d740 | variant 3 |
| `wip/348b-drawable` | d8dfa56 | variant 2b; `CLIPCRAFT_PROTO_DRAWABLE=size` or `=alloc` turns it on |

The 0.18.0 branches `wip/348-*` are unchanged.

### The drawable route (2b) re-measured on two screen scales (0.21.0)

Measured on 2026-12-14 for [#348](https://github.com/MurilloMaia/clipcraft/issues/348), to answer the
three questions the 0.20.0 section left open before building 2b. Screen unlocked
(`CGSSessionScreenIsLocked` absent), the Mac loaded by another build in parallel. **Result: no go.
2b is not built; #348 stays open in the backlog.**

**Method.** The `wip/348b-drawable` prototype (d8dfa56), one release build packed in an ad-hoc signed
`.app`; the baseline is the same binary without `CLIPCRAFT_PROTO_DRAWABLE`, `alloc` is the variant
of 0.20.0 (shrink the layer's `drawableSize`, take one drawable). Empty `CLIPCRAFT_DATA_DIR` per run, the
window shown through `clipcraft-cli show`, hidden again 3 s later by the prototype's auto-hide, `footprint`
1.5 s after the show and 2 and 60 s after the hide. Window mode and pop-up mode (the default), the pointer
placed on the external display or on the built-in one before the show, 3 rounds, baseline and `alloc`
interleaved: 24 runs. The Mac has two displays: the built-in Liquid Retina (3024 x 1964, **2x**) and an
external one (3440 x 1440, **1x**) above it.

**1. Why one run kept 16.8 MB: the screen scale, not noise.** The log of each run says the size
the layer had. A window at `900 x 600` points on the 1x display has a `900 x 600` drawable and
4.3 MB of `IOSurface` (two drawables); on the 2x display it has `1800 x 1200` and 16.8 MB (two
drawables of 8.2 MB, a third in some runs: 25.2 MB). In 0.20.0 the 16.8 MB run was the one whose window
opened on the built-in display (window at `y = 113`, against `y = -1215` on the external one in the
4.3 MB runs). So the "mean" of three runs mixed two scales, and **on a Retina window the surface is
four times as large**. In the 24 runs the window did not always open where the pointer was in window mode
(it opened on the built-in display in 10 of 12 window-mode runs whatever the pointer), so the "ext" and
"int" labels of the raw runs mean little; only the logged size does.

**2. Pop-up mode: 2b does not hold.** In pop-up mode `dismiss_popup` hides the window and then
restores the full layout (`restore_full_layout`: `InnerSize` and `OuterPosition`) in the same frame, so
the window is resized after the drawable was shrunk. That resize makes the layer take its size back and the
pool is allocated again at the full size. The surface after 60 s hidden, `alloc` against the baseline
(MB, three runs each, in the order of the rounds):

| Mode / scale | Baseline `IOSurface` at 60 s | `alloc` `IOSurface` at 60 s |
| --- | --- | --- |
| Pop-up, window at 720 x 480 pt | 18.2, 18.2, 5.8 (ext); 22.2, 8.4, 4.3 (int) | 1.3, 25.2, 0.0 (ext); 8.4, 16.8, 16.8 (int) |
| Window mode | 16.8, 16.8, 8.6 (ext); 16.8, 16.8, 4.3 (int) | 8.4, 8.4, 8.4 (ext); 16.8, 8.4, 16.8 (int) |

Two things follow. First, the baseline itself **grows when the pop-up hides** (2.7 MB shown, 18.2 MB
hidden in two runs): the return to the full size reallocates the pool at the larger size, so a pop-up
that has been used holds more surface than one that was never shown. Second, `alloc` freed the surface
(1.3 MB or less) in only 2 of 12 runs; in 10 of 12 a full-size drawable (8.4 or 16.8 MB, once 25.2 MB, more
than the baseline's 18.2 MB of the same round) stayed. In window mode the prototype's log shows the
layer back at `1800 x 1200` at the second hide call of the same run, so something sets the size again
between the calls, and when it does the saving is half or nothing.

**3. Another screen scale.** Measured (the two displays above), with the result under 1: the saving
is largest where the surface is largest (16.8 MB to 8.4 MB, 8.4 MB saved, in window mode on the Retina display; a clean 0.0 to 1.3 MB in two pop-up runs), and the restore on show put back `1800 x 1200` and `900 x 600` correctly in
every run, with no visible fault in the screenshots of the window's own region. **Not measured**: hiding on
one display and showing on the other (the window did not follow the pointer in window mode, so
it could not be forced); a window dragged to a screen of another scale while hidden.

**Opening time.** Time from the show request to the first `ui` pass, in ms, per run (a loaded Mac): baseline
window mode 3.3, 54.4, 27.5, 38.2, 63.5, 40.4; `alloc` 3.3, 64.8, 10.0, 30.4, 5.8, 4.6. The spread inside
one variant (3 to 65 ms) is larger than any difference between the two, so no cost of 2b is shown, and no
gain either.

**Why it is a no-go.** The saving is real when it works (up to the whole 16.8 MB of a Retina window) but it
does not hold: in 10 of 12 `alloc` runs a full-size drawable stayed, in pop-up mode the resize that follows
the hide undoes it by design, and the footprint of the baseline itself varied from 38 to 56 MB between
identical runs, more than the gain. Making it reliable would mean shrinking after the last resize of the
hide, from a frame that a hidden window does not run, on a property wgpu also sets when it configures the
surface. That is an undocumented race behind wgpu's back for a saving that depends on the screen and the
mode. The simple fix that would help the pop-up on its own is not this: avoid the resize back to the full
size while the window is hidden (restore it on show), which is a change of the pop-up's layout code, not
of the surface, and would need its own measurement.

**Recommendation.** Keep #348 open in the backlog, with the following ordered by value: (1) in pop-up mode
restore the full layout on the next show instead of on hide (it avoids the surface that grows from 2.7 to 18.2 MB
and costs no `unsafe`); (2) 2b only after (1), and only if the saving is still worth an `unsafe` block. No
app code changed for this note.

### The pop-up hides without resizing (0.21.0, #348)

The first item of the recommendation above is built: `dismiss_popup` no longer sends the full
layout (`InnerSize`, `OuterPosition`, frame, minimum) while it hides the window. When the window goes
out of sight (macOS always, since `platform::hide` is the app hide there; Windows and Linux with a
tray icon) the layout is kept in the egui context (`popup::keep_full_layout_for_show`) and
`platform::show` sends it ahead of `Visible(true)`, so the window is full size before it appears. Where
the window is only minimized (no tray on Windows or Linux) or a screenshot run, the old order stays:
the window can be seen. Opening the pop-up again takes the kept layout over and does not read the
pop-up's size as the full window's. If the app comes back without `platform::show` (a click on the Dock
icon), `apply_stale_full_layout` sends it once the window is focused. The size is never written to
`settings.json` (the window's geometry is only kept in memory).

**Measurement: not done.** The Mac was locked (`CGSSessionScreenIsLocked` true) when the work ended, so
no window reached the screen and no `IOSurface` was allocated; a run would have measured nothing. The
expected result, from the table above, is a hidden pop-up that stays near 1.3 to 2.7 MB of `IOSurface`
instead of growing to 18.2 MB on a 2x display. To be measured with the screen unlocked, pop-up mode,
before and after, with the scripts of the 0.21.0 section.

### Pop-up hide without resize, measured (0.21.0)

Measured on 2026-12-14 with the screen unlocked, for [#348](https://github.com/MurilloMaia/clipcraft/issues/348),
the measurement the section above left open. **Result: the hide no longer resizes the window back, and on the
1x display that removes the growth; on the 2x display it does not lower the hidden surface (16.6 MB in two of
three runs, against a constant 12.8 MB before). The pop-up shows and restores correctly in the three paths
checked; one frame at the pop-up's size was seen once on a Dock-click return. The 40-point resize found here is fixed in the same release (below).**

**Method.** Two release builds, each packed in an ad-hoc signed `.app`: *before* is `74509f7^1` (`75934db`),
*after* is `origin/release/0.21.0` (`83e8eeb`). The release build has no timing marks, so a throwaway patch
(not committed, applied to both trees alike) adds: a mark at each show request and at the first `ui` pass and
the next `logic` pass after it; an auto-hide 3 s after the first drawn frame that calls `dismiss_popup` (the real
dismiss path, not `hide_window`); a trace of each `ui` pass with the viewport's inner size and `pixels_per_point`
(the scale comes from that, not from where the pointer was); a `proto-hide` file in the data folder that
dismisses on demand, and a `proto-full` file that makes `clipcraft-cli show` open the full window although the
mode is pop-up (the control channel has no other way to the full window in pop-up mode). Per run: empty
`CLIPCRAFT_DATA_DIR`, `timeout 120 <app> --hidden`, the pointer put on the external or the built-in display,
`clipcraft-cli show` at 7 s, `footprint -p <pid> -j` 1.5 s after the show and 2 s and 60 s after the dismiss (the
auto-hide's own mark), the process killed by its own PID, the folder deleted. Pop-up mode (default settings), 3
rounds per display, before and after interleaved (the order swapped each round): 12 runs. Each run began with the
lock check (`CGSSessionScreenIsLocked` absent). The built-in display is 2x (`ppp` 2, pop-up drawable
1440 x 960), the external one 1x (720 x 480); in these 12 runs the pop-up followed the pointer every time, so
the labels below are the logged scale.

**Footprint and `IOSurface` in MB** (one value per run, in round order; `IOSurface` is dirty plus swapped):

| Scale | Build | Shown: `IOSurface` | Shown: footprint | 60 s after dismiss: `IOSurface` | 60 s after dismiss: footprint |
| --- | --- | --- | --- | --- | --- |
| 1x | before | 4.4, 4.8, 4.0 | 51.0, 45.6, 46.7 | 4.4, 5.7, **11.1** | 46.3, 40.4, 47.3 |
| 1x | after | 2.7, 4.0, 2.7 | 44.8, 46.3, 43.7 | 4.2, 4.1, 4.1 | 38.8, 40.4, 38.4 |
| 2x | before | 16.0, 16.0, 16.0 | 57.4, 57.2, 58.0 | 12.8, 12.8, 12.8 | 48.8, 48.5, 48.6 |
| 2x | after | 10.7, 10.7, 10.7 | 54.5, 53.8, 53.3 | **16.6**, 11.3, **16.6** | 52.0, 47.0, 52.2 |

The values at 2 s after the dismiss equal the 60 s ones to 0.1 MB in every run, so nothing is let go in the
minute (the 30 s eviction of the pictures, `EVICT_AFTER_HIDDEN_SECS`, does not touch the surface). Means at 60 s:
1x footprint 44.7 (before) against 39.2 (after), 2x footprint 48.6 against 50.4.

- **1x: the change works.** `before` grew in one run to 11.1 MB after the dismiss (shown at 4.0); `after` stayed at
  4.1 to 4.2 in three of three, and its footprint is 5.5 MB lower on average (three runs each, a loaded Mac: the
  spread inside a build, 6 to 7 MB, is as large as that, so read it as "not worse" rather than as a saving).
- **2x: it does not help the hidden window.** The growth the 0.21.0 re-measurement saw (2.7 MB shown, 18.2 MB
  hidden) was not reproduced in `before` here (16.0 shown, 12.8 hidden), so there is no growth to remove at 2x in
  these runs, and `after` ends at 16.6, 11.3 and 16.6 MB, more than `before`. Arithmetic on the sizes fits three
  drawables of 1440 x 960 (3 x 5.5 = 16.6 MB) in the two 16.6 runs and two of 1520 x 960 in the 11.3 run; it
  was not checked beyond that. The shown value is lower in `after` (10.7 against 16.0), because `before` still holds
  the surface of the full-size window when the pop-up appears.
- **The hidden window is still resized once, by 40 points.** In every dismiss whose frames were traced (`after`: 4 of the
  6 matrix runs logged any frame after the dismiss, and all 6 pop-up dismissals of the two visual runs), the first `ui` passes after the dismiss are at `720 x 480` and the next,
  within 5 ms, at `760 x 480` with the pop-up closed, in a window that is hidden. The likely cause is
  `leave_popup`'s `min_size_sent = None`: the window's own minimum is sent again on the next frame and it is wider
  than the pop-up (not checked in the code beyond that). So the surface is still reallocated at the dismiss
  (1440 to 1520 wide at 2x), which fits the 2x numbers above. **Fixed in 0.21.0**: while the full layout waits
  for the next show, `WindowState::send_min_size` sends nothing, and the minimum goes out after the show (a unit
  test grows a fake window by its minimum, as macOS does, and checks the hidden pop-up keeps its size). Not
  measured again on screen.

**Time from show to first paint.** The request to the first `ui` pass is 0.1 ms in all runs, because that pass is
the old hidden window's, before the pop-up has moved to its display. Request to the following `logic` pass after
the pop-up is at its size (ms, 3 runs each): 1x before 40.2, 2.6, 4.0; 1x after 36.5, 4.2, 5.5; 2x before 4.9, 6.1,
4.6; 2x after 4.4, 41.6, 34.7. The slow values are one per series at 1x and two at 2x, in the same range
(35 to 42 ms) in both builds, and the others are 3 to 6 ms: no change in opening time is shown, either way.

**On screen** (captures of the app's own window only, `screencapture -l <id>`; a sampler read the window list every
5 ms (2 ms in the reopen runs) and noted each change of size, level and visibility). The captures stay out of the repository.

- **(a) Full window after a dismissed pop-up: correct.** After a pop-up shown and dismissed, `clipcraft-cli show` (with
  the `proto-full` switch) gave the full window at once: the first `ui` pass was `900 x 600` at `ppp` 1 in `after`
  on both displays and in `before`; the first sighting of the window was outer `900 x 632`, level 0, with the title
  bar, and every capture is `900 x 632` with the full layout (on both displays, both builds). It opened on the external display
  where it had last been, not where the pointer was, in both builds. The scale changes from 2x (hidden pop-up) to 1x
  here, and the layout was right at that first frame.
- **(b) Pop-up again after a dismiss: correct.** After a hidden full window and after a hidden pop-up, `show` gave a
  `720 x 480` pop-up on the pointer's display with the right scale (`ppp` 2 or 1) at its first `ui` pass, floating
  (level 3), the sampler's first sighting already `720 x 480`; the captures are `1440 x 960` pixels on the 2x
  display (they look right: search field, tabs, list, detail pane, footer). One thing seen only on the first show
  after the start, in both builds: one `900 x 600` `ppp` 1 pass at the start of the pop-up (the window as it was
  started), and in `after` on the 1x display a full-size window sighted for
  29 ms before the pop-up size. Not compared with `before` at 1x.
- **(c) Dock click: works, with one possible fault.** `open -a <the .app>` on the running app (the system answered
  that it was already running and delivered a reopen; no second instance) brought the window back and
  `apply_stale_full_layout` restored the full size. In five of the six `after` runs (the sampler at 2 ms) the first time the window was on screen it was already
  `900 x 632` at level 0, and the captures made just before it appeared (`cap-01`, `cap-02`: `1520 x 960` pixels on 2x and
  `760 x 480` on 1x, of the pop-up-sized layout) are of the window while it was still hidden. In the sixth, the run with the
  5 ms sampler, the sampler saw the window on screen as **`760 x 480`
  at level 3 (the pop-up's floating level) at 119 ms, and as `900 x 632` at level 0 at 172 ms**, about 50 ms of a
  pop-up-sized frame, and the `ui` log agrees: a first pass at `760 x 480` `ppp` 2, then `900 x 600` `ppp` 1 12 ms
  later. In the matching 1x run the log has a `760 x 480` pass 334 ms before the full one, but the sampler never saw
  the window on screen at that size, so that one is probably a pass of the hidden window (a hidden window ran a pass about 1 s
  after every hide; not identified, the trace's own repaint request may cause it). `before` showed `900 x 632` from the first sighting in 2 of 2 runs. So the first frame can be at the
  pop-up's size for a few tens of ms on a Dock click; it was not reproduced in the other five, and no capture
  holds it (a capture takes 100 ms or more). Not fixed; it may be the same resize as above.

**Not done.** The screen locked again (`CGSSessionScreenLockedTime` 11:29:56) during a variant of (c)
with the Dock click 0.6 s after the dismiss (to land near the hidden window's wake-up); that run was thrown away and
nothing more was run. The other combinations of (c) (a click right after the dismiss, on the external display,
repeated) would tell whether the one sighting is rare or timing-bound. Also not done: hiding on one display and
showing on the other; the hotkey path (only the control channel and `open -a` were used).

### The drawables let go while hidden, built and measured (#348)

Measured on 2026-12-14 with the screen unlocked. **Result: the drawable route (2b) is built
(`platform::drawables`). Hidden for 60 s, the window's `IOSurface` fell from a mean of 8.6 MB to 3.5 MB (median 4.3
to 2.2) and the footprint from a mean of 44.5 MB to 39.8 MB (median 41.4 to 38.4), 13 runs each. Opening is not slower,
and no wrong or blank frame was seen. The release is not complete in every run: often the last picture shown stays,
and once (pop-up at 2x) nothing was let go.**

**What it does.** Before `NSApplication::hide`, each window's `CAMetalLayer` gets `drawableSize` 1 x 1 and one
`nextDrawable` is taken and dropped, which makes Core Animation rebuild its pool at that size. The size it had is
saved. Before the window is shown again it is put back, so the first frame is drawn at full size. When the system shows
the window by itself (a click on the Dock icon), a check at the top of `logic` does the same before the frame is drawn.
A layer that wgpu has already given another size (a resize while hidden) keeps that size. While hidden, wgpu draws
nothing: it skips acquiring a drawable for an occluded window.

**Method.** Two release builds in ad-hoc signed `.app` bundles: *base* is `main` (`25c9e94`) and *branch* is this
change, with the same throwaway patch on both (not committed). The patch adds a mark at each show request with the
time to the first `ui` pass, an auto-hide 3 s after that pass through the real paths (`dismiss_popup` for the pop-up,
`hide_window` otherwise), an optional resize to 700 x 500 five seconds after the hide, and log lines for the sizes
saved and restored. Each run:

- an empty `CLIPCRAFT_DATA_DIR`, with the clipboard watcher paused at once (`clipcraft-cli pause`);
- `timeout 150 <app> --hidden`;
- the pointer put on the built-in display (2x) or the external one (1x), then `clipcraft-cli show`;
- `footprint -j` 1.5 s after the show, then 2 s and 60 s after the hide;
- a second show, on the same display or the other one, through `show` or a Dock click (`open -a`);
- a capture of the app's own window (`screencapture -l`) right after the second show and 1.3 s later;
- the process killed by its PID and the folder deleted.

Pop-up and window mode, the two display orders, two rounds, then the resize and the Dock click, and a third round with
the capture taken at once: 13 runs per build.

**`IOSurface` 60 s after the hide, in MB:**

| Case | base | branch |
| --- | --- | --- |
| Pop-up, first shown at 2x | 10.7, 16.0, 21.4 | 0.0, 0.0, 10.7 |
| Pop-up, first shown at 1x | 4.0, 2.7 | 0.0, 2.7 |
| Window at 1x (show, resize, Dock) | 4.3, 4.3, 4.3, 4.3, 2.2, 4.3 | 2.2, 2.2, 4.3, 4.3, 2.2, 6.5, 2.2 |
| Window at 2x (show, Dock) | 16.8, 16.8 | 8.4 |

Where the window opened, and so the scale, is where it was last; the counts differ because one Dock run opened on
the other display.

What is left in the branch is most often one picture of the window: 2.2 MB at 900 x 600 and 8.4 MB at 1800 x 1200.
One variant also set the layer's `contents` to nil after the shrink. That left the window **blank** when it was
shown again, even 1.3 s later, and did not free that picture. It was dropped.

**Opening and what is shown.**
- From the show request to the first `ui` pass of the second show, median of 10: 31.7 ms in the branch and 33.9 ms in
  base. The spread is the same, 16 to 56 ms.
- The captures right after the second show are the full layout at the right size and scale in every branch run: on
  the other display, after a resize while hidden (700 x 532 shown, and wgpu's 700 x 500 kept over the saved
  900 x 600), and after a Dock click (the restore ran with no show request).
- Not seen: a frame shorter than a capture (about 100 ms).

**Not done:** Windows and Linux, which are not changed; the hotkey path, which takes the same `platform::show`; a
run longer than a minute hidden.

## Already tried, without a gain

| Change | Result |
| --- | --- |
| `NativeOptions::system_font_fallback = false` | no change |
| `wgpu_options.surface.desired_maximum_frame_latency = Some(1)` | no change |
| `malloc_zone_pressure_relief(NULL, 0)` 10 s after start-up | no change: the malloc memory is live, not fragmentation |
| No `with_icon` on macOS (bare binary, outside the `.app`) | worse, 49 MB: AppKit renders the generic icon at every size (`CG Image` 8.3 MB). Not measured inside the bundle |
| glow renderer | not measured: needs eframe's `glow` feature and a change to `App::on_exit`'s signature; OpenGL is deprecated on macOS |

## Not measured yet

- Memory and CPU with the window open.
- Growth over hours of use.
- Windows and Linux.
- A large Retina screenshot on the clipboard, which should cost more CPU than the PNG above.
