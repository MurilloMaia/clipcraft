"""Quick pop-up, welcome, dialogs and toasts."""
import lib
from build import *
from pages_a import pt, banner, empty, strip, recorder, lab, secrets, snippets, vault
import pages_b

APPS = {"Notes": "#E8B923", "Terminal": "#2B2F36", "Safari": "#2B8CF7", "Preview": "#5AA7E0", "Figma": "#A259FF", "Mail": "#3C9BF0", None: None}
POP = [("secret", "GitHub token", None, dict(pinned=True, masked=True)), ("text", "Order #48213 — tracking 1Z999AA10123456784", "Mail", dict(pinned=True)),
       ("secret", "Bank card", None, dict(masked=True)), ("text", "Meeting notes: move the launch review to Thursday 3pm", "Notes", {}), ("code", "import json…", "Terminal", dict(lang="py")),
       ("link", "https://example.com/docs/getting-started", "Safari", {}), ("image", "Picture 320 × 200", "Preview", {}), ("color", "#4078FF", "Figma", {})]
POP_KEYS = ["⏎ paste  ·  ⌘⏎ or ⌘-click copy only", "⌘1–9 pick  ·  ⇥ History / Snippets  ·  esc close", "⌘P pin  ·  ⌘⌫ delete  ·  ⌘I show  ·  ⌃Space preview", "⌥⌘⌫ clear history  ·  ⌘, settings"]
POP_KEYS_PC = ["Enter paste  ·  Ctrl+Enter or Ctrl-click copy only", "Ctrl+1–9 pick  ·  Tab History / Snippets  ·  Esc close", "Ctrl+P pin  ·  Ctrl+Backspace delete  ·  Ctrl+I show  ·  Ctrl+Space preview",
               "Alt+Ctrl+Backspace clear history  ·  Ctrl+, settings"]


def appicon(name):
    return F(name="App icon/" + str(name), w=18, h=18, r=5, fill=APPS[name], stroke="border/subtle") if APPS.get(name) else F(name="no app", w=18, h=18)


def pop_rows(sel=1, icons=True, hints=False, n=8, q=None):
    out = []
    for i, (k, t, app, kw) in enumerate(POP[:n], 1):
        title = L("Picture {} × {}", 320, 200) if k == "image" else t
        out.append(row(None, k, title, sel=i == sel, h=36, app=appicon(app) if icons else None,
                       extra=ui.hint(f"⌘{i}") if hints else Tx(K(f"⌘{i}"), 11, "text/tertiary"), note=f"{title[:30]}, row {i}", **kw))
    return out


def pop_head(tab=0, preview=True, hints=False):
    tg = lambda ic, on, note, key=None: F(Ic(ic, "accent/text" if on else "text/secondary"), ui.hint(key, at=(-34, 22)) if key and hints else None, d="h", w=32, h=32, r=6, fill="bg/selected" if on else "bg/surface",
                                          stroke="accent/text" if on else "border/control", main="center", cross="center", note=note)
    return F(seg([L("History"), "Snippets"], tab, note=f"{['History', 'Snippets'][tab]}, tab, selected"), sp(),
             tg("panel", preview, L("Preview (⌃Space)") + (", toggle button, on" if preview else ", toggle button, off"), "⌃Space"),
             tg("window", False, L("Open the full ClipCraft window") + ", button"), d="h", gap=8, w="fill", cross="center")


def pop_footer(hints=False):
    it = lambda t, k=None: F(Tx(t, 13, "text/primary", w="fill"), Tx(K(k), 11, "text/tertiary") if k else None, d="h", pad=[0, 10, 0, 10], h=32, w="fill", r=6, cross="center", note=t + ", button")
    return F(hline(), it(L("Clear history…"), "⌥⌘⌫"), it(L("Open ClipCraft")), it(L("Settings…"), "⌘,"), name="Footer", d="v", gap=2, w="fill")


def pop_preview(kind="secret"):
    if kind == "secret":
        body = [F(tile("secret"), Tx("GitHub token", 14, "text/primary", "Semi Bold", w="fill", lines=1), badge("Secret", "secret"), d="h", gap=8, w="fill", cross="center"),
                F(btn(L("Show"), icon="eye"), btn(L("Unpin"), icon="pin"), sp(), icon_btn("trash", "danger", note=L("Delete")), d="h", gap=8, w="fill"),
                content_box(Tx("••••••••••••", 13, mono=True)), kv([(L("First copy"), L("Today {}", "10:18")), (L("Last copy"), L("Today {}", "10:08")), (L("Copies"), "1")])]
    else:
        body = [F(tile("text"), Tx(L("Text"), 14, "text/primary", "Semi Bold", w="fill", lines=1), d="h", gap=8, w="fill", cross="center"),
                F(btn(L("Pin"), icon="pin"), btn(L("Save to Secrets…").replace("…", ""), icon="lock"), sp(), icon_btn("trash", "danger", note=L("Delete")), d="h", gap=8, w="fill"),
                content_box(Tx("Meeting notes: move the launch review to Thursday 3pm and invite the design team.", 12, mono=True, w="fill", lh=18)),
                kv([(L("Application"), "Notes"), (L("First copy"), L("Today {}", "10:18")), (L("Last copy"), L("Today {}", "10:18")), (L("Copies"), "1"),
                    (L("Size"), f"{L('{} characters', 81)} · {L('{} words', 14)}")])]
    return F(*body, name="Preview panel", d="v", gap=12, pad=14, w=300, h="fill", fill="bg/surface", stroke="border/subtle", sides="l", clip=True)


def popup(tab=0, preview=True, sel=1, minimal=False, hints=False, state=None, desc=False, q="", kind="secret", h=480):
    if tab == 1:
        sn = [("snippet", "Replies › Thanks"), ("snippet", "Replies › Signature"), ("image", "Replies › " + L("Picture {} × {}", 320, 200)), ("code", "Replies › Sample config"),
              ("snippet", "Stamps › " + L("Today's date")), ("snippet", "Stamps › " + L("Date and time"))]
        rows = [row(None, k, t, sel=i == 4, h=36, lang="json" if k == "code" else None, extra=F(Ic("info", "accent/text" if i == 4 else "text/tertiary", note=L("Snippet description")), Tx(K(f"⌘{i}"), 11, "text/tertiary"), d="h", gap=8, cross="center") if k == "code"
                    else Tx(K(f"⌘{i}"), 11, "text/tertiary")) for i, (k, t) in enumerate(sn, 1)]
    else:
        rows = pop_rows(sel, icons=not minimal, hints=hints, n=8 if not minimal else 9)
    if state == "empty":
        rows = [empty("app", L("Nothing here yet."), L("Copy anything in any app and it shows up here."), tw=260)]
    if state == "nomatch":
        rows = [empty("search", L("No matches."), None, btn(L("Clear search")), tw=260)]
    if state == "nosnip":
        rows = [empty("snippets", L("No snippets here yet"), L("Make them on the Snippets screen of the full window."), tw=260)]
    lst = F(None if minimal else pop_head(tab, preview, hints),
            None if minimal else field(q, L("Type to search") if tab == 0 else L("Search snippets"), icon="search", foc=True),
            Tx("Search field off: just start typing. Typed so far: “meet”", 11, "text/tertiary") if minimal else None,
            F(*rows, d="v", gap=2, w="fill", h="fill", clip=True), None if minimal else pop_footer(hints),
            name="Pop-up list", d="v", gap=8, pad=10, w=380, h="fill")
    side = None
    if desc:
        side = F(F(Tx("Replies › Sample config", 13, "text/primary", "Semi Bold", w="fill", lines=1), badge("JSON", "accent"), d="h", gap=8, w="fill", cross="center"),
                 F(F(Ic("info", "accent/text"), Tx(L("Description"), 12, "accent/text", "Medium"), d="h", gap=6, cross="center"),
                   Tx("Starting settings file for a new project. Change the name and the tags before using it.", 12, "text/primary", w="fill", lh=17), d="v", gap=6, pad=10, w="fill", r=8, fill="bg/selected"),
                 content_box(*[Tx(l, 12, c, mono=True) for l, c in (("{", "text/primary"), ('  "name": "clipcraft",', "code/string"), ('  "version": 1,', "code/number"), ('  "enabled": true', "code/keyword"), ("}", "text/primary"))]),
                 name="Description panel", d="v", gap=12, pad=14, w=300, h="fill", fill="bg/surface", stroke="border/subtle", sides="l")
    elif preview and not minimal:
        side = pop_preview(kind)
    st = None
    if hints:
        ks = POP_KEYS if lib.OS == "mac" else POP_KEYS_PC
        st = F(*[Tx(L(k), 11, "text/secondary", w="fill", lines=1) for k in ks], name="Keys strip", d="v", gap=3, pad=[8, 12, 8, 12], w="fill", fill="bg/raised", stroke="border/subtle", sides="t")
    w = 380 + (300 if side else 0)
    return F(F(lst, side, d="h", w="fill", h="fill"), st, name="Quick pop-up", d="v", w=w, h=h, r=12, fill="bg/window", stroke="border/control", shadow="window", clip=True,
             note="ClipCraft quick pop-up, window")


def popup_page():
    ui.new_page("05 Pop-up")
    ui.board("05-01-popup-preview", popup(), est=(800, 560))
    ui.board("05-02-popup-compact", popup(preview=False, sel=4), est=(500, 560))
    ui.board("05-03-popup-snippets-description", popup(tab=1, desc=True), est=(800, 560))
    ui.board("05-04-popup-minimal", popup(minimal=True, sel=4, h=380), est=(500, 500))
    ui.board("05-05-popup-empty-nomatch", popup(preview=False, state="empty", h=380), popup(preview=False, state="nomatch", q="invoice 2031", h=380), popup(tab=1, preview=False, state="nosnip", h=380), d="h", est=(1400, 500))
    ui.board("05-06-popup-shortcuts", popup(hints=True, kind="text", sel=4, h=560), est=(800, 640))
    ui.board("05-07-popup-pt", pt(popup), est=(800, 560))


# ---------------------------------------------------------------- welcome
def over(app, dlg, y, w=900, x=None, h=600):
    """A dialog over the app: scrim, then the dialog centred across."""
    dw = dlg.get("w", 440)
    dlg["p"]["absolute"] = True
    dlg["x"], dlg["y"] = (x if x is not None else (w - dw) / 2), y
    app["c"] += [ui.scrim(w, h), dlg]
    return app


def step(n, title, *body):
    return F(F(Tx(str(n), 12, "accent/text", "Semi Bold"), d="h", w=24, h=24, r=12, fill="bg/selected", main="center", cross="center"),
             F(Tx(title, 13, "text/primary", "Semi Bold"), *body, d="v", gap=5, w="fill"), d="h", gap=12, w="fill")


def welcome(clipy=False, blocked=True):
    steps = [
        step(1, L("Copy as you always do"), F(Tx(L("Then press"), 12, "text/secondary"), keys("⌘⇧V"), Tx(L("in any app to get it back."), 12, "text/secondary"), Tx(L("Change"), 12, "accent/text", "Medium", deco="underline", note=L("Change") + ", link"),
                                              d="h", gap=6, cross="center", wrap=True, w="fill")),
        step(2, L("Let ClipCraft paste for you"), note_text(LP("macOS asks for this once."), "text/secondary", 12),
             Tx(L("Not allowed to paste yet: switch on “ClipCraft” under Privacy & Security → Accessibility."), 12, "kind/temporary", w="fill", lh=17) if blocked else Tx(L("Allowed to paste into other apps"), 12, "state/success"),
             F(btn(L("Ask for permission"), "primary"), btn(L("Open Accessibility settings"), icon="external"), d="h", gap=8, wrap=True, w="fill") if blocked else None,
             note_text(L("After switching it on, quit ClipCraft and open it again.") + " " + L("If it's already on, remove ClipCraft from the list with −, then press Ask for permission again.")) if blocked else None),
        step(3, L("Private by default"), note_text(L("Passwords and card numbers you copy are spotted, hidden, and removed after {} s.", 60), "text/secondary", 12),
             note_text(LP("ClipCraft checks for updates once a day, sending"), "text/secondary", 12)),
    ]
    if clipy in ("notfound", "nomatch"):
        msg = L("Clipy's settings weren't found on this computer.") if clipy == "notfound" else L("Clipy's settings file was found, but none of its settings matched ours.")
        cl = F(F(Ic("chev-d", "text/secondary"), Tx(L("Bring my Clipy settings over"), 12, "text/primary", "Semi Bold"), d="h", gap=6, cross="center"),
               F(Ic("info", "text/tertiary"), Tx(msg, 12, "text/secondary", w="fill", lh=17), d="h", gap=8, w="fill"),
               note_text(L("Snippets: in Clipy, open Edit Snippets and use Export, then pick that file here.")),
               F(btn(L("Import snippets file…"), icon="import"), d="h"),
               note_text(L("Clipy's history can't be brought over: it keeps it in its own database.")),
               d="v", gap=8, pad=12, w="fill", r=8, fill="bg/window", stroke="border/subtle")
    elif clipy:
        found = ["Items to remember: 30", "Move used items to the top", "Paste automatically", "Show pictures in the menu", "Clear history menu item", "Ask before clearing", "Color swatches", "Replace the previous entry", "Show the menu-bar icon"]
        cl = F(F(Ic("chev-d", "text/secondary"), Tx(L("Bring my Clipy settings over"), 12, "text/primary", "Semi Bold"), d="h", gap=6, cross="center"),
               F(*[F(Ic("check", "state/success"), Tx(L(s.split(":")[0]) + (":" + s.split(":")[1] if ":" in s else ""), 12, "text/secondary"), d="h", gap=6, w=220, cross="center") for s in found], d="h", gap=4, wrap=True, w="fill"),
               F(btn(L("Use these {} settings from Clipy", 9), "primary"), btn(L("Import snippets file…"), icon="import"), d="h", gap=8, wrap=True, w="fill"),
               note_text(L("Snippets: in Clipy, open Edit Snippets and use Export, then pick that file here.") + " " + L("Clipy's history can't be brought over: it keeps it in its own database.")),
               d="v", gap=8, pad=12, w="fill", r=8, fill="bg/window", stroke="border/subtle")
    else:
        cl = F(Ic("chev-r", "text/secondary"), Tx(L("Bring my Clipy settings over"), 12, "text/primary", "Semi Bold"), sp(), Tx(L("Coming from Clipy?"), 11, "text/tertiary"), d="h", gap=6, pad=[0, 10, 0, 10], h=32, w="fill", r=6, stroke="border/subtle", cross="center",
               note=L("Bring my Clipy settings over") + ", collapsed, button")
    return dialog(L("Welcome to ClipCraft"), note_text(L("Your clipboard history, snippets and secrets — on Mac, Windows and Linux."), "text/secondary", 13),
                  F(Tx(L("Language"), 12, "text/secondary"), seg([L("Match system"), "English", "Português (Brasil)"], 0), d="h", gap=10, cross="center"), hline(), *steps, cl,
                  buttons=[btn(L("Skip")), btn(L("Start using ClipCraft"), "primary")], w=540)


def welcome_page():
    ui.new_page("06 Welcome")
    ui.screen("06-01-welcome", over(history(4, "text", h=640), welcome(), 20, h=640), est=(980, 800))
    ui.screen("06-02-welcome-clipy", over(history(4, "text", h=760), welcome(clipy=True, blocked=False), 20, h=760), est=(980, 920))
    ui.screen("06-03-welcome-pt", over(pt(history, 4, "text", h=680), pt(welcome), 20, h=680), est=(980, 840))
    ui.screen("06-05-welcome-clipy-not-found", over(history(4, "text", h=700), welcome(clipy="notfound", blocked=False), 20, h=700), est=(980, 860))
    ui.screen("06-06-welcome-clipy-no-match", over(history(4, "text", h=700), welcome(clipy="nomatch", blocked=False), 20, h=700), est=(980, 860))
    where = L("Find it in the menu bar, or press {} in any app.", K("⌘⇧V"))
    ui.screen("06-04-still-running", over(history(4, "text"), dialog(L("ClipCraft is still running"), note_text(where, "text/primary", 13),
              note_text(L("It keeps saving what you copy. To change this, see Settings → General → Window."), "text/secondary", 12), buttons=[btn(L("Got it"), "primary")], w=420, icon="info"), 200))


# ---------------------------------------------------------------- dialogs
def d_clear():
    return dialog(L("Clear history?"), note_text(L("This removes what you copied. Pinned items can stay."), "text/primary", 13),
                  Tx(L("This can't be undone.") + " " + L("What is on the system clipboard now is cleared too."), 12, "state/danger", w="fill", lh=17),
                  left=btn(L("Cancel")), buttons=[btn(L("Clear everything"), "danger"), btn(L("Keep pinned, clear the rest"), "primary")], w=470, icon="warn", ic="state/danger")


def d_reset(level=0):
    opts = [L("Only the settings (keep history, snippets and secrets)"), L("Settings and the history"), L("Everything, like a fresh install")]
    extra = [Tx("Also deletes your snippets, saved pictures, and every secret in the system vault. This can't be undone.", 12, "state/danger", w="fill", lh=17),
             F(Tx(L("Type {} to confirm:", "RESET"), 12, "text/secondary"), field("RESET", w=140, foc=True, mono=True), d="h", gap=10, cross="center")] if level == 2 else [Tx(L("This can't be undone."), 12, "state/danger")]
    return dialog(L("Restore factory settings"), *[radio(o, i == level) for i, o in enumerate(opts)], *extra,
                  left=btn(L("Cancel")), buttons=[btn(L("Save a backup first…"), icon="export"), btn(L("Restore"), "danger-fill" if level == 2 else "danger")], w=470, icon="trash", ic="state/danger")


def d_secret():
    return dialog(L("Save to Secrets"), note_text(L("Kept in {} under a name you choose. It stays until you delete it.", vault()), "text/secondary", 12),
                  lab(L("Name"), field("Meeting notes: move the", foc=True), L("e.g. Bank card, Wi-Fi at home, GitHub token")),
                  lab("Secret", F(field("•" * 40), btn(L("Show"), icon="eye"), d="h", gap=8, w="fill")),
                  left=None, buttons=[btn(L("Cancel")), btn(L("Save"), "primary")], w=440, icon="lock", ic="kind/secret")


def d_change(confirm=False):
    if confirm:
        return dialog(L("Replace the value saved in {}?", vault()), note_text(L("The old value can't be brought back. The name, the pin and the history entry stay as they are."), "text/primary", 13),
                      buttons=[btn(L("Cancel")), btn(L("Replace value"), "danger-fill")], w=440, icon="warn", ic="state/danger")
    return dialog(L("Change the value of “{}”", "Wi-Fi at home"), note_text(L("The new value replaces the old one in {}. The name and everything else stay.", vault()), "text/secondary", 12),
                  lab(L("New value"), F(field("•••••••••", foc=True), btn(L("Show"), icon="eye"), d="h", gap=8, w="fill")),
                  buttons=[btn(L("Cancel")), btn(L("Save new value"), "primary")], w=440, icon="lock", ic="kind/secret")


def d_picker():
    def r(n, c, on=False):
        return F(Inst("Checkbox/On" if on else "Checkbox/Off"), F(w=22, h=22, r=6, fill=c), Tx(n, 13, w="fill"), d="h", gap=10, pad=[0, 8, 0, 8], h=36, w="fill", r=6, cross="center", fill="bg/selected" if on else None,
                 note=f"{n}, checkbox, {'on' if on else 'off'}")
    return dialog(L("Choose apps to exclude"), note_text(L("Nothing copied while these apps are in front is saved."), "text/secondary", 12), field(ph=L("Search applications"), icon="search", foc=True),
                  F(overline(L("RECENTLY USED")), r("Safari", "#2B8CF7"), r("Terminal", "#2B2F36", True), overline(L("APPLICATIONS"), 158), r("1Password", "#1A6FDB", True), r("Activity Monitor", "#3A3F47"),
                    r("AirPort Utility", "#4AA3F0"), r("Android Studio", "#3DDC84"), d="v", gap=2, w="fill", h=268, clip=True, note=L("Applications") + ", list"),
                  left=btn(L("Browse…"), note=L("Pick an app from any folder")), buttons=[btn(L("Cancel")), btn(L("Add {}", 2), "primary")], w=460, icon="ban")


def d_hand():
    mods = [("⌃ Control", False), ("⌥ Option", True), ("⇧ Shift", False), ("⌘ Command", True)] if lib.OS == "mac" else [("Ctrl", True), ("Alt", True), ("Shift", False), ("Win", False)]
    return F(Tx(L("Build the shortcut by hand"), 13, "text/primary", "Semi Bold"), note_text("For combinations another app already uses: its key press never reaches ClipCraft."),
             F(*[check(m, on, w=None) for m, on in mods], d="h", gap=14, wrap=True, w="fill"),
             F(Tx(L("Key"), 12, "text/secondary"), select("R", w=90, note="Key, pop-up button, R"), sp(), keys("⌥⌘R"), d="h", gap=10, w="fill", cross="center"),
             note_text(L("Pick ⌃, ⌥ or ⌘ and a key.")), F(sp(), btn(L("Use this shortcut"), "primary"), d="h", w="fill"),
             name="By hand pop-over", d="v", gap=10, pad=14, w=330, r=10, fill="bg/raised", stroke="border/subtle", shadow="pop", note=L("Build the shortcut by hand") + ", pop-over")


def over_settings(fn, dlg, y, x=None):
    pages_b.FORCE_H[0] = 600
    try:
        return over(fn(), dlg, y, x=x)
    finally:
        pages_b.FORCE_H[0] = None


def dialogs_page():
    ui.new_page("07 Dialogs")
    ui.screen("07-01-clear-history", over(history(4, "text"), d_clear(), 190))
    ui.screen("07-02-restore-factory", over_settings(pages_b.advanced, d_reset(0), 150))
    ui.screen("07-03-restore-everything-confirm", over_settings(pages_b.advanced, d_reset(2), 120))
    ui.screen("07-04-save-to-secrets", over(history(4, "text"), d_secret(), 140))
    ui.screen("07-05-change-secret-value", over(secrets(), d_change(), 180))
    ui.screen("07-06-replace-value-confirm", over(secrets(), d_change(True), 210))
    low = dialog(L("Lower the history limit?"), note_text(L("This removes the {} oldest items. Lower the limit?", 8), "text/primary", 13), note_text(L("Pinned items, snippets and secrets are never removed.")),
                 buttons=[btn(L("Cancel")), btn(L("Lower the limit"), "danger-fill")], w=420, icon="warn", ic="state/danger")
    ui.screen("07-07-lower-history-limit", over_settings(pages_b.general, low, 200))
    old = dialog(L("Remove old items?"), note_text(L("This removes {} items older than {}. Continue?", 5, L("{} days", 7)), "text/primary", 13), note_text(L("Pinned items, snippets and secrets are never removed.")),
                 buttons=[btn(L("Cancel")), btn(L("Remove them"), "danger-fill")], w=420, icon="warn", ic="state/danger")
    ui.screen("07-08-remove-old-items", over_settings(pages_b.general, old, 200))
    ui.screen("07-09-app-picker", over_settings(pages_b.exclude, d_picker(), 40))
    pages_b.FORCE_H[0] = 600
    sc = pages_b.shortcuts()
    pages_b.FORCE_H[0] = None
    hand = d_hand()
    hand["p"]["absolute"], hand["x"], hand["y"] = True, 540, 148
    sc["c"].append(hand)
    ui.screen("07-10-shortcut-by-hand", sc)
    ui.screen("07-11-dialogs-pt", over(pt(history, 4, "text"), pt(d_clear), 190))


# ---------------------------------------------------------------- toasts
def toasts_page():
    ui.new_page("08 Toasts")
    col = lambda title, sub, *ts: F(Tx(title, 14, "text/primary", "Semi Bold"), note_text(sub, w=250), *ts, d="v", gap=10, w={"Error": 430, "Undo": 440}.get(title, 270))
    sheet = F(
        col("Success", "A tick in the success colour. Leaves after 1.6 s.", toast("success", L("Copied")), toast("success", L("Pasted")), toast("success", L("Saved “{}” to Secrets", "Bank card")), toast("success", L("Formatted")),
            toast("success", L("Added to “{}”", "Replies")), toast("success", L("Backup saved"))),
        col("Info", "A neutral note. Leaves after 1.6 s.", toast("info", L("Shown as {} code", "Python")), toast("info", L("Already tidy")), toast("info", L("Saving copies again")), toast("info", L("Paused: new copies aren't saved")),
            toast("info", L("Support details copied"))),
        col("Error", "Stays 4 s and is read out at once.", toast("error", L("Couldn't reach the clipboard")), toast("error", LP("Couldn't format it")), toast("error", L("Couldn't import that file.")), toast("error", L("Couldn't save the secret in the system vault.")),
            toast("error", L("That picture is missing"))),
        col("Undo", "Has a button. Stays 6 s, or until the next delete.", toast("undo", L("Deleted"), L("Undo"), "⌘Z"), toast("success", L("Restored")), toast("error", L("Couldn't bring it back")),
            Tx("Status-bar line (not a toast)", 12, "text/primary", "Semi Bold"), *[F(Tx(s, 11, "text/secondary"), d="h", pad=[0, 10, 0, 10], h=28, r=6, fill="bg/sidebar", stroke="border/subtle", cross="center")
            for s in (L("Last copy: from {} — saved", "Safari"), L("Last copy: from {} — not saved ({})", "1Password", L("excluded app")), L("Last copy: from {} — not saved ({})", L("another app"), L("marked confidential")))]),
        name="Toasts", d="h", gap=24, pad=24, r=12, fill="bg/window", stroke="border/subtle")
    ui.board("08-01-toasts", sheet, F(Tx("Dark", 12, "text/tertiary"), F(toast("success", L("Copied")), toast("info", L("Already tidy")), toast("error", L("Couldn't reach the clipboard")), toast("undo", L("Deleted"), L("Undo"), "⌘Z"), d="h", gap=12, pad=24, r=12,
             fill="bg/window", stroke="border/subtle", mode="Dark"), d="v", gap=8), est=(1400, 700), cross="min")
    a = history(4, "text")
    t = toast("undo", L("Deleted"), L("Undo"), "⌘Z", at=(430, 512))
    a["c"].append(t)
    ui.screen("08-02-toast-undo-in-context", a)
