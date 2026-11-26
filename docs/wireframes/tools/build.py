"""Writes the FigCraft command script for the whole ClipCraft "Slate" design.

Entry point: main.py (see run.sh). This file holds setup, components, the design-system
boards and the History building blocks.
"""
import json
import sys

import lib
from lib import F, Tx, Ic, El, Inst, sp, hline, vline, L, LP, K, cmd, emit, component
from tokens import T, THEMES, ratio, ACCENTS, accent_value
import ui
from ui import *

STYLE_MAP = {
    (20, "Semi Bold", False): "Title/20", (16, "Semi Bold", False): "Title/16", (14, "Semi Bold", False): "Heading/14",
    (13, "Regular", False): "Body/13", (13, "Medium", False): "Body/13 Medium", (13, "Semi Bold", False): "Body/13 Semi Bold",
    (12, "Regular", False): "Label/12", (12, "Medium", False): "Label/12 Medium", (11, "Regular", False): "Caption/11",
    (11, "Medium", False): "Caption/11 Medium", (11, "Semi Bold", False): "Overline/11", (12, "Regular", True): "Mono/12",
    (11, "Regular", True): "Mono/11", (11, "Medium", True): "Mono/11 Medium",
}


def setup():
    lib.STYLE_MAP.update(STYLE_MAP)
    cmd("file.rename", name="ClipCraft Slate")
    cmd("variable.createCollection", name="Theme", modes=THEMES)
    for k, v in T.items():
        cmd("variable.create", collection="Theme", name=k, type="color", values=dict(zip(THEMES, v)))
    amodes = [f"{a} {m}" for a in ACCENTS for m in ("Light", "Dark")]
    cmd("variable.createCollection", name="Accent", modes=amodes)
    for key in ("accent/fill", "accent/on-fill", "accent/text", "bg/selected", "focus/ring"):
        cmd("variable.create", collection="Accent", name="accent-set/" + key.split("/")[1], type="color",
            values={f"{a} {m}": accent_value(key, a, m) for a in ACCENTS for m in ("Light", "Dark")})
    cmd("variable.createCollection", name="Metrics", modes=["Default"])
    for k, v in {"space/1": 4, "space/2": 8, "space/3": 12, "space/4": 16, "space/6": 24, "radius/badge": 4,
                 "radius/control": 6, "radius/card": 8, "radius/dialog": 12, "size/control": 32, "size/row": 40,
                 "size/status-bar": 28, "size/sidebar": 176, "size/rail": 52, "size/text-min": 11,
                 "stroke/hairline": 1, "stroke/focus": 2}.items():
        cmd("variable.create", collection="Metrics", name=k, type="number", value=v)
    for (size, wt, mono), name in STYLE_MAP.items():
        cmd("style.create", type="text", name=name, value={"fontFamily": lib.MONO if mono else lib.FONT, "fontStyle": wt, "fontSize": size})
    for name, key in (("Elevation/Window", "window"), ("Elevation/Pop-over", "pop"), ("Elevation/Card", "card")):
        cmd("style.create", type="effect", name=name, value=lib.SHADOWS[key])
    cmd("annotation.addCategory", name="Accessible name")


def components():
    ui.new_page("Components", first=True)
    x = 0

    def add(name, node):
        nonlocal x
        component(name, node)
        lib.COMP[name] = emit(node, None, x, 0)
        x += 220

    for kind, name in ui.SIMPLE_BTN.items():
        b = btn("Button", kind, raw=True)
        b["label"]["prop"] = "Label"
        add(name, b)
    add("Toggle/On", F(El(14, "accent/on-fill"), d="h", pad=3, w=36, h=20, r=10, fill="accent/fill", main="max", cross="center"))
    add("Toggle/Off", F(El(14, "border/control"), d="h", pad=3, w=36, h=20, r=10, fill="bg/surface", stroke="border/control", main="min", cross="center"))
    add("Checkbox/On", F(Ic("check", "accent/on-fill", sw=2), d="h", w=18, h=18, r=4, fill="accent/fill", main="center", cross="center"))
    add("Checkbox/Off", F(d="h", w=18, h=18, r=4, fill="bg/surface", stroke="border/control", sw=1.5))
    add("Radio/On", F(El(8, "accent/on-fill"), d="h", w=18, h=18, r=9, fill="accent/fill", main="center", cross="center"))
    add("Radio/Off", F(d="h", w=18, h=18, r=9, fill="bg/surface", stroke="border/control", sw=1.5))
    t = Tx("⌘", 11, "text/secondary", "Medium")
    t["prop"] = "Label"
    kc = F(t, d="h", pad=[0, 5, 0, 5], h=20, r=4, fill="bg/surface", stroke="border/control", main="center", cross="center")
    kc["p"]["minWidth"] = 20
    add("Keycap", kc)


# ---------------------------------------------------------------- 00 design system
def card(title, *kids, w=None, d="v", gap=12, mode=None):
    return F(Tx(title, 14, "text/primary", "Semi Bold"), F(*kids, d=d, gap=gap, w="fill" if w else None, cross="center" if d == "h" else None, wrap=d == "h" and bool(w)),
             name=title, d="v", gap=12, pad=20, w=w, r=12, fill="bg/window", stroke="border/subtle", mode=mode)


def design_system():
    ui.new_page("00 Design system")
    cols = []
    for th in THEMES:
        i = THEMES.index(th)
        rows = [F(F(name="swatch", w=36, h=20, r=4, fill=k, stroke="border/control"), Tx(k, 11, "text/primary", w="fill", lines=1),
                  Tx(v[i][:9], 11, "text/tertiary", mono=True), d="h", gap=8, w="fill", cross="center") for k, v in T.items() if k != "desktop"]
        cols.append(F(Tx(th, 16, "text/primary", "Semi Bold"),
                      Tx({"Light": "Base theme", "Dark": "Base theme"}.get(th, "Optional colour theme"), 11, "text/tertiary"), *rows, name=th, d="v", gap=6, pad=16, w=270, r=12, fill="bg/window", stroke="border/subtle", mode=th))
    ui.board("00-01-colour-tokens", F(*cols, d="h", gap=16), est=(1800, 1100), mode="Light")

    type_rows = [F(Tx(n, 11, "text/tertiary", mono=True, w=150), Tx("Clipboard history, snippets and secrets — Histórico 0123", s, "text/primary", wt, mono=m), d="h", gap=16, cross="center")
                 for (s, wt, m), n in STYLE_MAP.items()]
    space = [F(F(w=v, h=16, r=2, fill="accent/fill"), Tx(f"{v}", 11, "text/secondary", mono=True), d="h", gap=8, cross="center") for v in (4, 8, 12, 16, 24)]
    radii = [F(F(w=56, h=40, r=r, fill="bg/surface", stroke="border/control"), Tx(f"{n} {r}", 11, "text/secondary"), d="v", gap=6, cross="center")
             for n, r in (("badge", 4), ("control", 6), ("card", 8), ("dialog", 12), ("chip / toast", 16))]
    sizes = [F(F(Tx(n, 11, "text/secondary"), d="h", w=150, h=hh, r=6, fill="bg/surface", stroke="border/control", main="center", cross="center"), Tx(f"{hh} pt", 11, "text/tertiary", mono=True), d="h", gap=8, cross="center")
             for n, hh in (("status bar", 28), ("control (minimum)", 32), ("list row", 40), ("row, spacious", 48))]
    fonts = [Tx(s, 12, "text/secondary", w=560, lh=17) for s in (
        "Interface font: Inter (bundled, OFL) so the three systems look the same; falls back to the system font: SF Pro (macOS), Segoe UI Variable (Windows), Cantarell / Noto Sans (Linux).",
        "Monospace: Menlo (macOS), Cascadia Mono / Consolas (Windows), DejaVu Sans Mono (Linux).",
        "Symbols such as ⌘ ⇧ ⌥ ⌃ ⏎ ⌫ ⇥ ↑ ↓ come from the bundled symbol fonts on Windows and Linux (already in assets/fonts).",
        "Smallest text is 11 pt (captions, overlines, keycaps). Body text is 13 pt. Nothing is drawn below 11 pt.")]
    ui.board("00-02-type-space-radius",
             F(card("Type scale", *type_rows), F(card("Spacing (4-pt scale)", *space), card("Radii", *radii, d="h"), card("Heights", *sizes), d="h", gap=16),
               card("Fonts and fallbacks", *fonts), d="v", gap=16), est=(1100, 1000))

    def specimens(mode):
        return F(
            Tx(mode, 16, "text/primary", "Semi Bold"),
            card("Buttons", btn(L("Paste"), "primary"), btn(L("Copy only")), btn(L("Delete"), "danger"), btn(L("Clear everything"), "danger-fill"),
                 btn(L("New snippet"), icon="plus"), btn(L("More actions"), chev=True), icon_btn("pin"), icon_btn("trash", "danger"), icon_btn("more", "ghost"),
                 ui.focus(btn(L("Copy only"), raw=True)), btn(L("Add"), "primary", disabled=True), d="h", w=620, gap=8),
            card("Fields", field(ph=L("Search history"), icon="search", trail=keys("⌘F"), w=280), field("Wi-Fi at home", w=200, foc=True), select(L("At the pointer"), w=170), num("50"),
                 d="h", w=620, gap=10),
            card("Choices", toggle(True), toggle(False), check(L("Number the items"), True, w=None), check(L("Start numbering at 0"), False, w=None), radio(L("Exact"), True, w=None),
                 radio(L("Fuzzy"), False, w=None), seg([L("Match system"), L("Light"), L("Dark")], 1), d="h", w=620, gap=14),
            card("Chips, badges, keycaps", chip(L("All"), 18, True), chip(L("Text"), 14), chip(L("Pinned"), 2, True, "pinned"), chip(L("Temporary"), 2, True, "temporary"), chip("Secrets", 3, True, "secret"),
                 badge(L("item|Pinned").split("|")[-1], "pinned"), badge("Temporary", "temporary"), badge("Secret", "secret"), badge("py", "accent", mono=True), badge(L("NEW"), "new"), badge("Error", "danger"), badge("OK", "success"),
                 keys("⌘⇧V"), ui.hint("⌘P"), d="h", w=620, gap=8),
            card("Navigation and rows", F(nav_item("history", L("History"), True, 18), nav_item("snippets", "Snippets", False, 6), nav_item("settings", L("Settings"), dot=True), d="v", gap=2, w=180),
                 F(overline(L("PINNED"), 2, "kind/pinned"), row(1, "secret", "GitHub token", "10 min ago", pinned=True, masked=True), row(2, "text", "Meeting notes: move the launch review", "32s ago", sel=True),
                   row(3, "code", "import json…", "2 min ago", lang="py"), ui.focus(row(4, "image", "Picture 320 × 200", "4 min ago")), row(5, "temp", "Card number •••• 1111", ring="40s"), d="v", gap=2, w=400),
                 d="h", w=620, gap=16),
            card("Menu, toasts, dialog", menu([(L("Save to Secrets…"), K("⌘S")), (L("Make temporary"), K("⌘T")), (L("Add to snippets"), None, "sub sel"), "sep", (L("Delete"), K("⌘⌫"), "danger")], w=230),
                 F(toast("success", L("Copied")), toast("info", L("Already tidy")), toast("error", L("Couldn't reach the clipboard")), toast("undo", L("Deleted"), L("Undo"), "⌘Z"), d="v", gap=8),
                 dialog(L("Clear history?"), note_text(L("This removes what you copied. Pinned items can stay."), "text/secondary", 13), buttons=[btn(L("Cancel")), btn(L("Clear history"), "primary")], w=380),
                 d="h", w=620, gap=16),
            name="Components / " + mode, d="v", gap=14, pad=24, r=16, fill="bg/sidebar", mode=mode)

    ui.board("00-03-components", F(specimens("Light"), specimens("Dark"), d="h", gap=24), est=(1500, 1500))
    ui.board("00-04-icons", card("Line icons, 16 pt, 1.5 pt stroke (each has an emoji twin for Icons → Emoji)",
                                 *[F(Ic(n, "text/primary"), Tx(n, 11, "text/tertiary"), d="v", gap=6, w=76, cross="center") for n in lib.ICONS], d="h", w=880, gap=10), est=(1000, 600))
    accent_board()


def accent_board():
    """The six accents of Settings → Appearance, in Light and Dark, with their contrast."""
    def cardfor(a, m):
        v = lambda k: accent_value(k, a, m)
        r = lambda fg, bg: f"{ratio(v(fg), v(bg)):.1f}"
        num = lambda label, val: F(Tx(label, 11, "text/tertiary", w="fill"), Tx(val, 11, "text/primary", mono=True), d="h", w="fill")
        return F(F(El(14, "accent-set/fill"), Tx(a, 14, "text/primary", "Semi Bold"), d="h", gap=8, cross="center"),
                 F(F(Tx(L("Paste"), 13, "accent-set/on-fill", "Medium"), d="h", pad=[0, 12, 0, 12], h=32, r=6, fill="accent-set/fill", cross="center"),
                   Tx(L("Change"), 13, "accent-set/text", "Medium", deco="underline"),
                   F(El(14, "accent-set/on-fill"), d="h", pad=3, w=36, h=20, r=10, fill="accent-set/fill", main="max", cross="center"),
                   F(Ic("check", "accent-set/on-fill", sw=2), d="h", w=18, h=18, r=4, fill="accent-set/fill", main="center", cross="center"), d="h", gap=10, cross="center"),
                 F(F(w=3, h=20, r=2, fill="accent-set/fill"), Tx("Meeting notes", 13, "text/primary", "Medium", w="fill", lines=1), Tx("32s", 11, "text/tertiary"), d="h", gap=8, pad=[0, 10, 0, 4], h=36, w="fill", r=6,
                   fill="accent-set/selected", cross="center"),
                 F(Tx("Wi-Fi at home", 13, "text/primary", w="fill"), d="h", pad=[0, 10, 0, 10], h=32, w="fill", r=6, fill="bg/surface", stroke="accent-set/ring", sw=2, cross="center"),
                 F(Tx("NEW", 11, "accent-set/on-fill", "Medium"), Tx("py", 11, "accent-set/text", "Medium", mono=True), d="h", gap=8, cross="center"),
                 hline(), num("fill", v("accent/fill")), num("text on fill", v("accent/on-fill")), num("accent text", v("accent/text")), num("selected row", v("bg/selected")),
                 hline(), num("text on fill", r("accent/on-fill", "accent/fill") + " : 1"), num("accent text on window", r("accent/text", "bg/window") + " : 1"), num("accent text on selected", r("accent/text", "bg/selected") + " : 1"),
                 num("tertiary text on selected", r("text/tertiary", "bg/selected") + " : 1"), num("focus ring on window", r("focus/ring", "bg/window") + " : 1"), num("fill on sidebar", r("accent/fill", "bg/sidebar") + " : 1"),
                 name=f"Accent/{a} {m}", d="v", gap=10, pad=16, w=236, fill="bg/window", stroke="border/subtle", r=10, mode=m, amode=f"{a} {m}")
    rows = [F(Tx(m, 14, "text/primary", "Semi Bold"), F(*[cardfor(a, m) for a in ACCENTS], d="h", gap=12), d="v", gap=10) for m in ("Light", "Dark")]
    ui.board("00-05-accents", F(Tx("Accent colours (Settings → Appearance → Accent color). They apply to the Default colour theme, in Light and in Dark. Text needs 4.5 : 1, controls 3 : 1.", 13, "text/primary", w=1400, lh=18),
                                *rows, d="v", gap=18), est=(1700, 1200), cross="min")


# ---------------------------------------------------------------- 01 history
def hist_rows(sel=4, foc=None, hints=False, n=9, short=False):
    data = [
        ("secret", "GitHub token", "10 min ago", dict(pinned=True, masked=True)),
        ("text", "Order #48213 — tracking 1Z999AA10123456784", "1 d ago", dict(pinned=True)),
        ("secret", "Bank card", "just now", dict(masked=True)),
        ("text", "Meeting notes: move the launch review to Thursday 3pm and invite the design team.", "32s ago", {}),
        ("code", "import json…", "2 min ago", dict(lang="py")),
        ("link", "https://example.com/docs/getting-started", "1 min ago", {}),
        ("image", L("Picture {} × {}", 320, 200), "4 min ago", {}),
        ("temp", L("Card number") + "  •••• 1111", "", dict(ring="40s")),
        ("color", "#4078FF", "6 min ago", {}),
    ][:n]
    times = {"10 min ago": L("{} min ago", 10), "1 d ago": L("one|{} d ago", 1).split("|")[-1], "just now": L("just now"), "32s ago": L("{}s ago", 32),
             "2 min ago": L("{} min ago", 2), "1 min ago": L("{} min ago", 1), "4 min ago": L("{} min ago", 4), "6 min ago": L("{} min ago", 6)}
    out = [overline(L("PINNED"), 2, "kind/pinned")]
    for i, (k, t, tm, kw) in enumerate(data, 1):
        if i == 3:
            out.append(overline(L("RECENT"), 16))
        note = {"secret": f"{t}, secret, row {i}", "temp": f"{L('Hidden item')}, {L('Card number')}, row {i}"}.get(k, f"{t[:40]}, row {i}")
        out.append(row(i, k, t, times.get(tm, tm), sel=i == sel, foc=i == foc, key=f"⌘{i}" if hints else None, note=note, **kw))
    return out


def search(q="", hints=False, foc=False, auto_paste=True):
    ph = L("Search history   ·   ↑ ↓ move   ·   Enter to paste").split("·")[0].strip()
    tr = F(Ic("x", "text/secondary"), d="h", w=24, h=24, r=12, main="center", cross="center", note=L("Clear search") + ", button") if q else (ui.hint("⌘F") if hints else keys("⌘F"))
    return field(q, ph, icon="search", trail=tr, foc=foc, note=L("Search history") + ", search field")


def list_col(*rows, q="", hints=False, banner=None, foc_search=False, w="fill", head=None, filt_btn=None, auto_paste=True):
    hintline = L("Search history   ·   ↑ ↓ move   ·   Enter to paste").split("·", 1)[-1].strip() if auto_paste else L("Search history   ·   ↑ ↓ move   ·   Enter to copy").split("·", 1)[-1].strip()
    return F(banner, F(search(q, hints, foc_search), filt_btn, d="h", gap=8, w="fill"), F(Tx(hintline, 11, "text/tertiary", w="fill", lines=1), d="h", pad=[0, 2, 0, 2], w="fill"), head,
             F(*rows, name="History list", d="v", gap=2, w="fill", h="fill", clip=True), name="List column", d="v", gap=8, pad=[12, 12, 0, 12], w=w, h="fill")


def kv(pairs, lw=84):
    return F(*[F(Tx(k, 12, "text/tertiary", w=lw), Tx(v, 12, "text/primary", w="fill", lh=17), d="h", gap=10, w="fill") for k, v in pairs],
             name="Details", d="v", gap=8, w="fill")


COMPACT = [False]


def actions(hints=False, pinned=False, paste="Paste", extra_more=None, foc=None):
    h = (lambda k: k) if hints else (lambda k: None)
    return F(btn(L(paste), "primary", key=h("⏎"), note=L("Copy, step aside and paste into the app you were using")),
             icon_btn("copy", note=L("Copy only")) if COMPACT[0] else btn(L("Copy only"), key=h("⌘⏎"), note=L("Copy it without pasting")),
             icon_btn("pin", note=L("Unpin") if pinned else L("Pin"), key=h("⌘P"), c="kind/pinned" if pinned else None), icon_btn("more", note=L("More actions")), extra_more, sp(),
             icon_btn("trash", "danger", note=L("Delete"), key=h("⌘⌫")), name="Actions", d="h", gap=8, w="fill", cross="center")


def content_box(*kids, h=None, pad=12):
    return F(*kids, name="Content", d="v", gap=4, pad=pad, w="fill", h=h, r=8, fill="bg/window", stroke="border/subtle", clip=True)


def detail(kind="text", hints=False, w=340, more=None):
    hd = lambda t, *b, k=kind: F(tile(k), Tx(t, 16, "text/primary", "Semi Bold", w="fill", lines=1), *b, d="h", gap=8, w="fill", cross="center")
    today = L("Today {}", "10:18")
    if kind == "text":
        body = [hd(L("Text")), actions(hints), content_box(Tx("Meeting notes: move the launch review to Thursday 3pm and invite the design team.", 12, mono=True, w="fill", lh=18)),
                kv([(L("Copied"), today), (L("Used"), L("not yet")), (L("Size"), f"{L('{} characters', 81)} · {L('{} words', 14)} · {L('{} line', 1)}"), (L("Application"), "Notes")])]
    elif kind == "code":
        code = [("import", " json"), None, ("def", " load_settings(path):"), ("#", "    # Read the settings file"), ("with", "     open(path) as f:"), ("", "        data = json.load(f)"),
                ("return", "     data.get(", '"theme"', ', ', '"dark"', ")"), None, ("", 'print(load_settings(', '"settings.json"', "))")]
        lines = []
        for ln in code:
            if ln is None:
                lines.append(Tx(" ", 12, mono=True))
            elif ln[0] == "#":
                lines.append(Tx(ln[1], 12, "code/comment", mono=True))
            else:
                parts = [Tx(("    " if ln[0] in ("with", "return") else "") + ln[0], 12, "code/keyword", mono=True)] if ln[0] else []
                for j, s in enumerate(ln[1:]):
                    parts.append(Tx(s.replace("     ", " ", 1) if j == 0 and ln[0] in ("with", "return") else s, 12, "code/string" if s.startswith('"') else "text/primary", mono=True))
                lines.append(F(*parts, d="h"))
        body = [hd(L("Code"), badge("Python", "accent")), actions(hints),
                F(Tx(L("code|Language").split("|")[-1], 12, "text/tertiary"), select("Python", note="Language, pop-up button, Python (Plain text is the first choice, ⌘E)"), btn(L("Format"), icon="code", key="⇧⌘F" if hints else None),
                  d="h", gap=8, w="fill", cross="center"),
                content_box(*lines), kv([(L("Copied"), L("Today {}", "10:16")), (L("Used"), L("not yet")), (L("Size"), f"{L('{} characters', 196)} · {L('{} words', 20)} · {L('{} lines', 9)}"), (L("Application"), "Terminal")])]
    elif kind == "image":
        pic = F(name="Picture", d="h", w="fill", h=180, r=6)
        pic["p"]["fills"] = [{"type": "linearGradient", "stops": ["#3D7BFF", "#B05CF0", "#FF9A57"]}]
        del pic["p"]["fill"]
        body = [hd(L("Picture")), actions(hints), content_box(pic, pad=8),
                F(Tx(L("Name"), 12, "text/tertiary", w=84), field(L("Picture {} × {}", 320, 200), note=L("Name") + ", text field"), d="h", gap=10, w="fill", cross="center"),
                kv([(L("Copied"), L("Today {}", "10:14")), (L("Used"), L("{} times", 2)), (L("Dimensions"), L("{} × {} pixels", 320, 200)), (L("Size"), "48 KB"), (L("Application"), "Preview")])]
    elif kind == "color":
        body = [hd("#4078FF", badge(L("Color"), "neutral")), actions(hints),
                content_box(F(name="Swatch", d="h", w="fill", h=72, r=6, fill="#4078FF", stroke="border/control"), Tx("#4078FF", 13, mono=True), Tx("rgb(64, 120, 255)", 12, "text/secondary", mono=True), Tx("hsl(222, 100%, 63%)", 12, "text/secondary", mono=True)),
                kv([(L("Copied"), L("Today {}", "10:12")), (L("Used"), L("not yet")), (L("Size"), f"{L('{} characters', 7)} · {L('{} word', 1)} · {L('{} line', 1)}"), (L("Application"), "Figma")])]
    elif kind == "temp":
        bar = F(F(d="h", w=118, h=4, r=2, fill="kind/temporary"), d="h", w="fill", h=4, r=2, fill="kind/temporary-bg")
        body = [hd(L("Card number"), badge(L("item|Temporary").split("|")[-1], "temporary")),
                F(F(Ic("timer", "kind/temporary"), Tx(L("Removes itself in {}", "40s"), 12, "kind/temporary", "Medium"), d="h", gap=6, cross="center"), bar, d="v", gap=6, w="fill",
                  note="Removes itself in 40 seconds, progress"),
                actions(hints, extra_more=None),
                content_box(F(Tx("••••  ••••  ••••  1111", 13, mono=True, w="fill"), btn(L("Show"), icon="eye", key="⌘I" if hints else None, note=L("Show") + ", button"), d="h", gap=8, w="fill", cross="center")),
                F(btn(L("Keep it (not temporary)"), raw=True, key="⌘T" if hints else None), btn(L("Save to Secrets…"), icon="lock"), d="h", gap=8, w="fill", wrap=True),
                kv([(L("Copied"), today), (L("Used"), L("not yet")), (L("Application"), "Safari")]),
                note_text(L("These temporary items stay in memory only: they are never saved to disk."))]
    else:  # secret
        body = [hd("Bank card", badge("Secret", "secret")), actions(hints),
                content_box(F(Tx("••••••••••••", 13, mono=True, w="fill"), btn(L("Show"), icon="eye", key="⌘I" if hints else None), d="h", gap=8, w="fill", cross="center")),
                F(btn(L("Open in Secrets"), icon="external", key="⌘O" if hints else None), btn(L("Remove from history"), raw=True), d="h", gap=8, w="fill", wrap=True),
                kv([(L("Saved on"), today), (L("Used"), L("not yet")), (L("Stored in"), L("your macOS Keychain") if lib.OS == "mac" else L("Windows Credential Manager") if lib.OS == "win" else L("your system keyring (Secret Service)"))]),
                note_text(L("The secret itself stays saved in Secrets") + ". " + L("When you copy a secret it never enters the history."))]
    return F(*body, more, name="Detail panel", d="v", gap=12, pad=16, w=w, h="fill", fill=ui.surface(), stroke="border/subtle", sides="l", clip=True)


def history(sel=4, kind="text", **kw):
    return ui.app("history", list_col(*hist_rows(sel)), detail(kind), **kw)


def history_page():
    ui.new_page("01 History")
    ui.screen("01-01-history-text", history(4, "text"))
    ui.screen("01-02-history-code", history(5, "code"))
    ui.screen("01-03-history-image", history(7, "image"))
    ui.screen("01-04-history-colour", history(9, "color"))
    ui.screen("01-05-history-temporary", history(8, "temp"))
    ui.screen("01-06-history-secret", history(3, "secret"))


