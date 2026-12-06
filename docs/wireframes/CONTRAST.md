# Contrast of every checked pair

Made by `python3 tools/tokens.py --md`. WCAG 2.x contrast ratio, sRGB. Text pairs need 4.5:1, control and non-text pairs need 3:1. Nothing is below its target.

Three checks were added after the design critique (M1, M15):

- **Headroom on the selected row.** `text/tertiary` on `bg/selected` (the timestamp and the row number of the selected row) must reach 5.0:1 and `border/control` on `bg/selected` 3.3:1, in every theme and with every accent. The "Needs" column shows these targets.
- **Glass panels.** With Glass panels on, the panel fill is see-through. Text and control borders are checked against the fill composited over the window colour with a major grid line behind it (the rows "over window + grid"). Selected and hovered rows are opaque fills, so glass never lowers their contrast; the glow is drawn outside the row and the control, never behind text.
- **Same-hue fills.** Where the selected, hover and pinned fills share a hue (Sepia, Forest, Midnight) they must differ in lightness by at least 1.08:1. Where the hues differ (blue selection on a grey hover) the number is given for reference.

| Foreground on background | Needs | Light | Dark | Midnight | Sepia | Forest | High contrast |
|---|---|---|---|---|---|---|---|
| `text/primary` on `bg/window` | 4.5:1 | 16.60 | 15.99 | 16.81 | 13.20 | 15.98 | 21.00 |
| `text/primary` on `bg/sidebar` | 4.5:1 | 15.32 | 16.74 | 17.57 | 11.74 | 16.93 | 21.00 |
| `text/primary` on `bg/surface` | 4.5:1 | 17.79 | 14.50 | 15.33 | 14.37 | 14.43 | 19.80 |
| `text/primary` on `bg/raised` | 4.5:1 | 17.79 | 12.94 | 13.61 | 15.00 | 12.66 | 18.42 |
| `text/primary` on `bg/hover` | 4.5:1 | 14.35 | 12.22 | 13.03 | 11.20 | 12.64 | 15.13 |
| `text/primary` on `bg/selected` | 4.5:1 | 14.39 | 11.41 | 11.67 | 10.27 | 11.25 | 12.84 |
| `text/secondary` on `bg/window` | 4.5:1 | 8.47 | 10.56 | 10.38 | 8.36 | 11.05 | 18.43 |
| `text/secondary` on `bg/sidebar` | 4.5:1 | 7.82 | 11.06 | 10.85 | 7.43 | 11.71 | 18.43 |
| `text/secondary` on `bg/surface` | 4.5:1 | 9.08 | 9.58 | 9.47 | 9.10 | 9.98 | 17.37 |
| `text/secondary` on `bg/raised` | 4.5:1 | 9.08 | 8.54 | 8.40 | 9.50 | 8.75 | 16.17 |
| `text/secondary` on `bg/hover` | 4.5:1 | 7.33 | 8.07 | 8.05 | 7.09 | 8.74 | 13.28 |
| `text/secondary` on `bg/selected` | 4.5:1 | 7.34 | 7.54 | 7.21 | 6.51 | 7.78 | 11.27 |
| `text/tertiary` on `bg/window` | 4.5:1 | 5.93 | 7.23 | 7.32 | 6.91 | 7.99 | 14.45 |
| `text/tertiary` on `bg/sidebar` | 4.5:1 | 5.47 | 7.58 | 7.65 | 6.15 | 8.47 | 14.45 |
| `text/tertiary` on `bg/surface` | 4.5:1 | 6.36 | 6.56 | 6.67 | 7.53 | 7.22 | 13.62 |
| `text/tertiary` on `bg/raised` | 4.5:1 | 6.36 | 5.85 | 5.92 | 7.86 | 6.33 | 12.68 |
| `text/tertiary` on `bg/hover` | 4.5:1 | 5.13 | 5.53 | 5.67 | 5.87 | 6.32 | 10.41 |
| `text/tertiary` on `bg/selected` | 5.0:1 | 5.14 | 5.17 | 5.08 | 5.38 | 5.63 | 8.84 |
| `accent/text` on `bg/window` | 4.5:1 | 6.36 | 9.02 | 11.50 | 6.24 | 10.96 | 14.88 |
| `accent/text` on `bg/sidebar` | 4.5:1 | 5.87 | 9.45 | 12.02 | 5.55 | 11.62 | 14.88 |
| `accent/text` on `bg/surface` | 4.5:1 | 6.82 | 8.18 | 10.49 | 6.79 | 9.90 | 14.02 |
| `accent/text` on `bg/raised` | 4.5:1 | 6.82 | 7.30 | 9.31 | 7.09 | 8.68 | 13.05 |
| `accent/text` on `bg/hover` | 4.5:1 | 5.50 | 6.90 | 8.92 | 5.29 | 8.67 | 10.72 |
| `accent/text` on `bg/selected` | 4.5:1 | 5.51 | 6.44 | 7.99 | 4.86 | 7.72 | 9.10 |
| `kind/pinned` on `bg/window` | 4.5:1 | 6.36 | 10.40 | 11.78 | 6.41 | 10.86 | 13.58 |
| `kind/pinned` on `bg/sidebar` | 4.5:1 | 5.87 | 10.89 | 12.31 | 5.70 | 11.50 | 13.58 |
| `kind/pinned` on `bg/surface` | 4.5:1 | 6.82 | 9.43 | 10.74 | 6.98 | 9.81 | 12.80 |
| `kind/pinned` on `bg/raised` | 4.5:1 | 6.82 | 8.41 | 9.54 | 7.29 | 8.60 | 11.91 |
| `kind/pinned` on `bg/selected` | 4.5:1 | 5.51 | 7.42 | 8.18 | 4.99 | 7.64 | 8.31 |
| `kind/temporary` on `bg/window` | 4.5:1 | 6.16 | 8.65 | 9.03 | 6.78 | 9.04 | 10.42 |
| `kind/temporary` on `bg/sidebar` | 4.5:1 | 5.68 | 9.06 | 9.43 | 6.03 | 9.58 | 10.42 |
| `kind/temporary` on `bg/surface` | 4.5:1 | 6.60 | 7.85 | 8.23 | 7.38 | 8.17 | 9.82 |
| `kind/temporary` on `bg/raised` | 4.5:1 | 6.60 | 7.00 | 7.31 | 7.70 | 7.16 | 9.14 |
| `kind/temporary` on `bg/selected` | 4.5:1 | 5.34 | 6.18 | 6.27 | 5.28 | 6.37 | 6.37 |
| `kind/secret` on `bg/window` | 4.5:1 | 6.27 | 8.26 | 8.26 | 7.20 | 9.09 | 11.78 |
| `kind/secret` on `bg/sidebar` | 4.5:1 | 5.78 | 8.65 | 8.64 | 6.41 | 9.63 | 11.78 |
| `kind/secret` on `bg/surface` | 4.5:1 | 6.72 | 7.49 | 7.54 | 7.84 | 8.21 | 11.11 |
| `kind/secret` on `bg/raised` | 4.5:1 | 6.72 | 6.68 | 6.69 | 8.19 | 7.20 | 10.34 |
| `kind/secret` on `bg/selected` | 4.5:1 | 5.43 | 5.90 | 5.74 | 5.61 | 6.40 | 7.21 |
| `state/danger` on `bg/window` | 4.5:1 | 6.03 | 7.41 | 7.61 | 6.66 | 7.83 | 9.35 |
| `state/danger` on `bg/sidebar` | 4.5:1 | 5.57 | 7.76 | 7.95 | 5.93 | 8.30 | 9.35 |
| `state/danger` on `bg/surface` | 4.5:1 | 6.47 | 6.72 | 6.94 | 7.25 | 7.08 | 8.82 |
| `state/danger` on `bg/raised` | 4.5:1 | 6.47 | 5.99 | 6.16 | 7.57 | 6.21 | 8.21 |
| `state/danger` on `bg/selected` | 4.5:1 | 5.23 | 5.29 | 5.28 | 5.19 | 5.52 | 5.72 |
| `state/success` on `bg/window` | 4.5:1 | 5.88 | 10.10 | 13.31 | 6.76 | 11.01 | 14.48 |
| `state/success` on `bg/sidebar` | 4.5:1 | 5.43 | 10.57 | 13.92 | 6.01 | 11.67 | 14.48 |
| `state/success` on `bg/surface` | 4.5:1 | 6.31 | 9.16 | 12.14 | 7.36 | 9.95 | 13.66 |
| `state/success` on `bg/raised` | 4.5:1 | 6.31 | 8.17 | 10.78 | 7.68 | 8.73 | 12.71 |
| `state/success` on `bg/selected` | 4.5:1 | 5.10 | 7.21 | 9.25 | 5.26 | 7.75 | 8.86 |
| `accent/on-fill` on `accent/fill` | 4.5:1 | 5.82 | 8.23 | 8.88 | 6.20 | 9.45 | 14.88 |
| `state/on-danger` on `state/danger-fill` | 4.5:1 | 6.47 | 6.58 | 6.58 | 7.82 | 6.60 | 9.35 |
| `accent/on-fill` on `accent/fill-hover` | 4.5:1 | 4.78 | 6.83 | 7.31 | 5.03 | 7.84 | 11.88 |
| `state/on-danger` on `state/danger-fill-hover` | 4.5:1 | 5.47 | 5.53 | 5.53 | 6.39 | 5.54 | 7.58 |
| `kind/pinned` on `kind/pinned-bg` | 4.5:1 | 6.03 | 7.70 | 8.36 | 6.34 | 7.63 | 8.55 |
| `kind/temporary` on `kind/temporary-bg` | 4.5:1 | 5.60 | 6.66 | 6.79 | 6.05 | 6.91 | 7.42 |
| `kind/secret` on `kind/secret-bg` | 4.5:1 | 5.60 | 6.59 | 6.54 | 6.36 | 6.90 | 9.35 |
| `state/danger` on `state/danger-bg` | 4.5:1 | 5.42 | 5.87 | 5.82 | 5.88 | 6.19 | 7.20 |
| `state/success` on `state/success-bg` | 4.5:1 | 5.45 | 7.29 | 8.91 | 6.22 | 7.55 | 8.57 |
| `text/primary` on `kind/pinned-bg` | 4.5:1 | 15.73 | 11.84 | 11.93 | 13.06 | 11.22 | 13.21 |
| `text/primary` on `kind/temporary-bg` | 4.5:1 | 15.11 | 12.30 | 12.65 | 11.78 | 12.21 | 14.96 |
| `text/primary` on `state/danger-bg` | 4.5:1 | 14.92 | 12.66 | 12.86 | 11.64 | 12.63 | 16.16 |
| `text/primary` on `state/success-bg` | 4.5:1 | 15.38 | 11.55 | 11.25 | 12.14 | 10.95 | 12.42 |
| `code/keyword` on `bg/surface` | 4.5:1 | 6.95 | 7.72 | 8.30 | 6.90 | 8.34 | 11.15 |
| `code/string` on `bg/surface` | 4.5:1 | 6.31 | 9.38 | 11.86 | 7.36 | 10.37 | 14.11 |
| `code/number` on `bg/surface` | 4.5:1 | 6.60 | 8.88 | 9.62 | 7.38 | 9.37 | 11.03 |
| `code/comment` on `bg/surface` | 4.5:1 | 6.36 | 6.56 | 6.67 | 7.53 | 7.22 | 13.62 |
| `code/keyword` on `bg/window` | 4.5:1 | 6.48 | 8.51 | 9.10 | 6.34 | 9.23 | 11.82 |
| `code/string` on `bg/window` | 4.5:1 | 5.88 | 10.34 | 13.00 | 6.76 | 11.48 | 14.96 |
| `code/number` on `bg/window` | 4.5:1 | 6.16 | 9.79 | 10.54 | 6.78 | 10.37 | 11.70 |
| `code/comment` on `bg/window` | 4.5:1 | 5.93 | 7.23 | 7.32 | 6.91 | 7.99 | 14.45 |
| `border/control` on `bg/window` | 3.0:1 | 3.93 | 4.84 | 4.96 | 4.50 | 5.89 | 21.00 |
| `focus/ring` on `bg/window` | 3.0:1 | 5.43 | 9.02 | 11.50 | 6.24 | 10.96 | 14.88 |
| `accent/fill` on `bg/window` | 3.0:1 | 5.43 | 8.06 | 8.87 | 5.28 | 10.11 | 14.88 |
| `state/danger-fill` on `bg/window` | 3.0:1 | 6.03 | 6.40 | 6.82 | 6.66 | 6.41 | 9.35 |
| `border/control` on `bg/sidebar` | 3.0:1 | 3.63 | 5.07 | 5.18 | 4.01 | 6.24 | 21.00 |
| `focus/ring` on `bg/sidebar` | 3.0:1 | 5.01 | 9.45 | 12.02 | 5.55 | 11.62 | 14.88 |
| `accent/fill` on `bg/sidebar` | 3.0:1 | 5.01 | 8.44 | 9.27 | 4.70 | 10.71 | 14.88 |
| `state/danger-fill` on `bg/sidebar` | 3.0:1 | 5.57 | 6.70 | 7.13 | 5.93 | 6.79 | 9.35 |
| `border/control` on `bg/surface` | 3.0:1 | 4.21 | 4.39 | 4.52 | 4.90 | 5.32 | 19.80 |
| `focus/ring` on `bg/surface` | 3.0:1 | 5.82 | 8.18 | 10.49 | 6.79 | 9.90 | 14.02 |
| `accent/fill` on `bg/surface` | 3.0:1 | 5.82 | 7.31 | 8.09 | 5.75 | 9.13 | 14.02 |
| `state/danger-fill` on `bg/surface` | 3.0:1 | 6.47 | 5.81 | 6.22 | 7.25 | 5.79 | 8.82 |
| `border/control` on `bg/raised` | 3.0:1 | 4.21 | 3.91 | 4.01 | 5.12 | 4.66 | 18.42 |
| `focus/ring` on `bg/raised` | 3.0:1 | 5.82 | 7.30 | 9.31 | 7.09 | 8.68 | 13.05 |
| `accent/fill` on `bg/raised` | 3.0:1 | 5.82 | 6.52 | 7.18 | 6.00 | 8.01 | 13.05 |
| `state/danger-fill` on `bg/raised` | 3.0:1 | 6.47 | 5.18 | 5.52 | 7.57 | 5.08 | 8.21 |
| `bg/surface` on `text/primary` | 4.5:1 | 17.79 | 14.50 | 15.33 | 14.37 | 14.43 | 19.80 |
| `focus/ring` on `bg/selected` | 3.0:1 | 4.71 | 6.44 | 7.99 | 4.86 | 7.72 | 9.10 |
| `accent/fill` on `bg/selected` | 3.0:1 | 4.71 | 5.75 | 6.16 | 4.11 | 7.12 | 9.10 |
| `border/control` on `bg/selected` | 3.3:1 | 3.41 | 3.45 | 3.44 | 3.51 | 4.15 | 12.84 |
| `border/control` on `bg/hover` | 3.0:1 | 3.40 | 3.70 | 3.84 | 3.82 | 4.66 | 15.13 |
| `text/primary` on `fx/glass-surface` over window + grid | 4.5:1 | 17.49 | 14.30 | 15.17 | 14.12 | 14.22 | 19.80 |
| `text/secondary` on `fx/glass-surface` over window + grid | 4.5:1 | 8.93 | 9.44 | 9.37 | 8.94 | 9.84 | 17.37 |
| `text/tertiary` on `fx/glass-surface` over window + grid | 4.5:1 | 6.25 | 6.47 | 6.60 | 7.39 | 7.11 | 13.62 |
| `accent/text` on `fx/glass-surface` over window + grid | 4.5:1 | 6.70 | 8.07 | 10.38 | 6.67 | 9.76 | 14.02 |
| `text/primary` on `fx/glass-sidebar` over window + grid | 4.5:1 | 15.18 | 16.30 | 17.23 | 11.72 | 16.51 | 21.00 |
| `text/secondary` on `fx/glass-sidebar` over window + grid | 4.5:1 | 7.75 | 10.77 | 10.64 | 7.42 | 11.42 | 18.43 |
| `text/tertiary` on `fx/glass-sidebar` over window + grid | 4.5:1 | 5.42 | 7.38 | 7.50 | 6.14 | 8.26 | 14.45 |
| `accent/text` on `fx/glass-sidebar` over window + grid | 4.5:1 | 5.82 | 9.20 | 11.79 | 5.54 | 11.33 | 14.88 |
| `border/control` on `fx/glass-surface` over window + grid | 3.0:1 | 4.14 | 4.33 | 4.47 | 4.82 | 5.24 | 19.80 |
| `border/control` on `fx/glass-sidebar` over window + grid | 3.0:1 | 3.59 | 4.93 | 5.08 | 4.00 | 6.09 | 21.00 |

| Lowest ratio | Light | Dark | Midnight | Sepia | Forest | High contrast |
|---|---|---|---|---|---|---|
| text pairs (need 4.5) | 4.78 | 5.17 | 5.08 | 4.86 | 5.52 | 5.72 |
| control / non-text pairs (need 3.0) | 3.40 | 3.45 | 3.44 | 3.51 | 4.15 | 8.21 |
| `text/tertiary` on `bg/selected` (need 5.0) | 5.14 | 5.17 | 5.08 | 5.38 | 5.63 | 8.84 |
| `border/control` on `bg/selected` (need 3.3) | 3.41 | 3.45 | 3.44 | 3.51 | 4.15 | 12.84 |

| Same-hue fills, lightness apart (need 1.08) | Light | Dark | Midnight | Sepia | Forest | High contrast |
|---|---|---|---|---|---|---|
| `bg/selected` and `bg/hover` | 1.00 (hues differ) | 1.07 (hues differ) | 1.12 | 1.09 | 1.12 | 1.18 (hues differ) |
| `kind/pinned-bg` and `bg/selected` | 1.09 (hues differ) | 1.04 (hues differ) | 1.02 (hues differ) | 1.27 | 1.00 (hues differ) | 1.03 (hues differ) |
| `kind/pinned-bg` and `bg/hover` | 1.10 (hues differ) | 1.03 (hues differ) | 1.09 (hues differ) | 1.17 | 1.13 (hues differ) | 1.15 (hues differ) |


## Accents (Light and Dark themes)

Made by `python3 tools/tokens.py --accents-md`. The fills are the app's own accent colours (`src/theme.rs`); the text on the fill, the accent text and the selected-row tint are derived from them. Every other token in a pair is the Light or Dark value above. The focus ring is the fill in Light and the accent text in Dark. Nothing is below its target.

The dark selected-row tints were lowered (Coral 18 %, Cyan 16 %, Blue 18 %, Violet 18 %, Emerald 14 %, Amber 16 %, Rose 20 % of the accent over the window colour), so the selected row has headroom instead of sitting on 4.5 / 3.0.

| Token | Coral Light | Coral Dark | Cyan Light | Cyan Dark | Blue Light | Blue Dark | Violet Light | Violet Dark | Emerald Light | Emerald Dark | Amber Light | Amber Dark | Rose Light | Rose Dark |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `accent/fill` | `#B83F2F` | `#F08070` | `#006BA1` | `#22E4FF` | `#1F5FD0` | `#7DB0FF` | `#6247EB` | `#B59CFF` | `#0B7449` | `#3DF5A0` | `#8B5B00` | `#FFC24A` | `#BF285D` | `#FF7AA8` |
| `accent/on-fill` | `#FFFFFF` | `#2A1410` | `#FFFFFF` | `#041B1F` | `#FFFFFF` | `#0B1626` | `#FFFFFF` | `#16131F` | `#FFFFFF` | `#071D13` | `#FFFFFF` | `#1F1709` | `#FFFFFF` | `#1F0F14` |
| `accent/text` | `#AE3A2E` | `#FF9A8D` | `#006091` | `#3DE7FF` | `#1B55BD` | `#8CBBFF` | `#5840D4` | `#BEA8FF` | `#0A6842` | `#54F6AB` | `#7D5200` | `#FFC960` | `#AC2454` | `#FF8AB2` |
| `bg/selected` | `#F8E4E0` | `#4A2926` | `#DBEAF2` | `#183941` | `#DCE8FB` | `#293346` | `#E9E5FC` | `#333046` | `#DDECE6` | `#1B372F` | `#EFE8DB` | `#3B3324` | `#F6E1E8` | `#452C39` |

| Foreground on background | Needs | Coral Light | Coral Dark | Cyan Light | Cyan Dark | Blue Light | Blue Dark | Violet Light | Violet Dark | Emerald Light | Emerald Dark | Amber Light | Amber Dark | Rose Light | Rose Dark |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `text/primary` on `bg/selected` | 4.5:1 | 14.54 | 11.55 | 14.46 | 11.12 | 14.39 | 11.41 | 14.47 | 11.44 | 14.59 | 11.57 | 14.60 | 11.22 | 14.28 | 11.30 |
| `text/secondary` on `bg/selected` | 4.5:1 | 7.42 | 7.63 | 7.38 | 7.34 | 7.34 | 7.54 | 7.39 | 7.56 | 7.45 | 7.64 | 7.45 | 7.41 | 7.29 | 7.47 |
| `text/tertiary` on `bg/selected` | 5.0:1 | 5.20 | 5.23 | 5.17 | 5.03 | 5.14 | 5.17 | 5.17 | 5.18 | 5.21 | 5.24 | 5.22 | 5.08 | 5.10 | 5.12 |
| `accent/text` on `bg/window` | 4.5:1 | 5.69 | 8.68 | 6.36 | 11.90 | 6.36 | 9.02 | 6.32 | 8.65 | 6.38 | 12.81 | 6.36 | 11.65 | 6.25 | 8.06 |
| `accent/text` on `bg/sidebar` | 4.5:1 | 5.25 | 9.08 | 5.87 | 12.46 | 5.87 | 9.45 | 5.83 | 9.06 | 5.89 | 13.41 | 5.87 | 12.20 | 5.77 | 8.44 |
| `accent/text` on `bg/surface` | 4.5:1 | 6.10 | 7.87 | 6.81 | 10.80 | 6.82 | 8.18 | 6.78 | 7.85 | 6.84 | 11.62 | 6.82 | 10.57 | 6.70 | 7.31 |
| `accent/text` on `bg/raised` | 4.5:1 | 6.10 | 7.02 | 6.81 | 9.63 | 6.82 | 7.30 | 6.78 | 7.00 | 6.84 | 10.36 | 6.82 | 9.43 | 6.70 | 6.52 |
| `accent/text` on `bg/hover` | 4.5:1 | 4.92 | 6.63 | 5.50 | 9.10 | 5.50 | 6.90 | 5.47 | 6.62 | 5.51 | 9.80 | 5.50 | 8.91 | 5.40 | 6.16 |
| `accent/text` on `bg/selected` | 4.5:1 | 4.98 | 6.27 | 5.54 | 8.28 | 5.51 | 6.44 | 5.51 | 6.20 | 5.60 | 9.27 | 5.60 | 8.18 | 5.38 | 5.70 |
| `kind/pinned` on `bg/selected` | 4.5:1 | 5.58 | 7.51 | 5.54 | 7.23 | 5.51 | 7.42 | 5.55 | 7.44 | 5.59 | 7.52 | 5.60 | 7.30 | 5.47 | 7.35 |
| `kind/temporary` on `bg/selected` | 4.5:1 | 5.40 | 6.25 | 5.36 | 6.02 | 5.34 | 6.18 | 5.37 | 6.19 | 5.41 | 6.26 | 5.42 | 6.07 | 5.30 | 6.12 |
| `kind/secret` on `bg/selected` | 4.5:1 | 5.49 | 5.97 | 5.46 | 5.74 | 5.43 | 5.90 | 5.46 | 5.91 | 5.51 | 5.98 | 5.51 | 5.80 | 5.39 | 5.84 |
| `state/danger` on `bg/selected` | 4.5:1 | 5.29 | 5.35 | 5.26 | 5.15 | 5.23 | 5.29 | 5.26 | 5.30 | 5.30 | 5.36 | 5.31 | 5.20 | 5.19 | 5.24 |
| `state/success` on `bg/selected` | 4.5:1 | 5.15 | 7.30 | 5.12 | 7.02 | 5.10 | 7.21 | 5.13 | 7.23 | 5.17 | 7.31 | 5.18 | 7.09 | 5.06 | 7.14 |
| `accent/on-fill` on `accent/fill` | 4.5:1 | 5.54 | 6.66 | 5.80 | 11.52 | 5.82 | 8.23 | 5.80 | 7.99 | 5.82 | 12.37 | 5.84 | 11.03 | 5.71 | 7.57 |
| `accent/on-fill` on `accent/fill-hover` | 4.5:1 | 4.63 | 5.62 | 4.76 | 9.52 | 4.78 | 6.83 | 4.77 | 6.66 | 4.75 | 10.16 | 4.69 | 9.12 | 4.87 | 6.30 |
| `focus/ring` on `bg/window` | 3.0:1 | 5.17 | 8.68 | 5.42 | 11.90 | 5.43 | 9.02 | 5.41 | 8.65 | 5.43 | 12.81 | 5.45 | 11.65 | 5.33 | 8.06 |
| `accent/fill` on `bg/window` | 3.0:1 | 5.17 | 6.79 | 5.42 | 11.51 | 5.43 | 8.06 | 5.41 | 7.75 | 5.43 | 12.49 | 5.45 | 11.05 | 5.33 | 7.27 |
| `focus/ring` on `bg/sidebar` | 3.0:1 | 4.77 | 9.08 | 5.00 | 12.46 | 5.01 | 9.45 | 4.99 | 9.06 | 5.01 | 13.41 | 5.03 | 12.20 | 4.92 | 8.44 |
| `accent/fill` on `bg/sidebar` | 3.0:1 | 4.77 | 7.11 | 5.00 | 12.05 | 5.01 | 8.44 | 4.99 | 8.11 | 5.01 | 13.08 | 5.03 | 11.57 | 4.92 | 7.62 |
| `focus/ring` on `bg/surface` | 3.0:1 | 5.54 | 7.87 | 5.80 | 10.80 | 5.82 | 8.18 | 5.80 | 7.85 | 5.82 | 11.62 | 5.84 | 10.57 | 5.71 | 7.31 |
| `accent/fill` on `bg/surface` | 3.0:1 | 5.54 | 6.16 | 5.80 | 10.44 | 5.82 | 7.31 | 5.80 | 7.03 | 5.82 | 11.33 | 5.84 | 10.03 | 5.71 | 6.60 |
| `focus/ring` on `bg/raised` | 3.0:1 | 5.54 | 7.02 | 5.80 | 9.63 | 5.82 | 7.30 | 5.80 | 7.00 | 5.82 | 10.36 | 5.84 | 9.43 | 5.71 | 6.52 |
| `accent/fill` on `bg/raised` | 3.0:1 | 5.54 | 5.49 | 5.80 | 9.31 | 5.82 | 6.52 | 5.80 | 6.27 | 5.82 | 10.10 | 5.84 | 8.94 | 5.71 | 5.89 |
| `focus/ring` on `bg/selected` | 3.0:1 | 4.53 | 6.27 | 4.72 | 8.28 | 4.71 | 6.44 | 4.72 | 6.20 | 4.77 | 9.27 | 4.80 | 8.18 | 4.58 | 5.70 |
| `accent/fill` on `bg/selected` | 3.0:1 | 4.53 | 4.91 | 4.72 | 8.00 | 4.71 | 5.75 | 4.72 | 5.55 | 4.77 | 9.04 | 4.80 | 7.76 | 4.58 | 5.14 |
| `border/control` on `bg/selected` | 3.3:1 | 3.44 | 3.50 | 3.42 | 3.36 | 3.41 | 3.45 | 3.43 | 3.46 | 3.45 | 3.50 | 3.46 | 3.39 | 3.38 | 3.42 |

| Lowest ratio | Coral Light | Coral Dark | Cyan Light | Cyan Dark | Blue Light | Blue Dark | Violet Light | Violet Dark | Emerald Light | Emerald Dark | Amber Light | Amber Dark | Rose Light | Rose Dark |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| text pairs (need 4.5) | 4.63 | 5.23 | 4.76 | 5.03 | 4.78 | 5.17 | 4.77 | 5.18 | 4.75 | 5.24 | 4.69 | 5.08 | 4.87 | 5.12 |
| control / non-text pairs (need 3.0) | 3.44 | 3.50 | 3.42 | 3.36 | 3.41 | 3.45 | 3.43 | 3.46 | 3.45 | 3.50 | 3.46 | 3.39 | 3.38 | 3.42 |
| `text/tertiary` on `bg/selected` (need 5.0) | 5.20 | 5.23 | 5.17 | 5.03 | 5.14 | 5.17 | 5.17 | 5.18 | 5.21 | 5.24 | 5.22 | 5.08 | 5.10 | 5.12 |
| `border/control` on `bg/selected` (need 3.3) | 3.44 | 3.50 | 3.42 | 3.36 | 3.41 | 3.45 | 3.43 | 3.46 | 3.45 | 3.50 | 3.46 | 3.39 | 3.38 | 3.42 |
