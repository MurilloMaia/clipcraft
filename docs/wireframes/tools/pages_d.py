"""Tray menus, per-system adaptations, themes and accessibility."""
import lib
from build import *
from tokens import THEMES
from pages_a import pt, snippets, secrets, strip, HIST_KEYS
import pages_b
import pages_c


def tray_menu(native, state=None, w=300):
    n = lambda i: K(f"⌘{i}")
    items = []
    if state == "update":
        items += [(L("Version {} is available…", "0.5.0"), None, "info"), "sep"]
    items.append(("head", L("History (paused)") if state == "paused" else L("History")))
    if state == "empty":
        items.append((L("   Nothing copied yet").strip(), None, "off"))
    else:
        items += [("GitHub token", None, "lock"), ("Order #48213 — tracking 1Z999AA1…", None, "pin"),
                  ("1.  Bank card", n(1), "lock sel"), ("2.  Meeting notes: move the launch…", n(2), "text"), ("3.  import json…", n(3), "code"),
                  ("4.  https://example.com/docs/getti…", n(4), "external"), ("5.  " + L("Picture {} × {}", 320, 200), n(5), "image"), ("6.  " + L("Hidden item"), n(6), "timer"),
                  ("11 – 20", None, "sub folder")]
    items += ["sep", ("head", "Snippets"), ("Replies", None, "sub folder"), ("Stamps", None, "sub folder"), "sep", ("Secrets", None, "sub lock"), "sep",
              (L("Pause saving"), None, "check" if state == "paused" else "chk"), (L("Ignore next copy"), None, "chk"), (L("Clear history…"), None, "chk"), "sep",
              (L("Open ClipCraft…"), None, "chk"), (L("Edit snippets…"), None, "chk"), (L("Manage secrets…"), None, "chk"), (L("Settings…"), K("⌘,"), "chk"), "sep",
              (L("Check for updates"), None, "chk"), (L("Quit ClipCraft"), K("⌘Q") if native == "mac" else None, "chk")]
    if state in ("paused", "update", "empty"):
        items = [i for i in items if i == "sep" or i[0] not in ("Replies", "Stamps", "Secrets", "Snippets") and i[:2] != ("head", "Snippets")]
        out = []
        for i in items:
            if i == "sep" and out and out[-1] == "sep":
                continue
            out.append(i)
        items = out
    return menu(items, w=w, native=native, note="ClipCraft menu")


def sub_menu(native):
    return menu([("Thanks", None, ""), ("Signature", None, ""), (L("Picture {} × {}", 320, 200), None, ""), ("Sample config", None, "")], w=190, native=native)


def bar(kind):
    """The strip of the system that holds the tray icon."""
    ic = lambda i, on=False: F(Ic(i, "#FFFFFF" if kind in ("mac", "gnome", "kde", "win") else "text/primary"), d="h", w=28, h=22, r=5, fill="#FFFFFF33" if on else None, main="center", cross="center",
                               note="ClipCraft, menu-bar icon" if on else None)
    clock = Tx("Thu 26 Nov  10:18", 12, "#FFFFFF", "Medium")
    if kind == "mac":
        return F(Tx("Finder", 13, "#FFFFFF", "Semi Bold"), Tx("File   Edit   View", 13, "#FFFFFF"), sp(), ic("wifi"), ic("app", True), ic("search"), clock, name="macOS menu bar", d="h", gap=14,
                 pad=[0, 14, 0, 14], w="fill", h=26, fill="#1E2430E6", cross="center")
    if kind == "gnome":
        return F(Tx("Activities", 13, "#FFFFFF", "Semi Bold"), sp(), clock, sp(), ic("app", True), ic("wifi"), name="GNOME top bar (AppIndicator)", d="h", gap=10, pad=[0, 12, 0, 12], w="fill", h=28, fill="#131313", cross="center")
    if kind == "kde":
        return F(Ic("menu", "#FFFFFF"), sp(), ic("app", True), ic("wifi"), ic("chev-u"), Tx("10:18", 12, "#FFFFFF", "Medium"), name="KDE Plasma panel", d="h", gap=8, pad=[0, 12, 0, 12], w="fill", h=40, fill="#232629", cross="center")
    return F(F(Ic("square", "#FFFFFF"), d="h", w=40, h=40, main="center", cross="center"), sp(), ic("chev-u"), ic("app", True), ic("wifi"), Tx("10:18\n26/11/2026", 11, "#FFFFFF", align="right"), name="Windows 11 taskbar", d="h", gap=8,
             pad=[0, 12, 0, 4], w="fill", h=44, fill="#1C2333", cross="center")


def tray_page():
    ui.new_page("09 Tray menu")
    styles = F(Tx("Icon styles (Settings → Menu bar → Style):", 12, "text/secondary"), *[F(Ic(i, "text/primary"), Tx(n, 12, "text/primary"), d="h", gap=6, cross="center") for i, n in (("app", "Clipboard"), ("stack", "Stack"), ("bookmark", "Bookmark"))],
               d="h", gap=16, pad=12, r=8, fill="bg/window", stroke="border/subtle", cross="center")
    ui.board("09-01-tray-macos", F(bar("mac"), F(sp(), tray_menu("mac"), sub_menu("mac"), sp(60, 1), d="h", gap=2, w="fill", pad=[4, 0, 0, 0], cross="max"), d="v", w=760), styles, est=(900, 900), pad=0, gap=20, cross="center")
    lib.OS = "win"
    ui.board("09-02-tray-windows", F(F(sp(), sub_menu("win"), tray_menu("win"), sp(40, 1), d="h", gap=2, w="fill", pad=[20, 0, 6, 0], cross="max"), bar("win"), d="v", w=760), est=(900, 1000), pad=0)
    lib.OS = "gnome"
    g = F(bar("gnome"), F(sp(), tray_menu("gnome", w=310), sp(20, 1), d="h", w="fill", pad=[6, 0, 20, 0]), d="v", w=460, fill="desktop")
    lib.OS = "kde"
    k = F(F(sp(), tray_menu("kde", w=300), sp(20, 1), d="h", w="fill", pad=[20, 0, 6, 0]), bar("kde"), d="v", w=460, fill="desktop")
    ui.board("09-03-tray-linux", F(Tx("GNOME (AppIndicator extension)", 12, "text/secondary", "Medium"), g, d="v", gap=8), F(Tx("KDE Plasma (system tray)", 12, "text/secondary", "Medium"), k, d="v", gap=8), d="h", est=(1100, 1100), cross="min", fill="bg/sidebar")
    lib.OS = "mac"
    cap = lambda t, m: F(Tx(t, 12, "text/secondary", "Medium"), m, d="v", gap=8)
    ui.board("09-04-tray-states", cap("Saving paused", tray_menu("mac", "paused", 280)), cap("A new version is out", tray_menu("mac", "update", 280)), cap("Nothing copied yet", tray_menu("mac", "empty", 280)), d="h", est=(1100, 700), cross="min")


# ---------------------------------------------------------------- 10 per system
def os_page():
    ui.new_page("10 Systems")
    ui.screen("10-01-window-macos", history(4, "text"), os="mac")
    lib.OS = "win"
    ui.screen("10-02-window-windows", history(3, "secret"), os="win")
    lib.OS = "gnome"
    ui.screen("10-03-window-gnome", snippets(), os="gnome")
    lib.OS = "kde"
    pages_b.FORCE_H[0] = pages_b.HEIGHTS.get("04-07-shortcuts", 1400) + 40
    ui.screen("10-04-window-kde", pages_b.shortcuts(), os="kde", est=(980, 1500))
    pages_b.FORCE_H[0] = None
    lib.OS = "mac"
    pairs = [("⌘⇧V", "Open history"), ("⌘F", "Search"), ("⌘⏎", "Copy only"), ("⌘⌫", "Delete"), ("⌥⌘P", "Pause or resume saving"), ("⌥⌘⌫", "Clear history…"), ("⌃Space", "Preview panel"), ("⇧⌘F", "Format code"), ("⌘,", "Settings")]

    def krow(k, label):
        lib.OS = "mac"
        a = keys(k) if "Space" not in k else F(ui.keycap("⌃"), ui.keycap("Space"), d="h", gap=3)
        lib.OS = "win"
        b = keys(k)
        lib.OS = "mac"
        return F(Tx(L(label), 12, "text/primary", w=190), F(a, d="h", w=130), b, d="h", gap=12, cross="center")

    table = F(Tx("Shortcut labels", 14, "text/primary", "Semi Bold"), F(Tx("Action", 11, "text/tertiary", "Semi Bold", w=190), Tx("macOS", 11, "text/tertiary", "Semi Bold", w=130), Tx("Windows and Linux", 11, "text/tertiary", "Semi Bold"), d="h", gap=12),
              *[krow(k, l) for k, l in pairs], note_text("One table in code (theme::sc) picks the label. Symbols on a Mac, words elsewhere. Keycaps grow with the word, never below 20 pt wide.", w=440),
              d="v", gap=8, pad=20, r=12, fill="bg/window", stroke="border/subtle")
    rows = [("Window frame", "Native title bar with traffic lights. App content starts below it.", "Native title bar, caption buttons on the right, 8 pt corners (Windows 11).", "GNOME: header bar drawn by the system or by winit's Adwaita frame. KDE: Breeze title bar."),
            ("Tray", "Menu-bar extra (template icon), menu opens downwards.", "Notification-area icon, menu opens upwards. Left click opens the pop-up, right click the menu.", "StatusNotifierItem / AppIndicator. GNOME needs the AppIndicator extension; without it the app says “The tray icon isn't available here”."),
            ("Name in Settings", "Menu bar", "Tray menu", "Tray menu"),
            ("Secrets live in", "macOS Keychain", "Windows Credential Manager", "Secret Service keyring"),
            ("Interface font", "Inter, then SF Pro", "Inter, then Segoe UI Variable", "Inter, then Cantarell / Noto Sans"),
            ("Monospace font", "Menlo", "Cascadia Mono, Consolas", "DejaVu Sans Mono"),
            ("Paste permission", "Accessibility permission: banner, welcome step 2, About", "Not needed: these parts are hidden", "X11: not needed. Wayland: note that apps in front can't be seen"),
            ("Only here", "Hide the Dock icon; confidential and other-device marks", "—", "Wayland note in Exclude apps")]
    grid = F(Tx("What changes per system", 14, "text/primary", "Semi Bold"), F(*[Tx(t, 11, "text/tertiary", "Semi Bold", w=w) for t, w in (("", 130), ("macOS", 230), ("Windows", 230), ("Linux (GNOME, KDE)", 260))], d="h", gap=12),
             *[F(Tx(a, 12, "text/primary", "Medium", w=130), Tx(b, 12, "text/secondary", w=230, lh=17), Tx(c, 12, "text/secondary", w=230, lh=17), Tx(d, 12, "text/secondary", w=260, lh=17), d="h", gap=12) for a, b, c, d in rows],
             d="v", gap=10, pad=20, r=12, fill="bg/window", stroke="border/subtle")
    lib.OS = "win"
    pp = pages_c.popup(hints=True, kind="text", sel=4, h=560)
    lib.OS = "mac"
    ui.board("10-05-keys-and-fonts", F(F(table, grid, d="v", gap=20), F(Tx("Pop-up on Windows / Linux: keys read Ctrl, Alt, Enter", 12, "text/secondary", "Medium"), pp, d="v", gap=10), d="h", gap=30), est=(1900, 900), cross="min")


# ---------------------------------------------------------------- 11 themes
def themes_page():
    ui.new_page("11 Themes")
    plan = [("Light", 4, "text"), ("Dark", 5, "code"), ("Midnight", 3, "secret"), ("Sepia", 7, "image"), ("Forest", 8, "temp"), ("High contrast", 4, "text")]
    for i, (th, sel, kind) in enumerate(plan, 1):
        base = "base theme" if i <= 2 else "optional colour theme"
        ui.FX[0] = th == "Midnight"   # Midnight is today's look: drawn with glow, glass and grid on
        ui.screen(f"11-{i:02d}-history-{th.lower().replace(' ', '-')}", history(sel, kind), mode=th)
        ui.FX[0] = False
    ui.board("11-07-popups-all-themes", F(*[F(Tx(th, 12, "text/primary", "Medium"), pages_c.popup(preview=False, sel=4, h=420), d="v", gap=10, pad=24, fill="desktop", mode=th) for th in THEMES], d="h", gap=0, w=1284, wrap=True),
             est=(1400, 1100), pad=0)

    def kit(th):
        return F(Tx(th, 14, "text/primary", "Semi Bold"),
                 F(btn(L("Paste"), "primary"), btn(L("Copy only")), btn(L("Delete"), "danger"), btn(L("Clear everything"), "danger-fill"), d="h", gap=8, wrap=True, w="fill"),
                 F(toggle(True), toggle(False), check(L("Number the items"), True, w=None), radio(L("Exact"), True, w=None), d="h", gap=12, cross="center", wrap=True, w="fill"),
                 field("Wi-Fi at home", foc=True), F(badge("Pinned", "pinned"), badge("Temporary", "temporary"), badge("Secret", "secret"), badge("py", "accent", mono=True), badge("Error", "danger"), badge("OK", "success"), d="h", gap=6, wrap=True, w="fill"),
                 F(row(1, "secret", "GitHub token", "10 min", pinned=True, masked=True), row(2, "text", "Meeting notes: move the launch review", "32s", sel=True), row(3, "temp", "Card number •••• 1111", ring="40s"), d="v", gap=2, w="fill"),
                 toast("undo", L("Deleted"), L("Undo"), "⌘Z"), pages_c.d_clear(), d="v", gap=14, pad=20, w=520, fill="bg/window", stroke="border/subtle", mode=th)

    ui.FX[0] = True
    ui.screen("11-09-history-light-effects", ui.app("history", list_col(*hist_rows(4, foc=6)), detail("text")), mode="Light")
    ui.screen("11-10-history-dark-effects", ui.app("history", list_col(*hist_rows(4, foc=6)), detail("text")), mode="Dark")
    ui.FX[0] = False
    kits = [kit(th) for th in THEMES]
    for k in kits:
        k["c"][-1]["w"] = 470
    ui.board("11-08-components-all-themes", F(*kits, d="h", gap=0, w=1560, wrap=True), est=(1700, 1500), pad=0)


# ---------------------------------------------------------------- 12 accessibility
def marker(n, x, y):
    return F(Tx(str(n), 11, "accent/on-fill", "Semi Bold"), name=f"Marker {n}", d="h", w=20, h=20, r=10, fill="accent/fill", stroke="bg/surface", sw=2, main="center", cross="center", at=(x, y))


def a11y_page():
    ui.new_page("12 Accessibility")
    names = [(1, 0, 46, "History, tab, selected"), (2, 0, 80, "All, 18 items, filter, selected"), (3, 212, 18, "Search history, search field"), (4, 212, 114, "GitHub token, secret, pinned, row 1 of 18"),
             (5, 212, 438, "Hidden item, Card number, removes itself in 40 seconds, row 8"), (6, 566, 42, "Paste: copy, step aside and paste into the app you were using, button"), (7, 652, 42, "Copy only, button"),
             (8, 746, 42, "Pin, button"), (9, 786, 42, "More actions, menu button"), (10, 852, 42, "Delete, button"), (11, 0, 524, "Save new copies, switch, on"), (12, 862, 566, "Show keyboard shortcuts, button")]
    a = ui.app("history", list_col(*hist_rows(4)), detail("text"))
    a["c"] += [marker(n, x, y) for n, x, y, _ in names]
    lst = F(Tx("What a screen reader says", 14, "text/primary", "Semi Bold"),
            note_text("Every control has a name, a role and a state. The names below are stored as annotations (category “Accessible name”) on the layers of the .figcraft file: 2 000+ of them, one per control.", w=360),
            *[F(F(Tx(str(n), 11, "accent/on-fill", "Semi Bold"), d="h", w=20, h=20, r=10, fill="accent/fill", main="center", cross="center"), Tx(t, 12, "text/primary", w=330, lh=17), d="h", gap=8) for n, _, _, t in names],
            hline(), note_text("Rules kept from today: a hidden item is read as “Hidden item”, never its text. A secret is read by its name only. Icon-only buttons (pin, more, delete, show) always have a name. A toast is announced politely, an error at once. "
                               "The selected filter and the selected row say “selected”. Counts are part of the name (“18 items”).", "text/secondary", 12, w=360),
            d="v", gap=8, pad=20, w=400, r=12, fill="bg/window", stroke="border/subtle")
    ui.board("12-01-screen-reader-names", window(a), lst, d="h", est=(1500, 760), cross="min")

    b = ui.app("history", list_col(*hist_rows(4, foc=5)), detail("text"))
    order = ["Sidebar: History, its filters, Snippets, Secrets, Settings", "Search field (⌘F jumps here)", "List rows. In a row: the row, then its pin, then its bin", "Detail: Paste, Copy only, Pin, More actions, Delete",
             "Detail: fields and the remaining buttons", "Sidebar: the Saving copies switch", "Status bar: the keyboard button"]
    sizes = F(F(btn("Button", raw=True), Tx("32 pt", 11, "text/tertiary", mono=True), d="v", gap=4, cross="center"), F(F(toggle(True), d="h", w=44, h=32, main="center", cross="center", stroke="border/subtle", dash=[3, 3]), Tx("36×20 in a 32 pt target", 11, "text/tertiary", mono=True), d="v", gap=4, cross="center"),
              F(F(Inst("Checkbox/On"), d="h", w=32, h=32, main="center", cross="center", stroke="border/subtle", dash=[3, 3]), Tx("18 in 32 pt", 11, "text/tertiary", mono=True), d="v", gap=4, cross="center"),
              F(icon_btn("pin"), Tx("32×32", 11, "text/tertiary", mono=True), d="v", gap=4, cross="center"), d="h", gap=16, cross="max", wrap=True, w="fill")
    panel = F(Tx("Keyboard focus", 14, "text/primary", "Semi Bold"),
              note_text("The ring is 2 pt, outside the control, in focus/ring. It is at least 3:1 against every background in every theme (see the README tables). It is drawn only for keyboard focus, never on click.", "text/secondary", 12, w=360),
              Tx("Tab order (reading order)", 12, "text/primary", "Semi Bold"), *[F(Tx(f"{i}.", 12, "text/tertiary", w=16), Tx(t, 12, "text/primary", w=330, lh=17), d="h", gap=6) for i, t in enumerate(order, 1)],
              note_text("Enter presses the button that has the focus. In a list, Enter uses the selected item. Esc clears the search, then hides the window. Arrow keys move in the list even while the search field has the focus.", "text/secondary", 12, w=360),
              hline(), Tx("Smallest sizes", 12, "text/primary", "Semi Bold"), sizes,
              note_text("Controls are at least 32 pt tall. Rows are 40 pt (32 pt compact, 48 pt spacious). Text is never smaller than 11 pt, at interface size “Small” too: the scale multiplies after the 11 pt floor.", "text/secondary", 12, w=360),
              d="v", gap=10, pad=20, w=400, r=12, fill="bg/window", stroke="border/subtle")
    ui.board("12-02-focus-order-and-targets", window(b), panel, d="h", est=(1500, 760), cross="min")
