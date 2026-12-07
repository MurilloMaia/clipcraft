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
LANG = "en"
OS = "mac"

# ---------------------------------------------------------------- scales (bound to the Metrics variables)
SPACE = {2: "space/0.5", 4: "space/1", 8: "space/2", 12: "space/3", 16: "space/4", 20: "space/5", 24: "space/6", 32: "space/8"}
_SNAP = {1: 2, 3: 4, 5: 4, 6: 8, 7: 8, 10: 8, 14: 12, 18: 16, 22: 24, 26: 24, 28: 32, 30: 32, 36: 32}
RADII = {"bar": 2, "badge": 4, "control": 6, "card": 8, "dialog": 12, "full": 999}
_RNAME = {2: "bar", 4: "badge", 6: "control", 8: "card", 12: "dialog", 999: "full"}
_RSNAP = {3: 4, 5: 6, 7: 8, 9: 999, 10: 12, 11: 999, 16: 999, 22: 999}
OS_MODE = {"mac": "macOS", "win": "Windows", "gnome": "GNOME", "kde": "KDE"}
CONTROL_R = {"mac": 6, "win": 4, "gnome": 6, "kde": 4}
BIND = {}          # (field, variable) -> [refs]
ESTYLE = {}        # effect style name -> [refs]
OFFSCALE = []      # values that had to be snapped (should stay empty)


def space(v):
    """A gap or padding value on the spacing scale (2 4 8 12 16 20 24 32; artboards may use 40 48 64)."""
    if v in SPACE or v == 0 or (v > 32 and v % 8 == 0):
        return v
    OFFSCALE.append(v)
    return _SNAP.get(v, min(SPACE, key=lambda s: abs(s - v)))


def radius(r):
    """(value, token): r is a token name or a number on the radius scale. 'control' follows the system."""
    if isinstance(r, str):
        return (CONTROL_R[OS] if r == "control" else RADII[r]), r
    if r not in _RNAME:
        OFFSCALE.append(("r", r))
        r = _RSNAP.get(r, 6)
    name = _RNAME[r]
    return (CONTROL_R[OS] if name == "control" else r), name


# ---------------------------------------------------------------- type scale: five steps, fixed line heights
STYLE_MAP = {
    (20, "Semi Bold", False): "Title/20", (15, "Semi Bold", False): "Heading/15",
    (13, "Regular", False): "Body/13", (13, "Medium", False): "Body/13 Medium",
    (12, "Regular", False): "Label/12", (12, "Medium", False): "Label/12 Medium",
    (11, "Regular", False): "Caption/11", (11, "Medium", False): "Caption/11 Medium",
    (12, "Regular", True): "Mono/12",
}
LINE = {20: 28, 15: 20, 13: 18, 12: 16, 11: 14}
MONO_LINE = 18


def type_step(size, wt, mono):
    """Any request lands on one of the nine styles."""
    if mono:
        return 12, "Regular"
    if size >= 18:
        return 20, "Semi Bold"
    if size >= 14:
        return 15, "Semi Bold"
    return size, ("Regular" if wt == "Regular" else "Medium")


# ---------------------------------------------------------------- language and keys
_pt = {}
_src = os.path.join(os.path.dirname(__file__), "..", "..", "..", "crates", "clipcraft-i18n", "locales", "pt-BR.yml")
if os.path.exists(_src):
    # One entry per line: "English": "Português", both JSON-style strings (see locales/pt-BR.yml).
    import json
    _dec = json.JSONDecoder()
    for _line in open(_src, encoding="utf8").read().splitlines():
        if _line.startswith('"'):
            _k, _end = _dec.raw_decode(_line)
            _v, _ = _dec.raw_decode(_line[_end + 2:])
            _pt[_k] = _v
NB = " "
# Words the new design adds or rewrites (not in locales/pt-BR.yml yet), and the sample content of the
# Portuguese frames. The glossary of locales/pt-BR.yml is kept: "Secrets" / "o secret" stay in English
# (#23), the exclude feature is "apps ignorados" (#22), pausing is "Pausado" / "o salvamento" (#20).
_pt.update({
    "Color theme": "Tema de cores", "Default": "Padrão", "Midnight": "Meia-noite", "Sepia": "Sépia", "Forest": "Floresta",
    "High contrast": "Alto contraste", "Library": "Biblioteca", "Details": "Detalhes", "Content": "Conteúdo",
    "Actions": "Ações", "Filter": "Filtrar", "Search settings": "Buscar nas configurações", "Search history": "Buscar no histórico", "System": "Sistema",
    # M18 / M19 rewrites
    "Remove from history": "Remover do histórico", "Copy only": "Apenas copiar", "Match system": "Automático (sistema)",
    "Exclude apps": "Apps ignorados", "Recent": "Recentes", "Last used": "Último uso", "Times used": "Vezes usado", "From": "Origem",
    "Keep": "Manter", "Type the shortcut": "Digitar o atalho", "Delete secret": "Apagar secret", "Delete snippet": "Apagar snippet",
    "Delete this snippet? You can't undo this.": "Apagar este snippet? Não dá para desfazer.",
    "Delete this secret? You can't undo this.": "Apagar este secret? Não dá para desfazer.",
    "Delete this folder and its snippets? You can't undo this.": "Apagar esta pasta e os snippets dela? Não dá para desfazer.",
    "This can't be undone.": "Não dá para desfazer.", "{} characters": "{} caracteres", "now": "agora", "never": "nunca",
    "Paused. New copies aren't saved.": "Pausado. Novas cópias não são salvas.", "Resume": "Retomar",
    "macOS is blocking paste. Items are copied; press ⌘V yourself.": "O macOS está bloqueando a colagem. Os itens são copiados; aperte ⌘V.",
    "Fix…": "Resolver…", "Folder": "Pasta", "Show in the menu-bar menu and the snippets pop-up": "Mostrar no menu da barra de menus e no pop-up de snippets",
    "Show in the tray menu and the snippets pop-up": "Mostrar no menu da bandeja e no pop-up de snippets",
    "↑ ↓ to move, Return to paste": "↑ ↓ para mover, Return para colar", "↑ ↓ to move, Enter to paste": "↑ ↓ para mover, Enter para colar",
    "⌘ + number pastes that row": "⌘ + número cola a linha", "All shortcuts…": "Todos os atalhos…",
    "Nothing copied yet": "Nada copiado ainda", "No matches": "Nenhum resultado", "No folders yet": "Nenhuma pasta ainda", "No secrets yet": "Nenhum secret ainda",
    "No snippets in this folder": "Nenhum snippet nesta pasta",
    "Couldn't open the history": "Não foi possível abrir o histórico", "Try again": "Tentar de novo",
    "The system vault is locked": "O cofre do sistema está bloqueado", "Unlock…": "Desbloquear…", "Loading…": "Carregando…",
    "Secrets are stored in {}, not in ClipCraft's files.": "Os secrets ficam no {}, não nos arquivos do ClipCraft.",
    "This theme has its own accent.": "Este tema tem sua própria cor.",
    "Sepia, Midnight, Forest and High contrast use their own colors.": "Sépia, Meia-noite, Floresta e Alto contraste usam cores próprias.",
    "Back": "Voltar", "Next": "Avançar", "Shortcut": "Atalho", "Position": "Posição", "Apps": "Apps", "Confidential copies": "Cópias confidenciais",
    "Network": "Rede", "How ClipCraft spots sensitive text": "Como o ClipCraft detecta texto sensível", "Resume saving": "Retomar o salvamento",
    "Not a valid pattern: missing }": "Padrão inválido: falta }", "Add by name": "Adicionar pelo nome", "Solid": "Opaco", "Clear": "Transparente",
    "Characters shown per item": "Caracteres mostrados por item", "Picture size": "Tamanho das imagens", "Format": "Formatar",
    "Show icons for pinned and temporary items": "Mostrar ícones de itens fixados e temporários",
    "Use number keys as shortcuts (⌘ + number)": "Usar teclas numéricas como atalho (⌘ + número)",
    "Secrets always show with a lock and their name only.": "Os secrets sempre aparecem com um cadeado e só o nome.",
    "Paste": "Colar", "Open a folder": "Abrir uma pasta", "Action": "Ação", "Keys and clicks": "Teclas e cliques",
    # sample content of the Portuguese frames
    "Meeting notes: move the launch review to Thursday 3pm and invite the design team.": "Anotações da reunião: adiar a revisão do lançamento para quinta às 15h e chamar o time de design.",
    "Order #48213 — tracking 1Z999AA10123456784": "Pedido nº 48213 — rastreio 1Z999AA10123456784", "Bank card": "Cartão do banco",
    "GitHub token": "Token do GitHub", "Wi-Fi at home": "Wi-Fi de casa", "Thanks": "Obrigado", "Signature": "Assinatura", "Notes": "Notas",
    "Replies": "Respostas", "Stamps": "Carimbos", "Sample config": "Config de exemplo", "Best regards,": "Atenciosamente,",
    "Thanks for getting in touch! I'll get back to you soon.": "Obrigado pelo contato! Respondo em breve.",
    "Thanks for getting in touch!\nI'll get back to you soon.": "Obrigado pelo contato!\nRespondo em breve.",
    "Preview": "Pré-visualização",
})

_MODS = "⌃⌥⇧⌘"


def chord(s):
    """Modifier glyphs in Apple's order: ⌃ ⌥ ⇧ ⌘, then the key."""
    return re.sub("[%s]{2,}" % _MODS, lambda m: "".join(sorted(m.group(0), key=_MODS.index)), s)


_MAC = [("⌘ (Ctrl on Windows and Linux)", "⌘"), ("⌘ (Ctrl no Windows e no Linux)", "⌘"), ("⌘/Ctrl", "⌘"), ("⌘ / Ctrl", "⌘"), ("⌥ Option / Alt", "⌥"), ("⇧ Shift", "⇧"),
        ("menu-bar / tray", "menu-bar"), ("Enter to paste", "Return to paste"), ("Enter para colar", "Return para colar"), ("Enter to copy", "Return to copy"),
        ("Works with Enter", "Works with Return"), ("Funciona com Enter", "Funciona com Return")]
_OSX = [("⌘ (Ctrl on Windows and Linux)", "Ctrl"), ("⌘ (Ctrl no Windows e no Linux)", "Ctrl"), ("⌘/Ctrl", "Ctrl"), ("⌘ / Ctrl", "Ctrl"), ("⌥ Option / Alt", "Alt"), ("⇧ Shift", "Shift"),
        ("menu-bar / tray", "tray"), ("Return", "Enter"),
        ("⌃, ⌥ or ⌘", "Ctrl, Alt or Win"), ("⌘-click", "Ctrl-click"), ("⌥⌘⌫", "Ctrl+Alt+Backspace"), ("⌥⌘", "Ctrl+Alt+"), ("⇧⌘", "Ctrl+Shift+"), ("⌘⏎", "Ctrl+Enter"), ("⌘⌫", "Ctrl+Backspace"),
        ("⌃Space", "Ctrl+Space"), ("⌘ + ", "Ctrl + "), ("⌘", "Ctrl+"), ("⌃", "Ctrl+"), ("⌥", "Alt+"), ("⇧", "Shift+"), ("⏎", "Enter"), ("⌫", "Backspace"), ("⇥", "Tab"), ("Ctrl+ ", "Ctrl "), ("Ctrl+,", "Ctrl+,")]
WARN = []


def osx(s):
    """Per-system wording: Mac key symbols in Apple's order on a Mac, words on Windows and Linux. Never "X / Y"."""
    s = chord(s)
    for a, b in (_MAC if OS == "mac" else _OSX):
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


def ago(n, unit):
    """One unit style everywhere: number, no-break space, unit ("32 s", "2 min", "1 d")."""
    return f"{n}{NB}{unit}"


def K(keys):
    """A shortcut as shown on this system: '⇧⌘V' on a Mac (⌃⌥⇧⌘ order), 'Ctrl+Shift+V' elsewhere."""
    if not keys:
        return keys
    if OS == "mac":
        return chord(keys)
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


# Elevation: three effect styles whose colour is bound to shadow/color (none in High contrast).
SHADOWS = {
    "window": ("Elevation/Window", [{"type": "dropShadow", "color": "#14181F2E", "offset": [0, 16], "radius": 40}]),
    "pop": ("Elevation/Pop-over", [{"type": "dropShadow", "color": "#14181F2E", "offset": [0, 8], "radius": 24}]),
    "card": ("Elevation/Card", [{"type": "dropShadow", "color": "#14181F2E", "offset": [0, 1], "radius": 2}]),
}


def F(*kids, name=None, d=None, gap=0, pad=0, w=None, h=None, fill=None, stroke=None, sw=1, sides=None, r=0,
      main=None, cross=None, clip=False, shadow=None, at=None, op=None, mode=None, note=None, kind="frame",
      dash=None, wrap=False, glow=False, amode=None, salign="inside", minw=None):
    """A frame. d='h'|'v' turns on auto layout. w/h: number, 'fill', or None (hug with auto layout).
    gap / pad snap to the spacing scale and r to the radius scale; both are bound to Metrics variables."""
    p = {"fill": col(fill)}
    binds = []
    if d:
        p["layout"] = "horizontal" if d == "h" else "vertical"
        gap = space(gap)
        p["gap"] = gap
        pads = [space(x) for x in (pad if isinstance(pad, (list, tuple)) else [pad] * 4)]
        p["padding"] = pads
        if gap:
            binds.append(("gap", SPACE.get(gap)))
        for side, v in zip(("paddingTop", "paddingRight", "paddingBottom", "paddingLeft"), pads):
            if v:
                binds.append((side, SPACE.get(v)))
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
        p["strokeAlign"] = salign
        if sides:
            p["strokeSides"] = [c in sides for c in "trbl"]
        if dash:
            p["dashes"] = dash
    if r:
        val, tok = radius(r)
        p["cornerRadius"] = val
        binds.append(("cornerRadius", "radius/" + tok))
    if minw:
        p["minWidth"] = minw
    p["clip"] = bool(clip)
    if op is not None:
        p["opacity"] = op
    if not name:
        name = "Row" if d == "h" else "Column" if d == "v" else "Box"
    n = {"k": kind, "name": name, "p": p, "c": _flat(kids), "mode": mode, "note": note, "amode": amode, "os": OS,
         "binds": [b for b in binds if b[1]], "estyle": SHADOWS[shadow][0] if shadow else None}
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
    """Text in one of the nine text styles (see STYLE_MAP); the line height comes from the style."""
    size, wt = type_step(size, wt, mono)
    p = {"fill": col(c), "fontFamily": MONO if mono else FONT, "fontStyle": wt, "fontSize": size,
         "lineHeight": MONO_LINE if mono else LINE[size]}
    if align:
        p["textAlign"] = align
    if deco:
        p["textDecoration"] = deco
    if op is not None:
        p["opacity"] = op
    n = {"k": "text", "text": str(text).replace("▾", "⌄"), "p": p, "name": name, "note": note, "style": style, "os": OS}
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
    "link": "M7 9A2.6 2.6 0 0 0 10.7 9L12.7 7A2.6 2.6 0 0 0 9 3.3L8.2 4.1 M9 7A2.6 2.6 0 0 0 5.3 7L3.3 9A2.6 2.6 0 0 0 7 12.7L7.8 11.9",
    "wrench": "M10.5 2.5A3.2 3.2 0 0 0 7.2 6.6L2.5 11.3L4.7 13.5L9.4 8.8A3.2 3.2 0 0 0 13.5 5.5L11.3 7.2L9.3 6.7L8.8 4.7Z",
    "menubar": "M2 3L14 3L14 13L2 13Z M2 5.5L14 5.5 M4 4.2L6.5 4.2",
    "funnel": "M2.5 3.5L13.5 3.5L9.5 8.5L9.5 12.5L6.5 13.5L6.5 8.5Z",
    "contrast": "M8 2.5A5.5 5.5 0 1 0 8 13.5A5.5 5.5 0 1 0 8 2.5 M8 2.5L8 13.5 M8 5.5L12.6 5.5 M8 8L13.5 8 M8 10.5L12.6 10.5",
    "indent": "M2.5 4L13.5 4 M7 8L13.5 8 M2.5 12L13.5 12 M2.5 6.5L4.5 8L2.5 9.5",
    "rows": "M2.5 3.5L13.5 3.5L13.5 7L2.5 7Z M2.5 9L13.5 9L13.5 12.5L2.5 12.5Z",
    "dot": "M8 5.5A2.5 2.5 0 1 0 8 10.5A2.5 2.5 0 1 0 8 5.5",
}


def scale_path(d, s):
    """Scale an icon path (M, L, C, A, Z with absolute coordinates) by s."""
    out = []
    for cmdl, args in re.findall(r"([MLCAZ])([^MLCAZ]*)", d):
        nums = [float(x) for x in args.replace(",", " ").split()]
        if cmdl == "A":
            for i in range(0, len(nums), 7):
                a = nums[i:i + 7]
                nums[i:i + 7] = [a[0] * s, a[1] * s, a[2], a[3], a[4], a[5] * s, a[6] * s]
        else:
            nums = [x * s for x in nums]
        out.append(cmdl + " ".join(("%g" % x) for x in nums))
    return " ".join(out)


def Ic(name, c="text/secondary", sw=1.5, note=None, at=None, size=16):
    """A line icon: 16 pt box, 1.5 pt stroke (24 pt and 12 pt are the same drawing, scaled; the stroke stays 1.5)."""
    path = ICONS[name] if size == 16 else scale_path(ICONS[name], size / 16)
    v = {"k": "vector", "path": path, "x": 0, "y": 0, "name": "glyph", "os": OS,
         "p": {"fill": "none", "stroke": col(c), "strokeWeight": sw, "strokeCap": "round", "strokeJoin": "round"}}
    f = F(v, name="icon/" + name, w=size, h=size, note=note, at=at)
    return f


def El(size, fill, stroke=None, sw=1, at=None):
    """A circle. Raw hex is used only for system chrome (traffic lights) and app-icon placeholders."""
    p = {"fill": col(fill)}
    if stroke:
        p.update(stroke=col(stroke), strokeWeight=sw, strokeAlign="inside")
    n = {"k": "ellipse", "w": size, "h": size, "p": p, "os": OS}
    if at:
        p["absolute"] = True
        n["x"], n["y"] = at
    return n


def Inst(comp, w=None, note=None, **props):
    return {"k": "inst", "comp": comp, "iprops": props, "w": w, "note": note, "os": OS}


def sp(w=None, h=None):
    """A spacer: fills the main axis when no size is given."""
    return F(name="spacer", d="h", w=w if w is not None else "fill", h=h if h is not None else 1)


def hline():
    return F(name="divider", d="h", w="fill", h=1, fill="border/subtle")


def vline():
    return F(name="divider", d="v", w=1, h="fill", fill="border/subtle")


# ---------------------------------------------------------------- emitter
def emit(n, parent=None, x=None, y=None, pos="mac"):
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
        prm["props"]["effects"] = [{"type": "dropShadow", "color": "#00000000", "offset": [0, 0], "radius": 12, "spread": 0}]
    CMDS.append({"command": "node.create", "as": ref, "params": prm})
    for field, var in n.get("binds", []):
        BIND.setdefault((field, var), []).append({"$ref": ref})
    if n.get("estyle"):
        ESTYLE.setdefault(n["estyle"], []).append({"$ref": ref})
    if n.get("os", "mac") != pos:
        CMDS.append({"command": "variable.setMode", "params": {"ids": [{"$ref": ref}], "collection": "Metrics", "mode": OS_MODE[n["os"]]}})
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
        emit(c, ref, pos=n.get("os", pos))
    return ref


def component(name, node):
    node["k"] = "component"
    node["name"] = name
    return node


def cmd(command, **params):
    CMDS.append({"command": command, "params": params})
