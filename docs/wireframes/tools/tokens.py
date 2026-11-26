"""ClipCraft "Slate" design tokens: six themes, plus the WCAG contrast check.

Run `python3 tokens.py` to print every checked pair and fail on any below AA
(4.5:1 for text, 3:1 for controls / non-text), for the six themes and for the six accents.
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
    "bg/hover":         ["#E4E7EC", "#2A2E38", "#1C2747", "#E3D6BD", "#223529", "#262626"],
    "bg/selected":      ["#DCE8FB", "#1F3558", "#123A55", "#EBD9B0", "#173A2C", "#00306B"],
    "border/subtle":    ["#DADEE5", "#2D323C", "#223052", "#D9CBB0", "#263A30", "#5C5C5C"],
    "border/control":   ["#737C8B", "#7C8698", "#6C82B5", "#857558", "#7A9C8B", "#FFFFFF"],
    "text/primary":     ["#14181F", "#F1F3F7", "#EAF2FF", "#2B2317", "#ECF5EF", "#FFFFFF"],
    "text/secondary":   ["#414956", "#C2C8D2", "#B4C0DC", "#4D4232", "#BFD0C6", "#F0F0F0"],
    "text/tertiary":    ["#566070", "#9DA6B5", "#93A1C2", "#5F5340", "#9DB3A7", "#D6D6D6"],
    "accent/fill":      ["#1F5FD0", "#7DB0FF", "#22E4FF", "#9A4B12", "#5FD9A3", "#FFD60A"],
    "accent/on-fill":   ["#FFFFFF", "#0B1626", "#04121C", "#FFFFFF", "#06231A", "#000000"],
    "accent/text":      ["#1B55BD", "#8CBBFF", "#4DE9FF", "#8A4210", "#6FE0AE", "#FFD60A"],
    "focus/ring":       ["#1F5FD0", "#8CBBFF", "#4DE9FF", "#8A4210", "#6FE0AE", "#FFD60A"],
    "kind/pinned":      ["#7D5200", "#F2BE5C", "#FFC24A", "#734D00", "#F2C45C", "#FFC83D"],
    "kind/pinned-bg":   ["#FBF0D9", "#3A2F14", "#3A2D10", "#F3E2B8", "#3A3415", "#3D2E00"],
    "kind/temporary":   ["#9A430A", "#FF9D5C", "#FF9A57", "#93400B", "#FFA366", "#FFA057"],
    "kind/temporary-bg":["#FCE9DC", "#40281A", "#3F2414", "#F6DCC6", "#3D2A1B", "#401E00"],
    "kind/secret":      ["#5B3FD6", "#B7A4FF", "#B59CFF", "#5A3FB8", "#C0AEFF", "#C9B8FF"],
    "kind/secret-bg":   ["#ECE8FC", "#2B2550", "#261F52", "#E6DDF2", "#2A2C4A", "#1F1250"],
    "state/danger":     ["#B4233C", "#FF8093", "#FF7A90", "#A8243A", "#FF8A8A", "#FF8A9A"],
    "state/danger-bg":  ["#FBE6EA", "#45202A", "#451C28", "#F5D9D6", "#44221F", "#4A0012"],
    "state/danger-fill":["#B4233C", "#FF8093", "#FF7A90", "#A8243A", "#FF8A8A", "#FF8A9A"],
    "state/on-danger":  ["#FFFFFF", "#2A0A10", "#2A0A10", "#FFFFFF", "#2A0A0A", "#000000"],
    "state/success":    ["#0B6E45", "#5FD9A3", "#3DF5A0", "#2F6B2F", "#7BE0A0", "#5CF0A8"],
    "state/success-bg": ["#DFF3EA", "#17382B", "#0E3A2A", "#DCE8CC", "#1A3C2A", "#003D22"],
    "code/keyword":     ["#8A2DA8", "#D69CFF", "#C9A2FF", "#8A2D8A", "#D6A8FF", "#E0B0FF"],
    "code/string":      ["#0B6E45", "#7BD8A8", "#5BEFB0", "#2F6B2F", "#9BE0A0", "#7DF0B0"],
    "code/number":      ["#9A430A", "#FFAE78", "#FFB070", "#93400B", "#FFB680", "#FFB070"],
    "code/comment":     ["#566070", "#9DA6B5", "#93A1C2", "#5F5340", "#9DB3A7", "#D6D6D6"],
    "overlay/scrim":    ["#14181F66", "#00000099", "#00000099", "#2B231766", "#00000099", "#000000B3"],
    "shadow/color":     ["#14181F2E", "#00000073", "#00000080", "#2B23172E", "#00000073", "#00000000"],
    # Effects (Settings → Appearance: Glow, Glass panels, Background). They work in every theme
    # except High contrast, which draws none of them.
    "fx/glow":          ["#1F5FD047", "#7DB0FF73", "#22E4FF73", "#9A4B1247", "#5FD9A373", "#00000000"],
    "fx/grid":          ["#14181F0A", "#FFFFFF0A", "#FFFFFF0A", "#2B23170A", "#FFFFFF0A", "#00000000"],
    "fx/grid-major":    ["#14181F17", "#FFFFFF17", "#FFFFFF17", "#2B231717", "#FFFFFF17", "#00000000"],
    "fx/glass-sidebar": ["#ECEEF2EB", "#111317E1", "#070A12E1", "#EADFCBEB", "#0B1310E1", "#000000FF"],
    "fx/glass-surface": ["#FFFFFFEB", "#1E2128E1", "#121A30E1", "#FBF6EAEB", "#17241EE1", "#0A0A0AFF"],
    "desktop":          ["#C9D2E0", "#0A0B0E", "#04060C", "#D6C7A8", "#070C0A", "#1A1A1A"],
}

TEXT, UI = 4.5, 3.0
BGS = ["bg/window", "bg/sidebar", "bg/surface", "bg/raised", "bg/hover", "bg/selected"]
PAIRS = []
for fg in ["text/primary", "text/secondary", "text/tertiary", "accent/text"]:
    PAIRS += [(fg, bg, TEXT) for bg in BGS]
for fg in ["kind/pinned", "kind/temporary", "kind/secret", "state/danger", "state/success"]:
    PAIRS += [(fg, bg, TEXT) for bg in ["bg/window", "bg/sidebar", "bg/surface", "bg/raised", "bg/selected"]]
PAIRS += [
    ("accent/on-fill", "accent/fill", TEXT),
    ("state/on-danger", "state/danger-fill", TEXT),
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
PAIRS += [("focus/ring", "bg/selected", UI), ("accent/fill", "bg/selected", UI), ("border/control", "bg/selected", UI),
          ("border/control", "bg/hover", UI)]


# The six accent colours of Settings → Appearance (src/theme.rs: Accent::ALL). They apply to
# the Default colour theme, so each has a Light and a Dark set: fill, text on the fill, accent
# text / focus ring, and the selected-row tint. Blue is the Default theme's own accent above.
# Fills are the app's own (theme.rs `Accent::colors`); text and tints are derived from them.
ACCENT_KEYS = ["accent/fill", "accent/on-fill", "accent/text", "bg/selected"]
ACCENTS = {
    "Cyan":    {"Light": ["#006BA1", "#FFFFFF", "#006091", "#DBEAF2"], "Dark": ["#22E4FF", "#041B1F", "#3DE7FF", "#18414A"]},
    "Blue":    {"Light": ["#1F5FD0", "#FFFFFF", "#1B55BD", "#DCE8FB"], "Dark": ["#7DB0FF", "#0B1626", "#8CBBFF", "#1F3558"]},
    "Violet":  {"Light": ["#6247EB", "#FFFFFF", "#5840D4", "#E9E5FC"], "Dark": ["#B59CFF", "#16131F", "#BEA8FF", "#3C3853"]},
    "Emerald": {"Light": ["#0B7449", "#FFFFFF", "#0A6842", "#DDECE6"], "Dark": ["#3DF5A0", "#071D13", "#54F6AB", "#1D4035"]},
    "Amber":   {"Light": ["#8B5B00", "#FFFFFF", "#7D5200", "#EFE8DB"], "Dark": ["#FFC24A", "#1F1709", "#FFC960", "#453A26"]},
    "Rose":    {"Light": ["#BF285D", "#FFFFFF", "#AC2454", "#F6E1E8"], "Dark": ["#FF7AA8", "#1F0F14", "#FF8AB2", "#533141"]},
}
# Every pair above that has an accent token or the selected tint on either side.
ACCENT_PAIRS = [p for p in PAIRS if any(k in ACCENT_KEYS or k == "focus/ring" for k in p[:2])]


def accent_value(token, accent, mode):
    """A token's colour in the Default theme (mode Light or Dark) with this accent."""
    fill, on, text, sel = ACCENTS[accent][mode]
    over = {"accent/fill": fill, "accent/on-fill": on, "accent/text": text, "focus/ring": text if mode == "Dark" else fill, "bg/selected": sel}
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
    for need, label in ((TEXT, "text pairs (need 4.5)"), (UI, "control / non-text pairs (need 3.0)")):
        out.append(f"| {label} | " + " | ".join(f"{min(ratio(accent_value(fg, a, m), accent_value(bg, a, m)) for fg, bg, n in ACCENT_PAIRS if n == need):.2f}" for a, m in cols) + " |")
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
    lo = [min(ratio(T[fg][i], T[bg][i]) for fg, bg, n in PAIRS if n == TEXT) for i in range(len(THEMES))]
    lu = [min(ratio(T[fg][i], T[bg][i]) for fg, bg, n in PAIRS if n == UI) for i in range(len(THEMES))]
    out.append("")
    out.append("| Lowest ratio | " + " | ".join(THEMES) + " |\n|---|" + "---|" * len(THEMES))
    out.append("| text pairs (need 4.5) | " + " | ".join(f"{x:.2f}" for x in lo) + " |")
    out.append("| control / non-text pairs (need 3.0) | " + " | ".join(f"{x:.2f}" for x in lu) + " |")
    return "\n".join(out)


if __name__ == "__main__":
    if "--md" in sys.argv:
        print(md())
    elif "--accents-md" in sys.argv:
        print(accents_md())
    else:
        bad = check()
        abad = check_accents()
        for b in bad + abad:
            print("FAIL %-14s %-18s on %-18s %5.2f < %s" % b)
        print(f"{len(PAIRS)} pairs x {len(THEMES)} themes checked, {len(bad)} below AA")
        print(f"{len(ACCENT_PAIRS)} accent pairs x {len(ACCENTS)} accents x 2 modes checked, {len(abad)} below AA")
        sys.exit(1 if bad or abad else 0)
