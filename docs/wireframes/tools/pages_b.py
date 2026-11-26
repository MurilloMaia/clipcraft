"""Settings: ten sections. Each frame shows the whole section (in the app the right side scrolls).

Layout rules: no cards. A group is a Heading 15 title and its rows; groups are 24 pt apart. The content
column is 600 pt wide at most, 24 pt from the pane edge. Two alignments only: a 200 pt label column plus
the control column, and full-width checkbox rows whose box sits at the label column's left edge. Helper
text sits under the thing it explains, at that thing's left edge. Reviewer notes are drawn beside the
window, never inside it.
"""
import json
import os

import lib
from build import *
from lib import LP
from pages_a import pt, recorder, at

LABEL_W, COL_W = 200, 600


def group(title, *rows, gap=8):
    return F(Tx(title, 15, "text/primary", "Semi Bold") if title else None, F(*rows, name="Rows", d="v", gap=gap, w="fill"), name="Group/" + (title or ""), d="v", gap=12, w="fill")


def srow(label, *controls, sub=None, d="h", extra=None):
    """Label column (200) + control column. Help sits under the control, at its left edge."""
    return F(F(Tx(label, 13, "text/primary", w="fill"), name="Label column", d="h", w=LABEL_W, h=32, cross="center"),
             F(F(*controls, name="Controls", d=d, gap=8 if d == "h" else 0, cross="center" if d == "h" else None, w="fill", wrap=d == "h"), extra, note_text(sub) if sub else None, name="Control column", d="v", gap=4, w="fill"),
             name="Setting/" + label, d="h", gap=16, w="fill")


def unit(t):
    return Tx(t, 13, "text/secondary")


def under(*kids):
    """Something that belongs to the checkbox above it: indented to the checkbox label (18 + 8 ≈ 24)."""
    return F(sp(24, 1), F(*kids, name="Dependent", d="v", gap=4, w="fill"), name="Indented", d="h", w="fill")


def slider(pos=0.3, w=176, value="50 %", ends=None, note="slider"):
    """Slider, always with its value field; optional end labels."""
    track = F(F(d="h", w=int(w * pos), h=4, r="bar", fill="accent/fill", name="Filled"), F(d="h", w=16, h=16, r="full", fill="bg/surface", stroke="accent/fill", sw=2, name="Thumb"),
              F(d="h", w="fill", h=4, r="bar", fill="border/control", name="Rest"), name="Slider", d="h", w=w, h=32, cross="center", note=f"{note}, {value}")
    return [Tx(ends[0], 12, "text/secondary") if ends else None, track, Tx(ends[1], 12, "text/secondary") if ends else None, num(value.replace(" ", lib.NB), 64)]


def disclosure(label, open_=False):
    return F(Ic("chev-d" if open_ else "chev-r", "text/secondary"), Tx(label, 13, "text/primary", "Medium", w="fill"), name="Disclosure/" + label, d="h", gap=8, h=32, w="fill", cross="center",
             note=f"{label}, {'expanded' if open_ else 'collapsed'}, button")


def page(title, *groups, intro=None, new=None, fill=True):
    col_ = F(F(Tx(title, 20, "text/primary", "Semi Bold"), new, name="Page title", d="h", gap=8, cross="center"), intro, *groups, name="Content column", d="v", gap=24, w=COL_W)
    return F(col_, name="Settings content", d="v", pad=24, w="fill", h="fill" if fill else None, fill=ui.surface(), stroke="border/subtle", sides="l")


# Heights measured by FigCraft in a first pass (run.sh), so each frame shows its whole section.
HEIGHTS = json.load(open(os.path.join(os.path.dirname(__file__), "heights.json"))) if os.path.exists(os.path.join(os.path.dirname(__file__), "heights.json")) else {}
CUR = [""]
FORCE_H = [None]


def settings(idx, title, *groups, intro=None, **kw):
    kw.pop("h", None)
    new = badge(L("NEW"), "new") if title == "Privacy & secrets" else None
    h = FORCE_H[0] or HEIGHTS.get(CUR[0])
    return ui.app("settings", page(L(title), *groups, intro=intro, new=new, fill=bool(h)), sub=idx, h=h, **kw)


def tray_word():
    return "Menu bar" if lib.OS == "mac" else "Tray menu"


def general():
    where = "menu bar" if lib.OS == "mac" else "tray"
    return settings(0, "General",
        group(L("Shortcut"),
              srow(L("Open ClipCraft"), recorder("⌘⇧V"), sub=L("Works from any app. Click the box and press the keys you want.")),
              srow(L("Shortcut opens"), radio(L("The quick pop-up"), True), radio(L("The full ClipCraft window")), d="v")),
        group(L("Search"), F(select(L("Smart (recommended)"), w=240), d="h", name="Controls"),
              note_text(L("Looks for the exact words first, then for close matches.") + " " + L("How the search box finds things in History, Snippets and the pop-up."))),
        group(L("Behavior"), check(L("Start ClipCraft when I log in"), False), check(L("Paste automatically after choosing an item"), True),
              under(status("ok", L("Allowed to paste into other apps"), tc="text/secondary")) if lib.OS == "mac" else None,
              check(L("Hide the window after choosing"), True)),
        group(L("History"), srow(L("History limit"), num("50"), unit(L("items"))), srow(L("Sort history by"), select(L("Last used"), w=176))),
        group(L("Automatic deletion"), check(L("Clear history when ClipCraft quits"), False),
              check(L("Clear history periodically"), True), under(F(select(L("Every day"), w=144), d="h", name="Controls")),
              srow(L("Remove items older than"), num("0"), unit(L(" days").strip()), sub=L("Pinned items, snippets and secrets are never removed. 0 days = keep until the list is full."))),
        group(L("Window"), check(L(f"Keep ClipCraft running in the {where} when I close the window"), True), check(L(f"Start hidden in the {where}"), False),
              check(L("Hide the Dock icon while hidden"), True) if lib.OS == "mac" else None))


def appearance():
    ui.FX[0] = True
    try:
        return appearance_()
    finally:
        ui.FX[0] = False


def theme_card(name, mode, on=False, split=None, w=144):
    """One card per theme. The chosen one has a 2 pt accent stroke and a check badge: never the focus colour."""
    def mini(m, ww="fill"):
        return F(F(w=40, h=4, r="bar", fill="text/primary"), F(w=28, h=4, r="bar", fill="text/tertiary"), F(w=24, h=8, r="bar", fill="accent/fill"), name="Sample " + m, d="v", gap=4, pad=8, w=ww, h=48,
                 fill="bg/window", mode=m)
    prev = F(mini(split[0]), mini(split[1]), name="Samples", d="h", w="fill", r="badge", clip=True) if split else F(mini(mode), name="Samples", d="h", w="fill", r="badge", clip=True)
    chk = F(Ic("check", "accent/on-fill", size=12), name="Chosen", d="h", w=16, h=16, r="full", fill="accent/fill", main="center", cross="center", at=(w - 22, 6)) if on else None
    return F(prev, Tx(L(name), 12, "text/primary", "Medium" if on else "Regular"), chk, name="Theme card/" + name, d="v", gap=8, pad=8, w=w, r="card", fill="bg/window",
             stroke="accent/fill" if on else "border/control", sw=2 if on else 1,
             note=f"{name}, theme, {'selected' if on else 'not selected'}")


def accent_row(disabled=False):
    from tokens import ACCENTS
    out = []
    for n, v in ACCENTS.items():
        on = n == "Blue" and not disabled
        out.append(F(F(Ic("check", "accent/on-fill", size=12) if on else None, name="Swatch", d="h", w=20, h=20, r="full", fill=v["Light"][0], main="center", cross="center"), name="Accent/" + n, d="h", w=32, h=32, r="full",
                     stroke="text/primary" if on else None, sw=2, main="center", cross="center", op=0.4 if disabled else None,
                     note=f"{n}, accent color, {'selected' if on else 'not selected'}" + (", unavailable" if disabled else "")))
    return out


def appearance_():
    preview = F(row(1, "text", L(MEETING), ago(32, "s"), sel=True), row(2, "secret", L("Bank card"), L("now"), masked=True), row(3, "temp", L("Card number") + "  •••• 1111", ring=ago(40, "s")),
                F(actions(), name="Action row", d="h", pad=[8, 8, 0, 8], w="fill"), name="Live preview", d="v", gap=2, pad=8, w="fill", r="card", fill="bg/window",
                note="Live preview: three real rows and the real action row")
    notes = ui.side_note("Notes for the reviewer (not shown in the app)",
                         note_text("One Theme control instead of three: System follows the computer's light or dark setting. The stored values (theme, color theme, accent) are all kept."),
                         note_text("With Midnight, Sepia, Forest or High contrast chosen, Accent color is disabled and says why:"),
                         F(F(*accent_row(True), d="h", gap=4, name="Accent color (disabled)"), status("info", L("This theme has its own accent.")), d="v", gap=4, pad=12, r="card", fill="bg/surface", w="fill", name="Disabled accent"),
                         note_text("This frame is drawn with Glow, Glass panels and the Still grid on: the selected row's bar and the Paste button glow, the sidebar and this pane are glass. High contrast draws none of the three."),
                         note_text("“Monospace previews” is off by default: plain text is set in the interface font. Code, color codes and shown secrets are always monospace."), w=280)
    return settings(1, "Appearance",
        preview,
        group(L("Language"), F(seg([L("Match system"), "English", "Português (Brasil)"], 0), d="h", name="Controls"), note_text(L("This computer is set to {}.", "English"))),
        group(L("Theme"), F(theme_card("System", None, split=("Light", "Dark")), theme_card("Light", "Light", True), theme_card("Dark", "Dark"), theme_card("Midnight", "Midnight"), d="h", gap=8, name="Theme cards"),
              F(theme_card("Sepia", "Sepia"), theme_card("Forest", "Forest"), theme_card("High contrast", "High contrast"), d="h", gap=8, name="Theme cards"),
              note_text(L("Sepia, Midnight, Forest and High contrast use their own colors.")),
              srow(L("Accent color"), *accent_row())),
        group("Effects", srow(L("Glow"), seg([L("Off"), L("Soft"), L("Normal"), L("Strong")], 1), sub=L("The light around focused and selected things.")),
              srow(L("Glass panels"), *slider(0.5, ends=(L("Solid"), L("Clear"))), sub=L("How much the background shows through the side panels.")),
              srow(L("Background"), seg([L("Moving grid"), L("Still grid"), L("Plain")], 1))),
        group("Layout", srow(L("Density"), seg([L("Compact"), L("Comfortable"), L("Spacious")], 1), sub=L("How tall the rows in lists are.")),
              srow(L("Interface size"), seg([L("Small"), L("Normal"), L("Large"), L("Larger")], 1), sub=L("Makes text and controls bigger or smaller everywhere.")),
              srow(L("Icons"), seg([L("Line icons"), L("Emoji")], 0), sub=L("Icons on the History / Snippets / Secrets / Settings tabs")),
              check(L("Show copied text in a monospace font in previews"), False),
              check(L("Reduce motion (no moving background, pulses or slides)"), False))), notes


def popup_s():
    where = L("Under the menu-bar icon") if lib.OS == "mac" else L("Under the menu-bar icon").replace("menu-bar", "tray")
    notes = ui.side_note("The two menus of this page, opened",
                         menu([(L("At the pointer"), None, "check"), (where, None, ""), (L("In the middle of the screen"), None, ""), (L("Where it was last time"), None, "")], w=260),
                         menu([(L("Never"), None, ""), (ago(1, "s"), None, ""), (ago(2, "s"), None, "check"), (ago(3, "s"), None, ""), (ago(5, "s"), None, "")], w=140), w=260)
    return settings(2, "Pop-up",
        group(L("Position"), F(select(L("At the pointer"), w=240, note=L("Pop-up appears") + ", pop-up button, " + L("At the pointer")), d="h", name="Controls"),
              note_text(L("The middle of the screen means the screen the pointer is on.") + " " + L("Whether the shortcut opens the pop-up or the full window, and how search works, are set in General."))),
        group(L("items").capitalize(), srow(L("Highlight matches"), seg([L("Color"), L("Underline"), L("Off")], 0)),
              srow(L("Pictures in the list"), seg([L("Small"), L("Medium"), L("Large"), L("Custom ({} px)", 48)], 1)),
              check(L("The icon of the app each item came from"), True), check(L("A color swatch for color codes like #4078FF"), True)),
        group("Show", check(L("Preview panel with details (⌃Space toggles it)"), True), check(L("Search field (when off, just start typing)"), True),
              check(L("Footer with Clear history and Settings"), True)),
        group(L("Snippet description"), srow(L("Open it beside the list after"), select(ago(2, "s"), w=112),
              sub=L("In the quick pop-up it opens beside the list after you rest on the snippet for a moment."))),
        group(L("Keys in the pop-up"), F(btn(L("Show keyboard shortcuts"), icon="keyboard"), d="h", name="Controls"), note_text(L("Every key of the pop-up is in the keyboard shortcuts list.")))), notes


def menubar():
    return settings(3, tray_word(),
        group(L("Icon"), check(L("Show the icon with a quick menu"), True), srow(L("Style"), seg([L("Clipboard"), L("Stack"), L("Bookmark")], 0))),
        group(L("items").capitalize(), srow(L("Items shown at the top level"), num("10"), unit(L("items")), sub=L("The rest is grouped into folders. Set to 0 to group everything into folders.")),
              srow(L("Items per folder"), num("10"), unit(L("items"))),
              srow(L("Characters shown per item"), num("60")),
              srow(L("Copying the same thing"), radio(L("Replace the previous entry (move it to the top)"), True), radio(L("Save it again when it is copied again")), d="v")),
        group(L("Menu items"), check(L("Show icons for pinned and temporary items"), True), check(L("Number the items"), True), under(check(L("Start numbering at 0"), False)),
              check(L("Use number keys as shortcuts (⌘ + number)"), True), check(L("Show snippet folders"), True), check(L("Show snippets above the history"), False),
              check(L("Add a menu item to clear the history"), True), under(check(L("Ask before clearing the history"), True)),
              note_text(L("Secrets always show with a lock and their name only."))),
        group(L("Previews"), check(L("Show pictures"), True),
              srow(L("Picture size"), num("40"), unit("×"), num("18"), unit("pt"), sub=L("macOS shows menu pictures at most 18 points tall.") if lib.OS == "mac" else None),
              check(L("Show a color swatch for color codes like #4078FF"), True)))


def types():
    notes = ui.side_note("“Marked confidential”, opened", menu([(L("Keep it as temporary"), None, "check"), (L("Don't save it"), None, ""), (L("Save it like anything else"), None, "")], w=240), w=240)
    return settings(4, "Types",
        group(L("Save to history"), check(L("Text (also links, rich text and HTML, kept as plain text)"), True), check(L("Pictures and screenshots"), True)),
        group(L("Confidential copies"), srow(L("Marked confidential"), select(L("Keep it as temporary"), w=240),
              sub=L("Password managers and some other apps mark what they copy as confidential.") + (" " + L("Only macOS tells apps about this mark.") if lib.OS == "mac" else "")),
              check(L("Don't save what was copied on my other Apple devices"), False) if lib.OS == "mac" else None,
              note_text(L("Copies that apps mark as short-lived (like auto-generated one-time codes) are never saved."))),
        group(L("Code"), note_text(LP("Any text in the history or in a snippet can be shown as code")),
              check(L("Mark what I copy as code when it looks like code"), True),
              srow(L("Default language"), select(L("Detect automatically"), w=240), sub=L("The language used when you turn a text into code. You can always pick another one on the item.")),
              srow(L("Standard formatter"), unit(L("Indent with")), select(L("{} spaces", 4), w=120)),
              check(L("Format automatically when a text is turned into code"), False,
                    sub=LP("JSON is re-indented, SQL gets")))), notes


def exclude():
    apps = [("1Password", "#1A6FDB"), ("Keychain Access", "#8A8F98")]
    lst = F(*[F(F(w=20, h=20, r="badge", fill=c, name="App icon"), Tx(n, 13, w="fill"), d="h", gap=8, pad=[0, 8, 0, 8], h=32, w="fill", r="control", cross="center", fill="bg/selected" if i == 0 else None, name="App row", note=f"{n}, row")
              for i, (n, c) in enumerate(apps)],
            name="App list", d="v", gap=2, pad=4, w="fill", h=112, r="card", fill="bg/window", stroke="border/subtle")
    linux = lib.OS in ("gnome", "kde")
    return settings(5, "Exclude apps",
        group(L("Apps"), radio(L("Ignore the apps listed"), True), radio(L("Ignore all apps except the ones listed"), False),
              note_text(L("Nothing you copy while one of these apps is in front is saved.")), lst,
              F(icon_btn("plus", note=L("Choose apps to exclude")), icon_btn("minus", note=L("Remove the selected app")), btn(L("Recent apps ▾").replace(" ▾", ""), chev=True, note=L("Apps you used recently")), name="List actions", d="h", gap=8, w="fill", cross="center"),
              srow(L("Add by name"), field(ph="Safari", w=240), btn(L("Add"), raw=True, disabled=True)),
              status("info", LP("On Wayland, apps can't see which app is in front")) if linux else None),
        group(L("Don't save text like this"), note_text(L("Wherever you copy it from.")),
              check(L("6-digit codes, like 482913 (one-time codes)"), True), check(L("Long numbers (10 digits or more)"), False),
              check(L("Anything containing:").rstrip(":"), True), under(field("password, PIN", w=320), note_text(L("Separate words with commas. Capital letters don't matter."))),
              srow(L("Advanced pattern"), field("^\\d{6", w=240, mono=True, bad=True, note=L("Advanced pattern") + ", text field, invalid"), btn(L("Examples ▾").replace(" ▾", ""), chev=True),
                   extra=status("danger", L("Not a valid pattern: missing }")),
                   sub=L("For experts: copies that match any of these regular expressions are never saved."))))


def keylist(title, lines):
    kw = 84 if lib.OS == "mac" else 132
    return F(Tx(L(title), 12, "text/primary", "Medium"), *[F(Tx(K(k), 12, "text/primary", w=kw), Tx(L(l), 12, "text/secondary", w="fill"), name="Shortcut", d="h", gap=8, w="fill") for k, l in lines],
             name="Keys/" + title, d="v", gap=4, w="fill")


def shortcuts():
    from pages_a import HIST_KEYS
    hot = [("Open history", "⌘⇧V"), ("Snippets", "⌘⇧B"), ("Secrets", None), ("Clear history", None), ("Open settings", None)]
    win = [("⌥⌘← →", "Previous / next tab"), ("⌥⌘1–4", "Go to tab 1–4"), ("⌘,", "Settings"), ("⌥⌘P", "Pause or resume saving"), ("⌥⌘⌫", "Clear history…"), ("⌘Q", "Quit ClipCraft")]
    snip = [("↑ ↓", "Move"), ("← →", "Folders"), ("⏎", "Paste"), ("⌘⏎", "Copy only"), ("⌘1–9", "Paste item 1–9"), ("⌘N", "New snippet"), ("⇧⌘N", "New folder"), ("⌘E", "Code / plain text"), ("⇧⌘F", "Format code"), ("⌘⌫", "Delete snippet")]
    sec = [("↑ ↓", "Move"), ("⏎", "Paste"), ("⌘⏎", "Copy only"), ("⌘N", "New secret"), ("⌘I", "Show / hide"), ("⌘P", "Pin in history"), ("⌘⌫", "Delete")]
    pop = [("⏎", "Paste"), ("⌘⏎", "Copy only"), ("⌘1–9", "Paste item 1–9"), ("⇥", "History / Snippets"), ("⌘P", "Pin / unpin"), ("⌘I", "Show / hide hidden text"), ("⌘S", "Save to Secrets…"), ("⌘⌫", "Delete"),
           ("⌃Space", "Preview panel"), ("⌥⌘⌫", "Clear history…"), ("⌘,", "Settings"), ("esc", "Close")]
    use = [(L("Paste"), [K("⏎"), "double-click", "a click in the pop-up or the menu", K("⌘1–9"), "its own shortcut"], "Copies, and pastes if “Paste automatically” is on. The Paste button always pastes."),
           (L("Copy only"), [K("⌘⏎"), lib.osx("⌘-click"), "the Copy only button"], "Copies without pasting."),
           (L("Open a folder"), ["the folder's shortcut"], "Opens what “Shortcut opens” says (pop-up or window), on that folder.")]
    table = F(F(Tx(L("Action"), 11, "text/tertiary", "Medium", w=LABEL_W), Tx(L("Keys and clicks"), 11, "text/tertiary", "Medium", w="fill"), name="Table header", d="h", gap=16, w="fill"),
              *[F(Tx(a, 13, "text/primary", w=LABEL_W), F(Tx("  ·  ".join(k), 13, "text/primary", w="fill"), note_text(s), d="v", gap=2, w="fill", name="Keys"), name="Use/" + a, d="h", gap=16, w="fill") for a, k, s in use],
              name="Using an item", d="v", gap=8, w="fill")
    return settings(6, "Shortcuts",
        group("From any app", note_text(L("These work from any app. Click a box and press the keys you want.")), *[srow(L(n), recorder(k, reserve=True)) for n, k in hot],
              note_text("If the keys do nothing, another app already uses that combination: use the keyboard button to type the shortcut." + " " + L("Snippet folders and single snippets get their own shortcuts on the Snippets screen."))),
        group(L("Discover them"), note_text(L("Hold ⌘ (Ctrl on Windows and Linux) on any screen, in the pop-up or in a dialog:")),
              check(L("Show each action's shortcut as a badge on its button"), True), check(L("Show a strip at the bottom listing the screen's shortcuts"), True),
              note_text(L("The strip is part of the window: it never opens over other windows or dialogs."))),
        group(L("Using an item"), note_text("The same everywhere: window, pop-up, " + ("menu-bar" if lib.OS == "mac" else "tray") + " menu, and a folder's or snippet's own shortcut."), table),
        group(L("Keyboard shortcuts"), note_text(LP("Every shortcut inside ClipCraft.")),
              F(F(keylist("History", HIST_KEYS[:16]), keylist("Secrets", sec), name="Column", d="v", gap=16, w="fill"),
                F(keylist("Everywhere in the window", win), keylist("Settings", [("⌥⌘↑ ↓", "Previous / next section")]), keylist("Snippets", snip), keylist("Quick pop-up", pop), name="Column", d="v", gap=16, w="fill"),
                name="Key lists", d="h", gap=24, w="fill")))


HOW = [("1. Spotting sensitive text (each time you copy)", "Card number: digits with a valid check digit. Secret key: a private-key block or a known key prefix (sk-, ghp_ …). Password-like: one word of 8–64 characters mixing 3 kinds of characters. Text longer than 4096 characters is never checked. You can fix a wrong guess with “Make temporary” / “Keep”."),
       ("2. Temporary items", "They get a removal time = copy time + the time set above; a ring counts down and changes colour once in the last 10 s. The watcher removes expired items every half second, even while the window is hidden. They are never written to disk and stay hidden until you press Show."),
       ("3. Secrets", "The value goes into your system's vault (Keychain / Credential Manager / Secret Service); ClipCraft keeps only the name. In the history and the menu a secret shows as a lock, its name and ••••••. Copying one never adds it to the history.")]


def privacy():
    notes = ui.side_note("“How ClipCraft spots sensitive text”, opened (closed by default, at the foot of the page)",
                         *[F(Tx(t, 12, "text/primary", "Medium", w="fill"), note_text(s), d="v", gap=4, w="fill", name="How it works") for t, s in HOW], w=320)
    return settings(7, "Privacy & secrets",
        group(L("Temporary items"), srow(L("Delete themselves after"), *slider(0.3, value="60 s", note=L("Delete themselves after"))), check(L("Also wipe them from the clipboard (and secrets you copy)"), True),
              note_text(L("Temporary items are never written to disk."))),
        group(L("Passwords, cards, keys"), check(L("Spot them automatically"), True), under(radio(L("Make them temporary"), True), radio(L("Don't record them at all")), radio(L("Keep them, just hidden"))),
              check(L("Hide their contents until I press Show"), True)),
        group("Secrets", F(F(Tx(L("{} secrets saved in {}", 3, vault()), 13), note_text(LP("Use “Save to Secrets” on any item")), d="v", gap=4, w="fill", name="Summary"),
              btn(L("Manage secrets…"), icon="lock"), name="Secrets summary", d="h", gap=16, w="fill", cross="center")),
        group(L("Network"), check(L("Check for updates automatically"), True, sub=LP("Once a day ClipCraft asks GitHub"))),
        group(L("Your data"), F(btn(L("Export history…"), icon="export"), d="h", name="Controls")),
        F(hline(), disclosure(L("How ClipCraft spots sensitive text")), name="Help", d="v", gap=8, w="fill"),
        intro=note_text(LP("New in ClipCraft: classic"), "text/secondary", 13)), notes


def advanced():
    return settings(8, "Advanced",
        group(L("Bring over from Clipy"), F(btn(L("Import settings and snippets…"), icon="import"), d="h", name="Controls")),
        group(L("Start over"), F(btn(L("Restore factory settings…"), icon="undo"), d="h", name="Controls"), note_text(L("Choose how much to reset; you can save a backup first."))),
        group(L("Clearing the history"), check(L("Also clear the system clipboard"), False)),
        group(L("Skip one copy"), note_text(L("Use “Ignore next copy” in the menu-bar menu before copying something you don't want saved.") if lib.OS == "mac" else
                                         L("Use “Ignore next copy” in the menu-bar menu before copying something you don't want saved.").replace("menu-bar", "tray"))),
        group(L("While choosing an item"), check(L("Hold ⌥ Option / Alt to delete it from the history"), False), check(L("Hold ⇧ Shift to paste it and then delete it"), False),
              note_text(L("Works with Enter and clicks in the window (Shift with a double-click)."))), h=600)


def upd(state):
    if state == "available":
        return [F(El(8, "accent/fill"), Tx(L("Version {} is available", "0.5.0"), 13, "text/primary", "Medium"), Tx(L("You have version {}.", "0.4.3"), 12, "text/secondary"), name="Headline", d="h", gap=8, cross="center"),
                F(Tx("Added", 12, "text/primary", "Medium"), note_text("• Check for a new version: once a day, or from About and the tray menu.\n• A small dot on Settings when a new version is out."),
                  Tx("Fixed", 12, "text/primary", "Medium"), note_text("• The pop-up keeps its place on a second screen."), name="Release notes", d="v", gap=4, pad=12, w="fill", r="card", fill="bg/window"),
                F(btn(L("Open the release page"), icon="external"), btn(L("Check for updates")), name="Update actions", d="h", gap=8, w="fill", cross="center"),
                note_text(L("Last checked {}.", L("Today {}", "10:16")), "text/tertiary")]
    t = {"none": ("ok", L("ClipCraft is up to date (version {}).", "0.4.3")), "checking": ("info", L("Checking for updates…")), "failed": ("danger", L("Couldn't check for updates. Try again later.")),
         "noinfo": ("info", L("No update information is published yet.")), "off": ("info", L("Automatic update checks are off.") + " " + "You can turn them on in Settings → Privacy & secrets.")}[state]
    return [status(t[0], t[1], tc="text/primary", size=13),
            F(note_text(L("Last checked {}.", L("Today {}", "10:16")) if state in ("none", "failed") else L("ClipCraft checks for updates once a day."), "text/tertiary"),
              F(btn(L("Check for updates"), disabled=state == "checking"), d="h", name="Controls"), name="Update actions", d="v", gap=8, pad=[0, 0, 0, 24], w="fill")]


def about(state="available"):
    stats = [(18, L("items in the history")), (14, L("texts")), (1, L("pictures")), (2, L("pinned")), (2, L("temporary")), (3, "secrets"), (2, L("snippet folders")), (6, "snippets")]
    cell = lambda n, l: F(Tx(l[:1].upper() + l[1:], 13, "text/secondary", w="fill"), Tx(str(n), 13, "text/primary", "Medium", align="right", w=40), name="Stat/" + l, d="h", gap=8, w="fill", h=24, cross="center")
    half = lambda items: F(*[cell(n, l) for n, l in items], name="Column", d="v", w="fill")
    privacy_ = [LP("Everything stays on this computer: no account and no sync"), LP("Passwords, card numbers and keys it spots"),
                L("Secret values live only in your system's vault. ClipCraft's files hold just their names."), L("What you copy in the apps on your Exclude list is never saved.")]
    beyond = ["A quick pop-up at the pointer, with a preview panel and three ways to search", "Secrets kept in your system's vault, shown only by name",
              "Snippets that hold text or pictures, with a shortcut per folder and per snippet", "Shortcuts for everything: hold ⌘ / Ctrl to see them", "Themes, accent colors, density and interface size",
              "The same app on macOS, Windows and Linux, in English and Portuguese"]
    notes = ui.side_note("The two disclosures, opened", Tx("Your privacy", 12, "text/primary", "Medium"), *[note_text("• " + s) for s in privacy_],
                         Tx("Beyond a classic clipboard manager", 12, "text/primary", "Medium"), *[note_text("• " + L(s)) for s in beyond], w=320)
    return settings(9, "About",
        F(ui.logo(48), F(Tx("ClipCraft", 20, "text/primary", "Semi Bold"), Tx(L("Version {} · {} ({})", "0.4.3", "macOS", L("64-bit ARM")), 12, "text/secondary"),
          note_text(LP("Everything you copy, ready to paste again")), d="v", gap=4, w="fill", name="Identity"), name="App header", d="h", gap=16, w="fill"),
        group(L("UPDATES").capitalize(), *upd(state)),
        group("Your library right now", F(half(stats[:4]), half(stats[4:]), name="Stats", d="h", gap=32, w="fill"),
              note_text(L("History is {}% full ({} of {} items; pinned ones don't count).", 32, 16, 50) + " " + L("{} copies kept since {}.", 42, L("date|{} {} {}", 3, L("month|Nov").split("|")[-1], 2026).split("|")[-1])
                        + " " + L("Most used: “{}” ({} times).", "Order #48213…", 4))),
        group("Is everything working?", status("ok", L("Watching the clipboard: new copies are saved."), tc="text/primary"), status("ok", L("Allowed to paste into other apps."), tc="text/primary"),
              status("ok", L("The menu-bar / tray icon is showing."), tc="text/primary"),
              status("ok", L("{} global shortcuts are active.", 2), tc="text/primary"), status("ok", L("Secrets are kept in {}.", vault()), tc="text/primary"),
              status("ok", L("History is saved in {} — {} on disk.", L("a database (it can't be corrupted by a sudden shutdown)"), "148 KB"), tc="text/primary"),
              status("info", L("ClipCraft doesn't start by itself when you log in."))),
        group("More", disclosure("Your privacy"), disclosure("Beyond a classic clipboard manager"), gap=0),
        group("Handy", F(btn(L("Open the data folder"), icon="folder"), btn(L("Copy support details"), icon="copy"), btn(L("Show the welcome again")), d="h", gap=8, wrap=True, w="fill", name="Controls"),
              note_text(L("Version, system and settings summary — never what you copied") + ".")),
        group("Credits", note_text("Inspired by the open-source clipboard managers Clipy and Maccy. Built with Rust and egui. The look is the “Slate” design.")),
        update=True), notes


def settings_page():
    ui.new_page("04 Settings")
    for i, (name, fn, est) in enumerate([("general", general, 900), ("appearance", appearance, 1000), ("popup", popup_s, 900), ("menu-bar", menubar, 950), ("types", types, 800), ("exclude-apps", exclude, 850),
                                         ("shortcuts", shortcuts, 1250), ("privacy", privacy, 1100), ("advanced", advanced, 720), ("about", about, 1400)], 1):
        CUR[0] = f"04-{i:02d}-{name}"
        res = fn()
        side = None
        if isinstance(res, tuple):
            res, side = res
        ui.screen(CUR[0], res, est=(1400 if side else 1030, est + 160), side=side)
    cards = []
    box = lambda cap, g: F(Tx(cap, 11, "text/tertiary", "Medium"), F(g, d="v", pad=16, r="card", fill="bg/surface", w="fill", name="Pane"), name="State/" + cap, d="v", gap=8, w=420)
    for st, cap in (("available", "A newer version is out"), ("none", "Up to date"), ("checking", "Checking"), ("failed", "The check failed"), ("noinfo", "Nothing published yet (404)"), ("off", "Automatic checks switched off")):
        cards.append(box(cap, group(L("Updates"), *upd(st))))
    cards.append(box("Paste permission missing (macOS)", group("Is everything working?",
                 status("warn", L("Not allowed to paste yet: switch on “{}” under Privacy & Security → Accessibility.", "ClipCraft"), tc="text/primary"),
                 F(btn(L("Ask for permission")), btn(L("Open Accessibility settings"), icon="external"), name="Buttons", d="h", gap=8, pad=[0, 0, 0, 24], w="fill", wrap=True),
                 F(note_text(L("If it's already on, remove ClipCraft from the list with −, then press Ask for permission again.")), d="h", pad=[0, 0, 0, 24], w="fill", name="Help"),
                 status("warn", L("Saving is paused: new copies are not saved."), tc="text/primary"), F(btn(L("Resume")), d="h", pad=[0, 0, 0, 24], name="Buttons"),
                 status("warn", L("The menu-bar / tray icon is switched off."), tc="text/primary"))))
    ui.board("04-11-about-update-states", F(*cards, d="h", gap=24, w=1308, wrap=True, name="States"), est=(1500, 1000), fill="bg/sidebar", cross="min")
    CUR[0] = "04-12-general-pt"
    ui.screen("04-12-general-pt", pt(general), est=(1030, 1100))
    sect = F(F(Tx(L("Settings"), 12, "text/secondary"), select(L("General"), w=200, note="Settings section, pop-up button, General"), sp(), name="Section picker", d="h", gap=8, w="fill", cross="center"),
             group(L("Shortcut"), srow(L("Open ClipCraft"), recorder("⌘⇧V")), srow(L("Shortcut opens"), radio(L("The quick pop-up"), True), radio(L("The full ClipCraft window")), d="v")),
             group(L("Behavior"), check(L("Start ClipCraft when I log in"), False), check(L("Paste automatically after choosing an item"), True), check(L("Hide the window after choosing"), True)),
             name="Settings content", d="v", gap=24, pad=[16, 24, 0, 24], w="fill", h="fill", clip=True, fill=ui.surface(), stroke="border/subtle", sides="l")
    ui.board("04-13-settings-narrow", window(ui.app("settings", sect, rail=True, w=760, h=480), w=760), est=(900, 680))
