"""Writes the FigCraft command script for the whole ClipCraft "Slate" design.

Entry point: main.py (see run.sh). This file holds setup, components, the design-system
boards and the History building blocks.
"""
import json
import sys

import lib
from lib import F, Tx, Ic, El, Inst, sp, hline, vline, L, LP, K, cmd, emit, component, ago, NB
from tokens import T, THEMES, ratio, ACCENTS, accent_value
import ui
from ui import *

STYLE_MAP = lib.STYLE_MAP
OSES = ["macOS", "Windows", "GNOME", "KDE"]
METRICS = {"space/0.5": 2, "space/1": 4, "space/2": 8, "space/3": 12, "space/4": 16, "space/5": 20, "space/6": 24, "space/8": 32,
           "radius/bar": 2, "radius/badge": 4, "radius/control": [6, 4, 6, 4], "radius/card": 8, "radius/dialog": 12, "radius/full": 999,
           "size/control": 32, "size/row": 40, "size/row-compact": 32, "size/row-spacious": 48, "size/status-bar": 32,
           "size/sidebar": 224, "size/rail": 52, "size/panel": 340, "size/dialog": 400, "size/dialog-wide": 480, "size/icon": 16, "size/text-min": 11,
           "stroke/hairline": 1, "stroke/focus": 2, "motion/fast": 90, "motion/base": 140, "motion/slow": 220}
MOTION = [("Hover, press", "fill cross-fade", "fast 90 ms"), ("Selection (row, sidebar)", "fill and bar fade; no slide", "fast 90 ms"),
          ("Detail panel content", "cross-fade", "fast 90 ms"), ("Sidebar group opens", "height", "base 140 ms"),
          ("Banner, in-place confirm", "height + fade", "base 140 ms"), ("Toast", "fade + 8 pt rise in; fade out; a new toast replaces, never stacks", "base in, fast out"),
          ("Rail collapse (208 → 52)", "width; labels fade in the first 90 ms", "slow 220 ms"),
          ("Shortcut strip and badges", "appear after a 300 ms hold; the strip overlays the list, never resizes it", "fade, fast 90 ms"),
          ("Countdown bar", "linear width; one colour change in the last 10 s; no pulse", "linear"),
          ("Moving grid", "slow drift; still under Reduce motion", "—"),
          ("Reduce motion", "every duration 0 except opacity at 90 ms; grid still; countdown steps once per second", "—")]


def setup():
    cmd("file.rename", name="ClipCraft Slate")
    cmd("variable.createCollection", name="Theme", modes=THEMES)
    for k, v in T.items():
        cmd("variable.create", collection="Theme", name=k, type="color", values=dict(zip(THEMES, v)))
    amodes = [f"{a} {m}" for a in ACCENTS for m in ("Light", "Dark")]
    cmd("variable.createCollection", name="Accent", modes=amodes)
    for key in ("accent/fill", "accent/on-fill", "accent/text", "bg/selected", "focus/ring"):
        cmd("variable.create", collection="Accent", name="accent-set/" + key.split("/")[1], type="color",
            values={f"{a} {m}": accent_value(key, a, m) for a in ACCENTS for m in ("Light", "Dark")})
    cmd("variable.createCollection", name="Metrics", modes=OSES)
    for k, v in METRICS.items():
        cmd("variable.create", collection="Metrics", name=k, type="number", values=dict(zip(OSES, v if isinstance(v, list) else [v] * 4)))
    for (size, wt, mono), name in STYLE_MAP.items():
        cmd("style.create", type="text", name=name, value={"fontFamily": lib.MONO if mono else lib.FONT, "fontStyle": wt, "fontSize": size,
                                                           "lineHeight": lib.MONO_LINE if mono else lib.LINE[size]})
    for name, value in lib.SHADOWS.values():
        cmd("style.create", type="effect", name=name, value=value)
        cmd("style.bind", style=name, field="effects/0/color", variable="shadow/color")
    cmd("annotation.addCategory", name="Accessible name")


def finish():
    """Bind what the frames use to the tokens: text styles, elevation styles, spacing and radius variables."""
    for name, ids in lib.STYLE_IDS.items():
        cmd("style.apply", ids=ids, style=name)
    for name, ids in lib.ESTYLE.items():
        cmd("style.apply", ids=ids, style=name)
    for (field, var), ids in lib.BIND.items():
        cmd("variable.bind", ids=ids, field=field, variable=var)
    for ref, label in lib.NOTES:
        cmd("annotation.add", id={"$ref": ref}, label=label, category="Accessible name")


def components():
    ui.new_page("Components", first=True)
    pos = [0, 0]

    def add(key, name, node, dx=200):
        component(name, node)
        lib.COMP[key] = emit(node, None, pos[0], pos[1])
        pos[0] += dx
        return lib.COMP[key]

    # Button: one component set, Kind x State (Default, Hover, Pressed, Focus, Disabled).
    refs = []
    for kind in ui.BTN:
        for state in ui.BTN_STATES:
            b = ui.btn_frame("Button", kind, state)
            b["label"]["prop"] = "Label"
            refs.append({"$ref": add(f"Button/{kind}/{state}", f"Kind={kind.replace('-', ' ').capitalize()}, State={state}", b, 140)})
        pos[0], pos[1] = 0, pos[1] + 60
    cmd("component.combineVariants", ids=refs)
    for name, ons in (("Toggle", (True, False)), ("Checkbox", (True, False)), ("Radio", (True, False))):
        pos[0], pos[1] = 0, pos[1] + 60
        for on in ons:
            if name == "Toggle":
                n = F(El(14, "accent/on-fill"), d="h", pad=[0, 4, 0, 4], w=36, h=20, r="full", fill="accent/fill", main="max", cross="center") if on else \
                    F(El(12, "border/control"), d="h", pad=[0, 4, 0, 4], w=36, h=20, r="full", fill="bg/surface", stroke="border/control", main="min", cross="center")
            elif name == "Checkbox":
                n = F(Ic("check", "accent/on-fill", sw=1.75), d="h", w=18, h=18, r="badge", fill="accent/fill", main="center", cross="center") if on else \
                    F(d="h", w=18, h=18, r="badge", fill="bg/surface", stroke="border/control", sw=1.5)
            else:
                n = F(El(8, "accent/on-fill"), d="h", w=18, h=18, r="full", fill="accent/fill", main="center", cross="center") if on else \
                    F(d="h", w=18, h=18, r="full", fill="bg/surface", stroke="border/control", sw=1.5)
            add(f"{name}/{'On' if on else 'Off'}", f"{name}/{'On' if on else 'Off'}", n, 80)
    pos[0], pos[1] = 0, pos[1] + 60
    t = Tx("⌘", 11, "text/secondary", "Medium")
    t["prop"] = "Label"
    add("Keycap", "Keycap", F(t, d="h", pad=[0, 4, 0, 4], h=20, r="badge", fill="bg/hover", main="center", cross="center", minw=20))


# ---------------------------------------------------------------- 00 design system
def card(title, *kids, w=None, d="v", gap=12, mode=None):
    return F(Tx(title, 15, "text/primary", "Semi Bold"), F(*kids, name="Specimens", d=d, gap=gap, w="fill" if w else None, cross="center" if d == "h" else None, wrap=d == "h" and bool(w)),
             name=title, d="v", gap=12, pad=20, w=w, r="dialog", fill="bg/window", mode=mode)


def design_system():
    ui.new_page("00 Design system")
    cols = []
    for th in THEMES:
        i = THEMES.index(th)
        rows = [F(F(name="swatch", w=32, h=20, r="badge", fill=k, stroke="border/subtle"), Tx(k, 11, "text/primary", w="fill", lines=1),
                  Tx(v[i][:9], 11, "text/tertiary"), name="Token", d="h", gap=8, w="fill", cross="center") for k, v in T.items() if k != "desktop"]
        cols.append(F(Tx(th, 15, "text/primary", "Semi Bold"), *rows, name=th, d="v", gap=4, pad=16, w=272, r="dialog", fill="bg/window", mode=th))
    ui.board("00-01-colour-tokens", F(*cols, d="h", gap=16), est=(1900, 1300), mode="Light")

    sample = "Clipboard history, snippets and secrets — Histórico 0123"
    type_rows = [F(Tx(f"{n}  ·  {s} / {lib.MONO_LINE if m else lib.LINE[s]}", 11, "text/tertiary", w=200), Tx(sample, s, "text/primary", wt, mono=m), name=n, d="h", gap=16, cross="center")
                 for (s, wt, m), n in STYLE_MAP.items()]
    use = [("Title 20 / 28", "the page title, once per screen"), ("Heading 15 / 20", "group and panel titles, dialog titles, empty-state titles"),
           ("Body 13 / 18", "everything you read or press; Medium for buttons and the current sidebar item"),
           ("Label 12 / 16", "field labels, helper text (text/secondary), metadata"), ("Caption 11 / 14", "timestamps, counts, units, keycaps (text/tertiary)"),
           ("Mono 12 / 18", "code, colour codes, shown secrets, {date} templates, regex fields. Never prose.")]
    space = [F(F(w=v, h=16, r="bar", fill="accent/fill"), Tx(f"{n.split('/')[1]}  ·  {v}", 11, "text/secondary"), name=n, d="h", gap=8, cross="center") for v, n in lib.SPACE.items()]
    radii = [F(F(w=56, h=40, r=n, fill="bg/surface", stroke="border/control"), Tx(n if r == 999 else f"{n} {r}", 11, "text/secondary"), name=n, d="v", gap=8, cross="center")
             for n, r in lib.RADII.items()]
    sizes = [F(F(Tx(n, 11, "text/secondary"), d="h", w=216, h=hh, pad=[0, 8, 0, 8], r="control", fill="bg/surface", stroke="border/control", main="center", cross="center"), Tx(f"{hh} pt", 11, "text/tertiary"), name=n, d="h", gap=8, cross="center")
             for n, hh in (("control, status bar, compact row", 32), ("list row (window and pop-up)", 40), ("row, spacious", 48))]
    elev = [F(F(Tx(n, 11, "text/secondary"), d="h", w=120, h=56, r="card", fill="bg/raised", main="center", cross="center", shadow=k), name=n, d="v", pad=16) for k, n in (("card", "Card 0 1 2"), ("pop", "Pop-over 0 8 24"), ("window", "Window 0 16 40"))]
    fonts = [Tx(s, 12, "text/secondary", w=560) for s in (
        "Interface font: Inter (bundled, OFL) so the three systems look the same; falls back to the system font: SF Pro (macOS), Segoe UI Variable (Windows), Cantarell / Noto Sans (Linux).",
        "Monospace: Menlo (macOS), Cascadia Mono / Consolas (Windows), DejaVu Sans Mono (Linux). Mono marks code and exact strings only.",
        "Numbers that line up in a column (row index, times, counts) use Inter's tabular figures.",
        "Smallest text is 11 pt (captions, keycaps). Body text is 13 pt. Nothing is drawn below 11 pt.")]
    ui.board("00-02-type-space-radius",
             F(card("Type: five steps, nine styles", *type_rows), card("Where each step is used", *[F(Tx(a, 12, "text/primary", "Medium", w=120), Tx(b, 12, "text/secondary", w=520), d="h", gap=16) for a, b in use]),
               F(card("Spacing (bound as space/*)", *space), card("Radii (radius/*; control is 4 on Windows and KDE)", *radii, d="h"), d="h", gap=16),
               F(card("Heights", *sizes), card("Elevation (colour bound to shadow/color; none in High contrast)", *elev, d="h", gap=8), d="h", gap=16),
               card("Fonts and fallbacks", *fonts), d="v", gap=16), est=(1200, 1500))

    def states():
        col_ = lambda t, *k: F(Tx(t, 11, "text/tertiary", "Medium"), *k, name=t, d="v", gap=8, w=150)
        cells = []
        for st in ui.BTN_STATES:
            cells.append(col_(st, Inst(f"Button/primary/{st}", Label=L("Paste")), Inst(f"Button/secondary/{st}", Label=L("Copy only")),
                              icon_btn("trash", "danger" if st in ("Hover", "Focus") else "secondary", foc=st == "Focus", note=L("Delete")),
                              field("Wi-Fi", w=140, foc=st == "Focus") if st != "Hover" else field("Wi-Fi", w=140),
                              F(row(1, "text", "Notes", ago(32, "s"), hover=st == "Hover", sel=st == "Pressed", foc=st == "Focus", slots=False), d="v", pad=2, w=150, name="Row holder", op=0.45 if st == "Disabled" else None),
                              F(nav_item("history", L("History"), "current" if st == "Pressed" else None, hover=st == "Hover", foc=st == "Focus"), d="v", pad=2, w=150, name="Item holder", op=0.45 if st == "Disabled" else None)))
        return cells

    def specimens(mode):
        return F(
            Tx(mode, 15, "text/primary", "Semi Bold"),
            card("Buttons: one filled accent button per window; delete is a neutral icon at rest", btn(L("Paste"), "primary"), btn(L("Copy only")), btn(L("New snippet"), icon="plus"), btn(L("More actions"), chev=True),
                 icon_btn("pin", note=L("Pin")), icon_btn("more", note=L("More actions")), icon_btn("trash", note=L("Delete")), btn(L("Clear everything"), "danger-fill"), d="h", w=640, gap=8),
            card("States (Default, Hover, Pressed / selected, Focus, Disabled)", *states(), d="h", w=640, gap=12),
            card("Fields", field(ph=L("Search history"), icon="search", trail=Tx(K("⌘F"), 12, "text/tertiary"), w=280), select(L("At the pointer"), w=170), num("50"), field("^\\d{6", w=140, mono=True, bad=True),
                 d="h", w=640, gap=12),
            card("Choices", toggle(True), toggle(False), check(L("Number the items"), True, w=None), check(L("Start numbering at 0"), False, w=None), radio(L("Exact"), True, w=None),
                 radio(L("Fuzzy"), False, w=None), seg([L("Light"), L("Dark")], 0), seg(["History", "Snippets"], 0, icons=["history", "snippets"]), d="h", w=640, gap=16),
            card("Badges, keycaps, shortcut badge, status lines", badge(L("item|Pinned").split("|")[-1], "pinned"), badge("Temporary", "temporary"), badge("Secret", "secret"), badge("py"), badge(L("NEW"), "new"),
                 keys("⌘⇧V"), ui.hint("⌘P"), F(status("danger", L("This can't be undone.")), status("ok", L("Allowed to paste into other apps"), tc="text/primary"), status("info", L("Automatic update checks are off.")), d="v", gap=4, w=300), d="h", w=640, gap=12),
            card("Sidebar and rows", F(nav_item("history", L("History"), "open"), nav_item("rows", L("All"), "current", 18, indent=16), nav_item("text", L("Text"), None, 14, indent=16, hover=True), nav_item("lock", "Secrets", None, 3),
                   nav_item("settings", L("Settings"), dot=True), d="v", gap=2, w=200),
                 F(overline(L("PINNED")), row(1, "secret", "GitHub token", ago(10, "min"), pinned=True, masked=True), row(2, "text", "Meeting notes: move the launch review", ago(32, "s"), sel=True),
                   row(3, "code", "import json…", ago(2, "min"), lang="py"), row(4, "image", "Picture 320 × 200", ago(4, "min"), foc=True), row(5, "temp", "Card number •••• 1111", ring=ago(40, "s")), d="v", gap=2, pad=2, w=420),
                 d="h", w=640, gap=16),
            card("Banner, menu, toasts, dialog", F(banner("paused", L("Paused. New copies aren't saved."), L("Resume")), banner("warn", L("macOS is blocking paste. Items are copied; press ⌘V yourself."), L("Fix…"), more=[]), d="v", gap=8, w=600),
                 menu([(L("Save to Secrets…"), K("⌘S"), "lock"), (L("Make temporary"), K("⌘T"), "timer"), (L("Add to snippets"), None, "sub sel snippets"), "sep", (L("Delete"), K("⌘⌫"), "danger trash")], w=232),
                 F(toast("success", L("Copied")), toast("error", L("Couldn't reach the clipboard")), toast("undo", L("Deleted"), L("Undo"), "⌘Z"), d="v", gap=8),
                 dialog(L("Clear history?"), note_text(L("This removes what you copied. Pinned items can stay."), "text/primary", 13), cancel=btn(L("Cancel")), confirm=btn(L("Clear history"), "danger-fill"), w=400),
                 d="h", w=640, gap=16),
            name="Components / " + mode, d="v", gap=16, pad=24, r="dialog", fill="bg/sidebar", mode=mode)

    ui.board("00-03-components", F(specimens("Light"), specimens("Dark"), d="h", gap=24), est=(1600, 1900))
    ui.board("00-04-icons", card("Line icons: 16 pt box, 1.5 pt stroke (24 pt in empty states is the same drawing). Icons → Emoji keeps today's emoji glyphs unchanged.",
                                 *[F(Ic(n, "text/primary"), Tx(n, 11, "text/tertiary"), name=n, d="v", gap=8, w=72, cross="center") for n in lib.ICONS], d="h", w=880, gap=12), est=(1100, 800))
    accent_board()
    motion = [F(Tx(a, 12, "text/primary", "Medium", w=200), Tx(b, 12, "text/secondary", w=460), Tx(c, 12, "text/secondary", w=140), name="Motion/" + a, d="h", gap=16) for a, b, c in MOTION]
    toks = F(*[F(Tx(n, 12, "text/primary", "Medium"), Tx(v, 12, "text/secondary"), name=n, d="v", gap=2, pad=12, w=200, r="card", fill="bg/surface") for n, v in
               (("motion/fast", "90 ms"), ("motion/base", "140 ms"), ("motion/slow", "220 ms"), ("easing", "cubic-bezier(0.2, 0, 0, 1) for enter and move; linear for the countdown"))], d="h", gap=12)
    ui.board("00-06-motion", card("Motion: three durations, one easing", toks, F(Tx("What moves", 11, "text/tertiary", "Medium", w=200), Tx("How", 11, "text/tertiary", "Medium", w=460), Tx("Timing", 11, "text/tertiary", "Medium", w=140), d="h", gap=16), *motion),
             est=(1100, 700))


def accent_board():
    """The seven accents of Settings → Appearance, in Light and Dark, with their contrast. The badges are
    built by the same badge() the screens use, bound to the accent set."""
    def cardfor(a, m):
        v = lambda k: accent_value(k, a, m)
        r = lambda fg, bg: f"{ratio(v(fg), v(bg)):.2f}"
        num_ = lambda label, val: F(Tx(label, 11, "text/tertiary", w="fill"), Tx(val, 11, "text/primary"), name=label, d="h", w="fill")
        return F(F(El(12, "accent-set/fill"), Tx(a, 15, "text/primary", "Semi Bold"), d="h", gap=8, cross="center"),
                 F(F(Tx(L("Paste"), 13, "accent-set/on-fill", "Medium"), name="Button/primary", d="h", pad=[0, 12, 0, 12], h=32, r="control", fill="accent-set/fill", cross="center"),
                   F(El(14, "accent-set/on-fill"), name="Toggle/On", d="h", pad=[0, 4, 0, 4], w=36, h=20, r="full", fill="accent-set/fill", main="max", cross="center"),
                   F(Ic("check", "accent-set/on-fill", sw=1.75), name="Checkbox/On", d="h", w=18, h=18, r="badge", fill="accent-set/fill", main="center", cross="center"),
                   Tx(L("Change"), 13, "accent-set/text", "Medium", deco="underline"), name="Fills", d="h", gap=12, cross="center"),
                 F(F(name="Selection bar", w=3, h=16, r="bar", fill="accent-set/fill"), Tx("Meeting notes", 13, "text/primary", w="fill", lines=1), Tx(ago(32, "s"), 11, "text/tertiary"), name="List row", d="h", gap=8, pad=[0, 8, 0, 4], h=40, w="fill", r="control",
                   fill="accent-set/selected", cross="center"),
                 F(F(Tx("Wi-Fi at home", 13, "text/primary", w="fill"), name="Field (focus)", d="h", pad=[0, 8, 0, 8], h=32, w="fill", r="control", fill="bg/surface", stroke="accent-set/ring", sw=2, salign="outside", cross="center"), d="h", pad=2, w="fill", name="Ring holder"),
                 F(badge(L("NEW"), "new", fill="accent-set/fill", tc="accent-set/on-fill"), badge("py", "accent", fill="accent-set/selected", tc="accent-set/text"), name="Badges", d="h", gap=8, cross="center"),
                 hline(), num_("fill", v("accent/fill")), num_("text on fill", v("accent/on-fill")), num_("accent text", v("accent/text")), num_("selected row", v("bg/selected")),
                 hline(), num_("text on fill", r("accent/on-fill", "accent/fill") + " : 1"), num_("accent text on window", r("accent/text", "bg/window") + " : 1"), num_("accent text on selected", r("accent/text", "bg/selected") + " : 1"),
                 num_("tertiary text on selected (≥ 5.0)", r("text/tertiary", "bg/selected") + " : 1"), num_("control border on selected (≥ 3.3)", r("border/control", "bg/selected") + " : 1"),
                 num_("focus ring on window", r("focus/ring", "bg/window") + " : 1"), num_("fill on sidebar", r("accent/fill", "bg/sidebar") + " : 1"),
                 name=f"Accent/{a} {m}", d="v", gap=8, pad=16, w=248, fill="bg/window", r="dialog", mode=m, amode=f"{a} {m}")
    rows = [F(Tx(m, 15, "text/primary", "Semi Bold"), F(*[cardfor(a, m) for a in ACCENTS], d="h", gap=12), name=m, d="v", gap=12) for m in ("Light", "Dark")]
    ui.board("00-05-accents", F(Tx("Accent colors (Settings → Appearance → Accent color). They apply to the Light and Dark themes. Text needs 4.5 : 1, controls 3 : 1; on the selected row the targets are 5.0 and 3.3.", 13, "text/primary", w=1400),
                                *rows, d="v", gap=24), est=(1800, 1300), cross="min")


# ---------------------------------------------------------------- 01 history
MEETING = "Meeting notes: move the launch review to Thursday 3pm and invite the design team."
ORDER = "Order #48213 — tracking 1Z999AA10123456784"


def hist_data():
    return [
        ("secret", L("GitHub token"), ago(10, "min"), dict(pinned=True, masked=True), None),
        ("text", L(ORDER), ago(1, "d"), dict(pinned=True), "Mail"),
        ("secret", L("Bank card"), L("now"), dict(masked=True), None),
        ("text", L(MEETING), ago(32, "s"), {}, "Notes"),
        ("code", "import json…", ago(2, "min"), dict(lang="py"), "Terminal"),
        ("link", "https://example.com/docs/getting-started", ago(1, "min"), {}, "Safari"),
        ("image", L("Picture {} × {}", 320, 200), ago(4, "min"), {}, "Preview"),
        ("temp", L("Card number") + "  •••• 1111", "", dict(ring=ago(40, "s")), None),
        ("color", "#4078FF", ago(6, "min"), {}, "Figma"),
    ]


def hist_rows(sel=4, foc=None, hints=False, n=9, apps=False, heads=True):
    out = [overline(L("PINNED"))] if heads else []
    for i, (k, t, tm, kw, app) in enumerate(hist_data()[:n], 1):
        if i == 3 and heads:
            out.append(overline(L("Recent")))
        note = {"secret": f"{t}, secret, row {i}", "temp": f"{L('Hidden item')}, {L('Card number')}, row {i}"}.get(k, f"{t[:40]}, row {i}")
        out.append(row(i, k, t, tm, sel=i == sel, foc=i == foc, key=hints, note=note + (", selected" if i == sel else ""), app=app if apps else None, **kw))
    return out


def search(q="", hints=False, foc=False, ph=None):
    ph = ph or L("Search history   ·   ↑ ↓ move   ·   Enter to paste").split("·")[0].strip()
    k = None
    if hints:
        k = ui.hint("⌘F")
    tr = F(Ic("x", "text/secondary"), name="Clear search", d="h", w=24, h=24, r="full", main="center", cross="center", note=L("Clear search") + ", button") if q else (k or Tx(K("⌘F"), 12, "text/tertiary", name="Key hint"))
    return field(q, ph, icon="search", trail=tr, foc=foc, note=L("Search history") + ", search field")


def list_col(*rows, q="", hints=False, banner=None, foc_search=False, w="fill", filt_btn=None, name="History list"):
    """Search, then the list. The list keeps a 2 pt inset so a focused row's ring is whole inside the clip."""
    return F(F(banner, F(search(q, hints, foc_search), filt_btn, name="Search row", d="h", gap=8, w="fill"), name="List header", d="v", gap=8, pad=[0, 2, 0, 2], w="fill"),
             F(*rows, name=name, d="v", gap=2, pad=2, w="fill", h="fill", clip=True), name="List column", d="v", gap=8, pad=[12, 12, 0, 12], w=w, h="fill")


def kv(pairs, lw=104):
    """Metadata: a 104 pt label column and a 12 pt gap, in both languages."""
    return F(*[F(Tx(k, 12, "text/tertiary", w=lw), Tx(v, 12, "text/primary", w="fill"), name="Detail/" + k, d="h", gap=12, w="fill") for k, v in pairs],
             name="Details", d="v", gap=8, w="fill")


COMPACT = [False]


def actions(hints=False, pinned=False, paste="Paste", confirm=False, pin=True, more=True):
    """The one action row: [Paste] primary, [Copy only], pin, more … delete (a neutral icon at rest)."""
    h = (lambda k: k) if hints else (lambda k: None)
    return F(btn(L(paste), "primary", key=h("⏎"), note=L("Copy, step aside and paste into the app you were using")),
             icon_btn("copy", note=L("Copy only")) if COMPACT[0] else btn(L("Copy only"), key=h("⌘⏎"), note=L("Copy it without pasting")),
             icon_btn("pin", note=L("Unpin") if pinned else L("Pin"), key=h("⌘P"), on=pinned) if pin else None,
             icon_btn("more", note=L("More actions")) if more else None, sp(),
             icon_btn("trash", "danger" if confirm else "secondary", note=L("Delete"), key=h("⌘⌫")), name="Actions", d="h", gap=8, w="fill", cross="center")


def content_box(*kids, h=None, pad=12):
    return F(*kids, name="Content", d="v", gap=4, pad=pad, w="fill", h=h, r="card", fill="bg/window", clip=True)


def confirm_box(question, verb):
    """An in-place confirm: the question on its own line, then a right-aligned button row."""
    return F(status("danger", question, tc="text/primary", size=13), F(sp(), *ui.order(btn(L("Cancel")), btn(verb, "danger-fill")), name="Buttons", d="h", gap=8, w="fill"),
             name="Confirm", d="v", gap=12, pad=12, w="fill", r="card", fill="state/danger-bg", note=question + ", confirmation")


def vault():
    return L("your macOS Keychain") if lib.OS == "mac" else L("Windows Credential Manager") if lib.OS == "win" else L("your system keyring (Secret Service)")


def secret_actions(w):
    """Remove from history, then the Open in Secrets link: on one line when both fit the panel (16 pt padding
    each side), otherwise the link goes under the button, so no label is cut in either language."""
    rm, label = L("Remove from history"), L("Open in Secrets")
    link = F(Ic("external", "accent/text"), Tx(label, 13, "accent/text", "Medium", note=label + ", link, " + K("⌘O")),
             name="Open in Secrets", d="h", gap=8, cross="center")
    if 7.0 * len(rm) + 24 + 8 + 16 + 8 + 7.0 * len(label) <= w - 32:
        return F(btn(rm, raw=True), sp(), link, name="Secret actions", d="h", gap=8, w="fill", cross="center")
    return F(btn(rm, raw=True), link, name="Secret actions", d="v", gap=12, w="fill")


def detail(kind="text", hints=False, w=PANEL_W, more=None, name="Detail panel"):
    """One panel spec for the window and the pop-up: padding 16, gap 12, title Heading 15, one metadata vocabulary."""
    hd = lambda t, *b, k=kind: F(tile(k), Tx(t, 15, "text/primary", "Semi Bold", w="fill", lines=1), *b, name="Header", d="h", gap=8, w="fill", cross="center")
    today = L("Today {}", "10:18")
    used = (L("Last used"), L("never")), (L("Times used"), "0")
    if kind == "text":
        body = [hd(L("Text")), actions(hints), content_box(Tx(L(MEETING), 13, w="fill")),
                kv([(L("Copied"), today), *used, (L("Size"), f"{L('{} characters', 81)} · {L('{} words', 14)}"), (L("From"), L("Notes"))])]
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
                lines.append(F(*parts, d="h", name="Code line"))
        body = [hd(L("Code")), actions(hints),
                F(Tx(L("code|Language").split("|")[-1], 12, "text/tertiary"), select("Python", note="Language, pop-up button, Python (Plain text is the first choice, ⌘E)"), sp(),
                  btn(L("Format"), icon="indent", key="⇧⌘F" if hints else None), name="Language", d="h", gap=8, w="fill", cross="center"),
                content_box(*lines), kv([(L("Copied"), L("Today {}", "10:16")), *used, (L("Size"), f"{L('{} characters', 196)} · {L('{} lines', 9)}"), (L("From"), "Terminal")])]
    elif kind == "image":
        pic = F(name="Picture", d="h", w="fill", h=176, r="control")
        pic["p"]["fills"] = [{"type": "linearGradient", "stops": ["#3D7BFF", "#B05CF0", "#FF9A57"]}]
        del pic["p"]["fill"]
        body = [hd(L("Picture")), actions(hints), content_box(pic, pad=8),
                F(Tx(L("Name"), 12, "text/tertiary", w=104), field(L("Picture {} × {}", 320, 200), note=L("Name") + ", text field"), name="Name", d="h", gap=12, w="fill", cross="center"),
                kv([(L("Copied"), L("Today {}", "10:14")), (L("Last used"), L("Today {}", "10:15")), (L("Times used"), "2"), (L("Size"), L("{} × {} pixels", 320, 200) + " · 48 KB"), (L("From"), L("Preview"))])]
    elif kind == "color":
        body = [hd("#4078FF", badge(L("Color"), "neutral")), actions(hints),
                content_box(F(name="Swatch", d="h", w="fill", h=72, r="control", fill="#4078FF"), Tx("#4078FF", 13, mono=True), Tx("rgb(64, 120, 255)", 12, "text/secondary", mono=True), Tx("hsl(222, 100%, 63%)", 12, "text/secondary", mono=True), pad=8),
                kv([(L("Copied"), L("Today {}", "10:12")), *used, (L("Size"), L("{} characters", 7)), (L("From"), "Figma")])]
    elif kind == "temp":
        bar = F(F(d="h", w=116, h=4, r="bar", fill="kind/temporary", name="Time left"), name="Countdown bar", d="h", w="fill", h=4, r="bar", fill="kind/temporary-bg")
        body = [hd(L("Card number"), badge(L("item|Temporary").split("|")[-1], "temporary")),
                F(F(Ic("timer", "kind/temporary"), Tx(L("Removes itself in {}", ago(40, "s")), 12, "kind/temporary", "Medium"), d="h", gap=8, cross="center"), bar, name="Countdown", d="v", gap=8, w="fill",
                  note="Removes itself in 40 seconds, progress"),
                actions(hints),
                content_box(F(Tx("••••  ••••  ••••  1111", 13, w="fill"), btn(L("Show"), icon="eye", key="⌘I" if hints else None, note=L("Show") + ", button"), d="h", gap=8, w="fill", cross="center", name="Hidden value")),
                F(btn(L("Keep"), raw=True, key="⌘T" if hints else None, note=L("Keep") + ", button, tooltip: Stop the countdown and keep this item"), btn(L("Save to Secrets…"), icon="lock"), name="Keep or save", d="h", gap=8, w="fill", wrap=True),
                kv([(L("Copied"), today), *used, (L("From"), "Safari")]),
                note_text(L("These temporary items stay in memory only: they are never saved to disk."))]
    else:  # secret
        body = [hd(L("Bank card"), badge("Secret", "secret")), actions(hints),
                content_box(F(Tx("••••••••••••", 13, w="fill"), btn(L("Show"), icon="eye", key="⌘I" if hints else None), d="h", gap=8, w="fill", cross="center", name="Hidden value")),
                kv([(L("Saved on"), today), *used, (L("Stored in"), vault())]),
                note_text(L("The secret itself stays saved in Secrets") + ". " + L("When you copy a secret it never enters the history.")),
                secret_actions(w)]
    return F(*body, more, name=name, d="v", gap=12, pad=16, w=w, h="fill", fill=ui.surface(), stroke="border/subtle", sides="l", clip=True)


def history(sel=4, kind="text", **kw):
    return ui.app("history", list_col(*hist_rows(sel)), detail(kind), **kw)
