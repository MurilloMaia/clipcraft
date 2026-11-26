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


def at(n, x, y):
    n["p"]["absolute"], n["x"], n["y"] = True, x, y
    return n


def strip(lines, cols=3, h=216, legend=None, more=None, kw=None):
    """The shortcut strip: neutral keycaps, text/secondary labels. It overlays the bottom of the content."""
    per = math.ceil(len(lines) / cols)
    kw = kw or (64 if lib.OS == "mac" else 132)
    columns = [F(*[F(F(Inst("Keycap", Label=K(k)), name="Key", d="h", w=kw), Tx(L(lbl), 11, "text/secondary", w="fill", lines=1), name="Shortcut", d="h", gap=8, w="fill", cross="center") for k, lbl in lines[i:i + per]],
                 name="Column", d="v", gap=4, w="fill") for i in range(0, len(lines), per)]
    return F(F(Tx(L("Keyboard shortcuts"), 12, "text/primary", "Medium"), Tx(legend, 11, "text/tertiary") if legend else None, sp(),
               Tx(more or L("Full list: Settings → Shortcuts"), 11, "text/tertiary"), name="Strip header", d="h", gap=12, w="fill", cross="center"),
             F(*columns, name="Keys", d="h", gap=16, w="fill"), name="Shortcut strip", d="v", gap=8, pad=[12, 16, 12, 16], w="fill", h=h, fill="bg/raised", stroke="border/subtle", sides="t",
             shadow="pop", note=L("Keyboard shortcuts") + ", shown while ⌘ is held")


HIST_KEYS = [("⌘F", "Search"), ("↑ ↓", "Move"), ("⏎", "Paste"), ("⌘⏎", "Copy only"), ("⌘1–9", "Paste item 1–9"), ("⌘P", "Pin / unpin"), ("⌘I", "Show / hide hidden text"),
             ("⌘S", "Save to Secrets…"), ("⇧⌘S", "Add to snippets"), ("⌘T", "Make temporary / keep"), ("⌘E", "Code / plain text"), ("⇧⌘F", "Format code"), ("⌘O", "Open in Secrets"),
             ("⌘⌫", "Delete"), ("⌘Z", "Undo delete"), ("esc", "Clear the search, or hide"), ("⌥⌘← →", "Previous / next tab"), ("⌘,", "Settings"), ("⌥⌘P", "Pause or resume saving"),
             ("⌥⌘⌫", "Clear history…"), ("⌘Q", "Quit ClipCraft")]
LANGS = ["Python", "JavaScript", "TypeScript", "JSON", "SQL", "Shell", "Rust", "Go"]


def narrow_history(sel=3, kind="secret"):
    fb = F(Ic("funnel", "text/secondary"), Tx(L("All"), 13, "text/primary", "Medium"), Tx("18", 11, "text/tertiary"), Ic("chev-d", "text/secondary"), name="Filter button", d="h", gap=8, pad=[0, 8, 0, 8], h=32,
           r="control", fill="bg/surface", stroke="border/control", cross="center", note=L("Filter") + ", pop-up button, " + L("All") + ", 18 items")
    COMPACT[0] = True
    try:
        return ui.app("history", list_col(*hist_rows(sel, n=7), filt_btn=fb), detail(kind, w=300), rail=True, w=760, h=480)
    finally:
        COMPACT[0] = False


def blocked_steps():
    return [note_text(L("Not allowed to paste yet: switch on “ClipCraft” under Privacy & Security → Accessibility."), "text/primary"), note_text(L("After switching it on, quit ClipCraft and open it again.")),
            note_text(L("If it's already on, remove ClipCraft from the list with −, then press Ask for permission again.")),
            F(btn(L("Ask for permission")), btn(L("Open Accessibility settings"), icon="external"), name="Buttons", d="h", gap=8, wrap=True, w="fill")]


def full(*kids):
    """The whole content area, for the one empty / loading / error state of a window (no detail panel)."""
    return F(*kids, name="Content", d="v", w="fill", h="fill")


def history_page():
    ui.new_page("01 History")
    ui.screen("01-01-history-text", history(4, "text", msg=L("Last copy: from {} — saved", "Notes")))
    ui.screen("01-02-history-code", history(5, "code"))
    ui.screen("01-03-history-image", history(7, "image"))
    ui.screen("01-04-history-colour", history(9, "color"))
    ui.screen("01-05-history-temporary", history(8, "temp"))
    ui.screen("01-06-history-secret", history(3, "secret"))

    m1 = at(menu([(L("Save to Secrets…"), K("⌘S"), "lock"), (L("Make temporary"), K("⌘T"), "timer"), (L("Add to snippets"), K("⇧⌘S"), "sub snippets"),
                  (L("Show as code"), K("⌘E"), "sub sel code")], w=256), 628, 88)
    m2 = at(menu([(L("Plain text"), None, "check"), (L("Detect automatically"), None, ""), "sep"] + [(l, None, "") for l in LANGS] + [("…", None, "off")], w=192), 434, 188)
    side = ui.side_note("“Add to snippets” opens this submenu:",
                        menu([("head", L("Choose a folder")), ("Replies", None, "folder"), ("Stamps", None, "folder"), "sep", (L("New folder…"), None, "plus")], w=224),
                        note_text("For a hidden item the menu shows “Keep”. For a picture it shows only “Add to snippets”. For code, “Show as code” is replaced by the Language control in the panel.", w=240), w=240)
    ui.screen("01-07-history-more-menu", ui.app("history", list_col(*hist_rows(4)), detail("text"), overlay=[m1, m2]), side=side, est=(1400, 800))

    nomatch = empty("search", L("No matches"), L("Nothing matches “{}” in {}", "invoice 2031", L("Pinned")) + ".", btn(L("Show all")), tw=360)
    variants = ui.side_note("Other wordings of this state (one message, one action each)",
                            *[F(Tx(t, 13, "text/primary", "Medium", w="fill"), note_text(s), name="Variant", d="v", gap=4, w="fill")
                              for t, s in ((L("Nothing matches “{}”", "invoice 2031") + ".", "Search with the filter on All. Action: Clear search."),
                                           (L("Nothing in {}", L("Images")) + ".", "A filter with no items and no search. Action: Show all."),
                                           (L("No matches"), "The pop-up and the tray menu use the title alone."))], w=260)
    ui.screen("01-08-history-no-match", ui.app("history", F(F(F(search("invoice 2031", foc=True), d="h", w="fill", name="Search row"), name="List header", d="v", pad=[12, 12, 0, 12], w="fill"), nomatch, name="Content", d="v", w="fill", h="fill"), sub=3, hint_line=False),
              side=variants, est=(1400, 800))

    ui.screen("01-09-history-empty", ui.app("history", full(empty("history", L("Nothing copied yet"), L("Copy anything. Then press this shortcut in any app to get it back:"), keys("⌘⇧V"))), empty=True, hint_line=False))

    pb = banner("paused", L("Paused. New copies aren't saved."), L("Resume"))
    ui.screen("01-10-history-paused", ui.app("history", list_col(*hist_rows(4, n=8), banner=pb), detail("text"), paused=True))

    blk = banner("warn", L("macOS is blocking paste. Items are copied; press ⌘V yourself."), L("Fix…"), more=[])
    open_ = banner("warn", L("macOS is blocking paste. Items are copied; press ⌘V yourself."), L("Fix…"), more=blocked_steps(), w=452)
    ui.screen("01-11-history-paste-blocked", ui.app("history", list_col(*hist_rows(3, n=8), banner=blk), detail("secret")),
              side=ui.side_note("After “Fix…” the banner opens in place (the list moves down while it is open):", open_, w=452), est=(1600, 800))

    ui.screen("01-12-history-shortcut-overlay", ui.app("history", list_col(*hist_rows(4, hints=True), hints=True), detail("text", hints=True), hints=True,
              strip=strip(HIST_KEYS, legend=L("⌘ + number pastes that row"))))
    ui.screen("01-13-history-keyboard-focus", ui.app("history", list_col(*hist_rows(4, foc=6)), detail("text"), foc_sub=3, hover_sub=1))
    ui.board("01-14-history-narrow-760x480", window(narrow_history(), w=760), est=(900, 680))
    ui.screen("01-15-history-pt", pt(history, 4, "text"))
    ui.board("01-16-history-narrow-pt", window(pt(narrow_history), w=760), est=(900, 680))
    ui.screen("01-17-history-loading", ui.app("history", list_col(*ui.skeleton(9), name="History list (loading)"), F(name="Detail panel (loading)", d="v", w=PANEL_W, h="fill", fill=ui.surface(), stroke="border/subtle", sides="l"),
              msg=L("Loading…"), hint_line=False))
    ui.screen("01-18-history-error", ui.app("history", full(empty("warn", L("Couldn't open the history"), "The history file can't be read. Your snippets and secrets are not affected.",
              F(btn(L("Try again")), btn(L("Open the data folder"), icon="folder"), d="h", gap=8, name="Buttons"), tw=380)), empty=True, hint_line=False),
              side=ui.side_note("Portuguese", Tx("Não foi possível abrir o histórico", 13, "text/primary", "Medium", w="fill"), note_text("[Tentar de novo]")))


# ---------------------------------------------------------------- 02 snippets
def recorder(value=None, recording=False, hand=True, reserve=False):
    """Shortcut recorder: the box, "Type the shortcut" (a keyboard icon button), and a clear button whose
    slot is always reserved so recorders line up down a page."""
    box = F(Tx(K(value) if value else (L("Press the keys…  (Esc cancels)") if recording else L("Click to record")), 13, "text/primary" if value else "text/tertiary", "Medium" if value else "Regular"),
            name="Shortcut recorder", d="h", w="fill", h=32, r="control", fill="bg/surface", stroke="border/control", main="center", cross="center",
            note=f"Shortcut, {K(value) if value else 'none'}, button")
    if recording:
        ui.focus(box)
    return F(box, icon_btn("keyboard", note=L("Type the shortcut")) if hand else None,
             icon_btn("x", "ghost", note=L("Remove this shortcut")) if value else (F(name="Clear slot", w=32, h=32) if reserve else None), name="Shortcut", d="h", gap=8, w="fill", cross="center")


def lab(label, control, note=None):
    return F(Tx(label, 12, "text/secondary"), control, note_text(note) if note else None, name="Field/" + label, d="v", gap=4, w="fill")


SNIPS = [("snippet", "Thanks", "Thanks for getting in touch! I'll get back to you soon.", None, None), ("snippet", "Signature", "Best regards,", "⌘⌥S", None),
         ("image", "Picture 320 × 200", "", None, None), ("code", "Sample config", "{", None, "json")]


def snip_rows(sel=1, hints=False, allf=False):
    out = []
    for i, (k, t, s, key, lang) in enumerate(SNIPS, 1):
        title = L("Picture {} × {}", 320, 200) if k == "image" else L(t)
        out.append(row(i, k, (L("Replies") + " › " if allf else "") + title, K(key) if key else "", sel=i == sel, sub=L(s) if s else None, lang=lang,
                       key=hints, note=f"{title}, snippet, row {i}" + (f", shortcut {K(key)}" if key else "")))
    if allf:
        out += [row(5, "snippet", L("Stamps") + " › " + L("Today's date"), sub="{date}"), row(6, "snippet", L("Stamps") + " › " + L("Date and time"), sub="{date} {time}")]
    return out


def tray_place():
    return L("Show in the menu-bar menu and the snippets pop-up") if lib.OS == "mac" else L("Show in the tray menu and the snippets pop-up")


def folder_popover(mode="folder"):
    """Folder properties, one click away (the ··· button of the list header): name, shortcut, where it shows,
    Import, Export, Delete folder."""
    allf = mode == "all"
    kids = [Tx(L("Folder"), 15, "text/primary", "Semi Bold")]
    if not allf:
        kids.append(lab(L("Folder name"), field(L("Replies"), note=L("Folder name") + ", text field")))
    kids.append(lab(L("Shortcut to open them") if allf else L("Shortcut to open this folder"), recorder("⌘⇧B" if allf else None if mode == "record" else "⌘⌥R", recording=mode == "record")))
    if mode == "record":
        kids.append(status("danger", L("{}: {} is already used by another shortcut", L("Shortcut to open this folder"), K("⌘⇧V"))))
    if not allf:
        kids.append(check(tray_place(), True, sub=None))
    kids += [hline(), F(btn(L("Import…"), icon="import", note=L("ClipCraft .json or Clipy's exported .xml")), btn(L("Export…"), icon="export"), sp(),
                        None if allf else icon_btn("trash", "danger" if mode == "confirm" else "secondary", note=L("Delete folder")), name="Folder actions", d="h", gap=8, w="fill")]
    if mode == "confirm":
        kids.append(confirm_box(L("Delete this folder and its snippets? You can't undo this."), L("Delete folder")))
    return F(*kids, name="Folder pop-over", d="v", gap=12, pad=16, w=320, r="dialog", fill="bg/raised", stroke="border/subtle", shadow="pop", note=L("Folder") + ", pop-over")


def snippet_list(sel=1, mode="folder", q="", narrow=False):
    """One 32 pt header (folder, its shortcut, ···), one row (search + New snippet), then the list."""
    allf = mode == "all"
    title = L("All snippets") if allf else L("Replies")
    open_ = mode in ("record", "confirm", "popover")
    if narrow:
        name = F(Ic("folder", "text/secondary"), Tx(title, 13, "text/primary", "Medium", w="fill", lines=1), Tx("4", 11, "text/tertiary"), Ic("chev-d", "text/secondary"),
                 name="Folder select", d="h", gap=8, pad=[0, 8, 0, 8], h=32, w="fill", r="control", fill="bg/surface", stroke="border/control", cross="center",
                 note=L("Folder") + ", pop-up button, " + title + ", 4 snippets, shortcut " + K("⌘⌥R"))
        head = F(name, icon_btn("more", note=L("Folder") + ", " + title, on=open_), name="Folder header", d="h", gap=8, w="fill", cross="center")
    else:
        head = F(Ic("stack" if allf else "folder", "text/secondary"), Tx(title, 15, "text/primary", "Semi Bold", w="fill", lines=1, note=title + ", folder name, press F2 to rename"),
                 keys("⌘⇧B" if allf else "⌘⌥R") if mode != "record" else None,
                 icon_btn("more", "ghost" if not open_ else "secondary", note=L("Folder") + ", " + title, on=open_), name="Folder header", d="h", gap=8, pad=[0, 0, 0, 8], w="fill", h=32, cross="center")
    return F(F(head, F(field(q, L("Search all folders") if allf else L("Search snippets"), icon="search"), btn(L("New snippet"), icon="plus"), name="Search row", d="h", gap=8, w="fill"),
               name="List header", d="v", gap=8, pad=[0, 2, 0, 2], w="fill"),
             F(*snip_rows(sel, allf=allf), name="Snippet list", d="v", gap=2, pad=2, w="fill", h="fill", clip=True),
             name="List column", d="v", gap=8, pad=[12, 12, 0, 12], w="fill", h="fill")


def snippet_editor(code=False, confirm=False, w=PANEL_W):
    chips = F(Tx(L("Insert:").rstrip(":"), 12, "text/secondary"), *[F(Tx(t, 12, "text/primary", mono=True), name="Template chip", d="h", pad=[0, 8, 0, 8], h=32, r="control", fill="bg/hover", cross="center", note=t + ", button: " + n)
              for t, n in (("{date}", L("Today's date when the snippet is pasted, like 2026-11-25")), ("{time}", L("The time when the snippet is pasted, like 14:05")), ("{clipboard}", L("What is on the clipboard when the snippet is pasted")))],
              name="Insert", d="h", gap=8, w="fill", cross="center")
    if code:
        text = content_box(*[Tx(l, 12, c, mono=True) for l, c in (("{", "text/primary"), ('  "name": "clipcraft",', "code/string"), ('  "version": 1,', "code/number"), ('  "tags": ["clipboard", "snippets"],', "code/string"), ('  "enabled": true', "code/keyword"), ("}", "text/primary"))], h="fill")
        desc = field("Starting settings file for a new project. Change the name and the tags before using it.", h=52, lines=2)
    else:
        text = field(L("Thanks for getting in touch!\nI'll get back to you soon."), h="fill" if w >= PANEL_W else 56, lines=4 if w >= PANEL_W else 2)
        desc = field(ph=L("Optional — what this snippet is for"), h=52, lines=2)
    small = w < PANEL_W
    return F(F(tile("code" if code else "snippet"), Tx(L("Sample config") if code else L("Thanks"), 15, "text/primary", "Semi Bold", w="fill", lines=1), badge(L("Replies")), name="Header", d="h", gap=8, w="fill", cross="center"),
             actions(pin=False, more=False, confirm=confirm),
             confirm_box(L("Delete this snippet? You can't undo this."), L("Delete snippet")) if confirm else None,
             lab(L("Title"), field(L("Sample config") if code else L("Thanks"))),
             None if confirm else lab(L("Shortcut to paste this snippet"), recorder(None)),
             lab(L("Description"), desc if not small else field(ph=L("Optional — what this snippet is for")), None if small or confirm else L("In the quick pop-up it opens beside the list after you rest on the snippet for a moment.")),
             F(lab(L("Folder"), select(L("Replies"), w="fill")), lab(L("Show as"), select("JSON" if code else L("Plain text"), w="fill")),
               None if small else btn(L("Format"), raw=True, disabled=not code, note=L("Format") + (", button" if code else ", button, unavailable for plain text")), name="Folder and format", d="h", gap=8, w="fill", cross="max"),
             text, chips, name="Snippet editor", d="v", gap=8 if small else 12, pad=16, w=w, h="fill", fill=ui.surface(), stroke="border/subtle", sides="l", clip=True)


def snippets(sel=1, mode="folder", code=False, sub=1, confirm=False, **kw):
    ov = [at(folder_popover(mode), 228, 48)] if mode in ("record", "confirm", "popover") else None
    return ui.app("snippets", snippet_list(sel, mode), snippet_editor(code, confirm), sub=sub, overlay=ov, hint_line=False, **kw)


def narrow_snippets():
    """760×480: the sidebar is a rail, so the folder name in the list header is a pop-up button (its menu is open here)."""
    m = at(menu([(L("All snippets"), "6     " + K("⌘⇧B"), "stack"), (L("Replies"), "4     " + K("⌘⌥R"), "folder sel"), (L("Stamps"), "2", "folder"), "sep", (L("New folder"), K("⇧⌘N"), "plus")], w=320), 66, 48)
    COMPACT[0] = True
    try:
        return ui.app("snippets", snippet_list(1, "folder", narrow=True), snippet_editor(w=300), rail=True, w=760, h=480, overlay=[m], hint_line=False)
    finally:
        COMPACT[0] = False


def snippets_page():
    ui.new_page("02 Snippets")
    ui.screen("02-01-snippets-text", snippets())
    ui.screen("02-02-snippets-code-description", snippets(4, code=True))
    ui.screen("02-03-snippets-all-search", snippets(1, "all", sub=0),
              side=ui.side_note("The ··· button of “All snippets” opens:", folder_popover("all"), w=320), est=(1500, 800))
    ui.screen("02-04-snippets-empty", ui.app("snippets", full(empty("folder", L("No folders yet"), L("Snippets that hold text or pictures, with a shortcut per folder and per snippet") + ".",
              F(btn(L("New folder"), icon="plus"), btn(L("Import…"), icon="import"), d="h", gap=8, name="Buttons"), tw=380)), empty=True, hint_line=False),
              side=ui.side_note("A folder with no snippets shows, in the list:", F(Tx(L("No snippets in this folder"), 13, "text/primary", "Medium", w="fill"),
                                note_text(L("Make one, or use “Add to snippets” on a history item.")), d="v", gap=4, w="fill", name="Variant"), w=260), est=(1400, 800))
    ui.screen("02-05-snippets-folder-edit", snippets(1, "record"))
    ui.screen("02-06-snippets-pt", pt(snippets))
    ui.screen("02-07-snippets-delete-folder", snippets(mode="confirm"))
    ui.board("02-08-snippets-narrow-760x480", window(narrow_snippets(), w=760), est=(900, 680))
    ui.board("02-09-snippets-narrow-pt", window(pt(narrow_snippets), w=760), est=(900, 680))
    ui.screen("02-10-snippets-delete-confirm", snippets(confirm=True))


# ---------------------------------------------------------------- 03 secrets
SECRETS = [("Wi-Fi at home", (2, "d")), ("Bank card", None), ("GitHub token", (10, "min"))]


def secrets(sel=1, shown=False, confirm=False, **kw):
    rows = [row(i, "secret", L(n), ago(*t) if t else L("never"), sel=i == sel, pinned=n == "GitHub token", note=f"{L(n)}, secret, row {i}") for i, (n, t) in enumerate(SECRETS, 1)]
    lst = F(F(F(field(ph=L("Find by name"), icon="search"), btn(L("New secret"), icon="plus"), name="Search row", d="h", gap=8, w="fill"), name="List header", d="v", pad=[0, 2, 0, 2], w="fill"),
            F(*rows, name="Secret list", d="v", gap=2, pad=2, w="fill", h="fill", clip=True),
            F(note_text(L("Secrets are stored in {}, not in ClipCraft's files.", vault()), "text/tertiary"), name="Footer note", d="h", pad=[0, 4, 12, 4], w="fill"),
            name="List column", d="v", gap=8, pad=[12, 12, 0, 12], w="fill", h="fill")
    name = L(SECRETS[sel - 1][0])
    value = F(Tx("correct-horse-battery" if shown else "••••••••••••", 13, mono=shown, w="fill", lines=1),
              F(Tx(L("{} characters", 21), 11, "text/tertiary"), sp(), btn(L("Hide") if shown else L("Show"), icon="eye-off" if shown else "eye"), name="Value actions", d="h", gap=8, w="fill", cross="center"), name="Value", d="v", gap=8, w="fill")
    det = F(F(tile("secret"), Tx(name, 15, "text/primary", "Semi Bold", w="fill", lines=1), name="Header", d="h", gap=8, w="fill", cross="center"),
            actions(more=False, confirm=confirm),
            confirm_box(L("Delete this secret? You can't undo this."), L("Delete secret")) if confirm else None,
            lab(L("Name"), field(name)),
            lab("Secret", content_box(value), L("Hidden again in {} s", 8).replace(" s", NB + "s") if shown else None),
            F(btn(L("Change value…"), icon="edit", note=L("Save a new value under the same name")), name="Change", d="h", gap=8, w="fill"),
            hline(), kv([(L("Saved on"), L("Today {}", "10:18")), (L("Last used"), L("never") if SECRETS[sel - 1][1] is None else ago(*SECRETS[sel - 1][1])), (L("Stored in"), vault())]),
            note_text(L("When you copy a secret it never enters the history, and it is wiped from the clipboard after {} (set in Settings).", ago(1, "min")), "text/tertiary"),
            name="Secret detail", d="v", gap=12, pad=16, w=PANEL_W, h="fill", fill=ui.surface(), stroke="border/subtle", sides="l", clip=True)
    return ui.app("secrets", lst, det, hint_line=False, **kw)


def secrets_page():
    ui.new_page("03 Secrets")
    ui.screen("03-01-secrets", secrets())
    ui.screen("03-02-secrets-shown", secrets(shown=True))
    ui.screen("03-03-secrets-delete-confirm", secrets(2, confirm=True))
    ui.screen("03-04-secrets-empty", ui.app("secrets", full(empty("lock", L("No secrets yet"),
              L("Keep passwords, card numbers and keys safe with a name.") + " " + L("Secrets are stored in {}, not in ClipCraft's files.", vault()), btn(L("New secret"), icon="plus"), tw=400)), empty=True, hint_line=False))
    ui.screen("03-05-secrets-pt", pt(secrets))
    ui.screen("03-06-secrets-vault-locked", ui.app("secrets", full(empty("lock", L("The system vault is locked"), "ClipCraft can't read your secrets until " + vault().replace("your ", "the ") + " is unlocked. Their names are still listed after you unlock.",
              btn(L("Unlock…")), tw=400)), hint_line=False),
              side=ui.side_note("Portuguese", Tx("O cofre do sistema está bloqueado", 13, "text/primary", "Medium", w="fill"), note_text("[Desbloquear…]")))
