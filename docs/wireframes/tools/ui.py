"""ClipCraft "Slate" components, written once and used by every screen.

Rules that hold everywhere (see README "Changes after critique"):
* one stroke weight of meaning: border/control only where the boundary is the affordance (fields,
  selects, checkboxes, radios, the switch-off track, secondary and icon buttons, the segmented track);
* focus/ring is used for keyboard focus only, as a whole 2 pt ring outside the control;
* accent colour = selection, the one primary button, switches and checkboxes; kind colours live in
  the 24 pt tile only; danger appears on hover, focus and while confirming;
* every gap, padding and radius is on the Metrics scale (lib.space / lib.radius bind them).
"""
import json
import os

import lib
from lib import F, Tx, Ic, El, Inst, sp, hline, vline, L, K, col, ago

SIDEBAR_W, RAIL_W, STATUS_H, ROW_H, PANEL_W = 224, 52, 32, 40, 340
BTN = {  # kind: (fill, stroke, text)
    "primary": ("accent/fill", None, "accent/on-fill"),
    "secondary": ("bg/surface", "border/control", "text/primary"),
    "danger": ("bg/surface", "state/danger", "state/danger"),
    "danger-fill": ("state/danger-fill", None, "state/on-danger"),
    "ghost": (None, None, "text/primary"),
}
BTN_STATES = ["Default", "Hover", "Pressed", "Focus", "Disabled"]

FX = [False]   # Glow, Glass panels and Background grid switched on (Settings → Appearance)


def focus(n):
    """Keyboard focus: a whole 2 pt ring outside the control, in focus/ring, at control radius + 2.
    Containers that clip keep a 2 pt inset so the ring is never cut (lists use pad 2)."""
    n["p"].update(stroke=col("focus/ring"), strokeWeight=2, strokeAlign="outside")
    n["p"].pop("strokeSides", None)
    n["focus"] = True
    if FX[0] and not n.get("estyle"):
        n["glow"] = True
    return n


def grid(w, h, step=32):
    """Background → Still grid / Moving grid: 1 pt lines every 32 pt, every fourth one stronger."""
    lines = [F(name="grid line", w=1, h=h, fill="fx/grid-major" if i % 4 == 0 else "fx/grid", at=(i * step, 0)) for i in range(1, int(w // step) + 1)]
    lines += [F(name="grid line", w=w, h=1, fill="fx/grid-major" if i % 4 == 0 else "fx/grid", at=(0, i * step)) for i in range(1, int(h // step) + 1)]
    return F(*lines, name="Background grid", w=w, h=h, at=(0, 0))


def hint_w(text):
    """Width of a shortcut badge: Caption/11 Medium, about 7 pt per letter and 12.5 pt per key symbol."""
    return sum(7.0 if ord(ch) < 128 else 12.5 for ch in text) + 8


def hint(keys, at=None, maxw=None):
    """A shortcut badge shown on a control while ⌘ / Ctrl is held: a 16 pt neutral inverse chip, absolute,
    never wider than its control (then only the last key is shown; the strip has the whole chord)."""
    t = K(keys)
    if maxw and hint_w(t) > maxw:
        t = t.split("+")[-1] if "+" in t else t.lstrip("⌃⌥⇧⌘")
        if hint_w(t) > maxw:
            return None   # not even the last key fits: the strip names the chord
    return F(Tx(t, 11, "bg/surface", "Medium"), name="Shortcut badge", d="h", pad=[0, 4, 0, 4], h=16, r="badge",
             fill="text/primary", main="center", cross="center", at=at)


def btn_frame(label, kind="secondary", state="Default", icon=None, chev=False, key=None, w=None, note=None):
    fill, stroke, tc = BTN[kind]
    if state == "Hover":
        fill = {"secondary": "bg/hover", "ghost": "bg/hover", "danger": "state/danger-bg"}.get(kind, fill)
    t = Tx(label, 13, tc, "Medium", name="Label")
    est = 7.0 * len(label) + 24 + (24 if icon else 0) + (24 if chev else 0)
    wd = w if isinstance(w, (int, float)) else est
    badge = None
    if key:
        k = hint(key, maxw=wd)
        if k:
            bw = hint_w(k["c"][0]["text"])
            k["p"]["absolute"], k["x"], k["y"] = True, round((wd - bw) / 2), -8
        badge = k
    n = F(Ic(icon, tc) if icon else None, t, Ic("chev-d", tc) if chev else None, badge,
          name=f"Button/{kind}", d="h", gap=8, pad=[0, 12, 0, 12], h=32, w=w, r="control", fill=fill, stroke=stroke,
          main="center", cross="center", note=note, glow=FX[0] and kind == "primary",
          op={"Disabled": 0.45, "Pressed": 0.8}.get(state))
    n["label"] = t
    return focus(n) if state == "Focus" else n


def btn(label, kind="secondary", icon=None, key=None, w=None, note=None, raw=False, chev=False, disabled=False, foc=False):
    state = "Disabled" if disabled else "Focus" if foc else "Default"
    if not (icon or key or w or raw or chev or (FX[0] and kind == "primary")) and lib.COMP:
        return Inst(f"Button/{kind}/{state}", note=note, Label=label)
    return btn_frame(label, kind, state, icon, chev, key, w, note)


def icon_btn(icon, kind="secondary", note=None, key=None, c=None, foc=False, on=False):
    """A 32 pt icon button. Its name comes from the tooltip and the accessible name (the annotation)."""
    fill, stroke, tc = BTN[kind]
    if kind == "secondary":
        tc = "text/secondary"
    if on:
        fill, tc = "bg/selected", "accent/text"
    k = None
    if key:
        k = hint(key, maxw=32)
        if k:
            k["p"]["absolute"], k["x"], k["y"] = True, round((32 - hint_w(k["c"][0]["text"])) / 2), -8
    n = F(Ic(icon, c or tc), k, name="Icon button/" + icon, d="h", w=32, h=32, r="control", fill=fill, stroke=stroke,
          main="center", cross="center", note=(note + ", button") if note and "button" not in note else note)
    return focus(n) if foc else n


def field(text="", ph=None, w="fill", icon=None, trail=None, h=32, foc=False, mono=False, note=None, lines=1, bad=False):
    shown = text if text else (ph or "")
    t = Tx(shown, 13, "text/primary" if text else "text/tertiary", w="fill", lines=lines, mono=mono)
    n = F(Ic(icon, "text/tertiary") if icon else None, t, trail, name="Field", d="h", gap=8,
          pad=[0, 8, 0, 8] if lines == 1 else 8, w=w, h=h, r="control", fill="bg/surface",
          stroke="state/danger" if bad else "border/control", cross="center" if lines == 1 else "min", note=note)
    return focus(n) if foc else n


def select(text, w=None, note=None):
    return F(Tx(text, 13, w="fill" if w else None, lines=1 if w else None), Ic("chev-d", "text/secondary"), name="Select",
             d="h", gap=8, pad=[0, 8, 0, 8], w=w, h=32, r="control", fill="bg/surface", stroke="border/control",
             cross="center", note=note)


def num(text, w=56):
    return F(Tx(text, 13, w="fill", align="right", lines=1), name="Number field", d="h", pad=[0, 8, 0, 8], w=w, h=32, r="control",
             fill="bg/surface", stroke="border/control", cross="center")


def toggle(on=True, note=None):
    return Inst("Toggle/On" if on else "Toggle/Off", note=note)


def _choice(box, label, sub, w, note, c="text/primary"):
    lab = Tx(label, 13, c, w="fill" if w == "fill" else None)
    if not sub:
        return F(box, lab, name="Choice", d="h", gap=8, w=w, h=32, cross="center", note=note)
    return F(box, F(lab, Tx(sub, 12, "text/secondary", w="fill"), name="Label and help", d="v", gap=2, w="fill"), name="Choice", d="h", gap=8,
             pad=[8, 0, 8, 0], w=w, cross="min", note=note)


def check(label, on=True, note=None, sub=None, w="fill", c="text/primary"):
    return _choice(Inst("Checkbox/On" if on else "Checkbox/Off"), label, sub, w, note or f"{label}, checkbox, {'on' if on else 'off'}", c)


def radio(label, on=False, sub=None, w="fill"):
    return _choice(Inst("Radio/On" if on else "Radio/Off"), label, sub, w, f"{label}, radio button, {'selected' if on else 'not selected'}")


def seg(options, sel=0, note=None, w=None, icons=None):
    """Segmented control: a 32 pt track with the control border; each segment is a 32 pt target; the
    chosen one is a raised chip with a check (or, for icon segments, the icon in text/primary)."""
    kids = []
    for i, o in enumerate(options):
        on = i == sel
        inner = [Ic(icons[i], "text/primary" if on else "text/tertiary")] if icons else \
                [Ic("check", "text/primary", size=12) if on else None, Tx(o, 13, "text/primary" if on else "text/secondary", "Medium" if on else "Regular")]
        chip = F(*inner, name="Chip", d="h", gap=4, pad=[0, 8, 0, 8], h="fill", w="fill" if w else None, r="control", fill="bg/surface" if on else None,
                 main="center", cross="center", shadow="card" if on else None)
        kids.append(F(chip, name="Segment", d="h", pad=[2, 0, 2, 0], h=32, w="fill" if w else None,
                      note=f"{o}, {'selected' if on else 'not selected'}, {i + 1} of {len(options)}" if icons else None))
    return F(*kids, name="Segmented control", d="h", gap=2, pad=[0, 2, 0, 2], h=32, w=w, r="card", fill="bg/hover", stroke="border/control",
             cross="center", note=note or f"{options[sel]}, selected, {sel + 1} of {len(options)}")


def keycap(t):
    return Inst("Keycap", Label=t) if lib.COMP else None


def keys(combo):
    """Keycaps for a shortcut, per system: ⇧ ⌘ V on a Mac, Ctrl Shift V elsewhere."""
    s = K(combo)
    parts = list(s.replace(" ", "")) if lib.OS == "mac" else s.split("+")
    return F(*[keycap(p) for p in parts], name="Shortcut", d="h", gap=2, cross="center")


BADGE = {"pinned": ("kind/pinned-bg", "kind/pinned"), "temporary": ("kind/temporary-bg", "kind/temporary"),
         "secret": ("kind/secret-bg", "kind/secret"), "danger": ("state/danger-bg", "state/danger"),
         "success": ("state/success-bg", "state/success"), "accent": ("bg/selected", "accent/text"),
         "neutral": ("bg/hover", "text/secondary"), "new": ("accent/fill", "accent/on-fill")}


def badge(text, kind="neutral", mono=False, fill=None, tc=None):
    """A 20 pt badge. `fill` / `tc` override the tokens (the accent board binds them to the accent set)."""
    bg, c = BADGE[kind]
    return F(Tx(text, 11, tc or c, "Medium"), name="Badge/" + kind, d="h", pad=[0, 8, 0, 8], h=20, r="badge", fill=fill or bg,
             cross="center", main="center")


APPS = {"Notes": "#E8B923", "Terminal": "#2B2F36", "Safari": "#2B8CF7", "Preview": "#5AA7E0", "Figma": "#A259FF", "Mail": "#3C9BF0"}


def tile(kind, size=24, swatch=None, app=None):
    """The 24 pt kind tile: the only place a kind colour appears in a row. `app` adds the source app's
    icon as a 12 pt overlay on the corner (pop-up, when "The icon of the app each item came from" is on)."""
    ov = F(name="App icon/" + app, w=12, h=12, r="bar", fill=APPS[app], stroke="bg/window", salign="outside", at=(size - 9, size - 9)) if app in APPS else None
    if kind == "image":
        n = F(ov, name="Thumbnail", w=size, h=size, r="control", stroke="border/subtle")
        n["p"]["fills"] = [{"type": "linearGradient", "stops": ["#3D7BFF", "#B05CF0", "#FF9A57"]}]
        del n["p"]["fill"]
        return n
    if kind == "color":
        return F(ov, name="Color swatch", w=size, h=size, r="control", fill=swatch or "#4078FF", stroke="border/subtle")
    bg, ic, c = {"text": ("bg/hover", "text", "text/secondary"), "code": ("bg/hover", "code", "text/secondary"),
                 "secret": ("kind/secret-bg", "lock", "kind/secret"), "temp": ("kind/temporary-bg", "timer", "kind/temporary"),
                 "pinned": ("kind/pinned-bg", "pin", "kind/pinned"),
                 "snippet": ("bg/hover", "snippets", "text/secondary"), "folder": ("bg/hover", "folder", "text/secondary"),
                 "link": ("bg/hover", "link", "text/secondary")}[kind]
    n = F(Ic(ic, c), name="Kind/" + kind, d="h", w=size, h=size, r="control", fill=bg, main="center", cross="center")
    if ov:
        n["c"].append(ov)
    return n


TIME_W = 44


def row(idx, kind, title, time="", sel=False, pinned=False, lang=None, foc=False, key=False, extra=None, masked=False,
        swatch=None, ring=None, h=ROW_H, note=None, app=None, c=None, sub=None, hover=False, slots=True):
    """The one list row, in the window and in the pop-up:
    [selection bar 3] [index or ⌘-digit keycap, 20, right] [tile 24] [title, fill] [badge] [pin slot 12] [time, 44, right].
    Empty slots keep their width, so pins and times line up down the list. Weight never changes on selection."""
    lead = None
    if idx is not None:
        lead = F(keycap(str(idx)), name="Index", d="h", w=20, main="max", cross="center") if key else Tx(str(idx), 11, "text/tertiary", w=20, align="right", name="Index")
    trail = None
    if slots:
        trail = F(F(Ic("pin", "text/tertiary", note="Pinned", size=12) if pinned else None, name="Pin slot", d="h", w=12, h=12),
                  F(Ic("timer", "kind/temporary", size=12), Tx(ring, 11, "kind/temporary", "Medium"), name="Countdown", d="h", gap=4, w=TIME_W, main="max", cross="center") if ring
                  else Tx(time or "", 11, "text/tertiary", w=TIME_W, align="right", lines=1, name="Time"), name="Trailing", d="h", gap=4, cross="center")
    n = F(
        F(name="Selection bar", w=3, h=16, r="bar", fill="accent/fill" if sel else None, glow=FX[0] and sel),
        lead,
        tile(kind, swatch=swatch, app=app),
        Tx(title, 13, c or "text/primary", w=None if masked or sub else "fill", lines=1, name="Title"),
        Tx("••••••", 13, "text/tertiary", w="fill", lines=1, name="Hidden value") if masked else None,
        Tx(sub, 12, "text/tertiary", w="fill", lines=1, name="Preview") if sub else None,
        badge(lang, "neutral") if lang else None,
        extra,
        trail,
        name="List row", d="h", gap=8, pad=[0, 8, 0, 4], w="fill", h=h, r="control", fill="bg/selected" if sel else "bg/hover" if hover else None,
        cross="center", note=note)
    return focus(n) if foc else n


def _bar():
    return F(name="Selection bar", w=3, h=16, r="bar", fill="accent/fill", at=(4, 8))


def nav_item(icon, label, state=None, count=None, key=None, dot=False, rail=False, note=None, indent=0, foc=False, hover=False, second=None):
    """A sidebar item. state: 'current' (the one selected thing: tint, 3 x 16 bar, Medium), 'open' (the
    parent of the current child: primary text, accent icon, no fill) or None. Children are indented 16 pt
    (icon column at 28, label at 52)."""
    cur, opn = state == "current", state == "open"
    ic = "accent/text" if cur or opn else "text/secondary"
    said = note or f"{label}, " + ("selected" if cur else "expanded" if opn else "not selected")
    if rail:
        n = F(Ic(icon, ic), El(6, "accent/fill", at=(26, 4)) if dot else None, name="Nav/" + label, d="h", w=36, h=36,
              r="control", fill="bg/selected" if cur else None, main="center", cross="center", note=said)
        return focus(n) if foc else n
    name = Tx(label, 13, "text/primary" if cur or opn else "text/secondary", "Medium" if cur or opn else "Regular", w="fill", lines=1)
    w_in = SIDEBAR_W - 24
    k = None
    if key:
        k = hint(key)
        k["p"]["absolute"], k["x"], k["y"] = True, round(w_in - hint_w(k["c"][0]["text"]) - (28 if count else 8)), 8
    n = F(_bar() if cur else None, sp(indent - 8, 1) if indent else None, Ic(icon, ic),
          F(name, Tx(second, 11, "text/tertiary", w="fill", lines=1), name="Label", d="v", w="fill") if second else name,
          El(6, "accent/fill") if dot else None,
          Tx(str(count), 11, "text/tertiary") if count else None, k,
          name="Nav/" + label, d="h", gap=8, pad=[0, 8, 0, 12], w="fill", h=44 if second else 32, r="control",
          fill="bg/selected" if cur else "bg/hover" if hover else None, cross="center", note=said)
    return focus(n) if foc else n


def overline(label, count=None, c=None):
    """A quiet section header: Caption 11 Medium in text/tertiary. No rule, no count (counts live in the sidebar)."""
    return F(Tx(label[:1].upper() + label[1:].lower(), 11, "text/tertiary", "Medium"),
             name="Section header", d="h", pad=[0, 8, 0, 12], w="fill", h=24, cross="center")


def menu(items, w=240, native=None, note=None):
    """A pop-up menu. items: 'sep' | ('head', text) | (label, shortcut|None, flags) with flags in
    {'sub','check','danger','sel','off'} or a leading icon name. Radius and row height of the tray
    menus come from the system (native=...)."""
    ih = {"mac": 24, "win": 32, "gnome": 34, "kde": 30}.get(native, 32)
    checks = any("check" in ((list(i) + [None, ""])[2] or "") for i in items if i != "sep")
    kids = []
    for it in items:
        if it == "sep":
            kids.append(F(hline(), name="Separator", d="h", pad=[4, 8, 4, 8], w="fill"))
            continue
        if it[0] == "head":
            kids.append(F(Tx(it[1], 11, "text/tertiary", "Medium"), name="Menu header", d="h", pad=[0, 8, 0, 8], h=24, w="fill", cross="center"))
            continue
        label, short, flags = (list(it) + [None, ""])[:3]
        flags = flags or ""
        sel = "sel" in flags
        inv = sel and native == "mac"
        tc = "state/danger" if "danger" in flags else ("accent/on-fill" if inv else "text/primary")
        if "off" in flags:
            tc = "text/tertiary"
        icon = next((f for f in flags.split() if f in lib.ICONS and f != "check"), None)
        kids.append(F(
            F(Ic("check", tc) if "check" in flags else None, name="Check slot", w=16, h=16, d="h") if checks else None,
            Ic(icon, tc if inv or "danger" in flags else "text/secondary") if icon else None,
            Tx(label, 13, tc, w="fill", lines=1),
            Tx(short, 12, tc if inv else "text/tertiary") if short else None,
            Ic("chev-r", tc if inv else "text/tertiary") if "sub" in flags else None,
            name="Menu item", d="h", gap=8, pad=[0, 8, 0, 8], h=ih, w="fill", r="badge",
            fill=("accent/fill" if native == "mac" else "bg/hover") if sel else None, cross="center"))
    m = F(*kids, name="Menu", d="v", pad=4, w=w, r="card", fill="bg/raised", stroke="border/subtle", shadow="pop", note=note)
    m["p"]["cornerRadius"] = {"mac": 8, "win": 8, "gnome": 12, "kde": 4}.get(native, 8)
    m["binds"] = [b for b in m["binds"] if b[0] != "cornerRadius"] if native else m["binds"]
    return m


def note_text(s, c="text/secondary", size=12, w="fill"):
    """Helper text: Label 12 in text/secondary, under the thing it explains."""
    return Tx(s, size, c, w=w)


STATUS = {"danger": ("warn", "state/danger"), "warn": ("warn", "kind/temporary"), "ok": ("check", "state/success"), "info": ("info", "text/secondary")}


def status(kind, text, *extra, size=12, tc=None):
    """A status line: never colour alone, always its icon first (warn, check or info) in the same colour."""
    ic, c = STATUS[kind]
    return F(Ic(ic, c), Tx(text, size, tc or (c if kind in ("danger", "warn") else "text/primary"), w="fill"), *extra, name="Status/" + kind, d="h", gap=8, w="fill", cross="min")


def order(cancel, confirm):
    """Button order: macOS and GNOME [Cancel] [Confirm]; Windows and KDE [Confirm] [Cancel]. Right-aligned."""
    return [cancel, confirm] if lib.OS in ("mac", "gnome") else [confirm, cancel]


def dialog(title, *body, cancel=None, confirm=None, extra=(), w=400, at=None, left=None, h=None, footer=None):
    """A dialog: 400 (confirm) or 480 (form or picker). Title Heading 15 with no icon, body, button row.
    A third, safer action sits at the far left on every system."""
    pair = order(cancel, confirm) if cancel is not None and confirm is not None else [x for x in (cancel, confirm) if x is not None]
    return F(
        Tx(title, 15, "text/primary", "Semi Bold", w="fill", name="Title"),
        *body, sp(1, "fill") if h else None,
        footer or F(left, sp(), *extra, *pair, name="Buttons", d="h", gap=8, w="fill", cross="center", pad=[4, 0, 0, 0]),
        name="Dialog", d="v", gap=12, pad=20, w=w, h=h, r="dialog", fill="bg/raised", stroke="border/subtle", shadow="pop", at=at,
        note=f"{title}, dialog")


def toast(kind, text, action=None, key=None, at=None):
    """One 36 pt toast: radius 8, bg/raised, hairline, pop-over shadow. Undo is a text button with a quiet key."""
    ic, c = {"success": ("check", "state/success"), "info": ("info", "text/secondary"), "error": ("warn", "state/danger"),
             "undo": ("trash", "text/secondary")}[kind]
    return F(Ic(ic, c), Tx(text, 13, "text/primary"),
             F(Tx(action, 13, "accent/text", "Medium"), Tx(K(key), 11, "text/tertiary") if key else None, name="Text button", d="h", gap=4, pad=[0, 0, 0, 8], h=32,
               cross="center", note=f"{action}, button") if action else None,
             name="Toast/" + kind, d="h", gap=8, pad=[0, 12, 0, 12], h=36, r="card",
             fill="bg/raised", stroke="border/subtle", shadow="pop", cross="center", at=at,
             note=f"{text} (announced politely; errors assertively)")


def banner(kind, text, action=None, more=None, w="fill"):
    """One banner: 40 pt, one line, bg/surface, a 3 pt left bar in the state colour (its only border), icon, text, one text button,
    a chevron when it can expand. `more` is the expanded content (drawn under the line)."""
    ic, c = {"warn": ("warn", "kind/temporary"), "info": ("info", "text/secondary"), "danger": ("warn", "state/danger"), "ok": ("check", "state/success"),
             "paused": ("pause", "text/primary")}[kind]
    bar = "accent/fill" if kind in ("info", "paused") else c
    line = F(Ic(ic, c), Tx(text, 12, "text/primary", w="fill", lines=1),
             Tx(action, 12, "accent/text", "Medium", note=action + ", button") if action else None,
             Ic("chev-u" if more else "chev-d", "text/secondary", note="Show the steps, button") if more is not None else None,
             name="Line", d="h", gap=8, pad=[0, 12, 0, 12], h=40, w="fill", cross="center")
    body = F(*more, name="Steps", d="v", gap=8, pad=[0, 12, 12, 32], w="fill") if more else None
    return F(line, body, name="Banner/" + kind, d="v", w=w, r="badge", fill="bg/surface", stroke=bar, sw=3, sides="l", clip=True, note=text + ", alert")


def empty(icon, title, text=None, *extra, tw=320):
    """The one empty state of a window: a 24 pt line icon, Heading 15 (no full stop), one Body line, one action."""
    return F(Ic(icon, "text/tertiary", size=24), F(Tx(title, 15, "text/primary", "Semi Bold", w=tw, align="center"),
             Tx(text, 13, "text/secondary", w=tw, align="center") if text else None, name="Message", d="v", gap=4, cross="center"), *extra,
             name="Empty state", d="v", gap=12, pad=24, w="fill", h="fill", main="center", cross="center")


def skeleton(n=6, h=ROW_H):
    """Loading: skeleton rows in bg/hover (no shimmer under Reduce motion)."""
    widths = [220, 150, 190, 120, 240, 170, 200, 140]
    return [F(F(name="Tile", w=24, h=24, r="control", fill="bg/hover"), F(name="Line", w=widths[i % 8], h=8, r="badge", fill="bg/hover"), name="Skeleton row", d="h", gap=8,
              pad=[0, 8, 0, 32], w="fill", h=h, cross="center") for i in range(n)]


# ---------------------------------------------------------------- window chrome and app shell
def titlebar(os, title="ClipCraft", w="fill"):
    if os == "mac":
        return F(F(El(12, "#FF5F57"), El(12, "#FEBC2E"), El(12, "#28C840"), name="Traffic lights", d="h", gap=8, w=60, cross="center"), sp(),
                 Tx(title, 13, "text/secondary", "Medium"), sp(), sp(60), name="Title bar (macOS)", d="h",
                 pad=[0, 12, 0, 12], h=28, w=w, fill="bg/sidebar", cross="center")
    if os == "win":
        cap = lambda i: F(Ic(i, "text/primary"), name="Caption button", d="h", w=46, h=32, main="center", cross="center")
        return F(F(Ic("app", "accent/on-fill", size=12), name="App icon", d="h", w=16, h=16, r="badge", fill="accent/fill", main="center", cross="center"), Tx(title, 12, "text/primary"), sp(),
                 cap("minus"), cap("square"), cap("x"), name="Title bar (Windows 11)", d="h", gap=8, pad=[0, 0, 0, 12], h=32,
                 w=w, fill="bg/sidebar", cross="center")
    if os == "gnome":
        rb = lambda i: F(Ic(i, "text/primary"), name="Window button", d="h", w=24, h=24, r="full", fill="bg/hover", main="center", cross="center")
        return F(sp(88), sp(), Tx(title, 13, "text/primary", "Medium"), sp(), F(rb("minus"), rb("square"), rb("x"), name="Window buttons", d="h", gap=8, w=88, main="max"),
                 name="Header bar (GNOME)", d="h", pad=[0, 12, 0, 12], h=38, w=w, fill="bg/sidebar", cross="center")
    kb = lambda i: F(Ic(i, "text/primary"), name="Window button", d="h", w=28, h=28, main="center", cross="center")
    return F(F(F(Ic("app", "accent/on-fill", size=12), name="App icon", d="h", w=16, h=16, r="badge", fill="accent/fill", main="center", cross="center"), name="Left", d="h", w=84, cross="center"), sp(),
             Tx(title, 13, "text/primary"), sp(), F(kb("chev-d"), kb("chev-u"), kb("x"), name="Window buttons", d="h", w=84),
             name="Title bar (KDE Plasma)", d="h", pad=[0, 4, 0, 8], h=30, w=w, fill="bg/sidebar", cross="center")


def window(content, os=None, title="ClipCraft", w=900, bar=True):
    os = os or lib.OS
    n = F(titlebar(os, title) if bar else None, content, name=f"Window ({os})", d="v", w=w,
          fill="bg/window", stroke="border/subtle", clip=True, shadow="window")
    n["p"]["cornerRadius"] = {"mac": 10, "win": 8, "gnome": 12, "kde": 4}[os]   # drawn by the system, not a token
    return n


def logo(size=22):
    return F(Ic("app", "accent/on-fill", size=24 if size >= 40 else 16), name="App icon", d="h", w=size, h=size, r="control" if size < 40 else "dialog", fill="accent/fill", main="center", cross="center")


SECTIONS = [("General", "gear"), ("Appearance", "contrast"), ("Pop-up", "popup"), ("Menu bar", "menubar"), ("Types", "file"),
            ("Exclude apps", "ban"), ("Shortcuts", "keyboard"), ("Privacy & secrets", "shield"), ("Advanced", "wrench"), ("About", "info")]
FILTERS = [("All", 18, "rows"), ("Text", 14, "text"), ("Images", 1, "image"), ("Pinned", 2, "pin"), ("Temporary", 2, "timer"), ("Secrets", 3, "lock")]
FOLDERS = [("All snippets", 6, "⌘⇧B"), ("Replies", 4, "⌘⌥R"), ("Stamps", 2, "")]


def sidebar(tab, paused=False, update=False, rail=False, hints=False, h="fill", sub=0, empty=False, foc_sub=None, hover_sub=None):
    """Sidebar: History (its filters), Snippets (its folders), Secrets, Settings (its sections); the Saving
    row at the foot. No brand row: the title bar names the app. Counts live here and only here; zeros are hidden;
    an open group shows its counts on the children."""
    cnt = (0, 0, 0) if empty else (18, 6, 3)
    tabs = [("history", "History", "history", cnt[0]), ("snippets", "Snippets", "snippets", cnt[1]), ("secrets", "Secrets", "lock", cnt[2])]
    nav = []
    for i, (t, lab, ic, n) in enumerate(tabs):
        here = tab == t
        has_kids = t != "secrets" and not rail and not (empty and t == "history")
        st = None if not here else ("open" if has_kids else "current")
        nav.append(nav_item(ic, L(lab), st, count=None if (here and has_kids) else n, rail=rail, key=f"⌥⌘{i + 1}" if hints else None,
                            note=f"{L(lab)}, tab, {'selected' if here else 'not selected'}" + (f", {n} items" if n else "")))
        if rail or not here:
            continue
        if t == "history" and not empty:
            nav += [nav_item(ic2, L(lab2), "current" if i2 == sub else None, count=n2, indent=16, foc=foc_sub == i2, hover=hover_sub == i2,
                             note=f"{L(lab2)}, filter, {n2} items, {'selected' if i2 == sub else 'not selected'}") for i2, (lab2, n2, ic2) in enumerate(FILTERS)]
        if t == "snippets" and not empty:
            nav += [nav_item("stack" if i2 == 0 else "folder", L(lab2), "current" if i2 == sub else None, count=n2, indent=16, second=K(k2) if k2 else None,
                             note=f"{L(lab2)}, folder, {n2} snippets, " + (f"shortcut {K(k2)}, " if k2 else "") + ("selected" if i2 == sub else "not selected")) for i2, (lab2, n2, k2) in enumerate(FOLDERS)]
        if t == "snippets":
            nav.append(nav_item("plus", L("New folder"), None, indent=16, key="⇧⌘N" if hints else None, note=L("New folder") + ", button"))
    nav.append(nav_item("settings", L("Settings"), "open" if tab == "settings" and not rail else "current" if tab == "settings" else None, dot=update and tab != "settings", rail=rail,
                        key="⌘," if hints else None, note=L("Settings") + (", tab, a new version is available" if update else ", tab")))
    if tab == "settings" and not rail:
        for i, (lab, ic) in enumerate(SECTIONS):
            lab = "Tray menu" if lab == "Menu bar" and lib.OS != "mac" else lab
            nav.append(nav_item(ic, L(lab), "current" if i == sub else None, indent=16, dot=update and lab == "About",
                                note=f"{L(lab)}, settings section, {'selected' if i == sub else 'not selected'}" + (", a new version is available" if update and lab == "About" else "")))
    swnote = f"{L('Save new copies')}, switch, {'off' if paused else 'on'}"
    if rail:
        sw = F(Ic("pause", "kind/temporary") if paused else El(8, "state/success"), name="Saving state", d="h", w=36, h=36, r="control",
               main="center", cross="center", note=swnote + (", tooltip: " + L("Paused") if paused else ", tooltip: " + L("Saving copies")))
        return F(*nav, sp(1, "fill"), sw, name="Sidebar (rail)", d="v", gap=4, pad=8, w=RAIL_W, h=h, fill="bg/sidebar", stroke="border/subtle", sides="r", cross="center")
    k = None
    if hints:
        k = hint("⌥⌘P")
        k["p"]["absolute"], k["x"], k["y"] = True, SIDEBAR_W - 24 - 8 - 36, -8
    sw = F(Ic("pause", "text/primary") if paused else None, Tx(L("Paused") if paused else L("Saving copies"), 13, "text/primary" if paused else "text/secondary", "Medium" if paused else "Regular", w="fill", lines=1),
           k, toggle(not paused), name="Saving switch", d="h", gap=8, pad=[0, 8, 0, 12], h=32, w="fill", cross="center", note=swnote)
    return F(*nav, sp(1, "fill"), hline(), sw, name="Sidebar", d="v", gap=2, pad=12, w=SIDEBAR_W, h=h, fill="fx/glass-sidebar" if FX[0] else "bg/sidebar",
             stroke="border/subtle", sides="r")


def statusbar(msg=None, hints_on=False, hint_line=True):
    """32 pt. Only what is unique to it: the "Last copy" line (or, while the list has focus, the key hint),
    "Open from any app" with its keys, and the 32 x 32 keyboard button. Counts live in the sidebar."""
    mid = msg or (L("↑ ↓ to move, Return to paste") if hint_line else None)
    return F(Tx(mid, 11, "text/secondary" if msg else "text/tertiary", w="fill", lines=1) if mid else sp(),
             Tx(L("Open from any app"), 11, "text/tertiary"), keys("⌘⇧V"),
             F(Ic("keyboard", "accent/text" if hints_on else "text/secondary"), name="Keyboard button", d="h", w=32, h=32, r="control", fill="bg/selected" if hints_on else None, main="center", cross="center",
               note=L("Show keyboard shortcuts") + ", button" + (", pressed" if hints_on else "")),
             name="Status bar", d="h", gap=8, pad=[0, 0, 0, 12], h=STATUS_H, w="fill", fill="bg/sidebar", stroke="border/subtle",
             sides="t", cross="center")


def app(tab, *main, paused=False, update=False, rail=False, hints=False, msg=None, w=900, h=600, strip=None, overlay=None,
        sub=0, empty=False, foc_sub=None, hover_sub=None, hint_line=None, counts=None):
    """The app's own area (below the system title bar): sidebar | main, then the status bar.
    `strip` (the shortcut strip) overlays the bottom of the content; it never resizes the list."""
    ov = list(overlay or [])
    if strip is not None:
        sw = RAIL_W if rail else SIDEBAR_W
        strip["p"]["absolute"], strip["x"], strip["y"] = True, sw, h - STATUS_H - strip["h"]
        strip["w"] = w - sw
        strip["p"]["sizingH"] = "fixed"
        ov.insert(0, strip)
    return F(grid(w, h) if FX[0] and h else None, F(sidebar(tab, paused, update, rail, hints, sub=sub, empty=empty, foc_sub=foc_sub, hover_sub=hover_sub, h="fill" if h else None), *main,
             name="Body", d="h", w="fill", h="fill" if h else None, clip=bool(h)),
             statusbar(msg, hints_on=hints, hint_line=(tab != "settings") if hint_line is None else hint_line), *ov, name="App", d="v", w=w, h=h,
             fill="bg/window", clip=True)


def surface():
    """Fill of the detail and settings panes: translucent when Glass panels is on."""
    return "fx/glass-surface" if FX[0] else "bg/surface"


def scrim(w=900, h=600):
    return F(name="Scrim", w=w, h=h, fill="overlay/scrim", at=(0, 0))


def side_note(title, *kids, w=260):
    """A reviewer's note beside a window: never drawn inside the product."""
    return F(Tx(title, 12, "text/secondary", "Medium", w="fill"), *kids, name="Note (not part of the product)", d="v", gap=12, w=w)


# ---------------------------------------------------------------- pages and artboards
_cursor = {"x": 0, "y": 0, "rowh": 0, "n": 0}
_sizes_file = os.path.join(os.path.dirname(__file__), "sizes.json")
SIZES = json.load(open(_sizes_file)) if os.path.exists(_sizes_file) else {}   # frame name -> [w, h], measured by run.sh
BOARDS = []


def new_page(name, first=False):
    if first:
        lib.cmd("page.rename", name=name)
    else:
        lib.cmd("page.add", name=name)
    _cursor.update(x=0, y=0, rowh=0, n=0)


def board(name, *content, mode="Light", pad=64, d="v", est=(1000, 760), gap=24, cross="center", fill="desktop", w=None, h=None):
    """A top-level artboard; its name is the PNG's file name. 64 pt of padding holds the whole window
    shadow (offset 16 + blur 40), the frame clips, and frames never overlap (positions use measured sizes)."""
    n = F(*content, name=name, d=d, gap=gap, pad=pad, fill=fill, mode=mode, cross=cross, w=w, h=h, clip=True)
    size = SIZES.get(name, est)
    if _cursor["n"] and _cursor["n"] % 4 == 0:
        _cursor.update(x=0, y=_cursor["y"] + _cursor["rowh"] + 160, rowh=0)
    lib.emit(n, None, _cursor["x"], _cursor["y"])
    _cursor["x"] += size[0] + 160
    _cursor["rowh"] = max(_cursor["rowh"], size[1])
    _cursor["n"] += 1
    BOARDS.append(name)


def screen(name, content, mode="Light", os=None, w=900, est=None, side=None):
    if side is not None:
        board(name, window(content, os=os, w=w), side, mode=mode, d="h", cross="min", est=est or (w + 500, 800))
    else:
        board(name, window(content, os=os, w=w), mode=mode, est=est or (w + 128, 800))
