"""ClipCraft "Slate" design tokens: six themes, plus the WCAG contrast check.

Run `python3 tokens.py` to print every checked pair and fail on any below AA
(4.5:1 for text, 3:1 for controls / non-text). `python3 tokens.py --md` prints
the Markdown tables used in ../README.md.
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
    else:
        bad = check()
        for b in bad:
            print("FAIL %-14s %-18s on %-18s %5.2f < %s" % b)
        print(f"{len(PAIRS)} pairs x {len(THEMES)} themes checked, {len(bad)} below AA")
        sys.exit(1 if bad else 0)
