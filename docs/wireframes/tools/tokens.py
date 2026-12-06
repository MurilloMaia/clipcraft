"""ClipCraft "Slate" design tokens: six themes, plus the WCAG contrast check.

Run `python3 tokens.py` to print every checked pair and fail on any below AA
(4.5:1 for text, 3:1 for controls / non-text), for the six themes and for the seven accents.
The selected row has headroom targets (5.0 / 3.3), glass panels are checked composited, and same-hue
fills must differ in lightness by 1.08 : 1.
`python3 tokens.py --md` and `--accents-md` print the Markdown tables of ../CONTRAST.md.
"""
import sys

THEMES = ["Light", "Dark", "Midnight", "Sepia", "Forest", "High contrast"]

#            token               Light      Dark       Midnight   Sepia      Forest     High contrast
T = {
    "bg/window":        ["#F6F7F9", "#16181D", "#0B1020", "#F4ECDD", "#101A16", "#000000"],
    "bg/sidebar":       ["#ECEEF2", "#111317", "#070A12", "#EADFCB", "#0B1310", "#000000"],
    "bg/surface":       ["#FFFFFF", "#1E2128", "#121A30", "#FBF6EA", "#17241E", "#0A0A0A"],
    "bg/raised":        ["#FFFFFF", "#262A33", "#1A2440", "#FFFBF2", "#1E2F27", "#141414"],
    "bg/hover":         ["#E4E7EC", "#2A2E38", "#1C2747", "#E6DAC3", "#1F2F26", "#262626"],
    "bg/selected":      ["#DCE8FB", "#293346", "#10334B", "#E8D09B", "#173A2C", "#00306B"],
    "border/subtle":    ["#DADEE5", "#2D323C", "#223052", "#D9CBB0", "#263A30", "#5C5C5C"],
    "border/control":   ["#737C8B", "#7C8698", "#6C82B5", "#786A4F", "#7A9C8B", "#FFFFFF"],
    "text/primary":     ["#14181F", "#F1F3F7", "#EAF2FF", "#2B2317", "#ECF5EF", "#FFFFFF"],
    "text/secondary":   ["#414956", "#C2C8D2", "#B4C0DC", "#4D4232", "#BFD0C6", "#F0F0F0"],
    "text/tertiary":    ["#566070", "#9DA6B5", "#93A1C2", "#5A4E3B", "#9DB3A7", "#D6D6D6"],
    "accent/fill":      ["#1F5FD0", "#7DB0FF", "#56BFD8", "#9A4B12", "#5FD9A3", "#FFD60A"],
    "accent/on-fill":   ["#FFFFFF", "#0B1626", "#04121C", "#FFFFFF", "#06231A", "#000000"],
    "accent/text":      ["#1B55BD", "#8CBBFF", "#7AD7EC", "#8A4210", "#6FE0AE", "#FFD60A"],
    "focus/ring":       ["#1F5FD0", "#8CBBFF", "#7AD7EC", "#8A4210", "#6FE0AE", "#FFD60A"],
    "kind/pinned":      ["#7D5200", "#F2BE5C", "#FFC24A", "#734D00", "#F2C45C", "#FFC83D"],
    "kind/pinned-bg":   ["#FBF0D9", "#3A2F14", "#3A2D10", "#F6EBCF", "#3A3415", "#3D2E00"],
    "kind/temporary":   ["#9A430A", "#FF9D5C", "#FF9A57", "#873A0A", "#FFA366", "#FFA057"],
    "kind/temporary-bg":["#FCE9DC", "#40281A", "#3F2414", "#F6DCC6", "#3D2A1B", "#401E00"],
    "kind/secret":      ["#5B3FD6", "#B7A4FF", "#B59CFF", "#6B3F5A", "#C0AEFF", "#C9B8FF"],
    "kind/secret-bg":   ["#ECE8FC", "#2B2550", "#261F52", "#ECDCD8", "#2A2C4A", "#1F1250"],
    "state/danger":     ["#B4233C", "#FF8093", "#FF7A90", "#9C2136", "#FF8A8A", "#FF8A9A"],
    "state/danger-bg":  ["#FBE6EA", "#45202A", "#451C28", "#F5D9D6", "#44221F", "#4A0012"],
    "state/danger-fill":["#B4233C", "#FF6B6B", "#FF6B6B", "#9C2136", "#FF6B6B", "#FF8A9A"],
    "state/on-danger":  ["#FFFFFF", "#2A0A10", "#2A0A10", "#FFFFFF", "#2A0A0A", "#000000"],
    "state/success":    ["#0B6E45", "#5FD9A3", "#3DF5A0", "#275C27", "#7BE0A0", "#5CF0A8"],
    "state/success-bg": ["#DFF3EA", "#17382B", "#0E3A2A", "#DCE8CC", "#1A3C2A", "#003D22"],
    "code/keyword":     ["#8A2DA8", "#D69CFF", "#C9A2FF", "#8A2D8A", "#D6A8FF", "#E0B0FF"],
    "code/string":      ["#0B6E45", "#7BD8A8", "#5BEFB0", "#275C27", "#9BE0A0", "#7DF0B0"],
    "code/number":      ["#9A430A", "#FFAE78", "#FFB070", "#873A0A", "#FFB680", "#FFB070"],
    "code/comment":     ["#566070", "#9DA6B5", "#93A1C2", "#5A4E3B", "#9DB3A7", "#D6D6D6"],
    "overlay/scrim":    ["#14181F66", "#00000099", "#00000099", "#2B231766", "#00000099", "#000000B3"],
    "shadow/color":     ["#14181F2E", "#00000073", "#00000080", "#2B23172E", "#00000073", "#00000000"],
    # Effects (Settings → Appearance: Glow, Glass panels, Background). They work in every theme
    # except High contrast, which draws none of them.
    "fx/glow":          ["#1F5FD047", "#7DB0FF73", "#56BFD873", "#9A4B1247", "#5FD9A373", "#00000000"],
    "fx/grid":          ["#14181F0A", "#FFFFFF0A", "#FFFFFF0A", "#2B23170A", "#FFFFFF0A", "#00000000"],
    "fx/grid-major":    ["#14181F17", "#FFFFFF17", "#FFFFFF17", "#2B231717", "#FFFFFF17", "#00000000"],
    "fx/glass-sidebar": ["#ECEEF2EB", "#111317E1", "#070A12E1", "#EADFCBEB", "#0B1310E1", "#000000FF"],
    "fx/glass-surface": ["#FFFFFFEB", "#1E2128E1", "#121A30E1", "#FBF6EAEB", "#17241EE1", "#0A0A0AFF"],
    "desktop":          ["#C9D2E0", "#0A0B0E", "#04060C", "#D6C7A8", "#070C0A", "#1A1A1A"],
}

TEXT, UI = 4.5, 3.0
# Headroom for the selected row, where the eye is: the timestamp / row number (text/tertiary) and
# control borders on bg/selected must clear 5.0 and 3.3, not just 4.5 and 3.0 (critique M1).
HEAD_TEXT, HEAD_UI = 5.0, 3.3
BGS = ["bg/window", "bg/sidebar", "bg/surface", "bg/raised", "bg/hover", "bg/selected"]
PAIRS = []
for fg in ["text/primary", "text/secondary", "text/tertiary", "accent/text"]:
    PAIRS += [(fg, bg, HEAD_TEXT if (fg, bg) == ("text/tertiary", "bg/selected") else TEXT) for bg in BGS]
for fg in ["kind/pinned", "kind/temporary", "kind/secret", "state/danger", "state/success"]:
    PAIRS += [(fg, bg, TEXT) for bg in ["bg/window", "bg/sidebar", "bg/surface", "bg/raised", "bg/selected"]]
PAIRS += [
    ("accent/on-fill", "accent/fill", TEXT),
    ("state/on-danger", "state/danger-fill", TEXT),
    # Hovered and pressed buttons: the label colour at 10 % over the fill (src/theme.rs
    # `hover_over`). A fill that passes at rest can still fail here (#241's first Light + Coral).
    ("accent/on-fill", "accent/fill-hover", TEXT),
    ("state/on-danger", "state/danger-fill-hover", TEXT),
    ("kind/pinned", "kind/pinned-bg", TEXT), ("kind/temporary", "kind/temporary-bg", TEXT),
    ("kind/secret", "kind/secret-bg", TEXT), ("state/danger", "state/danger-bg", TEXT),
    ("state/success", "state/success-bg", TEXT),
    ("text/primary", "kind/pinned-bg", TEXT), ("text/primary", "kind/temporary-bg", TEXT),
    ("text/primary", "state/danger-bg", TEXT), ("text/primary", "state/success-bg", TEXT),
    ("code/keyword", "bg/surface", TEXT), ("code/string", "bg/surface", TEXT),
    ("code/number", "bg/surface", TEXT), ("code/comment", "bg/surface", TEXT),
    ("code/keyword", "bg/window", TEXT), ("code/string", "bg/window", TEXT),
    ("code/number", "bg/window", TEXT), ("code/comment", "bg/window", TEXT),
]
for bg in ["bg/window", "bg/sidebar", "bg/surface", "bg/raised"]:
    PAIRS += [("border/control", bg, UI), ("focus/ring", bg, UI), ("accent/fill", bg, UI),
              ("state/danger-fill", bg, UI)]
PAIRS += [("bg/surface", "text/primary", TEXT)]   # shortcut badges and tooltips: inverse chip
PAIRS += [("focus/ring", "bg/selected", UI), ("accent/fill", "bg/selected", UI), ("border/control", "bg/selected", HEAD_UI),
          ("border/control", "bg/hover", UI)]

# Glass panels: the panel fill is see-through, so text on it is checked against the fill composited
# over the worst thing behind it (the window colour with a major grid line). Selected rows and
# hovered rows are opaque fills (bg/selected, bg/hover), so glass never lowers their contrast.
GLASS = [(fg, panel, TEXT) for panel in ("fx/glass-surface", "fx/glass-sidebar") for fg in ("text/primary", "text/secondary", "text/tertiary", "accent/text")]
GLASS += [("border/control", "fx/glass-surface", UI), ("border/control", "fx/glass-sidebar", UI)]
# Same-hue fills must be told apart by lightness too (critique M15): at least 1.08 : 1.
DISTINCT = {"Sepia": [("bg/selected", "bg/hover"), ("kind/pinned-bg", "bg/selected"), ("kind/pinned-bg", "bg/hover")],
            "Forest": [("bg/selected", "bg/hover")], "Midnight": [("bg/selected", "bg/hover")]}
DISTINCT_MIN = 1.08


def rgba(h):
    h = h.lstrip("#")
    return [int(h[i:i + 2], 16) for i in (0, 2, 4)] + [int(h[6:8], 16) / 255 if len(h) == 8 else 1.0]


def over(top, bottom):
    """`top` (may have alpha) drawn over the opaque `bottom`."""
    t, b = rgba(top), rgba(bottom)
    return "#" + "".join("%02X" % round(t[i] * t[3] + b[i] * (1 - t[3])) for i in range(3))


HOVER_ALPHA = "1A"   # 26 / 255, as `hover_over` in src/theme.rs


def hover_fill(on, fill):
    """The fill of a hovered or pressed primary / danger button: `on` at 10 % over `fill`."""
    return over("#" + on.lstrip("#")[:6] + HOVER_ALPHA, fill)


# Derived tokens (not in the design file): the button hover fills, so the tables cover them too.
T["accent/fill-hover"] = [hover_fill(T["accent/on-fill"][i], T["accent/fill"][i]) for i in range(len(THEMES))]
T["state/danger-fill-hover"] = [hover_fill(T["state/on-danger"][i], T["state/danger-fill"][i]) for i in range(len(THEMES))]


def glass_bg(panel, i):
    return over(T[panel][i], over(T["fx/grid-major"][i], T["bg/window"][i]))


def check_glass():
    bad = []
    for i, th in enumerate(THEMES):
        for fg, panel, need in GLASS:
            r = ratio(T[fg][i], glass_bg(panel, i))
            if r < need:
                bad.append((th, fg, panel + " (composited)", round(r, 2), need))
        for a, b in DISTINCT.get(th, []):
            r = ratio(T[a][i], T[b][i])
            if r < DISTINCT_MIN:
                bad.append((th, a, b + " (distinct)", round(r, 2), DISTINCT_MIN))
    return bad


# The seven accent colours of Settings → Appearance (src/theme.rs: Accent::ALL). They apply to
# the Default colour theme, so each has a Light and a Dark set: fill, text on the fill, accent
# text / focus ring, and the selected-row tint. Coral is the new-install brand default.
# Fills are the app's own (theme.rs `Accent::colors`); text and tints are derived from them.
ACCENT_KEYS = ["accent/fill", "accent/on-fill", "accent/text", "bg/selected"]
ACCENT_DERIVED = ["accent/fill-hover"]   # computed from the fill and the text on it
ACCENTS = {
    "Coral":   {"Light": ["#B83F2F", "#FFFFFF", "#AE3A2E", "#F8E4E0"], "Dark": ["#F08070", "#2A1410", "#FF9A8D", "#4A2926"]},
    "Cyan":    {"Light": ["#006BA1", "#FFFFFF", "#006091", "#DBEAF2"], "Dark": ["#22E4FF", "#041B1F", "#3DE7FF", "#183941"]},
    "Blue":    {"Light": ["#1F5FD0", "#FFFFFF", "#1B55BD", "#DCE8FB"], "Dark": ["#7DB0FF", "#0B1626", "#8CBBFF", "#293346"]},
    "Violet":  {"Light": ["#6247EB", "#FFFFFF", "#5840D4", "#E9E5FC"], "Dark": ["#B59CFF", "#16131F", "#BEA8FF", "#333046"]},
    "Emerald": {"Light": ["#0B7449", "#FFFFFF", "#0A6842", "#DDECE6"], "Dark": ["#3DF5A0", "#071D13", "#54F6AB", "#1B372F"]},
    "Amber":   {"Light": ["#8B5B00", "#FFFFFF", "#7D5200", "#EFE8DB"], "Dark": ["#FFC24A", "#1F1709", "#FFC960", "#3B3324"]},
    "Rose":    {"Light": ["#BF285D", "#FFFFFF", "#AC2454", "#F6E1E8"], "Dark": ["#FF7AA8", "#1F0F14", "#FF8AB2", "#452C39"]},
}
# Every pair above that has an accent token or the selected tint on either side.
ACCENT_PAIRS = [p for p in PAIRS if any(k in ACCENT_KEYS or k in ACCENT_DERIVED or k == "focus/ring" for k in p[:2])]


def accent_value(token, accent, mode):
    """A token's colour in the Default theme (mode Light or Dark) with this accent."""
    fill, on, text, sel = ACCENTS[accent][mode]
    over = {"accent/fill": fill, "accent/on-fill": on, "accent/text": text, "focus/ring": text if mode == "Dark" else fill, "bg/selected": sel}
    over["accent/fill-hover"] = hover_fill(on, fill)
    if accent == "Blue":
        over["focus/ring"] = T["focus/ring"][THEMES.index(mode)]
    return over.get(token, T[token][THEMES.index(mode)])


def check_accents():
    bad = []
    for a in ACCENTS:
        for mode in ("Light", "Dark"):
            for fg, bg, need in ACCENT_PAIRS:
                r = ratio(accent_value(fg, a, mode), accent_value(bg, a, mode))
                if r < need:
                    bad.append((f"{a} {mode}", fg, bg, round(r, 2), need))
    return bad


def accents_md():
    cols = [(a, m) for a in ACCENTS for m in ("Light", "Dark")]
    out = ["| Token | " + " | ".join(f"{a} {m}" for a, m in cols) + " |\n|---|" + "---|" * len(cols)]
    for i, k in enumerate(ACCENT_KEYS):
        out.append(f"| `{k}` | " + " | ".join(f"`{ACCENTS[a][m][i]}`" for a, m in cols) + " |")
    out.append("")
    out.append("| Foreground on background | Needs | " + " | ".join(f"{a} {m}" for a, m in cols) + " |\n|---|---|" + "---|" * len(cols))
    for fg, bg, need in ACCENT_PAIRS:
        out.append(f"| `{fg}` on `{bg}` | {need}:1 | " + " | ".join(f"{ratio(accent_value(fg, a, m), accent_value(bg, a, m)):.2f}" for a, m in cols) + " |")
    out.append("")
    out.append("| Lowest ratio | " + " | ".join(f"{a} {m}" for a, m in cols) + " |\n|---|" + "---|" * len(cols))
    for test, label in ((lambda n: n >= TEXT, "text pairs (need 4.5)"), (lambda n: n < TEXT, "control / non-text pairs (need 3.0)")):
        out.append(f"| {label} | " + " | ".join(f"{min(ratio(accent_value(fg, a, m), accent_value(bg, a, m)) for fg, bg, n in ACCENT_PAIRS if test(n)):.2f}" for a, m in cols) + " |")
    out.append(f"| `text/tertiary` on `bg/selected` (need {HEAD_TEXT}) | " + " | ".join(f"{ratio(accent_value('text/tertiary', a, m), accent_value('bg/selected', a, m)):.2f}" for a, m in cols) + " |")
    out.append(f"| `border/control` on `bg/selected` (need {HEAD_UI}) | " + " | ".join(f"{ratio(accent_value('border/control', a, m), accent_value('bg/selected', a, m)):.2f}" for a, m in cols) + " |")
    return "\n".join(out)


def lum(h):
    h = h.lstrip("#")[:6]
    c = [int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    c = [x / 12.92 if x <= 0.03928 else ((x + 0.055) / 1.055) ** 2.4 for x in c]
    return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]


def ratio(a, b):
    la, lb = sorted([lum(a), lum(b)], reverse=True)
    return (la + 0.05) / (lb + 0.05)


def check():
    bad = []
    for fg, bg, need in PAIRS:
        for i, th in enumerate(THEMES):
            r = ratio(T[fg][i], T[bg][i])
            if r < need:
                bad.append((th, fg, bg, round(r, 2), need))
    return bad


def md():
    out = []
    out.append("| Token | " + " | ".join(THEMES) + " |\n|---|" + "---|" * len(THEMES))
    for k, v in T.items():
        out.append(f"| `{k}` | " + " | ".join(f"`{x}`" for x in v) + " |")
    out.append("")
    out.append("| Foreground on background | Needs | " + " | ".join(THEMES) + " |\n|---|---|" + "---|" * len(THEMES))
    for fg, bg, need in PAIRS:
        out.append(f"| `{fg}` on `{bg}` | {need}:1 | " + " | ".join(f"{ratio(T[fg][i], T[bg][i]):.2f}" for i in range(len(THEMES))) + " |")
    for fg, panel, need in GLASS:
        out.append(f"| `{fg}` on `{panel}` over window + grid | {need}:1 | " + " | ".join(f"{ratio(T[fg][i], glass_bg(panel, i)):.2f}" for i in range(len(THEMES))) + " |")
    lo = [min(ratio(T[fg][i], T[bg][i]) for fg, bg, n in PAIRS if n >= TEXT) for i in range(len(THEMES))]
    lu = [min(ratio(T[fg][i], T[bg][i]) for fg, bg, n in PAIRS if n < TEXT) for i in range(len(THEMES))]
    out.append("")
    out.append("| Lowest ratio | " + " | ".join(THEMES) + " |\n|---|" + "---|" * len(THEMES))
    out.append("| text pairs (need 4.5) | " + " | ".join(f"{x:.2f}" for x in lo) + " |")
    out.append("| control / non-text pairs (need 3.0) | " + " | ".join(f"{x:.2f}" for x in lu) + " |")
    out.append(f"| `text/tertiary` on `bg/selected` (need {HEAD_TEXT}) | " + " | ".join(f"{ratio(T['text/tertiary'][i], T['bg/selected'][i]):.2f}" for i in range(len(THEMES))) + " |")
    out.append(f"| `border/control` on `bg/selected` (need {HEAD_UI}) | " + " | ".join(f"{ratio(T['border/control'][i], T['bg/selected'][i]):.2f}" for i in range(len(THEMES))) + " |")
    out.append("")
    out.append("| Same-hue fills, lightness apart (need 1.08) | " + " | ".join(THEMES) + " |\n|---|" + "---|" * len(THEMES))
    for a, b in [("bg/selected", "bg/hover"), ("kind/pinned-bg", "bg/selected"), ("kind/pinned-bg", "bg/hover")]:
        out.append(f"| `{a}` and `{b}` | " + " | ".join((f"{ratio(T[a][i], T[b][i]):.2f}" + ("" if (a, b) in DISTINCT.get(th, []) else " (hues differ)")) for i, th in enumerate(THEMES)) + " |")
    return "\n".join(out)


if __name__ == "__main__":
    if "--md" in sys.argv:
        print(md())
    elif "--accents-md" in sys.argv:
        print(accents_md())
    else:
        bad = check()
        abad = check_accents()
        gbad = check_glass()
        for b in bad + abad + gbad:
            print("FAIL %-14s %-18s on %-18s %5.2f < %s" % b)
        print(f"{len(PAIRS)} pairs x {len(THEMES)} themes checked, {len(bad)} below AA")
        print(f"{len(ACCENT_PAIRS)} accent pairs x {len(ACCENTS)} accents x 2 modes checked, {len(abad)} below AA")
        print(f"{len(GLASS)} glass-composited pairs x {len(THEMES)} themes and {sum(len(v) for v in DISTINCT.values())} lightness-apart pairs checked, {len(gbad)} failing")
        print(f"selected-row headroom: text/tertiary on bg/selected >= {HEAD_TEXT}, border/control on bg/selected >= {HEAD_UI} (themes and accents)")
        sys.exit(1 if bad or abad or gbad else 0)
