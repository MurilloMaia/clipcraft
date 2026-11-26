"""Settings: ten sections. Each frame shows the whole section (in the app the right side scrolls)."""
import json
import os

import lib
from build import *
from lib import LP
from pages_a import pt, banner, recorder, vault


def group(title, *rows, gap=6):
    return F(Tx(title, 13, "text/primary", "Semi Bold") if title else None, *rows, name="Group/" + (title or ""), d="v", gap=gap, pad=16, w="fill", r=8,
             fill="bg/surface", stroke="border/subtle")


def srow(label, *controls, sub=None, d="h"):
    return F(F(Tx(label, 13, "text/secondary", w=190, lh=18), d="h", pad=[7, 0, 0, 0]),
             F(F(*controls, d=d, gap=8 if d == "h" else 0, cross="center" if d == "h" else None, w="fill", wrap=d == "h"), note_text(sub) if sub else None, d="v", gap=4, w="fill"),
             name="Setting/" + label, d="h", gap=16, w="fill")


def unit(t):
    return Tx(t, 13, "text/secondary")


def slider(pos=0.3, w=180):
    return F(F(d="h", w=int(w * pos), h=4, r=2, fill="accent/fill"), F(d="h", w=18, h=18, r=9, fill="bg/surface", stroke="accent/fill", sw=2), F(d="h", w="fill", h=4, r=2, fill="border/control"),
             name="Slider", d="h", w=w, h=32, cross="center", note="slider")


def page(title, *groups, intro=None, new=None):
    return F(F(Tx(title, 20, "text/primary", "Semi Bold"), new, d="h", gap=10, cross="center"), intro, *groups, name="Settings content", d="v", gap=14, pad=[18, 24, 24, 24], w="fill")


# Heights measured by FigCraft in a first pass (run.sh), so each frame shows its whole section.
HEIGHTS = json.load(open(os.path.join(os.path.dirname(__file__), "heights.json"))) if os.path.exists(os.path.join(os.path.dirname(__file__), "heights.json")) else {}
CUR = [""]
FORCE_H = [None]


def settings(idx, title, *groups, intro=None, **kw):
    kw.pop("h", None)
    new = badge(L("NEW"), "new") if title == "Privacy & secrets" else None
    return ui.app("settings", page(L(title), *groups, intro=intro, new=new), sub=idx, h=FORCE_H[0] or HEIGHTS.get(CUR[0]), **kw)


def tray_word():
    return "Menu bar" if lib.OS == "mac" else "Tray menu"


def general():
    where = "menu bar" if lib.OS == "mac" else "tray"
    return settings(0, "General",
        group(L("Open ClipCraft").rstrip(":"),
              srow(L("Open ClipCraft"), recorder("⌘⇧V"), sub=L("Works from any app. Click the box and press the keys you want.")),
              srow(L("Shortcut opens"), radio(L("The quick pop-up"), True), radio(L("The full ClipCraft window")), d="v"),
              srow(L("Search"), select(L("Smart (recommended)"), w=220), sub=L("Looks for the exact words first, then for close matches.") + " " + L("How the search box finds things in History, Snippets and the pop-up."))),
        group(L("Behavior"), check(L("Start ClipCraft when I log in"), False), check(L("Paste automatically after choosing an item"), True, sub=L("Allowed to paste into other apps")),
              check(L("Hide the window after choosing"), True)),
        group(L("History"), srow(L("History limit"), num("50"), unit(L("items"))), srow(L("Sort history by"), select(L("Last used"), w=180))),
        group(L("Automatic deletion"), check(L("Clear history when ClipCraft quits"), False),
              F(check(L("Clear history periodically"), True, w=None), select(L("Every day"), w=140), d="h", gap=12, w="fill", cross="center"),
              srow(L("Remove items older than"), num("0"), unit(L(" days").strip())), note_text(L("Pinned items, snippets and secrets are never removed. 0 days = keep until the list is full."))),
        group(L("Window"), check(L(f"Keep ClipCraft running in the {where} when I close the window"), True), check(L(f"Start hidden in the {where}"), False),
              check(L("Hide the Dock icon while hidden"), True) if lib.OS == "mac" else None))


def appearance():
    ui.FX[0] = True
    try:
        return appearance_()
    finally:
        ui.FX[0] = False


def appearance_():
    preview = F(row(1, "text", L("Meeting notes: launch review on Thursday"), sel=True), row(2, "secret", "Bank card", masked=True), row(3, "temp", L("Password") + " — •••••••• " + L("({} characters)", 13)),
                F(btn(L("Copy"), "primary"), btn(L("Pin"), icon="pin"), btn(L("Delete"), "danger", icon="trash"), d="h", gap=8, pad=[6, 0, 0, 10]), name="Live preview", d="v", gap=2, pad=12, w="fill", r=8, fill=None, stroke="border/control")

    def tcard(name, mode, on=False):
        c = F(F(F(w=40, h=6, r=3, fill="text/primary"), F(w=28, h=6, r=3, fill="text/tertiary"), F(w=22, h=10, r=3, fill="accent/fill"), d="v", gap=4, pad=8, w="fill", h=48, r=5, fill="bg/window", stroke="border/subtle"),
              Tx(L(name), 12, "text/primary", "Medium" if on else "Regular"), name="Theme card/" + name, d="v", gap=6, pad=6, w=112, r=8, fill="bg/sidebar", stroke="border/control", mode=mode,
              note=f"{name}, colour theme, {'selected' if on else 'not selected'}")
        return ui.focus(c) if on else c

    from tokens import ACCENTS
    accents = [(n, v["Light"][0]) for n, v in ACCENTS.items()]
    acc = [F(El(20, c), d="h", w=32, h=32, r=16, stroke="focus/ring" if n == "Blue" else None, sw=2, main="center", cross="center", note=f"{n}, accent colour, {'selected' if n == 'Blue' else 'not selected'}") for n, c in accents]
    return settings(1, "Appearance",
        preview,
        group(L("Language") + " · " + L("Theme"),
              srow(L("Language"), seg([L("Match system"), "English", "Português (Brasil)"], 0), sub=L("This computer is set to {}.", "English")),
              srow(L("Theme"), seg([L("Match system"), L("Light"), L("Dark")], 1), sub="Light and dark are the two base themes."),
              srow(L("Color theme"), tcard("Default", "Light", True), tcard("Midnight", "Midnight"), tcard("Sepia", "Sepia"), tcard("Forest", "Forest"), tcard("High contrast", "High contrast"),
                   sub="New. Optional colour themes. Default follows Theme (light or dark); the other four bring their own colours and accent."),
              srow(L("Accent color"), *acc, sub="Cyan, Blue, Violet, Emerald, Amber, Rose. Used by the Default colour theme, in Light and in Dark; each one passes AA (see 00-05-accents).")),
        group("Effects", srow(L("Glow"), seg([L("Off"), L("Soft"), L("Normal"), L("Strong")], 2), sub=L("The light around focused and selected things.")),
              srow(L("Glass panels"), slider(0.5), sub=L("How much the background shows through the side panels.")),
              srow(L("Background"), seg([L("Moving grid"), L("Still grid"), L("Plain")], 1)),
              note_text("These three work as today in Light and Dark, and in Midnight, Sepia and Forest. High contrast draws none of them. This frame is drawn with all three on: the glow on the selected row, the Copy button and the focus ring, the glass sidebar, and the grid behind the cards.")),
        group("Layout", srow(L("Density"), seg([L("Compact"), L("Comfortable"), L("Spacious")], 1), sub=L("How tall the rows in lists are.")),
              srow(L("Interface size"), seg([L("Small"), L("Normal"), L("Large"), L("Larger")], 1), sub=L("Makes text and controls bigger or smaller everywhere.")),
              srow(L("Icons"), seg([L("Line icons"), L("Emoji")], 0), sub=L("Icons on the History / Snippets / Secrets / Settings tabs")),
              check(L("Show copied text in a monospace font in previews"), True),
              check(L("Reduce motion (no moving background, pulses or slides)"), False)))


def popup_s():
    return settings(2, "Pop-up",
        group(L("Pop-up appears"), srow(L("Pop-up appears"), select(L("At the pointer"), w=230), sub=L("The middle of the screen means the screen the pointer is on.")),
              note_text("Choices: " + " · ".join([L("At the pointer"), L("Under the menu-bar icon"), L("In the middle of the screen"), L("Where it was last time")])),
              note_text(L("Whether the shortcut opens the pop-up or the full window, and how search works, are set in General."))),
        group(L("Search"), srow(L("Highlight matches"), seg([L("Color"), L("Underline"), L("Off")], 0))),
        group("Show", check(L("Preview panel with details (⌃Space toggles it)"), True), check(L("Search field (when off, just start typing)"), True), check(L("The icon of the app each item came from"), True),
              check(L("A color swatch for color codes like #4078FF"), True), check(L("Footer with Clear history and Settings"), True),
              srow(L("Pictures in the list"), seg([L("Small"), L("Medium"), L("Large"), L("Custom ({} px)", 48)], 1))),
        group(L("Snippet description"), srow(L("Open it beside the list after"), select(L("{} s", 2), w=110), sub="Choices: " + L("Never") + ", 1 s, 2 s, 3 s, 5 s. " + L("In the quick pop-up it opens beside the list after you rest on the snippet for a moment."))),
        group(L("Keys in the pop-up"), F(note_text(L("Every key of the pop-up is in the keyboard shortcuts list."), "text/secondary", 13), btn(L("Show keyboard shortcuts"), icon="keyboard"), d="h", gap=12, w="fill", cross="center")))


def menubar():
    return settings(3, tray_word(),
        group(L("Icon"), check(L("Show the icon with a quick menu"), True), srow(L("Style"), seg([L("Clipboard"), L("Stack"), L("Bookmark")], 0))),
        group(L("items").capitalize(), srow(L("Items shown at the top level"), num("10"), unit(L("items")), sub=L("The rest is grouped into folders. Set to 0 to group everything into folders.")),
              srow(L("Items per folder"), num("10"), unit(L("items"))),
              srow(L("Item text"), unit(L("Show the first")), num("60"), unit(L("characters of each item"))),
              srow(L("Copying the same thing"), radio(L("Replace the previous entry (move it to the top)"), True), radio(L("Save it again when it is copied again")), d="v")),
        group(L("Menu items"), check(L("Show icons (📌 pinned, ⏱ temporary)"), True), check(L("Number the items"), True), F(sp(26, 1), check(L("Start numbering at 0"), False), d="h", w="fill"),
              check(L("Use number keys as shortcuts (⌘/Ctrl + number)"), True), check(L("Show snippet folders"), True), check(L("Show snippets above the history"), False),
              check(L("Add a menu item to clear the history"), True), F(sp(26, 1), check(L("Ask before clearing the history"), True), d="h", w="fill"),
              note_text(L("Secrets always show with a 🔒 and their name only."))),
        group(L("Previews"), F(check(L("Show pictures"), True, w=None), num("40"), unit(L("wide ×")), num("18"), unit(L("tall")), d="h", gap=8, w="fill", cross="center"),
              note_text(L("macOS shows menu pictures at most 18 points tall.")) if lib.OS == "mac" else None, check(L("Show a color swatch for color codes like #4078FF"), True)))


def types():
    return settings(4, "Types",
        group(L("Save to history"), check(L("Text (also links, rich text and HTML, kept as plain text)"), True), check(L("Pictures and screenshots"), True)),
        group(L("Marked confidential"), srow(L("Marked confidential"), select(L("Keep it as temporary"), w=220),
              sub=L("Password managers and some other apps mark what they copy as confidential.") + " " + L("Only macOS tells apps about this mark.")),
              note_text("Choices: " + " · ".join([L("Keep it as temporary"), L("Don't save it"), L("Save it like anything else")])),
              srow(L("Other devices"), check(L("Don't save what was copied on my other Apple devices"), False)),
              note_text(L("Copies that apps mark as short-lived (like auto-generated one-time codes) are never saved."))),
        group(L("Code"), note_text(LP("Any text in the history or in a snippet can be shown as code")),
              check(L("Mark what I copy as code when it looks like code"), True),
              srow(L("Default language"), select(L("Detect automatically"), w=220), sub=L("The language used when you turn a text into code. You can always pick another one on the item.")),
              srow(L("Standard formatter"), unit(L("Indent with")), select(L("{} spaces", 4), w=120)),
              check(L("Format automatically when a text is turned into code"), False,
                    sub=LP("JSON is re-indented, SQL gets"))))


def exclude():
    apps = [("1Password", "#1A6FDB"), ("Keychain Access", "#8A8F98")]
    lst = F(*[F(F(w=20, h=20, r=5, fill=c), Tx(n, 13, w="fill"), d="h", gap=10, pad=[0, 10, 0, 10], h=36, w="fill", r=6, cross="center", fill="bg/selected" if i == 0 else None, note=f"{n}, row") for i, (n, c) in enumerate(apps)],
            name="App list", d="v", gap=2, pad=6, w="fill", h=120, r=8, fill="bg/window", stroke="border/control")
    return settings(5, "Exclude apps",
        group(L("Exclude apps"), radio(L("Ignore the apps listed"), True), radio(L("Ignore all apps except the ones listed"), False),
              note_text(L("Nothing you copy while one of these apps is in front is saved.")), lst,
              F(icon_btn("plus", note=L("Choose apps to exclude")), icon_btn("minus", note=L("Remove the selected app")), btn(L("Recent apps ▾").replace(" ▾", ""), chev=True, note=L("Apps you used recently")), sp(),
                unit(L("Or type its name:")), field(ph="Safari", w=180), d="h", gap=8, w="fill", cross="center"),
              note_text("Linux, Wayland: " + LP("On Wayland, apps can't see which app is in front")) ),
        group(L("Don't save text like this"), note_text(L("Wherever you copy it from.")),
              check(L("6-digit codes, like 482913 (one-time codes)"), True), check(L("Long numbers (10 digits or more)"), False),
              F(check(L("Anything containing:"), True, w=None), field("password, PIN", w=240), d="h", gap=12, w="fill", cross="center"),
              note_text(L("Separate words with commas. Capital letters don't matter.")),
              srow(L("Advanced pattern"), field("^\\d{6}$", w=220, mono=True), btn(L("Examples ▾").replace(" ▾", ""), chev=True), badge(L("not a valid pattern"), "danger"),
                   sub=L("For experts: copies that match any of these regular expressions are never saved.") + " Examples: " + ", ".join([L("Six-digit codes"), L("Anything with “password”"), L("Long numbers (10+ digits)")]))))


def keylist(title, lines):
    return F(Tx(L(title), 12, "text/primary", "Semi Bold"), *[F(Tx(K(k), 11, "accent/text", "Medium", w=70 if lib.OS == "mac" else 110), Tx(L(l), 11, "text/secondary", w="fill", lh=15), d="h", gap=6, w="fill") for k, l in lines],
             d="v", gap=4, w="fill")


def shortcuts():
    from pages_a import HIST_KEYS
    hot = [("Open history", "⌘⇧V"), ("Snippets", "⌘⇧B"), ("Secrets", None), ("Clear history", None), ("Open settings", None)]
    win = [("⌥⌘← →", "Previous / next tab"), ("⌥⌘1–4", "Go to tab 1–4"), ("⌘,", "Settings"), ("⌥⌘P", "Pause or resume saving"), ("⌥⌘⌫", "Clear history…"), ("⌘Q", "Quit ClipCraft")]
    snip = [("↑ ↓", "Move"), ("← →", "Folders"), ("⏎", "Paste"), ("⌘⏎", "Copy only"), ("⌘1–9", "Paste item 1–9"), ("⌘N", "New snippet"), ("⇧⌘N", "New folder"), ("⌘E", "Code / plain text"), ("⇧⌘F", "Format code"), ("⌘⌫", "Delete snippet")]
    sec = [("↑ ↓", "Move"), ("⏎", "Paste"), ("⌘⏎", "Copy only"), ("⌘N", "New secret"), ("⌘I", "Show / hide"), ("⌘P", "Pin in history"), ("⌘⌫", "Delete")]
    pop = [("⏎", "Paste"), ("⌘⏎", "Copy only"), ("⌘1–9", "Paste item 1–9"), ("⇥", "History / Snippets"), ("⌘P", "Pin / unpin"), ("⌘I", "Show / hide hidden text"), ("⌘S", "Save to Secrets…"), ("⌘⌫", "Delete"),
           ("⌃Space", "Preview panel"), ("⌥⌘⌫", "Clear history…"), ("⌘,", "Settings"), ("esc", "Close")]
    return settings(6, "Shortcuts",
        group("From any app", note_text(L("These work from any app. Click a box and press the keys you want.")), *[srow(L(n), recorder(k)) for n, k in hot],
              note_text(L("If the letter does nothing, another app already uses that combination: use ▾ to set it by hand.")),
              note_text(L("Snippet folders and single snippets get their own shortcuts on the Snippets screen."))),
        group(L("Discover them"), note_text(L("Hold ⌘ (Ctrl on Windows and Linux) on any screen, in the pop-up or in a dialog:"), "text/secondary", 12),
              check(L("Show each action's shortcut as a badge on its button"), True), check(L("Show a strip at the bottom listing the screen's shortcuts"), True),
              note_text(L("The strip is part of the window: it never opens over other windows or dialogs."))),
        group(L("Using an item"), note_text(L("The same everywhere — window, pop-up, menu-bar menu, and a folder's or snippet's own shortcut:"), "text/secondary", 12),
              note_text(LP("⏎ · double-click · a click in the pop-up"), "text/primary", 12),
              note_text(L("⌘⏎ · ⌘-click · the Copy button → copies only.  The Paste button → always pastes."), "text/primary", 12),
              note_text(L("A folder's shortcut opens what “Shortcut opens” says (pop-up or window), on that folder."), "text/primary", 12)),
        group(L("Keyboard shortcuts"), note_text(LP("Every shortcut inside ClipCraft.")),
              F(F(keylist("Everywhere in the window", win), keylist("Settings", [("⌥⌘↑ ↓", "Previous / next section")]), keylist("Secrets", sec), d="v", gap=14, w="fill"),
                keylist("History", HIST_KEYS[:16]), F(keylist("Snippets", snip), keylist("Quick pop-up", pop), d="v", gap=14, w="fill"), d="h", gap=16, w="fill")))


def privacy():
    how = [("1. Spotting sensitive text (each time you copy)", "Card number: digits with a valid check digit. Secret key: a private-key block or a known key prefix (sk-, ghp_ …). Password-like: one word of 8–64 characters mixing 3 kinds of characters. Text longer than 4096 characters is never checked. You can fix a wrong guess with “Make temporary” / “Keep it”."),
           ("2. Temporary items", "They get a removal time = copy time + the time set below; a ring counts down and turns red in the last 10 s. The watcher removes expired items every half second, even while the window is hidden. They are never written to disk and stay hidden until you press Show."),
           ("3. Secrets", "The value goes into your system's vault (Keychain / Credential Manager / Secret Service); ClipCraft keeps only the name. In the history and the menu a secret shows as 🔒 name ••••••. Copying one never adds it to the history.")]
    return settings(7, "Privacy & secrets",
        group(L("How it works"), *[F(Tx(t, 12, "text/primary", "Medium"), note_text(s, "text/secondary"), d="v", gap=3, w="fill") for t, s in how], gap=10),
        group(L("Temporary items"), srow(L("Delete themselves after"), slider(0.3), num("60 s", 64)), check(L("Also wipe them from the clipboard (and secrets you copy)"), True),
              note_text(L("Temporary items are never written to disk."))),
        group(L("Passwords, cards, keys"), check(L("Spot them automatically"), True), F(sp(26, 1), F(radio(L("Make them temporary"), True), radio(L("Don't record them at all")), radio(L("Keep them, just hidden")), d="v", w="fill"), d="h", w="fill"),
              check(L("Hide their contents until I press Show"), True)),
        group("Secrets", F(F(Tx(L("{} secrets saved in {}", 3, vault()), 13), note_text(LP("Use “Save to Secrets” on any item")), d="v", gap=4, w="fill"),
              btn(L("Manage secrets…"), icon="lock"), d="h", gap=12, w="fill", cross="center")),
        group(L("Updates"), check(L("Check for updates automatically"), True, sub=LP("Once a day ClipCraft asks GitHub"))),
        group(L("Your data"), F(btn(L("Export history…"), icon="export"), d="h")),
        intro=banner("info", LP("New in ClipCraft: classic")))


def advanced():
    return settings(8, "Advanced",
        group(L("Bring over from Clipy"), F(btn(L("Import settings and snippets…"), icon="import"), d="h")),
        group(L("Start over"), F(btn(L("Restore factory settings…"), "danger", icon="trash"), d="h"), note_text(L("Choose how much to reset; you can save a backup first."))),
        group(L("Clearing the history"), check(L("Also clear the system clipboard"), False)),
        group(L("Skip one copy"), note_text(L("Use “Ignore next copy” in the menu-bar menu before copying something you don't want saved."), "text/secondary", 12)),
        group(L("While choosing an item"), check(L("Hold ⌥ Option / Alt to delete it from the history"), False), check(L("Hold ⇧ Shift to paste it and then delete it"), False),
              note_text(L("Works with Enter and clicks in the window (Shift with a double-click)."))), h=600)


def status(ok, text, *extra):
    return F(Ic("check" if ok else "warn", "state/success" if ok else "kind/temporary"), Tx(text, 12, "text/primary", w="fill", lh=17), *extra, d="h", gap=8, w="fill")


def upd(state):
    if state == "available":
        return [F(El(8, "accent/fill"), Tx(L("Version {} is available", "0.5.0"), 14, "text/primary", "Semi Bold"), d="h", gap=8, cross="center"), note_text(L("You have version {}.", "0.4.3"), "text/secondary", 12),
                F(Tx("Added", 12, "text/primary", "Medium"), note_text("• Check for a new version: once a day, or from About and the tray menu.\n• A small dot on Settings when a new version is out.", "text/secondary", 12),
                  Tx("Fixed", 12, "text/primary", "Medium"), note_text("• The pop-up keeps its place on a second screen.", "text/secondary", 12), d="v", gap=4, pad=10, w="fill", r=6, fill="bg/window", stroke="border/subtle"),
                note_text(L("Last checked {}.", L("Today {}", "10:16"))), F(btn(L("Open the release page"), "primary", icon="external"), btn(L("Check for updates")), d="h", gap=8)]
    t = {"none": (True, L("ClipCraft is up to date (version {}).", "0.4.3")), "checking": (True, L("Checking for updates…")), "failed": (False, L("Couldn't check for updates. Try again later.")),
         "noinfo": (True, L("No update information is published yet.")), "off": (True, L("Automatic update checks are off.") + " " + "You can turn them on in Settings → Privacy & secrets.")}[state]
    return [status(*t) if state != "checking" else F(Ic("history", "accent/text"), Tx(t[1], 12, w="fill"), d="h", gap=8, w="fill"),
            note_text(L("Last checked {}.", L("Today {}", "10:16")) if state in ("none", "failed") else L("ClipCraft checks for updates once a day.")),
            F(btn(L("Check for updates"), disabled=state == "checking"), d="h")]


def about(state="available"):
    stats = [(18, L("items in the history")), (14, L("texts")), (1, L("pictures")), (2, L("pinned")), (2, L("temporary")), (3, "secrets"), (2, L("snippet folders")), (6, "snippets")]
    return settings(9, "About",
        F(ui.logo(44), F(Tx("ClipCraft", 20, "text/primary", "Semi Bold"), Tx(L("Version {} · {} ({})", "0.4.3", "macOS", L("64-bit ARM")), 12, "text/secondary"),
          note_text(LP("Everything you copy, ready to paste again"), "text/secondary", 12), d="v", gap=4, w="fill"), d="h", gap=14, w="fill"),
        group(L("UPDATES").capitalize(), *upd(state)),
        group("Your library right now", F(*[F(Tx(str(n), 16, "text/primary", "Semi Bold"), Tx(l, 11, "text/tertiary", lines=1), d="v", gap=2, pad=10, w=150, r=6, fill="bg/window", stroke="border/subtle") for n, l in stats], d="h", gap=8, w="fill", wrap=True),
              note_text(L("History is {}% full ({} of {} items; pinned ones don't count).", 32, 16, 50), "text/secondary"),
              note_text(L("{} copies kept since {}.", 42, L("date|{} {} {}", 3, L("month|Nov").split("|")[-1], 2026).split("|")[-1]), "text/secondary"),
              note_text(L("Most used: “{}” ({} times).", "Order #48213…", 4), "text/secondary")),
        group("Is everything working?", status(True, L("Watching the clipboard: new copies are saved.")), status(True, L("Allowed to paste into other apps.")), status(True, L("The menu-bar / tray icon is showing.")),
              status(True, L("{} global shortcuts are active.", 2)), status(True, L("Secrets are kept in {}.", vault())),
              status(True, L("History is saved in {} — {} on disk.", L("a database (it can't be corrupted by a sudden shutdown)"), "148 KB")), status(True, L("ClipCraft doesn't start by itself when you log in."))),
        group("Your privacy", *[note_text("• " + s, "text/secondary", 12) for s in (LP("Everything stays on this computer: no account and no sync"),
              LP("Passwords, card numbers and keys it spots"), L("Secret values live only in your system's vault. ClipCraft's files hold just their names."), L("What you copy in the apps on your Exclude list is never saved."))]),
        group("Beyond a classic clipboard manager", *[note_text("• " + L(s), "text/secondary", 12) for s in ("A quick pop-up at the pointer, with a preview panel and three ways to search", "Secrets kept in your system's vault, shown only by name",
              "Snippets that hold text or pictures, with a shortcut per folder and per snippet", "Shortcuts for everything: hold ⌘ / Ctrl to see them", "Themes, accent colors, density and interface size", "The same app on macOS, Windows and Linux, in English and Portuguese")]),
        group("Handy", F(btn(L("Open the data folder"), icon="folder"), btn(L("Copy support details"), icon="copy"), btn(L("Show the welcome again")), d="h", gap=8, wrap=True, w="fill"),
              note_text(L("Version, system and settings summary — never what you copied"))),
        group("Credits", note_text("Inspired by the open-source clipboard managers Clipy and Maccy. Built with Rust and egui. The look is the “Slate” design.", "text/secondary", 12)),
        update=True)


def settings_page():
    ui.new_page("04 Settings")
    for i, (name, fn, est) in enumerate([("general", general, 900), ("appearance", appearance, 1000), ("popup", popup_s, 900), ("menu-bar", menubar, 950), ("types", types, 800), ("exclude-apps", exclude, 850),
                                         ("shortcuts", shortcuts, 1250), ("privacy", privacy, 1100), ("advanced", advanced, 720), ("about", about, 1400)], 1):
        CUR[0] = f"04-{i:02d}-{name}"
        ui.screen(CUR[0], fn(), est=(980, est + 60))
    cards = []
    for st, cap in (("available", "A newer version is out"), ("none", "Up to date"), ("checking", "Checking"), ("failed", "The check failed"), ("noinfo", "Nothing published yet (404)"), ("off", "Automatic checks switched off")):
        cards.append(F(Tx(cap, 11, "text/tertiary", "Semi Bold"), group(L("Updates"), *upd(st)), d="v", gap=6, w=400))
    cards.append(F(Tx("Paste permission missing (macOS)", 11, "text/tertiary", "Semi Bold"), group("Is everything working?",
                 status(False, L("Not allowed to paste yet: switch on “{}” under Privacy & Security → Accessibility.", "ClipCraft")),
                 F(sp(24, 1), btn(L("Ask for permission"), "primary"), btn(L("Open Accessibility settings"), icon="external"), d="h", gap=8, w="fill", wrap=True),
                 note_text(L("If it's already on, remove ClipCraft from the list with −, then press Ask for permission again.")),
                 status(False, L("Saving is paused: new copies are not saved."), btn(L("Resume"))), status(False, L("The menu-bar / tray icon is switched off."))), d="v", gap=6, w=400))
    ui.board("04-11-about-update-states", F(*cards, d="h", gap=20, w=1240, wrap=True), est=(1400, 900), fill="bg/sidebar", cross="min")
    CUR[0] = "04-12-general-pt"
    ui.screen("04-12-general-pt", pt(general), est=(980, 960))
    sect = F(F(Tx(L("Settings"), 12, "text/tertiary"), select(L("General"), w=200, note="Settings section, pop-up button, General"), sp(), d="h", gap=10, w="fill", cross="center"),
             group(L("Open ClipCraft").rstrip(":"), srow(L("Open ClipCraft"), recorder("⌘⇧V")), srow(L("Shortcut opens"), radio(L("The quick pop-up"), True), radio(L("The full ClipCraft window")), d="v")),
             group(L("Behavior"), check(L("Start ClipCraft when I log in"), False), check(L("Paste automatically after choosing an item"), True), check(L("Hide the window after choosing"), True)),
             name="Settings content", d="v", gap=12, pad=[14, 20, 0, 20], w="fill", h="fill", clip=True)
    ui.board("04-13-settings-narrow", window(ui.app("settings", sect, rail=True, w=760, h=480), w=760), est=(840, 640))
