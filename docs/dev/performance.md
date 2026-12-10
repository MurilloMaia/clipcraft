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
