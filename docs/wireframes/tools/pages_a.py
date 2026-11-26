"""History (states), Snippets and Secrets."""
import math

import lib
from build import *


def pt(fn, *a, **k):
    lib.LANG = "pt"
    try:
        return fn(*a, **k)
    finally:
        lib.LANG = "en"


def banner(kind, title, lines=(), buttons=()):
    bg, c, ic = {"warn": ("kind/temporary-bg", "kind/temporary", "warn"), "info": ("bg/selected", "accent/text", "info"),
                 "danger": ("state/danger-bg", "state/danger", "warn"), "ok": ("state/success-bg", "state/success", "check")}[kind]
    return F(F(Ic(ic, c), Tx(title, 12, "text/primary", "Medium", w="fill", lh=17), d="h", gap=8, w="fill"),
             *[Tx(l, 11, "text/primary", w="fill", lh=15) for l in lines], F(*buttons, d="h", gap=8, wrap=True, w="fill") if buttons else None,
             name="Banner/" + kind, d="v", gap=6, pad=10, w="fill", r=8, fill=bg, stroke=c, note=title + ", alert")


def empty(icon, title, text=None, *extra, tw=300):
    return F(F(Ic(icon, "accent/text"), d="h", w=48, h=48, r=12, fill="bg/selected", main="center", cross="center"),
             Tx(title, 14, "text/primary", "Semi Bold", w=tw, align="center", lh=20), Tx(text, 12, "text/secondary", w=tw, align="center", lh=17) if text else None, *extra,
             name="Empty state", d="v", gap=10, pad=24, w="fill", h="fill", main="center", cross="center")


def strip(lines, cols=4):
    per = math.ceil(len(lines) / cols)
    columns = [F(*[F(Tx(K(k), 11, "accent/text", "Medium", w=74), Tx(L(lbl), 11, "text/secondary", w="fill", lines=1), d="h", gap=6, w="fill") for k, lbl in lines[i:i + per]],
                 d="v", gap=4, w="fill") for i in range(0, len(lines), per)]
    return F(F(Tx(L("Keyboard shortcuts"), 12, "text/primary", "Semi Bold"), sp(), Tx(L("Full list: Settings → Shortcuts"), 11, "text/tertiary"), d="h", w="fill"),
             F(*columns, d="h", gap=12, w="fill"), name="Shortcut strip", d="v", gap=8, pad=[10, 16, 10, 16], w="fill", fill="bg/raised", stroke="border/subtle", sides="t")


HIST_KEYS = [("⌘F", "Search"), ("↑ ↓", "Move"), ("⏎", "Paste"), ("⌘⏎", "Copy only"), ("⌘1–9", "Paste item 1–9"), ("⌘P", "Pin / unpin"), ("⌘I", "Show / hide hidden text"),
             ("⌘S", "Save to Secrets…"), ("⇧⌘S", "Add to snippets"), ("⌘T", "Make temporary / keep"), ("⌘E", "Code / plain text"), ("⇧⌘F", "Format code"), ("⌘O", "Open in Secrets"),
             ("⌘⌫", "Delete"), ("⌘Z", "Undo delete"), ("esc", "Clear the search, or hide"), ("⌥⌘← →", "Previous / next tab"), ("⌘,", "Settings"), ("⌥⌘P", "Pause or resume saving"),
             ("⌥⌘⌫", "Clear history…"), ("⌘Q", "Quit ClipCraft")]
LANGS = ["Python", "JavaScript", "TypeScript", "JSON", "SQL", "Shell", "Rust", "Go"]


def narrow_history(sel=3, kind="secret"):
    fb = btn(L("All"), icon="menu", chev=True, note=L("All") + ", filter, pop-up button")
    COMPACT[0] = True
    try:
        return ui.app("history", list_col(*hist_rows(sel, n=7), filt_btn=fb), detail(kind, w=300), rail=True, w=760, h=480)
    finally:
        COMPACT[0] = False


def history_page():
    ui.new_page("01 History")
    ui.screen("01-01-history-text", history(4, "text"))
    ui.screen("01-02-history-code", history(5, "code"))
    ui.screen("01-03-history-image", history(7, "image"))
    ui.screen("01-04-history-colour", history(9, "color"))
    ui.screen("01-05-history-temporary", history(8, "temp"))
    ui.screen("01-06-history-secret", history(3, "secret"))

    m1 = menu([(L("Save to Secrets…"), K("⌘S"), "lock"), (L("Make temporary"), K("⌘T"), "timer"), (L("Add to snippets"), K("⇧⌘S"), "sub snippets"),
               (L("Show as code"), K("⌘E"), "sub sel code")], w=250)
    m1["p"]["absolute"], m1["x"], m1["y"] = True, 564, 90
    m2 = menu([(L("Plain text"), None, "check"), (L("Detect automatically"), None, ""), "sep"] + [(l, None, "") for l in LANGS] + [("…", None, "off")], w=190)
    m2["p"]["absolute"], m2["x"], m2["y"] = True, 378, 186
    side = F(Tx("“Add to snippets” opens this submenu:", 12, "text/secondary", w=220, lh=17),
             menu([("head", L("Choose a folder")), ("Replies", None, "folder"), ("Stamps", None, "folder"), "sep", (L("New folder…"), None, "plus")], w=220),
             Tx("For a hidden item the menu shows “Keep it (not temporary)”. For a picture it shows only “Add to snippets”. For code, “Show as code” is replaced by the Language control in the panel.", 12, "text/secondary", w=220, lh=17),
             d="v", gap=12)
    ui.board("01-07-history-more-menu", window(ui.app("history", list_col(*hist_rows(4)), detail("text"), overlay=[m1, m2])), side, d="h", est=(1300, 760), cross="min")

    nomatch = empty("search", L("Nothing matches “{}” in {}", "invoice 2031", L("Pinned")), None,
                    F(btn(L("Clear search")), btn(L("Show all"), "primary"), d="h", gap=8))
    variants = F(Tx("Other wordings of this state", 12, "text/secondary", "Medium"),
                 *[F(Tx(t, 13, "text/primary", "Medium", w="fill", lh=18), Tx(s, 11, "text/tertiary", w="fill", lh=15), d="v", gap=4, pad=12, w=240, r=8, fill="bg/window", stroke="border/subtle")
                   for t, s in ((L("Nothing matches “{}”", "invoice 2031"), "Search with the filter on All: one button, Clear search."),
                                (L("Nothing in {}", L("Images")), "A filter with no items and no search: one button, Show all."),
                                (L("No matches."), "The pop-up and the tray menu use the short form."))], d="v", gap=10)
    ui.board("01-08-history-no-match", window(ui.app("history", list_col(nomatch, q="invoice 2031", foc_search=True),
             F(empty("text", L("Nothing selected"), L("Pick an item to see it here.")), d="v", w=340, h="fill", fill=ui.surface(), stroke="border/subtle", sides="l"), sub=3)),
             variants, d="h", est=(1300, 760), cross="min")

    ui.screen("01-09-history-empty", ui.app("history", F(empty("app", L("Nothing copied yet"), L("Copy anything. Then press this shortcut in any app to get it back:"), keys("⌘⇧V")), d="v", w="fill", h="fill"), empty=True))

    pb = banner("info", L("Paused: new copies aren't saved"), (), [btn(L("Resume"), "primary")])
    ui.screen("01-10-history-paused", ui.app("history", list_col(*hist_rows(4, n=7), banner=pb), detail("text"), paused=True,
              msg=L("Last copy: from {} — not saved ({})", "Safari", L("Paused").lower())))

    blk = banner("warn", L("Pasting is blocked by macOS. Your item was copied — press ⌘V to paste it yourself."),
                 [L("Not allowed to paste yet: switch on “ClipCraft” under Privacy & Security → Accessibility."), L("After switching it on, quit ClipCraft and open it again."),
                  L("If it's already on, remove ClipCraft from the list with −, then press Ask for permission again.")],
                 [btn(L("Ask for permission"), "primary"), btn(L("Open Accessibility settings"), icon="external")])
    ui.screen("01-11-history-paste-blocked", ui.app("history", list_col(*hist_rows(3, n=5), banner=blk), detail("secret")))

    ui.screen("01-12-history-shortcut-overlay", ui.app("history", list_col(*hist_rows(4, hints=True, n=6), hints=True), detail("text", hints=True), hints=True, strip=strip(HIST_KEYS)))
    ui.screen("01-13-history-keyboard-focus", ui.app("history", list_col(*hist_rows(4, foc=6)), detail("text"), foc_sub=3))
    ui.board("01-14-history-narrow-760x480", window(narrow_history(), w=760), est=(840, 640))
    ui.screen("01-15-history-pt", pt(history, 4, "text"))
    ui.board("01-16-history-narrow-pt", window(pt(narrow_history), w=760), est=(840, 640))


# ---------------------------------------------------------------- 02 snippets
def recorder(value=None, recording=False, hand=True):
    box = F(Tx(K(value) if value else (L("Press the keys…  (Esc cancels)") if recording else L("Click to record")), 13, "text/primary" if value else "text/tertiary", "Medium" if value else "Regular"),
            name="Shortcut recorder", d="h", w="fill", h=32, r=6, fill="bg/surface", stroke="border/control", main="center", cross="center",
            note=f"Shortcut, {K(value) if value else 'none'}, button")
    if recording:
        ui.focus(box)
    return F(box, btn(L("By hand ▾").replace(" ▾", ""), chev=True, note=L("Build the shortcut by hand")) if hand else None,
             icon_btn("x", note=L("Remove this shortcut")) if value else None, name="Shortcut", d="h", gap=8, w="fill", cross="center")


def lab(label, control, note=None):
    return F(Tx(label, 12, "text/secondary"), control, note_text(note) if note else None, d="v", gap=4, w="fill")


SNIPS = [("snippet", "Thanks", "Thanks for getting in touch! I'll get back to you soon.", None, None), ("snippet", "Signature", "Best regards,", "⌘⌥S", None),
         ("image", "Picture 320 × 200", "", None, None), ("code", "Sample config", "{", None, "json")]


def snip_rows(sel=1, hints=False, allf=False):
    out = []
    for i, (k, t, s, key, lang) in enumerate(SNIPS, 1):
        title = L("Picture {} × {}", 320, 200) if k == "image" else t
        out.append(row(i, k, ("Replies › " if allf else "") + title, "", sel=i == sel, sub=s or None, lang=lang,
                       extra=Tx(K(key), 11, "accent/text", "Medium") if key else None, key=f"⌘{i}" if hints else None, note=f"{t}, snippet, row {i}"))
    if allf:
        out += [row(5, "snippet", "Stamps › " + L("Today's date"), sub="{date}"), row(6, "snippet", "Stamps › " + L("Date and time"), sub="{date} {time}")]
    return out


def snippet_list(sel=1, mode="folder", q=""):
    if mode == "all":
        head = F(Ic("menu", "text/secondary"), Tx(L("All snippets"), 16, "text/primary", "Semi Bold", w="fill"), d="h", gap=8, w="fill", h=32, cross="center")
        extra = [lab(L("Shortcut to open them"), recorder("⌘⇧B"))]
    else:
        confirm = mode == "confirm"
        head = F(Ic("folder", "text/secondary"), field("Replies", note=L("Folder name") + ", text field"),
                 [btn(L("Cancel")), btn(L("Delete folder"), "danger", icon="trash")] if confirm else icon_btn("trash", "danger", note=L("Delete folder")), d="h", gap=8, w="fill", cross="center")
        extra = [lab(L("Shortcut to open this folder"), recorder(None if mode == "record" else "⌘⌥R", recording=mode == "record")),
                 banner("danger", L("{}: {} is already used by another shortcut", L("Shortcut to open this folder"), K("⌘⇧V"))) if mode == "record" else None,
                 check(L("Show this folder in the menu-bar menu and in the general snippets pop-up"), True)]
    return F(head, *extra, hline(),
             F(btn(L("New snippet"), icon="plus"), field(q, L("Search all folders") if mode == "all" else L("Search snippets"), icon="search"), d="h", gap=8, w="fill"),
             F(*snip_rows(sel, allf=mode == "all"), d="v", gap=2, w="fill", h="fill", clip=True),
             F(btn(L("Import…"), icon="import", note=L("ClipCraft .json or Clipy's exported .xml")), btn(L("Export…"), icon="export"), d="h", gap=8, w="fill"),
             name="Snippet list", d="v", gap=10, pad=12, w="fill", h="fill")


def snippet_editor(code=False, confirm=False, w=340):
    ins = F(Tx(L("Insert:"), 12, "text/secondary"), *[F(Tx(t, 12, "accent/text", "Medium", mono=True), d="h", pad=[0, 8, 0, 8], h=32, r=6, stroke="border/control", fill="bg/surface", cross="center", note=n)
            for t, n in (("{date}", L("Today's date when the snippet is pasted, like 2026-11-25")), ("{time}", L("The time when the snippet is pasted, like 14:05")), ("{clipboard}", L("What is on the clipboard when the snippet is pasted")))],
            d="h", gap=6, w="fill", cross="center")
    if code:
        text = content_box(*[Tx(l, 12, c, mono=True) for l, c in (("{", "text/primary"), ('  "name": "clipcraft",', "code/string"), ('  "version": 1,', "code/number"), ('  "tags": ["clipboard", "snippets"],', "code/string"), ('  "enabled": true', "code/keyword"), ("}", "text/primary"))], h="fill")
        desc = field("Starting settings file for a new project. Change the name and the tags before using it.", h=52, lines=2)
    else:
        text = field("Thanks for getting in touch!\nI'll get back to you soon.", h="fill" if w >= 340 else 64, lines=4, mono=True)
        desc = field(ph=L("Optional — what this snippet is for"), h=52, lines=2)
    dele = [icon_btn("trash", "danger", note=L("Delete snippet"))] if confirm else [btn(L("Delete"), "danger", icon="trash")]
    ask = F(Tx(L("Delete snippet") + "?  " + L("This can't be undone."), 12, "text/primary", w="fill", lh=17), btn(L("Cancel")), btn(L("Delete snippet"), "danger-fill"), d="h", gap=8, pad=8, w="fill", r=8,
            fill="state/danger-bg", stroke="state/danger", cross="center", note=L("Delete snippet") + ", confirmation") if confirm else None
    return F(F(tile("code" if code else "snippet"), Tx("Sample config" if code else "Thanks", 16, "text/primary", "Semi Bold", w="fill", lines=1), badge("Replies", "accent"), d="h", gap=8, w="fill", cross="center"),
             F(btn(L("Paste"), "primary"), btn(L("Copy only")), sp(), *dele, d="h", gap=8, w="fill"), ask,
             lab(L("Title"), field("Sample config" if code else "Thanks")),
             lab(L("Shortcut to paste this snippet"), recorder(None)),
             lab(L("Description"), desc, L("In the quick pop-up it opens beside the list after you rest on the snippet for a moment.")),
             F(lab(L("Folder"), select("Replies", w="fill")), None if w < 340 else lab(L("Show as"), select("JSON" if code else L("Plain text"), w="fill")), None if w < 340 else icon_btn("code", note=L("Format")), d="h", gap=8, w="fill", cross="max"),
             F(lab(L("Show as"), select(L("Plain text"), w="fill")), icon_btn("code", note=L("Format")), d="h", gap=8, w="fill", cross="max") if w < 340 else None,
             text, ins, name="Snippet editor", d="v", gap=10, pad=16, w=w, h="fill", fill=ui.surface(), stroke="border/subtle", sides="l", clip=True)


def snippets(sel=1, mode="folder", code=False, sub=1, **kw):
    return ui.app("snippets", snippet_list(sel, mode), snippet_editor(code), sub=sub, **kw)


def narrow_snippets():
    """760×480: the sidebar is a rail, so the folders are a pop-up button above the list (its menu is open here)."""
    fsel = F(Ic("folder", "text/secondary"), Tx("Replies", 13, "text/primary", "Medium", w="fill", lines=1), Tx("4", 11, "text/tertiary"), Tx(K("⌘⌥R"), 11, "accent/text", "Medium"), Ic("chev-d", "text/secondary"),
             name="Folder select", d="h", gap=8, pad=[0, 8, 0, 10], h=32, w="fill", r=6, fill="bg/surface", stroke="border/control", cross="center", note=L("Folder") + ", pop-up button, Replies, 4 snippets, shortcut " + K("⌘⌥R"))
    col = F(F(fsel, d="h", pad=[12, 12, 0, 12], w="fill"), snippet_list(1, "folder"), d="v", w="fill", h="fill", clip=True)
    m = menu([(L("All snippets"), "6     " + K("⌘⇧B"), "menu"), ("Replies", "4     " + K("⌘⌥R"), "folder sel"), ("Stamps", "2", "folder"), "sep", (L("New folder"), K("⇧⌘N"), "plus")], w=330)
    m["p"]["absolute"], m["x"], m["y"] = True, 64, 48
    return ui.app("snippets", col, snippet_editor(w=300), rail=True, w=760, h=480, overlay=[m])


def snippets_page():
    ui.new_page("02 Snippets")
    ui.screen("02-01-snippets-text", snippets())
    ui.screen("02-02-snippets-code-description", snippets(4, code=True))
    ui.screen("02-03-snippets-all-search", snippets(1, "all", sub=0))
    ui.screen("02-04-snippets-empty", ui.app("snippets", F(empty("snippets", L("Make a folder to start."), L("Snippets that hold text or pictures, with a shortcut per folder and per snippet"),
              F(btn(L("New folder"), "primary", icon="plus"), btn(L("Import…"), icon="import"), d="h", gap=8)), d="v", w="fill", h="fill"),
              F(empty("text", L("No snippets here yet"), L("Make one, or use “Add to snippets” on a history item.")), d="v", w=340, h="fill", fill=ui.surface(), stroke="border/subtle", sides="l"), empty=True))
    ui.screen("02-05-snippets-folder-edit", ui.app("snippets", snippet_list(1, "record"), snippet_editor(confirm=True), sub=1))
    ui.screen("02-06-snippets-pt", pt(snippets))
    ui.screen("02-07-snippets-delete-folder", snippets(mode="confirm"))
    ui.board("02-08-snippets-narrow-760x480", window(narrow_snippets(), w=760), est=(840, 640))
    ui.board("02-09-snippets-narrow-pt", window(pt(narrow_snippets), w=760), est=(840, 640))


# ---------------------------------------------------------------- 03 secrets
SECRETS = ["Wi-Fi at home", "Bank card", "GitHub token"]


def vault():
    return L("your macOS Keychain") if lib.OS == "mac" else L("Windows Credential Manager") if lib.OS == "win" else L("your system keyring (Secret Service)")


def secrets(sel=1, shown=False, confirm=False, **kw):
    rows = [row(i, "secret", n, sel=i == sel, pinned=n == "GitHub token", note=f"{n}, secret, row {i}") for i, n in enumerate(SECRETS, 1)]
    lst = F(F(btn(L("New secret"), "primary", icon="plus"), field(ph=L("Find by name"), icon="search"), d="h", gap=8, w="fill"), overline("Secrets", 3, "kind/secret"),
            F(*rows, d="v", gap=2, w="fill", h="fill"), note_text(L("They are stored in {}, not in ClipCraft's files.", vault())), name="Secret list", d="v", gap=8, pad=12, w="fill", h="fill")
    value = F(Tx("correct-horse-battery" if shown else "••••••••••••", 13, mono=True, w="fill", lines=1),
              F(Tx(L("({} characters)", 21), 11, "text/tertiary"), sp(), btn(L("Hide") if shown else L("Show"), icon="eye-off" if shown else "eye"), d="h", gap=8, w="fill", cross="center"), d="v", gap=6, w="fill")
    dele = [icon_btn("trash", "danger", note=L("Delete"))] if confirm else [btn(L("Delete"), "danger", icon="trash")]
    ask = F(Tx(L("This can't be undone."), 12, "text/primary", w="fill", lh=17), btn(L("Cancel")), btn(L("Delete for good"), "danger-fill"), d="h", gap=8, pad=8, w="fill", r=8,
            fill="state/danger-bg", stroke="state/danger", cross="center", note=L("Delete for good") + ", confirmation") if confirm else None
    det = F(F(tile("secret"), Tx(SECRETS[sel - 1], 16, "text/primary", "Semi Bold", w="fill", lines=1), badge("Secret", "secret"), d="h", gap=8, w="fill", cross="center"),
            F(btn(L("Paste"), "primary"), btn(L("Copy only")), icon_btn("pin", note=L("Pin in history")), sp(), d="h", gap=8, w="fill"),
            lab(L("Name"), field(SECRETS[sel - 1])),
            lab("Secret", content_box(value), L("Hidden again in {} s", 8) if shown else None),
            F(btn(L("Change value…"), icon="edit", note=L("Save a new value under the same name")), sp(), *dele, d="h", gap=8, w="fill"),
            ask,
            hline(), kv([(L("Saved on"), L("Today {}", "10:18")), (L("Used"), L("not yet")), (L("Stored in"), vault())]),
            note_text(L("When you copy a secret it never enters the history, and it is wiped from the clipboard after {} (set in Settings).", "1m 00s") if "{}" in L("When you copy a secret it never enters the history, and it is wiped from the clipboard after {} (set in Settings).") else L("When you copy a secret it never enters the history.")),
            name="Secret detail", d="v", gap=12, pad=16, w=340, h="fill", fill=ui.surface(), stroke="border/subtle", sides="l", clip=True)
    return ui.app("secrets", lst, det, **kw)


def secrets_page():
    ui.new_page("03 Secrets")
    ui.screen("03-01-secrets", secrets())
    ui.screen("03-02-secrets-shown", secrets(shown=True))
    ui.screen("03-03-secrets-delete-confirm", secrets(2, confirm=True))
    ui.screen("03-04-secrets-empty", ui.app("secrets", F(empty("lock", L("No secrets yet. Press New secret, or use “Save to Secrets” on a copied password or card.").split(".")[0],
              L("Keep passwords, card numbers and keys safe with a name.") + " " + L("They are stored in {}, not in ClipCraft's files.", vault()), btn(L("New secret"), "primary", icon="plus")), d="v", w="fill", h="fill"), empty=True))
    ui.screen("03-05-secrets-pt", pt(secrets))
