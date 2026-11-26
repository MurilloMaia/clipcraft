"""Quick pop-up, welcome, dialogs and toasts."""
import lib
from build import *
from pages_a import pt, at, strip, recorder, lab, secrets, snippets, full
import pages_b

POP_W = 380
POP_KEYS = [("⏎", "Paste"), ("⌘⏎", "Copy only"), ("⌘1–9", "Paste item 1–9"), ("⇥", "History / Snippets"), ("⌃Space", "Preview panel"), ("esc", "Close")]


def pop_h(n):
    """The pop-up is sized to whole rows: 12 + header 32 + 8 + list + 8 + footer 37 + 8."""
    return 12 + 32 + 8 + (n * ui.ROW_H + (n - 1) * 2 + 4) + 8 + 37 + 8


def pop_rows(sel=1, icons=True, hints=False, n=8):
    return hist_rows(sel, hints=hints, n=n, apps=icons, heads=False)


def pop_head(tab=0, preview=True, hints=False, q="", foc=True):
    k = None
    if hints:
        k = ui.hint("⌃Space", maxw=32)   # too wide for the 32 pt button: no badge, the strip names it
        if k:
            k = at(k, round((32 - ui.hint_w(k["c"][0]["text"])) / 2), -8)
    pv = icon_btn("panel", note=L("Preview (⌃Space)") + (", toggle button, on" if preview else ", toggle button, off"), on=preview)
    if k:
        pv["c"].append(k)
    return F(field(q, L("Search history") if tab == 0 else L("Search snippets"), icon="search", foc=foc, note=(L("Search history") if tab == 0 else L("Search snippets")) + ", search field"),
             seg([L("History"), "Snippets"], tab, icons=["history", "snippets"], note=f"{['History', 'Snippets'][tab]}, tab, selected (Tab switches)"),
             pv, icon_btn("window", note=L("Open the full ClipCraft window")), name="Pop-up header", d="h", gap=8, w="fill", cross="center")


def pop_footer():
    """One 32 pt bar of text buttons; the destructive one is last, at the far right."""
    it = lambda t: F(Tx(t, 12, "text/secondary"), name="Text button", d="h", pad=[0, 8, 0, 8], h=32, r="control", cross="center", note=t + ", button")
    return F(hline(), F(it(L("Open ClipCraft")), it(L("Settings…")), sp(), it(L("Clear history…")), name="Footer bar", d="h", w="fill", cross="center"), name="Footer", d="v", gap=4, w="fill")


def popup(tab=0, preview=True, sel=3, minimal=False, hints=False, state=None, desc=False, q="", kind="secret", n=8, foc=True):
    if tab == 1:
        sn = [("snippet", L("Replies") + " › " + L("Thanks")), ("snippet", L("Replies") + " › " + L("Signature")), ("image", L("Replies") + " › " + L("Picture {} × {}", 320, 200)), ("code", L("Replies") + " › " + L("Sample config")),
              ("snippet", L("Stamps") + " › " + L("Today's date")), ("snippet", L("Stamps") + " › " + L("Date and time"))]
        rows = [row(i, k, t, sel=i == 4, lang="json" if k == "code" else None, extra=Ic("info", "text/secondary" if i == 4 else "text/tertiary", note=L("Snippet description")) if k == "code" else None,
                    note=f"{t}, snippet, row {i}") for i, (k, t) in enumerate(sn, 1)]
        n = 6
    else:
        rows = pop_rows(sel, icons=not minimal, hints=hints, n=n)
    if state == "empty":
        rows = [empty("history", L("Nothing copied yet"), L("Copy anything in any app and it shows up here."), tw=260)]
    if state == "nomatch":
        rows = [empty("search", L("No matches"), None, btn(L("Clear search")), tw=260)]
    if state == "nosnip":
        rows = [empty("snippets", L("No snippets in this folder"), L("Make them on the Snippets screen of the full window."), tw=260)]
    typed = F(Tx(L("Filter"), 12, "text/tertiary"), F(Tx("meet", 12, "text/primary", "Medium"), Ic("x", "text/secondary", size=12), name="Filter chip", d="h", gap=4, pad=[0, 4, 0, 8], h=20, r="badge", fill="bg/hover", cross="center",
              note="Typed so far: meet. Clear, button"), name="Typed filter", d="h", gap=8, pad=[0, 0, 0, 4], h=32, w="fill", cross="center") if minimal else None
    if minimal:
        rows = [r for r in rows if "Meeting" in r.get("note", "") or "Anotações" in r.get("note", "")] or rows[:1]
        n = 2
    h = pop_h(n) - (41 if minimal else 0)
    lst = F(typed if minimal else pop_head(tab, preview, hints, q, foc),
            F(*rows, name="Pop-up list", d="v", gap=2, pad=2, w="fill", h="fill", clip=True), None if minimal else pop_footer(),
            name="List column", d="v", gap=8, pad=[12, 12, 8, 12], w=POP_W, h="fill")
    side = None
    if desc:
        side = F(F(tile("code"), Tx(L("Sample config"), 15, "text/primary", "Semi Bold", w="fill", lines=1), badge(L("Replies")), name="Header", d="h", gap=8, w="fill", cross="center"),
                 actions(pin=False, more=False),
                 F(Tx(L("Description"), 12, "text/secondary"),
                   Tx("Starting settings file for a new project. Change the name and the tags before using it.", 13, "text/primary", w="fill"), name="Description", d="v", gap=4, w="fill"),
                 content_box(*[Tx(l, 12, c, mono=True) for l, c in (("{", "text/primary"), ('  "name": "clipcraft",', "code/string"), ('  "version": 1,', "code/number"), ('  "enabled": true', "code/keyword"), ("}", "text/primary"))]),
                 name="Description panel", d="v", gap=12, pad=16, w=ui.PANEL_W, h="fill", fill="bg/surface", stroke="border/subtle", sides="l")
    elif preview and not minimal and not state:
        side = detail(kind, name="Preview panel")
    ov = []
    w = POP_W + (ui.PANEL_W if side else 0)
    if hints:
        st = strip(POP_KEYS, cols=2, h=124, legend=L("⌘ + number pastes that row"), more=L("All shortcuts…"), kw=64 if lib.OS == "mac" else 88)
        st["w"], st["p"]["sizingH"] = w, "fixed"
        ov.append(at(st, 0, h - 124))
    return F(F(lst, side, name="Body", d="h", w="fill", h="fill"), *ov, name="Quick pop-up", d="v", w=w, h=h, r="dialog", fill="bg/window", stroke="border/subtle", shadow="window", clip=True,
             note="ClipCraft quick pop-up, window")


def popup_page():
    ui.new_page("05 Pop-up")
    ui.board("05-01-popup-preview", popup(), est=(900, 600))
    ui.board("05-02-popup-compact", popup(preview=False, sel=4, foc=False), ui.side_note("The search field has the focus when the pop-up opens (05-01). Here ↓ has moved to the list, so the field shows its resting border: the ring means focus and nothing else.", w=POP_W),
             est=(560, 700))
    ui.board("05-03-popup-snippets-description", popup(tab=1, desc=True), est=(900, 600))
    ui.board("05-04-popup-minimal", popup(minimal=True, sel=4), ui.side_note("Search field and footer switched off (Settings → Pop-up → Show): just start typing. The typed text is a filter chip and the list is filtered.", w=POP_W),
             est=(560, 500))
    ui.board("05-05-popup-empty-nomatch", popup(preview=False, state="empty", n=5), popup(preview=False, state="nomatch", q="invoice 2031", n=5), popup(tab=1, preview=False, state="nosnip", n=5), d="h", est=(1500, 500))
    ui.board("05-06-popup-shortcuts", popup(hints=True, kind="text", sel=4), est=(900, 600))
    ui.board("05-07-popup-pt", pt(popup), est=(900, 600))


# ---------------------------------------------------------------- welcome
def over(app, dlg, y, w=900, x=None, h=600):
    """A dialog over the app: scrim, then the dialog centred across."""
    dw = dlg.get("w", 400)
    dlg["p"]["absolute"] = True
    dlg["x"], dlg["y"] = (x if x is not None else (w - dw) / 2), y
    app["c"] += [ui.scrim(w, h), dlg]
    return app


def welcome(page=1, clipy=False, blocked=True):
    """First run: three pages in a 480 x 400 sheet. Skip stays on every page."""
    pages = 3 if lib.OS == "mac" else 2
    if page == 1:
        title = L("Welcome to ClipCraft")
        body = [note_text(L("Your clipboard history, snippets and secrets — on Mac, Windows and Linux."), "text/secondary", 13),
                F(Tx(L("Language"), 12, "text/secondary"), seg([L("Match system"), "English", "Português (Brasil)"], 0), name="Language", d="v", gap=4, w="fill"),
                F(Tx(L("Copy as you always do"), 13, "text/primary", "Medium"),
                  F(Tx(L("Then press"), 13, "text/secondary"), keys("⌘⇧V"), Tx(L("in any app to get it back."), 13, "text/secondary"), name="Shortcut", d="h", gap=8, cross="center", wrap=True, w="fill"),
                  F(Tx(L("Change"), 13, "accent/text", "Medium", deco="underline", note=L("Change") + ", link"), d="h", name="Link"), name="Step", d="v", gap=4, w="fill")]
    elif page == 2:
        title = L("Let ClipCraft paste for you")
        body = [note_text(LP("macOS asks for this once."), "text/secondary", 13),
                status("warn", L("Not allowed to paste yet: switch on “ClipCraft” under Privacy & Security → Accessibility."), size=13) if blocked else status("ok", L("Allowed to paste into other apps"), size=13, tc="text/primary"),
                F(btn(L("Ask for permission")), btn(L("Open Accessibility settings"), icon="external"), name="Buttons", d="h", gap=8, wrap=True, w="fill") if blocked else None,
                note_text(L("After switching it on, quit ClipCraft and open it again.") + " " + L("If it's already on, remove ClipCraft from the list with −, then press Ask for permission again.")) if blocked else None]
    else:
        title = L("Private by default")
        body = [note_text(L("Passwords and card numbers you copy are spotted, hidden, and removed after {} s.", 60).replace("60 s", ago(60, "s")) + " " + LP("ClipCraft checks for updates once a day, sending"), "text/secondary", 13), hline()]
        head = lambda open_: F(Ic("chev-d" if open_ else "chev-r", "text/secondary"), Tx(L("Bring my Clipy settings over"), 13, "text/primary", "Medium", w="fill"), None if open_ else Tx(L("Coming from Clipy?"), 12, "text/tertiary"),
                               name="Disclosure", d="h", gap=8, w="fill", h=32, cross="center", note=L("Bring my Clipy settings over") + (", expanded" if open_ else ", collapsed") + ", button")
        if clipy in ("notfound", "nomatch"):
            msg = L("Clipy's settings weren't found on this computer.") if clipy == "notfound" else L("Clipy's settings file was found, but none of its settings matched ours.")
            body += [head(True), status("info", msg), F(btn(L("Import snippets file…"), icon="import"), d="h", name="Buttons"),
                     note_text(L("Snippets: in Clipy, open Edit Snippets and use Export, then pick that file here.") + " " + L("Clipy's history can't be brought over: it keeps it in its own database."))]
        elif clipy:
            found = ["Items to remember: 30", "Move used items to the top", "Paste automatically", "Show pictures in the menu", "Clear history menu item", "Ask before clearing", "Color swatches", "Replace the previous entry", "Show the menu-bar icon"]
            body += [head(True),
                     F(*[F(Ic("check", "state/success", size=12), Tx(L(s.split(":")[0]) + (":" + s.split(":")[1] if ":" in s else ""), 12, "text/secondary", w="fill", lines=1), name="Found", d="h", gap=4, w=216, cross="center") for s in found],
                       name="Found settings", d="h", gap=4, wrap=True, w="fill"),
                     F(btn(L("Use these {} settings from Clipy", 9)), btn(L("Import snippets file…"), icon="import"), name="Buttons", d="h", gap=8, wrap=True, w="fill"),
                     note_text(L("Clipy's history can't be brought over: it keeps it in its own database."))]
        else:
            body.append(head(False))
    last = page == pages or (page == 3)
    dots = F(*[F(name="Page dot", w=16 if i == min(page, pages) else 6, h=6, r="full", fill="accent/fill" if i == min(page, pages) else "border/control") for i in range(1, pages + 1)], name="Pages", d="h", gap=4, cross="center",
             note=f"Page {min(page, pages)} of {pages}")
    nxt = btn(L("Start using ClipCraft") if last else L("Next"), "primary")
    back = btn(L("Back")) if page > 1 else None
    footer = F(btn(L("Skip"), "ghost", raw=True), sp(), dots, sp(), *([back, nxt] if back else [nxt]), name="Buttons", d="h", gap=8, w="fill", cross="center")
    return dialog(title, *body, w=480, h=400, footer=footer)


def welcome_page():
    ui.new_page("06 Welcome")
    ui.screen("06-01-welcome", over(history(4, "text"), welcome(1), 100))
    ui.screen("06-02-welcome-clipy", over(history(4, "text"), welcome(3, clipy=True), 100))
    lib.LANG = "pt"
    sheets = [welcome(1), welcome(2), welcome(3)]
    lib.LANG = "en"
    ui.board("06-03-welcome-pt", *sheets, d="h", est=(1700, 560))
    where = L("Find it in the menu bar, or press {} in any app.", K("⌘⇧V"))
    ui.screen("06-04-still-running", over(history(4, "text"), dialog(L("ClipCraft is still running"), note_text(where, "text/primary", 13),
              note_text(L("It keeps saving what you copy. To change this, see Settings → General → Window.")), confirm=btn(L("Got it"), "primary"), w=400), 200))
    ui.screen("06-05-welcome-clipy-not-found", over(history(4, "text"), welcome(3, clipy="notfound"), 100))
    ui.screen("06-06-welcome-clipy-no-match", over(history(4, "text"), welcome(3, clipy="nomatch"), 100))
    ui.screen("06-07-welcome-paste-permission", over(history(4, "text"), welcome(2), 100),
              side=ui.side_note("Once the permission is given, page 2 reads:", welcome(2, blocked=False),
                                note_text("Windows and Linux need no permission: there the welcome has two pages (1 Shortcut and language, 2 Privacy and Clipy import).", w=480), w=480), est=(1700, 800))
    ui.screen("06-08-welcome-privacy", over(history(4, "text"), welcome(3), 100))


# ---------------------------------------------------------------- dialogs
def d_clear():
    return dialog(L("Clear history?"), note_text(L("This removes what you copied. Pinned items can stay."), "text/primary", 13),
                  status("danger", L("This can't be undone.") + " " + L("What is on the system clipboard now is cleared too.")),
                  left=btn(L("Clear everything"), "danger"), cancel=btn(L("Cancel")), confirm=btn(L("Keep pinned, clear the rest"), "danger-fill"), w=480)


def d_reset(level=0):
    opts = [L("Only the settings (keep history, snippets and secrets)"), L("Settings and the history"), L("Everything, like a fresh install")]
    extra = [status("danger", L("Also deletes your snippets, saved pictures, and every secret in the system vault. This can't be undone.")),
             F(Tx(L("Type {} to confirm:", "RESET").rstrip(":"), 12, "text/secondary"), field("RESET", w=144, foc=True, mono=True), name="Confirm by typing", d="v", gap=4)] if level == 2 else [status("danger", L("This can't be undone."))]
    return dialog(L("Restore factory settings"), F(*[radio(o, i == level) for i, o in enumerate(opts)], name="Choices", d="v", w="fill"), *extra,
                  left=btn(L("Save a backup first…"), icon="export"), cancel=btn(L("Cancel")), confirm=btn(L("Restore"), "danger-fill"), w=480)


def d_secret():
    return dialog(L("Save to Secrets"), note_text(L("Kept in {} under a name you choose. It stays until you delete it.", vault())),
                  lab(L("Name"), field(L(MEETING)[:23], foc=True), L("e.g. Bank card, Wi-Fi at home, GitHub token")),
                  lab("Secret", F(field("•" * 40), btn(L("Show"), icon="eye"), d="h", gap=8, w="fill", name="Value")),
                  cancel=btn(L("Cancel")), confirm=btn(L("Save"), "primary"), w=480)


def d_change(confirm=False):
    if confirm:
        return dialog(L("Replace the value saved in {}?", vault()), note_text(L("The old value can't be brought back. The name, the pin and the history entry stay as they are."), "text/primary", 13),
                      status("danger", L("This can't be undone.")), cancel=btn(L("Cancel")), confirm=btn(L("Replace value"), "danger-fill"), w=400)
    return dialog(L("Change the value of “{}”", L("Wi-Fi at home")), note_text(L("The new value replaces the old one in {}. The name and everything else stay.", vault())),
                  lab(L("New value"), F(field("•••••••••", foc=True), btn(L("Show"), icon="eye"), d="h", gap=8, w="fill", name="Value")),
                  cancel=btn(L("Cancel")), confirm=btn(L("Save new value"), "primary"), w=480)


def d_picker(loading=False):
    def r(n, c, on=False):
        return F(Inst("Checkbox/On" if on else "Checkbox/Off"), F(w=20, h=20, r="badge", fill=c, name="App icon"), Tx(n, 13, w="fill"), name="App row", d="h", gap=8, pad=[0, 8, 0, 8], h=36, w="fill", r="control", cross="center",
                 note=f"{n}, checkbox, {'on' if on else 'off'}")
    if loading:
        lst = F(overline(L("APPLICATIONS")), *ui.skeleton(6, h=36), name="Applications (loading)", d="v", gap=2, pad=2, w="fill", h=272, clip=True, note=L("Applications") + ", list, loading")
    else:
        lst = F(overline(L("RECENTLY USED")), r("Safari", "#2B8CF7"), r("Terminal", "#2B2F36", True), overline(L("APPLICATIONS")), r("1Password", "#1A6FDB", True), r("Activity Monitor", "#3A3F47"),
                r("AirPort Utility", "#4AA3F0"), name="Applications", d="v", gap=2, pad=2, w="fill", h=272, clip=True, note=L("Applications") + ", list, 158 items")
    return dialog(L("Choose apps to exclude"), note_text(L("Nothing copied while these apps are in front is saved.")), field(ph=L("Search applications"), icon="search", foc=not loading),
                  lst, left=btn(L("Browse…"), note=L("Pick an app from any folder")), cancel=btn(L("Cancel")), confirm=btn(L("Add {}", 2), "primary", disabled=loading), w=480)


def d_hand():
    """"Type the shortcut": modifiers in one row of four in the system's order, [Cancel] [Use this shortcut], anchored below its row."""
    mods = [("⌃ Control", False), ("⌥ Option", True), ("⇧ Shift", False), ("⌘ Command", True)] if lib.OS == "mac" else [("Ctrl", True), ("Alt", True), ("Shift", False), ("Win", False)]
    return F(Tx(L("Type the shortcut"), 15, "text/primary", "Semi Bold"), note_text("For combinations another app already uses: its key press never reaches ClipCraft."),
             F(*[check(m, on, w=None) for m, on in mods], name="Modifiers", d="h", gap=12, w="fill"),
             F(Tx(L("Key"), 12, "text/secondary"), select("R", w=88, note="Key, pop-up button, R"), sp(), keys("⌥⌘R"), name="Key", d="h", gap=8, w="fill", cross="center"),
             F(sp(), *ui.order(btn(L("Cancel")), btn(L("Use this shortcut"), "primary")), name="Buttons", d="h", gap=8, w="fill"),
             name="Type the shortcut pop-over", d="v", gap=12, pad=16, w=432, r="dialog", fill="bg/raised", stroke="border/subtle", shadow="pop", note=L("Type the shortcut") + ", pop-over")


def over_settings(fn, dlg, y, x=None):
    pages_b.FORCE_H[0] = 600
    try:
        return over(fn(), dlg, y, x=x)
    finally:
        pages_b.FORCE_H[0] = None


def dialogs_page():
    ui.new_page("07 Dialogs")
    ui.screen("07-01-clear-history", over(history(4, "text"), d_clear(), 200))
    ui.screen("07-02-restore-factory", over_settings(pages_b.advanced, d_reset(0), 150))
    ui.screen("07-03-restore-everything-confirm", over_settings(pages_b.advanced, d_reset(2), 110))
    ui.screen("07-04-save-to-secrets", over(history(4, "text"), d_secret(), 140))
    ui.screen("07-05-change-secret-value", over(secrets(), d_change(), 180))
    ui.screen("07-06-replace-value-confirm", over(secrets(), d_change(True), 210))
    low = dialog(L("Lower the history limit?"), note_text(L("This removes the {} oldest items. Lower the limit?", 8), "text/primary", 13), status("info", L("Pinned items, snippets and secrets are never removed.")),
                 cancel=btn(L("Cancel")), confirm=btn(L("Lower the limit"), "danger-fill"), w=400)
    ui.screen("07-07-lower-history-limit", over_settings(pages_b.general, low, 200))
    old = dialog(L("Remove old items?"), note_text(L("This removes {} items older than {}. Continue?", 5, L("{} days", 7)), "text/primary", 13), status("info", L("Pinned items, snippets and secrets are never removed.")),
                 cancel=btn(L("Cancel")), confirm=btn(L("Remove them"), "danger-fill"), w=400)
    ui.screen("07-08-remove-old-items", over_settings(pages_b.general, old, 200))
    ui.screen("07-09-app-picker", over_settings(pages_b.exclude, d_picker(), 40))
    pages_b.FORCE_H[0] = 600
    sc = pages_b.shortcuts()
    pages_b.FORCE_H[0] = None
    sc["c"].append(at(d_hand(), 400, 172))
    ui.screen("07-10-shortcut-by-hand", sc)
    ui.screen("07-11-dialogs-pt", over(pt(history, 4, "text"), pt(d_clear), 200))
    ui.screen("07-12-app-picker-loading", over_settings(pages_b.exclude, d_picker(loading=True), 40))
    lib.OS = "win"
    win = F(Tx("Windows and KDE: [Confirm] [Cancel], control radius 4", 12, "text/secondary", "Medium"), d_clear(), d_change(True), name="Windows / KDE", d="v", gap=16)
    lib.OS = "mac"
    mac = F(Tx("macOS and GNOME: [Cancel] [Confirm], control radius 6", 12, "text/secondary", "Medium"), d_clear(), d_change(True), name="macOS / GNOME", d="v", gap=16)
    ui.board("07-13-button-order-per-system", mac, win, d="h", gap=32, est=(1300, 600), cross="min", fill="bg/sidebar")


# ---------------------------------------------------------------- toasts
def toasts_page():
    ui.new_page("08 Toasts")
    col = lambda title, sub, *ts: F(Tx(title, 15, "text/primary", "Semi Bold"), note_text(sub, w=260), *ts, name=title, d="v", gap=8, w={"Error": 360}.get(title, 290))
    sheet = F(
        col("Success", "A tick in the success colour. 1.6 s, plus 50 ms per character over 12, at most 4 s.", toast("success", L("Copied")), toast("success", L("Pasted")), toast("success", L("Saved “{}” to Secrets", "Bank card")), toast("success", L("Formatted")),
            toast("success", L("Added to “{}”", "Replies")), toast("success", L("Backup saved"))),
        col("Info", "A neutral note. Same duration rule.", toast("info", L("Shown as {} code", "Python")), toast("info", L("Already tidy")), toast("info", L("Saving copies again")), toast("info", L("Paused: new copies aren't saved")),
            toast("info", L("Support details copied"))),
        col("Error", "Stays 4 s and is read out at once. No full stop.", toast("error", L("Couldn't reach the clipboard")), toast("error", LP("Couldn't format it").rstrip(".")), toast("error", L("Couldn't import that file.").rstrip(".")),
            toast("error", L("Couldn't save the secret in the system vault.").rstrip(".")), toast("error", L("That picture is missing"))),
        col("Undo", "A text button. Stays 6 s, or until the next delete. A new toast replaces the one showing; they never stack.", toast("undo", L("Deleted"), L("Undo"), "⌘Z"), toast("success", L("Restored")), toast("error", L("Couldn't bring it back")),
            Tx("Status-bar line (not a toast)", 12, "text/primary", "Medium"), *[F(Tx(s, 11, "text/secondary"), name="Status-bar line", d="h", pad=[0, 12, 0, 12], h=32, r="control", fill="bg/sidebar", cross="center")
            for s in (L("Last copy: from {} — saved", "Safari"), L("Last copy: from {} — not saved ({})", "1Password", L("excluded app")), L("Last copy: from {} — not saved ({})", L("another app"), L("marked confidential")))]),
        name="Toasts", d="h", gap=24, pad=24, r="dialog", fill="bg/window")
    ui.board("08-01-toasts", sheet, F(Tx("Dark", 12, "text/secondary", "Medium"), F(toast("success", L("Copied")), toast("info", L("Already tidy")), toast("error", L("Couldn't reach the clipboard")), toast("undo", L("Deleted"), L("Undo"), "⌘Z"), d="h", gap=12, pad=24, r="dialog",
             fill="bg/window", mode="Dark", name="Toasts (Dark)"), d="v", gap=8, name="Dark"), est=(1500, 700), cross="min")
    a = history(4, "text")
    a["c"].append(toast("undo", L("Deleted"), L("Undo"), "⌘Z", at=(304, 516)))
    ui.screen("08-02-toast-undo-in-context", a)
