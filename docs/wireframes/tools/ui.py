"""ClipCraft "Slate" components, written once and used by every screen."""
import lib
from lib import F, Tx, Ic, El, Inst, sp, hline, vline, L, K, col

SIMPLE_BTN = {"primary": "Button/Primary", "secondary": "Button/Secondary", "danger": "Button/Danger",
              "danger-fill": "Button/Danger fill"}
BTN = {  # kind: (fill, stroke, text)
    "primary": ("accent/fill", None, "accent/on-fill"),
    "secondary": ("bg/surface", "border/control", "text/primary"),
    "danger": ("bg/surface", "state/danger", "state/danger"),
    "danger-fill": ("state/danger-fill", None, "state/on-danger"),
    "ghost": (None, None, "text/secondary"),
}


FX = [False]   # Glow, Glass panels and Background grid switched on (Settings → Appearance)


def focus(n):
    """The keyboard focus ring: 2 px, outside the control, in focus/ring (with the glow when Glow is on)."""
    n["p"].update(stroke=col("focus/ring"), strokeWeight=2, strokeAlign="outside")
    if FX[0] and "effects" not in n["p"]:
        n["glow"] = True
    return n


def grid(w, h, step=32):
    """Background → Still grid / Moving grid: 1 pt lines every 32 pt, every fourth one stronger."""
    lines = [F(name="grid line", w=1, h=h, fill="fx/grid-major" if i % 4 == 0 else "fx/grid", at=(i * step, 0)) for i in range(1, int(w // step) + 1)]
    lines += [F(name="grid line", w=w, h=1, fill="fx/grid-major" if i % 4 == 0 else "fx/grid", at=(0, i * step)) for i in range(1, int(h // step) + 1)]
    return F(*lines, name="Background grid", w=w, h=h, at=(0, 0))


def hint(keys, at=None):
    """A shortcut badge shown on a control while ⌘ / Ctrl is held (it sits on the control's corner)."""
    return F(Tx(K(keys), 11, "accent/on-fill", "Semi Bold"), name="shortcut badge", d="h", pad=[1, 4, 1, 4], r=4,
             fill="accent/fill", stroke="bg/surface", cross="center", at=at)


def btn(label, kind="secondary", icon=None, key=None, w=None, note=None, raw=False, chev=False, disabled=False):
    if not (icon or key or w or raw or chev or disabled or (FX[0] and kind == "primary")) and kind in SIMPLE_BTN and lib.COMP:
        return Inst(SIMPLE_BTN[kind], note=note, Label=label)
    fill, stroke, tc = BTN[kind]
    t = Tx(label, 13, tc, "Medium", name="Label")
    est = 7.0 * len(label) + 24 + (22 if icon else 0)
    n = F(Ic(icon, tc) if icon else None, t, Ic("chev-d", tc) if chev else None, hint(key, at=(est - 12, -10)) if key else None,
          name="Button/" + kind, d="h", gap=6, pad=[0, 12, 0, 12], h=32, w=w, r=6, fill=fill, stroke=stroke,
          main="center", cross="center", note=note, op=0.45 if disabled else None, glow=FX[0] and kind == "primary")
    n["label"] = t
    return n


def icon_btn(icon, kind="secondary", note=None, key=None, c=None):
    fill, stroke, tc = BTN[kind]
    return F(Ic(icon, c or tc), hint(key, at=(14, -10)) if key else None, name="Icon button/" + icon, d="h", w=32,
             h=32, r=6, fill=fill, stroke=stroke, main="center", cross="center", note=note)


def field(text="", ph=None, w="fill", icon=None, trail=None, h=32, foc=False, mono=False, note=None, lines=1):
    shown = text if text else (ph or "")
    t = Tx(shown, 13 if not mono else 12, "text/primary" if text else "text/tertiary", w="fill", lines=lines, mono=mono,
           lh=18 if lines != 1 else None)
    n = F(Ic(icon, "text/tertiary") if icon else None, t, trail, name="Field", d="h", gap=8,
          pad=[0, 10, 0, 10] if lines == 1 else [8, 10, 8, 10], w=w, h=h, r=6, fill="bg/surface",
          stroke="border/control", cross="center" if lines == 1 else "min", note=note)
    return focus(n) if foc else n


def select(text, w=None, note=None):
    return F(Tx(text, 13, w="fill" if w else None, lines=1 if w else None), Ic("chev-d", "text/secondary"), name="Select",
             d="h", gap=8, pad=[0, 8, 0, 10], w=w, h=32, r=6, fill="bg/surface", stroke="border/control",
             cross="center", note=note)


def num(text, w=56):
    return F(Tx(text, 13, w="fill", align="right", lines=1), name="Number field", d="h", pad=[0, 10, 0, 10], w=w, h=32, r=6,
             fill="bg/surface", stroke="border/control", cross="center")


def toggle(on=True, note=None):
    return Inst("Toggle/On" if on else "Toggle/Off", note=note)


def check(label, on=True, note=None, sub=None, w="fill", c="text/primary"):
    box = Inst("Checkbox/On" if on else "Checkbox/Off")
    lab = Tx(label, 13, c, w="fill" if w == "fill" else None, lh=18)
    body = lab if not sub else F(lab, Tx(sub, 11, "text/tertiary", w="fill", lh=15), d="v", gap=2, w="fill")
    return F(box, body, name="Checkbox", d="h", gap=8, pad=[7, 0, 7, 0], w=w, cross="min" if sub else "center",
             note=note or f"{label}, checkbox, {'on' if on else 'off'}")


def radio(label, on=False, sub=None, w="fill"):
    lab = Tx(label, 13, w="fill" if w == "fill" else None, lh=18)
    body = lab if not sub else F(lab, Tx(sub, 11, "text/tertiary", w="fill", lh=15), d="v", gap=2, w="fill")
    return F(Inst("Radio/On" if on else "Radio/Off"), body, name="Radio", d="h", gap=8, pad=[7, 0, 7, 0], w=w,
             cross="min" if sub else "center", note=f"{label}, radio button, {'selected' if on else 'not selected'}")


def seg(options, sel=0, note=None, w=None):
    kids = []
    for i, o in enumerate(options):
        on = i == sel
        kids.append(F(Tx(o, 13, "text/primary" if on else "text/secondary", "Medium" if on else "Regular"), name="Segment",
                      d="h", pad=[0, 12, 0, 12], h=28, r=5, fill="bg/surface" if on else None,
                      stroke="border/control" if on else None, main="center", cross="center",
                      w="fill" if w else None))
    return F(*kids, name="Segmented control", d="h", gap=2, pad=2, h=32, w=w, r=7, fill="bg/hover", cross="center",
             note=note or f"{options[sel]}, selected, {sel + 1} of {len(options)}")


def chip(label, count=None, on=False, kind=None, foc=False):
    tc = {"pinned": "kind/pinned", "temporary": "kind/temporary", "secret": "kind/secret"}.get(kind, "accent/text")
    bg = {"pinned": "kind/pinned-bg", "temporary": "kind/temporary-bg", "secret": "kind/secret-bg"}.get(kind, "bg/selected")
    n = F(Tx(label, 13, tc if on else "text/secondary", "Medium" if on else "Regular"),
          Tx(str(count), 11, tc if on else "text/tertiary", "Medium") if count is not None else None,
          name="Chip", d="h", gap=6, pad=[0, 12, 0, 12], h=32, r=16, fill=bg if on else None,
          stroke=tc if on else "border/control", main="center", cross="center",
          note=f"{label}, {count} items, {'selected' if on else 'not selected'}")
    return focus(n) if foc else n


def keycap(t):
    return Inst("Keycap", Label=t) if lib.COMP else None


def keys(combo):
    """Keycaps for a shortcut, per system: ⌘ ⇧ V on a Mac, Ctrl Shift V elsewhere."""
    s = K(combo)
    parts = list(s.replace(" ", "")) if lib.OS == "mac" else s.split("+")
    return F(*[keycap(p) for p in parts], name="Shortcut", d="h", gap=3, cross="center")


def badge(text, kind="neutral", mono=False):
    bg, tc = {"pinned": ("kind/pinned-bg", "kind/pinned"), "temporary": ("kind/temporary-bg", "kind/temporary"),
              "secret": ("kind/secret-bg", "kind/secret"), "danger": ("state/danger-bg", "state/danger"),
              "success": ("state/success-bg", "state/success"), "accent": ("bg/selected", "accent/text"),
              "neutral": ("bg/hover", "text/secondary"), "new": ("accent/fill", "accent/on-fill")}[kind]
    return F(Tx(text, 11, tc, "Medium", mono=mono), name="Badge/" + kind, d="h", pad=[0, 6, 0, 6], h=20, r=4, fill=bg,
             cross="center", main="center")


def tile(kind, size=24, swatch=None):
    if kind == "image":
        n = F(name="Thumbnail", w=size, h=size, r=5, stroke="border/subtle")
        n["p"]["fills"] = [{"type": "linearGradient", "stops": ["#3D7BFF", "#B05CF0", "#FF9A57"]}]
        del n["p"]["fill"]
        return n
    if kind == "color":
        return F(name="Color swatch", w=size, h=size, r=5, fill=swatch or "#4078FF", stroke="border/control")
    bg, ic, c = {"text": ("bg/hover", "text", "text/secondary"), "code": ("bg/selected", "code", "accent/text"),
                 "secret": ("kind/secret-bg", "lock", "kind/secret"), "temp": ("kind/temporary-bg", "timer", "kind/temporary"),
                 "snippet": ("bg/selected", "snippets", "accent/text"), "folder": ("bg/hover", "folder", "text/secondary"),
                 "link": ("bg/hover", "external", "text/secondary")}[kind]
    return F(Ic(ic, c), name="Kind/" + kind, d="h", w=size, h=size, r=6, fill=bg, main="center", cross="center")


def row(idx, kind, title, time="", sel=False, pinned=False, lang=None, foc=False, key=None, extra=None, masked=False,
        swatch=None, ring=None, h=40, note=None, app=None, c=None, sub=None):
    tc = c or ("kind/secret" if kind == "secret" else "text/primary")
    n = F(
        F(name="Selection bar", w=3, h=20, r=2, fill="accent/fill" if sel else None, glow=FX[0] and sel),
        (hint(key) if key else Tx(str(idx), 11, "text/tertiary", mono=True, w=16, align="right")) if idx is not None else None,
        app,
        tile(kind, swatch=swatch),
        Tx(title, 13, tc, "Medium" if sel else "Regular", w=None if masked or sub else "fill", lines=1),
        Tx("••••••", 13, "text/tertiary", w="fill", lines=1) if masked else None,
        Tx(sub, 12, "text/tertiary", w="fill", lines=1) if sub else None,
        badge(lang, "accent", mono=True) if lang else None,
        F(Ic("timer", "kind/temporary"), Tx(ring, 11, "kind/temporary", "Medium"), d="h", gap=3, cross="center") if ring else None,
        extra,
        Ic("pin", "kind/pinned", note="Pinned") if pinned else None,
        Tx(time, 11, "text/tertiary") if time else None,
        name="List row", d="h", gap=8, pad=[0, 10, 0, 4], w="fill", h=h, r=6, fill="bg/selected" if sel else None,
        cross="center", note=note)
    return focus(n) if foc else n


def nav_item(icon, label, sel=False, count=None, key=None, dot=False, rail=False, new=False, note=None):
    tc = "accent/text" if sel else "text/secondary"
    if rail:
        return F(Ic(icon, tc), El(6, "accent/fill", at=(24, 5)) if dot else None, name="Nav/" + label, d="h", w=36, h=36,
                 r=6, fill="bg/selected" if sel else None, main="center", cross="center",
                 note=note or f"{label}, tab, {'selected' if sel else 'not selected'}")
    return F(Ic(icon, tc), Tx(label, 13, "text/primary" if sel else "text/secondary", "Medium" if sel else "Regular", w="fill", lines=1),
             badge(L("NEW"), "new") if new else None,
             El(6, "accent/fill") if dot else None,
             hint(key) if key else (Tx(str(count), 11, "text/tertiary") if count is not None else None),
             name="Nav/" + label, d="h", gap=10, pad=[0, 10, 0, 10], w="fill", h=32, r=6,
             fill="bg/selected" if sel else None, cross="center",
             note=note or f"{label}, tab, {'selected' if sel else 'not selected'}")


def overline(label, count=None, c="text/tertiary"):
    return F(Tx(label.upper(), 11, c, "Semi Bold", ls=0.6), hline(),
             Tx(str(count), 11, "text/tertiary") if count is not None else None,
             name="Section header", d="h", gap=8, pad=[0, 10, 0, 10], w="fill", h=28, cross="center")


def menu(items, w=240, native=None, note=None):
    """A pop-up menu. items: 'sep' | ('head', text) | (label, shortcut|None, flags) with flags in
    {'sub','check','danger','sel','off'} or a leading icon name."""
    ih = {"mac": 24, "win": 32, "gnome": 34, "kde": 30}.get(native, 32)
    kids = []
    for it in items:
        if it == "sep":
            kids.append(F(hline(), d="h", pad=[4, 8, 4, 8], w="fill"))
            continue
        if it[0] == "head":
            kids.append(F(Tx(it[1], 11, "text/tertiary", "Semi Bold"), d="h", pad=[0, 10, 0, 10], h=24, w="fill", cross="center"))
            continue
        label, short, flags = (list(it) + [None, ""])[:3]
        flags = flags or ""
        sel = "sel" in flags
        tc = "state/danger" if "danger" in flags else ("accent/on-fill" if sel and native == "mac" else "text/primary")
        if "off" in flags:
            tc = "text/tertiary"
        icon = next((f for f in flags.split() if f in lib.ICONS and f != "check"), None)
        kids.append(F(
            F(Ic("check", tc) if "check" in flags else None, name="check slot", w=16, h=16, d="h") if any("check" in ((list(i) + [None, ""])[2] or "") for i in items if i != "sep") else None,
            Ic(icon, tc) if icon else None,
            Tx(label, 13, tc, w="fill", lines=1),
            Tx(short, 12, tc if sel and native == "mac" else "text/tertiary") if short else None,
            Ic("chev-r", tc if sel and native == "mac" else "text/tertiary") if "sub" in flags else None,
            name="Menu item", d="h", gap=8, pad=[0, 10, 0, 10], h=ih, w="fill", r=5 if native != "win" else 4,
            fill=("accent/fill" if native == "mac" else "bg/hover") if sel else None, cross="center"))
    return F(*kids, name="Menu", d="v", pad=5, w=w, r={"mac": 8, "win": 8, "gnome": 12, "kde": 4}.get(native, 8),
             fill="bg/raised", stroke="border/subtle", shadow="pop", note=note)


def dialog(title, *body, buttons=(), w=440, icon=None, ic="accent/text", at=None, left=None):
    return F(
        F(Ic(icon, ic) if icon else None, Tx(title, 16, "text/primary", "Semi Bold", w="fill", lh=22), d="h", gap=8, w="fill", cross="center"),
        *body,
        F(left, sp(), *buttons, d="h", gap=8, w="fill", cross="center", pad=[4, 0, 0, 0]),
        name="Dialog", d="v", gap=12, pad=20, w=w, r=12, fill="bg/raised", stroke="border/subtle", shadow="pop", at=at,
        note=f"{title}, dialog")


def note_text(s, c="text/tertiary", size=11, w="fill"):
    return Tx(s, size, c, w=w, lh=size + 4)


def toast(kind, text, action=None, key=None, at=None):
    ic, c = {"success": ("check", "state/success"), "info": ("info", "accent/text"), "error": ("warn", "state/danger"),
             "undo": ("trash", "text/secondary")}[kind]
    return F(Ic(ic, c), Tx(text, 13, "text/primary", "Medium"),
             F(Tx(action, 13, "accent/text", "Semi Bold"), keys(key) if key else None, d="h", gap=6, pad=[0, 10, 0, 10], h=32,
               r=16, stroke="border/control", cross="center", note=f"{action}, button") if action else None,
             name="Toast/" + kind, d="h", gap=8, pad=[0, 6 if action else 16, 0, 14], h=44 if action else 36, r=22,
             fill="bg/raised", stroke="border/control", shadow="pop", cross="center", at=at,
             note=f"{text} (announced politely; errors assertively)")


# ---------------------------------------------------------------- window chrome and app shell
def titlebar(os, title="ClipCraft", w="fill"):
    if os == "mac":
        return F(F(El(12, "#FF5F57"), El(12, "#FEBC2E"), El(12, "#28C840"), d="h", gap=8, w=60, cross="center"), sp(),
                 Tx(title, 13, "text/secondary", "Semi Bold"), sp(), sp(60), name="Title bar (macOS)", d="h",
                 pad=[0, 10, 0, 10], h=28, w=w, fill="bg/sidebar", stroke="border/subtle", sides="b", cross="center")
    if os == "win":
        cap = lambda i: F(Ic(i, "text/primary", sw=1), d="h", w=46, h=32, main="center", cross="center")
        return F(F(Ic("app", "accent/on-fill", sw=1.2), d="h", w=16, h=16, r=4, fill="accent/fill"), Tx(title, 12, "text/primary"), sp(),
                 cap("minus"), cap("square"), cap("x"), name="Title bar (Windows 11)", d="h", gap=8, pad=[0, 0, 0, 12], h=32,
                 w=w, fill="bg/sidebar", cross="center")
    if os == "gnome":
        rb = lambda i: F(Ic(i, "text/primary"), d="h", w=24, h=24, r=12, fill="bg/hover", main="center", cross="center")
        return F(sp(88), sp(), Tx(title, 13, "text/primary", "Bold"), sp(), F(rb("minus"), rb("square"), rb("x"), d="h", gap=8, w=88, main="max"),
                 name="Header bar (GNOME)", d="h", pad=[0, 10, 0, 10], h=38, w=w, fill="bg/sidebar", stroke="border/subtle",
                 sides="b", cross="center")
    kb = lambda i: F(Ic(i, "text/primary"), d="h", w=28, h=28, main="center", cross="center")
    return F(F(F(Ic("app", "accent/on-fill", sw=1.2), d="h", w=16, h=16, r=4, fill="accent/fill"), d="h", w=84, cross="center"), sp(),
             Tx(title, 13, "text/primary"), sp(), F(kb("chev-d"), kb("chev-u"), kb("x"), d="h", w=84),
             name="Title bar (KDE Plasma)", d="h", pad=[0, 4, 0, 8], h=30, w=w, fill="bg/sidebar", cross="center")


def window(content, os=None, title="ClipCraft", w=900, bar=True):
    os = os or lib.OS
    return F(titlebar(os, title) if bar else None, content, name=f"Window ({os})", d="v", w=w,
             r={"mac": 10, "win": 8, "gnome": 12, "kde": 4}[os], fill="bg/window", stroke="border/subtle", clip=True,
             shadow="window")


def logo(size=22):
    return F(Ic("app", "accent/on-fill"), name="App icon", d="h", w=size, h=size, r=6, fill="accent/fill", main="center", cross="center")


SECTIONS = [("General", "gear"), ("Appearance", "palette"), ("Pop-up", "popup"), ("Menu bar", "menu"), ("Types", "file"),
            ("Exclude apps", "ban"), ("Shortcuts", "keyboard"), ("Privacy & secrets", "shield"), ("Advanced", "settings"), ("About", "info")]
FILTERS = [("All", 18, "text/tertiary"), ("Text", 14, "text/tertiary"), ("Images", 1, "text/tertiary"), ("Pinned", 2, "kind/pinned"),
           ("Temporary", 2, "kind/temporary"), ("Secrets", 3, "kind/secret")]
FOLDERS = [("All snippets", 6, "⌘⇧B"), ("Replies", 4, "⌘⌥R"), ("Stamps", 2, "")]


def subitem(label, right=None, sel=False, dotc=None, icon=None, new=False, dot=False, key=None, kind="item", foc=False, second=None):
    """A sidebar sub-item. `second` is a second line (a folder's shortcut): the item is then 44 pt tall."""
    name = Tx(label, 12, "text/primary" if sel else "text/secondary", "Medium" if sel else "Regular", w="fill", lines=1)
    n = F(El(6, dotc) if dotc else None, Ic(icon, "accent/text" if sel else "text/tertiary") if icon else None,
          F(name, Tx(second, 11, "accent/text", "Medium", w="fill", lines=1), d="v", gap=1, w="fill") if second else name,
          El(6, "accent/fill") if dot or new else None,
          hint(key) if key else (Tx(str(right), 11, "text/tertiary") if right not in (None, "") else None),
          name="Sub-item/" + label, d="h", gap=8, pad=[0, 10, 0, 36 if not icon else 12], w="fill", h=44 if second else 32, r=6,
          fill="bg/hover" if sel else None, cross="center",
          note=f"{label}, {kind}, " + (f"{right} snippets, " if kind == "folder" else "") + (f"shortcut {second}, " if second else "") + f"{'selected' if sel else 'not selected'}" + (", new" if new else "") + (", a new version is available" if dot else ""))
    return focus(n) if foc else n


def sidebar(tab, paused=False, update=False, rail=False, hints=False, h="fill", sub=0, empty=False, foc_sub=None):
    cnt = (0, 0, 0) if empty else (18, 6, 3)
    tabs = [("history", "History", "history", cnt[0]), ("snippets", "Snippets", "snippets", cnt[1]), ("secrets", "Secrets", "lock", cnt[2])]
    nav = []
    for i, (t, lab, ic, n) in enumerate(tabs):
        nav.append(nav_item(ic, L(lab), sel=tab == t, count=n, rail=rail, key=f"⌥⌘{i + 1}" if hints else None))
        if rail or tab != t:
            continue
        if t == "history":
            fl = FILTERS[:1] if empty else FILTERS
            nav += [subitem(L(lab2), 0 if empty else n2, i2 == sub, dotc=c, kind="filter", foc=foc_sub == i2) for i2, (lab2, n2, c) in enumerate(fl)]
        if t == "snippets" and not empty:
            nav += [subitem(L(lab2), n2, i2 == sub, icon="menu" if i2 == 0 else "folder", kind="folder", second=K(k2) if k2 else None) for i2, (lab2, n2, k2) in enumerate(FOLDERS)]
        if t == "snippets":
            nav.append(subitem(L("New folder"), None, False, icon="plus", key="⇧⌘N" if hints else None, kind="button"))
    setn = nav_item("settings", L("Settings"), sel=tab == "settings", dot=update and tab != "settings", rail=rail, key="⌘," if hints else None,
                    note=L("Settings") + (", tab, a new version is available" if update else ", tab"))
    nav.append(setn)
    if tab == "settings" and not rail:
        for i, (lab, ic) in enumerate(SECTIONS):
            lab = "Tray menu" if lab == "Menu bar" and lib.OS != "mac" else lab
            nav.append(subitem(L(lab), None, i == sub, icon=ic, new=lab == "Privacy & secrets", dot=update and lab == "About", kind="settings section"))
    state = L("Paused") if paused else L("Saving copies")
    swnote = f"{L('Save new copies')}, switch, {'off' if paused else 'on'}"
    if rail:
        sw = F(Ic("play" if paused else "pause", "kind/temporary" if paused else "state/success"), d="h", w=36, h=36, r=6,
               stroke="border/control", main="center", cross="center", note=swnote)
        return F(F(logo(), d="h", h=36, cross="center"), *nav, sp(1, "fill"), sw, name="Sidebar (rail)", d="v", gap=4,
                 pad=[8, 8, 8, 8], w=52, h=h, fill="bg/sidebar", stroke="border/subtle", sides="r", cross="center")
    sw = F(Tx(state, 12, "kind/temporary" if paused else "text/primary", "Medium", w="fill", lines=1),
           hint("⌥⌘P", at=(96, -10)) if hints else None, toggle(not paused), name="Saving switch", d="h", gap=8, pad=[0, 8, 0, 10], h=40,
           w="fill", r=8, fill="bg/window", stroke="border/subtle", cross="center", note=swnote)
    return F(F(logo(), Tx("ClipCraft", 14, "text/primary", "Semi Bold"), d="h", gap=8, pad=[0, 0, 0, 6], h=32, cross="center"),
             *nav, sp(1, "fill"), sw, name="Sidebar", d="v", gap=2, pad=10, w=208, h=h, fill="fx/glass-sidebar" if FX[0] else "bg/sidebar",
             stroke="border/subtle", sides="r")


def statusbar(msg=None, compact=False, counts=(18, 2, 2, 3), hints_on=False):
    def c(dot, n, label):
        return F(El(6, dot), Tx(str(n), 11, "text/primary", "Medium"), Tx(label, 11, "text/tertiary"), d="h", gap=4, cross="center")
    return F(c("accent/fill", counts[0], L("items")), c("kind/pinned", counts[1], L("pinned")),
             None if compact else c("kind/temporary", counts[2], L("temporary")),
             None if compact else c("kind/secret", counts[3], "secrets"),
             sp(), Tx(msg, 11, "text/secondary", lines=1) if msg else None, sp() if msg else None,
             Tx(L("Open from any app"), 11, "text/tertiary"), keys("⌘⇧V"),
             F(Ic("keyboard", "accent/text" if hints_on else "text/secondary"), d="h", w=28, h=28, r=6, main="center", cross="center",
               note=L("Show keyboard shortcuts") + ", button"),
             name="Status bar", d="h", gap=12, pad=[0, 6, 0, 12], h=28, w="fill", fill="bg/sidebar", stroke="border/subtle",
             sides="t", cross="center")


def app(tab, *main, paused=False, update=False, rail=False, hints=False, msg=None, w=900, h=600, strip=None, overlay=None,
        counts=(18, 2, 2, 3), sub=0, empty=False, foc_sub=None):
    """The app's own area (below the system title bar): sidebar | main, then the status bar."""
    if empty:
        counts = (0, 0, 0, 0)
    return F(grid(w, h) if FX[0] and h else None, F(sidebar(tab, paused, update, rail, hints, sub=sub, empty=empty, foc_sub=foc_sub, h="fill" if h else None), *main, d="h", w="fill", h="fill" if h else None, clip=bool(h)), strip,
             statusbar(msg, compact=rail, counts=counts, hints_on=hints), *(overlay or []), name="App", d="v", w=w, h=h,
             fill="bg/window", clip=True)


def surface():
    """Fill of the detail panels: translucent when Glass panels is on."""
    return "fx/glass-surface" if FX[0] else "bg/surface"


def scrim(w=900, h=600):
    return F(name="Scrim", w=w, h=h, fill="overlay/scrim", at=(0, 0))


_cursor = {"x": 0, "y": 0, "rowh": 0, "n": 0}


def new_page(name, first=False):
    if first:
        lib.cmd("page.rename", name=name)
    else:
        lib.cmd("page.add", name=name)
    _cursor.update(x=0, y=0, rowh=0, n=0)


def board(name, *content, mode="Light", pad=40, d="v", est=(1000, 760), gap=24, cross="center", fill="desktop", w=None, h=None):
    """A top-level artboard; its name is the PNG's file name."""
    n = F(*content, name=name, d=d, gap=gap, pad=pad, fill=fill, mode=mode, cross=cross, w=w, h=h)
    if _cursor["n"] and _cursor["n"] % 4 == 0:
        _cursor.update(x=0, y=_cursor["y"] + _cursor["rowh"] + 120, rowh=0)
    lib.emit(n, None, _cursor["x"], _cursor["y"])
    _cursor["x"] += est[0] + 120
    _cursor["rowh"] = max(_cursor["rowh"], est[1])
    _cursor["n"] += 1


def screen(name, content, mode="Light", os=None, w=900, est=None):
    board(name, window(content, os=os, w=w), mode=mode, est=est or (w + 80, 760))
