"""A tiny layout DSL that turns Python calls into a FigCraft command script.

Every layer is made by a FigCraft command (node.create, instance.create, variable.*, style.*,
annotation.add ...). `build.py` writes the script; `figcraft-cli run` executes it headless.
"""
import itertools
import os
import re

from tokens import T, THEMES

FONT, MONO = "Inter", "Menlo"
_n = itertools.count(1)
CMDS = []          # the script
COMP = {}          # component name -> step name
STYLE_IDS = {}     # text style name -> [refs]
NOTES = []         # (ref, label)
STYLE_MAP = {}     # (size, weight, mono) -> text style name
LANG = "en"
OS = "mac"

# ---------------------------------------------------------------- language and keys
_pt = {}
_src = os.path.join(os.path.dirname(__file__), "..", "..", "..", "src", "i18n_pt.rs")
if os.path.exists(_src):
    for a, b in re.findall(r'\(\s*"((?:[^"\\]|\\.)*)"\s*,\s*"((?:[^"\\]|\\.)*)"\s*,?\s*\)', open(_src, encoding="utf8").read()):
        _pt[a.replace('\\"', '"').replace("\\n", "\n").replace("\\\\", "\\")] = b.replace('\\"', '"').replace("\\n", "\n").replace("\\\\", "\\")
# Words the new design adds (not in src/i18n_pt.rs yet).
_pt.update({
    "Color theme": "Tema de cores", "Default": "Padrão", "Midnight": "Meia-noite", "Sepia": "Sépia", "Forest": "Floresta",
    "High contrast": "Alto contraste", "Library": "Biblioteca", "Details": "Detalhes", "Content": "Conteúdo",
    "Actions": "Ações", "Filter": "Filtrar", "Search settings": "Buscar nas configurações",
})


_OSX = [("⌘ (Ctrl on Windows and Linux)", "Ctrl"), ("⌘ (Ctrl no Windows e no Linux)", "Ctrl"), ("⌘/Ctrl", "Ctrl"), ("⌘ / Ctrl", "Ctrl"), ("⌥ Option / Alt", "Alt"), ("⇧ Shift", "Shift"),
        ("⌃, ⌥ or ⌘", "Ctrl, Alt or Win"), ("⌘-click", "Ctrl-click"), ("⌥⌘⌫", "Ctrl+Alt+Backspace"), ("⌥⌘", "Ctrl+Alt+"), ("⇧⌘", "Ctrl+Shift+"), ("⌘⏎", "Ctrl+Enter"), ("⌘⌫", "Ctrl+Backspace"),
        ("⌃Space", "Ctrl+Space"), ("⌘", "Ctrl+"), ("⌃", "Ctrl+"), ("⌥", "Alt+"), ("⇧", "Shift+"), ("⏎", "Enter"), ("⌫", "Backspace"), ("⇥", "Tab"), ("Ctrl+ ", "Ctrl "), ("Ctrl+,", "Ctrl+,")]
WARN = []


def osx(s):
    """Prose with Mac key symbols, as shown on Windows and Linux (the app does this with theme::sc)."""
    if OS == "mac":
        return s
    for a, b in _OSX:
        s = s.replace(a, b)
    return s


def L(s, *a):
    """Translate (Portuguese frames use the app's own table) and fill {} slots."""
    if LANG == "pt":
        s = _pt.get(s, s)
    for x in a:
        s = s.replace("{}", str(x), 1)
    return osx(s)


def LP(prefix, *a):
    """The app's own string that starts with `prefix` (long texts are looked up, not retyped)."""
    for k in _pt:
        if k.startswith(prefix):
            return L(k, *a)
    return L(prefix, *a)


def K(keys):
    """A shortcut as shown on this system: '⌘⇧V' on a Mac, 'Ctrl+Shift+V' elsewhere."""
    if OS == "mac" or not keys:
        return keys
    m = {"⌘": "Ctrl", "⌃": "Ctrl", "⌥": "Alt", "⇧": "Shift"}
    mods, i = [], 0
    while i < len(keys) and keys[i] in m:
        if m[keys[i]] not in mods:
            mods.append(m[keys[i]])
        i += 1
    mods.sort(key=["Ctrl", "Alt", "Shift"].index)
    rest = keys[i:].strip()
    rest = {"⏎": "Enter", "⌫": "Backspace", "⇥": "Tab", "esc": "Esc"}.get(rest, rest)
    return "+".join(mods + ([rest] if rest else []))


# ---------------------------------------------------------------- nodes
def col(c):
    if c is None:
        return "none"
    return c if c.startswith("#") else {"$var": c}


def _flat(kids):
    out = []
    for k in kids:
        if k is None:
            continue
        if isinstance(k, (list, tuple)):
            out += _flat(k)
        else:
            out.append(k)
    return out


SHADOWS = {
    "window": [{"type": "dropShadow", "color": "#00000047", "offset": [0, 18], "radius": 44}],
    "pop": [{"type": "dropShadow", "color": "#00000040", "offset": [0, 8], "radius": 24}],
    "card": [{"type": "dropShadow", "color": "#0000001F", "offset": [0, 1], "radius": 3}],
}


def F(*kids, name=None, d=None, gap=0, pad=0, w=None, h=None, fill=None, stroke=None, sw=1, sides=None, r=0,
      main=None, cross=None, clip=False, shadow=None, at=None, op=None, mode=None, note=None, kind="frame",
      dash=None, wrap=False, glow=False, amode=None):
    """A frame. d='h'|'v' turns on auto layout. w/h: number, 'fill', or None (hug with auto layout)."""
    p = {"fill": col(fill)}
    if d:
        p["layout"] = "horizontal" if d == "h" else "vertical"
        p["gap"] = gap
        p["padding"] = pad if not isinstance(pad, (list, tuple)) else list(pad)
        if main:
            p["mainAlign"] = main
        if cross:
            p["crossAlign"] = cross
        if wrap:
            p["wrap"] = True
    for axis, v in (("H", w), ("V", h)):
        if v == "fill":
            p["sizing" + axis] = "fill"
        elif v is None and d:
            p["sizing" + axis] = "hug"
        elif d or v is not None:
            p["sizing" + axis] = "fixed"
    if stroke:
        p["stroke"] = col(stroke)
        p["strokeWeight"] = sw
        p["strokeAlign"] = "inside"
        if sides:
            p["strokeSides"] = [c in sides for c in "trbl"]
        if dash:
            p["dashes"] = dash
    if r:
        p["cornerRadius"] = r
    p["clip"] = bool(clip)
    if shadow:
        p["effects"] = SHADOWS[shadow]
    if op is not None:
        p["opacity"] = op
    n = {"k": kind, "name": name, "p": p, "c": _flat(kids), "mode": mode, "note": note, "amode": amode}
    if glow and not shadow:
        n["glow"] = True
    if isinstance(w, (int, float)):
        n["w"] = w
    if isinstance(h, (int, float)):
        n["h"] = h
    if at:
        p["absolute"] = True
        n["x"], n["y"] = at
    return n


def Tx(text, size=13, c="text/primary", wt="Regular", w=None, mono=False, lines=None, align=None, lh=None,
       ls=None, deco=None, op=None, at=None, name=None, note=None, style=None):
    p = {"fill": col(c), "fontFamily": MONO if mono else FONT, "fontStyle": wt, "fontSize": size}
    if lh:
        p["lineHeight"] = lh
    if ls:
        p["letterSpacing"] = ls
    if align:
        p["textAlign"] = align
    if deco:
        p["textDecoration"] = deco
    if op is not None:
        p["opacity"] = op
    n = {"k": "text", "text": str(text).replace("▾", "⌄"), "p": p, "name": name, "note": note, "style": style}
    if OS != "mac" and any(ch in n["text"] for ch in "⌘⌥⇧⌃⏎⌫⇥"):
        WARN.append(n["text"][:80])
    if w == "fill":
        p["sizingH"] = "fill"
        p["textAutoResize"] = "truncate" if lines == 1 else "height"
    elif w is not None:
        n["w"] = w
        p["textAutoResize"] = "truncate" if lines == 1 else "height"
    if lines:
        p["maxLines"] = lines
    if at:
        p["absolute"] = True
        n["x"], n["y"] = at
    return n


ICONS = {
    "history": "M8 2.5A5.5 5.5 0 1 0 8 13.5A5.5 5.5 0 1 0 8 2.5 M8 5L8 8L10.2 9.4",
    "snippets": "M5.5 4.5L2 8L5.5 11.5 M10.5 4.5L14 8L10.5 11.5 M9 3.5L7 12.5",
    "lock": "M4 7.5L12 7.5L12 13.5L4 13.5Z M5.5 7.5L5.5 5.5A2.5 2.5 0 0 1 10.5 5.5L10.5 7.5",
    "settings": "M2.5 5L8.5 5 M12 5L13.5 5 M2.5 11L4 11 M7.5 11L13.5 11 M10.25 3.25A1.75 1.75 0 1 0 10.25 6.75A1.75 1.75 0 1 0 10.25 3.25 M5.75 9.25A1.75 1.75 0 1 0 5.75 12.75A1.75 1.75 0 1 0 5.75 9.25",
    "search": "M7 2.5A4.5 4.5 0 1 0 7 11.5A4.5 4.5 0 1 0 7 2.5 M10.3 10.3L13.5 13.5",
    "pin": "M6 2.5L10 2.5L9.5 6.5L11.5 9L4.5 9L6.5 6.5Z M8 9L8 13.5",
    "trash": "M3 4.5L13 4.5 M6.5 4.5L6.5 2.5L9.5 2.5L9.5 4.5 M4.5 4.5L5 13.5L11 13.5L11.5 4.5 M7 7L7 11 M9 7L9 11",
    "eye": "M1.5 8C3 5 5.5 3.5 8 3.5C10.5 3.5 13 5 14.5 8C13 11 10.5 12.5 8 12.5C5.5 12.5 3 11 1.5 8Z M8 6A2 2 0 1 0 8 10A2 2 0 1 0 8 6",
    "eye-off": "M1.5 8C3 5 5.5 3.5 8 3.5C10.5 3.5 13 5 14.5 8C13 11 10.5 12.5 8 12.5C5.5 12.5 3 11 1.5 8Z M2.5 2.5L13.5 13.5",
    "plus": "M8 3L8 13 M3 8L13 8",
    "minus": "M3 8L13 8",
    "x": "M4 4L12 12 M12 4L4 12",
    "check": "M3 8.5L6.2 11.7L13 5",
    "chev-r": "M6 3.5L10.5 8L6 12.5",
    "chev-l": "M10 3.5L5.5 8L10 12.5",
    "chev-d": "M3.5 6L8 10.5L12.5 6",
    "chev-u": "M3.5 10L8 5.5L12.5 10",
    "folder": "M2 4L6 4L7.5 5.5L14 5.5L14 12.5L2 12.5Z",
    "image": "M2.5 3.5L13.5 3.5L13.5 12.5L2.5 12.5Z M2.5 10.5L5.5 7.5L8 10L10 8L13.5 11.5 M10 5.5A1 1 0 1 0 10 7.5A1 1 0 1 0 10 5.5",
    "text": "M3 4.5L13 4.5 M3 8L13 8 M3 11.5L9 11.5",
    "code": "M6 2.5C4.5 2.5 4 3 4 4.5L4 6.5C4 7.5 3.5 8 2.5 8C3.5 8 4 8.5 4 9.5L4 11.5C4 13 4.5 13.5 6 13.5 M10 2.5C11.5 2.5 12 3 12 4.5L12 6.5C12 7.5 12.5 8 13.5 8C12.5 8 12 8.5 12 9.5L12 11.5C12 13 11.5 13.5 10 13.5",
    "timer": "M8 4.5A4.75 4.75 0 1 0 8 14A4.75 4.75 0 1 0 8 4.5 M8 7L8 9.5 M6.5 2L9.5 2",
    "copy": "M5.5 5.5L13.5 5.5L13.5 13.5L5.5 13.5Z M3 10.5L2.5 10.5L2.5 2.5L10.5 2.5L10.5 3",
    "paste": "M4 3.5L12 3.5L12 13.5L4 13.5Z M6 2.5L10 2.5L10 4.5L6 4.5Z",
    "more": "M3.5 8A0.5 0.5 0 1 0 4.5 8A0.5 0.5 0 1 0 3.5 8 M7.5 8A0.5 0.5 0 1 0 8.5 8A0.5 0.5 0 1 0 7.5 8 M11.5 8A0.5 0.5 0 1 0 12.5 8A0.5 0.5 0 1 0 11.5 8",
    "info": "M8 2.5A5.5 5.5 0 1 0 8 13.5A5.5 5.5 0 1 0 8 2.5 M8 7.5L8 11 M8 5L8 5.4",
    "warn": "M8 2.5L14 13L2 13Z M8 6.5L8 9.5 M8 11.2L8 11.5",
    "pause": "M5.5 3.5L5.5 12.5 M10.5 3.5L10.5 12.5",
    "play": "M5 3.5L12 8L5 12.5Z",
    "external": "M9.5 2.5L13.5 2.5L13.5 6.5 M13.5 2.5L8 8 M6.5 4L3.5 4L3.5 12.5L12 12.5L12 9.5",
    "keyboard": "M1.5 4.5L14.5 4.5L14.5 11.5L1.5 11.5Z M4 7L4.5 7 M6.5 7L7 7 M9 7L9.5 7 M11.5 7L12 7 M5 9.5L11 9.5",
    "window": "M2 3L14 3L14 13L2 13Z M2 6L14 6",
    "panel": "M2 3L14 3L14 13L2 13Z M9.5 3L9.5 13",
    "undo": "M4 6.5L9.5 6.5A3 3 0 0 1 9.5 12.5L6 12.5 M6 4L3.5 6.5L6 9",
    "palette": "M8 2.5A5.5 5.5 0 1 0 8 13.5C9 13.5 9.3 12.8 9 12C8.6 11 9.3 10 10.5 10L12 10C13 10 13.5 9.3 13.5 8.5C13.5 5.5 11 2.5 8 2.5",
    "shield": "M8 2L13 4L13 8C13 11 10.8 13 8 14C5.2 13 3 11 3 8L3 4Z",
    "ban": "M8 2.5A5.5 5.5 0 1 0 8 13.5A5.5 5.5 0 1 0 8 2.5 M4.2 4.2L11.8 11.8",
    "menu": "M2.5 4.5L13.5 4.5 M2.5 8L13.5 8 M2.5 11.5L13.5 11.5",
    "file": "M4 2L9.5 2L12 4.5L12 14L4 14Z M9.5 2L9.5 4.5L12 4.5",
    "popup": "M2 3L14 3L14 11L2 11Z M5 13.5L11 13.5",
    "import": "M8 2.5L8 9.5 M5 7L8 10L11 7 M3 13L13 13",
    "export": "M8 10L8 3 M5 5.5L8 2.5L11 5.5 M3 13L13 13",
    "edit": "M3 13L3.5 10L10.5 3L13 5.5L6 12.5Z",
    "sun": "M8 5.5A2.5 2.5 0 1 0 8 10.5A2.5 2.5 0 1 0 8 5.5 M8 1.5L8 3 M8 13L8 14.5 M1.5 8L3 8 M13 8L14.5 8 M3.4 3.4L4.5 4.5 M11.5 11.5L12.6 12.6 M3.4 12.6L4.5 11.5 M11.5 4.5L12.6 3.4",
    "moon": "M12.5 9.5A5.5 5.5 0 0 1 6.5 3.5A5.5 5.5 0 1 0 12.5 9.5Z",
    "square": "M4 4L12 4L12 12L4 12Z",
    "gear": "M8 5.5A2.5 2.5 0 1 0 8 10.5A2.5 2.5 0 1 0 8 5.5 M8 1.5L8 3.2 M8 12.8L8 14.5 M1.5 8L3.2 8 M12.8 8L14.5 8 M3.4 3.4L4.6 4.6 M11.4 11.4L12.6 12.6 M3.4 12.6L4.6 11.4 M11.4 4.6L12.6 3.4",
    "bookmark": "M4.5 2.5L11.5 2.5L11.5 13.5L8 11L4.5 13.5Z",
    "stack": "M8 2.5L14 5.5L8 8.5L2 5.5Z M2 8.5L8 11.5L14 8.5 M2 11L8 14L14 11",
    "wifi": "M2 6.5C5.5 3.5 10.5 3.5 14 6.5 M4.2 9C6.5 7.2 9.5 7.2 11.8 9 M8 11.8L8 12.2",
    "app": "M4.5 3.5L11.5 3.5L11.5 13.5L4.5 13.5Z M6.5 2.5L9.5 2.5L9.5 4.5L6.5 4.5Z M6.5 7.5L9.5 7.5 M6.5 10L9.5 10",
    "help": "M8 2.5A5.5 5.5 0 1 0 8 13.5A5.5 5.5 0 1 0 8 2.5 M6.3 6.3A1.8 1.8 0 1 1 8 8.3L8 9.3 M8 11L8 11.4",
}


def Ic(name, c="text/secondary", sw=1.5, note=None, at=None):
    v = {"k": "vector", "path": ICONS[name], "x": 0, "y": 0,
         "p": {"fill": "none", "stroke": col(c), "strokeWeight": sw, "strokeCap": "round", "strokeJoin": "round"}}
    f = F(v, name="icon/" + name, w=16, h=16, note=note, at=at)
    return f


def El(size, fill, stroke=None, sw=1, at=None):
    p = {"fill": col(fill)}
    if stroke:
        p.update(stroke=col(stroke), strokeWeight=sw, strokeAlign="inside")
    n = {"k": "ellipse", "w": size, "h": size, "p": p}
    if at:
        p["absolute"] = True
        n["x"], n["y"] = at
    return n


def Inst(comp, w=None, note=None, **props):
    return {"k": "inst", "comp": comp, "iprops": props, "w": w, "note": note}


def sp(w=None, h=None):
    """A spacer: fills the main axis when no size is given."""
    return F(name="spacer", d="h", w=w if w is not None else "fill", h=h if h is not None else 1)


def hline():
    return F(name="divider", d="h", w="fill", h=1, fill="border/subtle")


def vline():
    return F(name="divider", d="v", w=1, h="fill", fill="border/subtle")


# ---------------------------------------------------------------- emitter
def emit(n, parent=None, x=None, y=None):
    ref = f"n{next(_n)}"
    k = n["k"]
    if k == "inst":
        prm = {"component": {"$ref": COMP[n["comp"]]}}
        if parent:
            prm["parent"] = {"$ref": parent}
        CMDS.append({"command": "instance.create", "as": ref, "params": prm})
        if n["iprops"]:
            CMDS.append({"command": "instance.setProperties", "params": {"ids": [{"$ref": ref}], "properties": n["iprops"]}})
        if n.get("w") == "fill":
            CMDS.append({"command": "node.set", "params": {"ids": [{"$ref": ref}], "sizingH": "fill"}})
        if n.get("note"):
            NOTES.append((ref, n["note"]))
        return ref
    prm = {"type": "frame" if k == "component" else k, "props": dict(n["p"]), "select": False}
    if k == "component":
        prm["type"] = "component"
    if n.get("name"):
        prm["name"] = n["name"]
    if parent:
        prm["parent"] = {"$ref": parent}
    for key in ("w", "h"):
        if key in n:
            prm["width" if key == "w" else "height"] = n[key]
    if "x" in n:
        prm["x"], prm["y"] = n["x"], n["y"]
    if x is not None:
        prm["x"], prm["y"] = x, y
    if k == "text":
        prm["text"] = n["text"]
    if k == "vector":
        prm["path"] = n["path"]
    if n.get("glow"):
        prm["props"]["effects"] = [{"type": "dropShadow", "color": "#00000000", "offset": [0, 0], "radius": 14, "spread": 1}]
    CMDS.append({"command": "node.create", "as": ref, "params": prm})
    if n.get("glow"):
        CMDS.append({"command": "variable.bind", "params": {"ids": [{"$ref": ref}], "field": "effects/0/color", "variable": "fx/glow"}})
    if n.get("amode"):
        CMDS.append({"command": "variable.setMode", "params": {"ids": [{"$ref": ref}], "collection": "Accent", "mode": n["amode"]}})
    if n.get("mode"):
        CMDS.append({"command": "variable.setMode", "params": {"ids": [{"$ref": ref}], "collection": "Theme", "mode": n["mode"]}})
    if n.get("note"):
        NOTES.append((ref, n["note"]))
    if k == "text":
        st = STYLE_MAP.get((n["p"]["fontSize"], n["p"]["fontStyle"], n["p"]["fontFamily"] == MONO))
        if st:
            STYLE_IDS.setdefault(st, []).append({"$ref": ref})
    if n.get("prop"):
        CMDS.append({"command": "component.addProperty", "params": {"id": {"$ref": ref}, "name": n["prop"], "type": "text"}})
    for c in n.get("c", []):
        emit(c, ref)
    return ref


def component(name, node):
    node["k"] = "component"
    node["name"] = name
    return node


def cmd(command, **params):
    CMDS.append({"command": command, "params": params})
