# Contrast of every checked pair

Made by `python3 tools/tokens.py --md`. WCAG 2.x contrast ratio, sRGB. Text pairs need 4.5:1, control and non-text pairs need 3:1. Nothing is below its target.

| Foreground on background | Needs | Light | Dark | Midnight | Sepia | Forest | High contrast |
|---|---|---|---|---|---|---|---|
| `text/primary` on `bg/window` | 4.5:1 | 16.60 | 15.99 | 16.81 | 13.20 | 15.98 | 21.00 |
| `text/primary` on `bg/sidebar` | 4.5:1 | 15.32 | 16.74 | 17.57 | 11.74 | 16.93 | 21.00 |
| `text/primary` on `bg/surface` | 4.5:1 | 17.79 | 14.50 | 15.33 | 14.37 | 14.43 | 19.80 |
| `text/primary` on `bg/raised` | 4.5:1 | 17.79 | 12.94 | 13.61 | 15.00 | 12.66 | 18.42 |
| `text/primary` on `bg/hover` | 4.5:1 | 14.35 | 12.22 | 13.03 | 10.79 | 11.73 | 15.13 |
| `text/primary` on `bg/selected` | 4.5:1 | 14.39 | 11.06 | 10.58 | 11.13 | 11.25 | 12.84 |
| `text/secondary` on `bg/window` | 4.5:1 | 8.47 | 10.56 | 10.38 | 8.36 | 11.05 | 18.43 |
| `text/secondary` on `bg/sidebar` | 4.5:1 | 7.82 | 11.06 | 10.85 | 7.43 | 11.71 | 18.43 |
| `text/secondary` on `bg/surface` | 4.5:1 | 9.08 | 9.58 | 9.47 | 9.10 | 9.98 | 17.37 |
| `text/secondary` on `bg/raised` | 4.5:1 | 9.08 | 8.54 | 8.40 | 9.50 | 8.75 | 16.17 |
| `text/secondary` on `bg/hover` | 4.5:1 | 7.33 | 8.07 | 8.05 | 6.83 | 8.11 | 13.28 |
| `text/secondary` on `bg/selected` | 4.5:1 | 7.34 | 7.31 | 6.53 | 7.05 | 7.78 | 11.27 |
| `text/tertiary` on `bg/window` | 4.5:1 | 5.93 | 7.23 | 7.32 | 6.39 | 7.99 | 14.45 |
| `text/tertiary` on `bg/sidebar` | 4.5:1 | 5.47 | 7.58 | 7.65 | 5.69 | 8.47 | 14.45 |
| `text/tertiary` on `bg/surface` | 4.5:1 | 6.36 | 6.56 | 6.67 | 6.96 | 7.22 | 13.62 |
| `text/tertiary` on `bg/raised` | 4.5:1 | 6.36 | 5.85 | 5.92 | 7.27 | 6.33 | 12.68 |
| `text/tertiary` on `bg/hover` | 4.5:1 | 5.13 | 5.53 | 5.67 | 5.23 | 5.87 | 10.41 |
| `text/tertiary` on `bg/selected` | 4.5:1 | 5.14 | 5.01 | 4.61 | 5.39 | 5.63 | 8.84 |
| `accent/text` on `bg/window` | 4.5:1 | 6.36 | 9.02 | 13.00 | 6.24 | 10.96 | 14.88 |
| `accent/text` on `bg/sidebar` | 4.5:1 | 5.87 | 9.45 | 13.58 | 5.55 | 11.62 | 14.88 |
| `accent/text` on `bg/surface` | 4.5:1 | 6.82 | 8.18 | 11.85 | 6.79 | 9.90 | 14.02 |
| `accent/text` on `bg/raised` | 4.5:1 | 6.82 | 7.30 | 10.52 | 7.09 | 8.68 | 13.05 |
| `accent/text` on `bg/hover` | 4.5:1 | 5.50 | 6.90 | 10.08 | 5.10 | 8.05 | 10.72 |
| `accent/text` on `bg/selected` | 4.5:1 | 5.51 | 6.24 | 8.18 | 5.26 | 7.72 | 9.10 |
| `kind/pinned` on `bg/window` | 4.5:1 | 6.36 | 10.40 | 11.78 | 6.41 | 10.86 | 13.58 |
| `kind/pinned` on `bg/sidebar` | 4.5:1 | 5.87 | 10.89 | 12.31 | 5.70 | 11.50 | 13.58 |
| `kind/pinned` on `bg/surface` | 4.5:1 | 6.82 | 9.43 | 10.74 | 6.98 | 9.81 | 12.80 |
| `kind/pinned` on `bg/raised` | 4.5:1 | 6.82 | 8.41 | 9.54 | 7.29 | 8.60 | 11.91 |
| `kind/pinned` on `bg/selected` | 4.5:1 | 5.51 | 7.20 | 7.42 | 5.41 | 7.64 | 8.31 |
| `kind/temporary` on `bg/window` | 4.5:1 | 6.16 | 8.65 | 9.03 | 6.01 | 9.04 | 10.42 |
| `kind/temporary` on `bg/sidebar` | 4.5:1 | 5.68 | 9.06 | 9.43 | 5.34 | 9.58 | 10.42 |
| `kind/temporary` on `bg/surface` | 4.5:1 | 6.60 | 7.85 | 8.23 | 6.54 | 8.17 | 9.82 |
| `kind/temporary` on `bg/raised` | 4.5:1 | 6.60 | 7.00 | 7.31 | 6.83 | 7.16 | 9.14 |
| `kind/temporary` on `bg/selected` | 4.5:1 | 5.34 | 5.99 | 5.68 | 5.06 | 6.37 | 6.37 |
| `kind/secret` on `bg/window` | 4.5:1 | 6.27 | 8.26 | 8.26 | 6.30 | 9.09 | 11.78 |
| `kind/secret` on `bg/sidebar` | 4.5:1 | 5.78 | 8.65 | 8.64 | 5.61 | 9.63 | 11.78 |
| `kind/secret` on `bg/surface` | 4.5:1 | 6.72 | 7.49 | 7.54 | 6.86 | 8.21 | 11.11 |
| `kind/secret` on `bg/raised` | 4.5:1 | 6.72 | 6.68 | 6.69 | 7.16 | 7.20 | 10.34 |
| `kind/secret` on `bg/selected` | 4.5:1 | 5.43 | 5.72 | 5.20 | 5.32 | 6.40 | 7.21 |
| `state/danger` on `bg/window` | 4.5:1 | 6.03 | 7.41 | 7.61 | 6.01 | 7.83 | 9.35 |
| `state/danger` on `bg/sidebar` | 4.5:1 | 5.57 | 7.76 | 7.95 | 5.34 | 8.30 | 9.35 |
| `state/danger` on `bg/surface` | 4.5:1 | 6.47 | 6.72 | 6.94 | 6.54 | 7.08 | 8.82 |
| `state/danger` on `bg/raised` | 4.5:1 | 6.47 | 5.99 | 6.16 | 6.83 | 6.21 | 8.21 |
| `state/danger` on `bg/selected` | 4.5:1 | 5.23 | 5.13 | 4.79 | 5.06 | 5.52 | 5.72 |
| `state/success` on `bg/window` | 4.5:1 | 5.88 | 10.10 | 13.31 | 5.48 | 11.01 | 14.48 |
| `state/success` on `bg/sidebar` | 4.5:1 | 5.43 | 10.57 | 13.92 | 4.87 | 11.67 | 14.48 |
| `state/success` on `bg/surface` | 4.5:1 | 6.31 | 9.16 | 12.14 | 5.96 | 9.95 | 13.66 |
| `state/success` on `bg/raised` | 4.5:1 | 6.31 | 8.17 | 10.78 | 6.23 | 8.73 | 12.71 |
| `state/success` on `bg/selected` | 4.5:1 | 5.10 | 6.99 | 8.38 | 4.62 | 7.75 | 8.86 |
| `accent/on-fill` on `accent/fill` | 4.5:1 | 5.82 | 8.23 | 12.28 | 6.20 | 9.45 | 14.88 |
| `state/on-danger` on `state/danger-fill` | 4.5:1 | 6.47 | 7.62 | 7.34 | 7.05 | 8.07 | 9.35 |
| `kind/pinned` on `kind/pinned-bg` | 4.5:1 | 6.03 | 7.70 | 8.36 | 5.87 | 7.63 | 8.55 |
| `kind/temporary` on `kind/temporary-bg` | 4.5:1 | 5.60 | 6.66 | 6.79 | 5.36 | 6.91 | 7.42 |
| `kind/secret` on `kind/secret-bg` | 4.5:1 | 5.60 | 6.59 | 6.54 | 5.63 | 6.90 | 9.35 |
| `state/danger` on `state/danger-bg` | 4.5:1 | 5.42 | 5.87 | 5.82 | 5.30 | 6.19 | 7.20 |
| `state/success` on `state/success-bg` | 4.5:1 | 5.45 | 7.29 | 8.91 | 5.04 | 7.55 | 8.57 |
| `text/primary` on `kind/pinned-bg` | 4.5:1 | 15.73 | 11.84 | 11.93 | 12.09 | 11.22 | 13.21 |
| `text/primary` on `kind/temporary-bg` | 4.5:1 | 15.11 | 12.30 | 12.65 | 11.78 | 12.21 | 14.96 |
| `text/primary` on `state/danger-bg` | 4.5:1 | 14.92 | 12.66 | 12.86 | 11.64 | 12.63 | 16.16 |
| `text/primary` on `state/success-bg` | 4.5:1 | 15.38 | 11.55 | 11.25 | 12.14 | 10.95 | 12.42 |
| `code/keyword` on `bg/surface` | 4.5:1 | 6.95 | 7.72 | 8.30 | 6.90 | 8.34 | 11.15 |
| `code/string` on `bg/surface` | 4.5:1 | 6.31 | 9.38 | 11.86 | 5.96 | 10.37 | 14.11 |
| `code/number` on `bg/surface` | 4.5:1 | 6.60 | 8.88 | 9.62 | 6.54 | 9.37 | 11.03 |
| `code/comment` on `bg/surface` | 4.5:1 | 6.36 | 6.56 | 6.67 | 6.96 | 7.22 | 13.62 |
| `code/keyword` on `bg/window` | 4.5:1 | 6.48 | 8.51 | 9.10 | 6.34 | 9.23 | 11.82 |
| `code/string` on `bg/window` | 4.5:1 | 5.88 | 10.34 | 13.00 | 5.48 | 11.48 | 14.96 |
| `code/number` on `bg/window` | 4.5:1 | 6.16 | 9.79 | 10.54 | 6.01 | 10.37 | 11.70 |
| `code/comment` on `bg/window` | 4.5:1 | 5.93 | 7.23 | 7.32 | 6.39 | 7.99 | 14.45 |
| `border/control` on `bg/window` | 3.0:1 | 3.93 | 4.84 | 4.96 | 3.82 | 5.89 | 21.00 |
| `focus/ring` on `bg/window` | 3.0:1 | 5.43 | 9.02 | 13.00 | 6.24 | 10.96 | 14.88 |
| `accent/fill` on `bg/window` | 3.0:1 | 5.43 | 8.06 | 12.27 | 5.28 | 10.11 | 14.88 |
| `state/danger-fill` on `bg/window` | 3.0:1 | 6.03 | 7.41 | 7.61 | 6.01 | 7.83 | 9.35 |
| `border/control` on `bg/sidebar` | 3.0:1 | 3.63 | 5.07 | 5.18 | 3.40 | 6.24 | 21.00 |
| `focus/ring` on `bg/sidebar` | 3.0:1 | 5.01 | 9.45 | 13.58 | 5.55 | 11.62 | 14.88 |
| `accent/fill` on `bg/sidebar` | 3.0:1 | 5.01 | 8.44 | 12.82 | 4.70 | 10.71 | 14.88 |
| `state/danger-fill` on `bg/sidebar` | 3.0:1 | 5.57 | 7.76 | 7.95 | 5.34 | 8.30 | 9.35 |
| `border/control` on `bg/surface` | 3.0:1 | 4.21 | 4.39 | 4.52 | 4.16 | 5.32 | 19.80 |
| `focus/ring` on `bg/surface` | 3.0:1 | 5.82 | 8.18 | 11.85 | 6.79 | 9.90 | 14.02 |
| `accent/fill` on `bg/surface` | 3.0:1 | 5.82 | 7.31 | 11.19 | 5.75 | 9.13 | 14.02 |
| `state/danger-fill` on `bg/surface` | 3.0:1 | 6.47 | 6.72 | 6.94 | 6.54 | 7.08 | 8.82 |
| `border/control` on `bg/raised` | 3.0:1 | 4.21 | 3.91 | 4.01 | 4.34 | 4.66 | 18.42 |
| `focus/ring` on `bg/raised` | 3.0:1 | 5.82 | 7.30 | 10.52 | 7.09 | 8.68 | 13.05 |
| `accent/fill` on `bg/raised` | 3.0:1 | 5.82 | 6.52 | 9.93 | 6.00 | 8.01 | 13.05 |
| `state/danger-fill` on `bg/raised` | 3.0:1 | 6.47 | 5.99 | 6.16 | 6.83 | 6.21 | 8.21 |
| `focus/ring` on `bg/selected` | 3.0:1 | 4.71 | 6.24 | 8.18 | 5.26 | 7.72 | 9.10 |
| `accent/fill` on `bg/selected` | 3.0:1 | 4.71 | 5.58 | 7.72 | 4.45 | 7.12 | 9.10 |
| `border/control` on `bg/selected` | 3.0:1 | 3.41 | 3.35 | 3.12 | 3.22 | 4.15 | 12.84 |
| `border/control` on `bg/hover` | 3.0:1 | 3.40 | 3.70 | 3.84 | 3.12 | 4.32 | 15.13 |

| Lowest ratio | Light | Dark | Midnight | Sepia | Forest | High contrast |
|---|---|---|---|---|---|---|
| text pairs (need 4.5) | 5.10 | 5.01 | 4.61 | 4.62 | 5.52 | 5.72 |
| control / non-text pairs (need 3.0) | 3.40 | 3.35 | 3.12 | 3.12 | 4.15 | 8.21 |


## Accents (Default colour theme, Light and Dark)

Made by `python3 tools/tokens.py --accents-md`. The fills are the app's own accent colours (`src/theme.rs`); the text on the fill, the accent text and the selected-row tint are derived from them. Every other token in a pair is the Light or Dark value above. The focus ring is the fill in Light and the accent text in Dark. Nothing is below its target.

| Token | Cyan Light | Cyan Dark | Blue Light | Blue Dark | Violet Light | Violet Dark | Emerald Light | Emerald Dark | Amber Light | Amber Dark | Rose Light | Rose Dark |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `accent/fill` | `#006BA1` | `#22E4FF` | `#1F5FD0` | `#7DB0FF` | `#6247EB` | `#B59CFF` | `#0B7449` | `#3DF5A0` | `#8B5B00` | `#FFC24A` | `#BF285D` | `#FF7AA8` |
| `accent/on-fill` | `#FFFFFF` | `#041B1F` | `#FFFFFF` | `#0B1626` | `#FFFFFF` | `#16131F` | `#FFFFFF` | `#071D13` | `#FFFFFF` | `#1F1709` | `#FFFFFF` | `#1F0F14` |
| `accent/text` | `#006091` | `#3DE7FF` | `#1B55BD` | `#8CBBFF` | `#5840D4` | `#BEA8FF` | `#0A6842` | `#54F6AB` | `#7D5200` | `#FFC960` | `#AC2454` | `#FF8AB2` |
| `bg/selected` | `#DBEAF2` | `#18414A` | `#DCE8FB` | `#1F3558` | `#E9E5FC` | `#3C3853` | `#DDECE6` | `#1D4035` | `#EFE8DB` | `#453A26` | `#F6E1E8` | `#533141` |

| Foreground on background | Needs | Cyan Light | Cyan Dark | Blue Light | Blue Dark | Violet Light | Violet Dark | Emerald Light | Emerald Dark | Amber Light | Amber Dark | Rose Light | Rose Dark |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `text/primary` on `bg/selected` | 4.5:1 | 14.46 | 9.98 | 14.39 | 11.06 | 14.47 | 10.04 | 14.59 | 10.29 | 14.60 | 10.02 | 14.28 | 10.04 |
| `text/secondary` on `bg/selected` | 4.5:1 | 7.38 | 6.59 | 7.34 | 7.31 | 7.39 | 6.63 | 7.45 | 6.80 | 7.45 | 6.62 | 7.29 | 6.63 |
| `text/tertiary` on `bg/selected` | 4.5:1 | 5.17 | 4.52 | 5.14 | 5.01 | 5.17 | 4.54 | 5.21 | 4.66 | 5.22 | 4.54 | 5.10 | 4.54 |
| `accent/text` on `bg/window` | 4.5:1 | 6.36 | 11.90 | 6.36 | 9.02 | 6.32 | 8.65 | 6.38 | 12.81 | 6.36 | 11.65 | 6.25 | 8.06 |
| `accent/text` on `bg/sidebar` | 4.5:1 | 5.87 | 12.46 | 5.87 | 9.45 | 5.83 | 9.06 | 5.89 | 13.41 | 5.87 | 12.20 | 5.77 | 8.44 |
| `accent/text` on `bg/surface` | 4.5:1 | 6.81 | 10.80 | 6.82 | 8.18 | 6.78 | 7.85 | 6.84 | 11.62 | 6.82 | 10.57 | 6.70 | 7.31 |
| `accent/text` on `bg/raised` | 4.5:1 | 6.81 | 9.63 | 6.82 | 7.30 | 6.78 | 7.00 | 6.84 | 10.36 | 6.82 | 9.43 | 6.70 | 6.52 |
| `accent/text` on `bg/hover` | 4.5:1 | 5.50 | 9.10 | 5.50 | 6.90 | 5.47 | 6.62 | 5.51 | 9.80 | 5.50 | 8.91 | 5.40 | 6.16 |
| `accent/text` on `bg/selected` | 4.5:1 | 5.54 | 7.43 | 5.51 | 6.24 | 5.51 | 5.44 | 5.60 | 8.25 | 5.60 | 7.30 | 5.38 | 5.06 |
| `kind/pinned` on `bg/selected` | 4.5:1 | 5.54 | 6.49 | 5.51 | 7.20 | 5.55 | 6.53 | 5.59 | 6.69 | 5.60 | 6.52 | 5.47 | 6.53 |
| `kind/temporary` on `bg/selected` | 4.5:1 | 5.36 | 5.40 | 5.34 | 5.99 | 5.37 | 5.43 | 5.41 | 5.57 | 5.42 | 5.42 | 5.30 | 5.43 |
| `kind/secret` on `bg/selected` | 4.5:1 | 5.46 | 5.16 | 5.43 | 5.72 | 5.46 | 5.19 | 5.51 | 5.32 | 5.51 | 5.18 | 5.39 | 5.19 |
| `state/danger` on `bg/selected` | 4.5:1 | 5.26 | 4.63 | 5.23 | 5.13 | 5.26 | 4.65 | 5.30 | 4.77 | 5.31 | 4.64 | 5.19 | 4.65 |
| `state/success` on `bg/selected` | 4.5:1 | 5.12 | 6.30 | 5.10 | 6.99 | 5.13 | 6.34 | 5.17 | 6.50 | 5.18 | 6.33 | 5.06 | 6.34 |
| `accent/on-fill` on `accent/fill` | 4.5:1 | 5.80 | 11.52 | 5.82 | 8.23 | 5.80 | 7.99 | 5.82 | 12.37 | 5.84 | 11.03 | 5.71 | 7.57 |
| `focus/ring` on `bg/window` | 3.0:1 | 5.42 | 11.90 | 5.43 | 9.02 | 5.41 | 8.65 | 5.43 | 12.81 | 5.45 | 11.65 | 5.33 | 8.06 |
| `accent/fill` on `bg/window` | 3.0:1 | 5.42 | 11.51 | 5.43 | 8.06 | 5.41 | 7.75 | 5.43 | 12.49 | 5.45 | 11.05 | 5.33 | 7.27 |
| `focus/ring` on `bg/sidebar` | 3.0:1 | 5.00 | 12.46 | 5.01 | 9.45 | 4.99 | 9.06 | 5.01 | 13.41 | 5.03 | 12.20 | 4.92 | 8.44 |
| `accent/fill` on `bg/sidebar` | 3.0:1 | 5.00 | 12.05 | 5.01 | 8.44 | 4.99 | 8.11 | 5.01 | 13.08 | 5.03 | 11.57 | 4.92 | 7.62 |
| `focus/ring` on `bg/surface` | 3.0:1 | 5.80 | 10.80 | 5.82 | 8.18 | 5.80 | 7.85 | 5.82 | 11.62 | 5.84 | 10.57 | 5.71 | 7.31 |
| `accent/fill` on `bg/surface` | 3.0:1 | 5.80 | 10.44 | 5.82 | 7.31 | 5.80 | 7.03 | 5.82 | 11.33 | 5.84 | 10.03 | 5.71 | 6.60 |
| `focus/ring` on `bg/raised` | 3.0:1 | 5.80 | 9.63 | 5.82 | 7.30 | 5.80 | 7.00 | 5.82 | 10.36 | 5.84 | 9.43 | 5.71 | 6.52 |
| `accent/fill` on `bg/raised` | 3.0:1 | 5.80 | 9.31 | 5.82 | 6.52 | 5.80 | 6.27 | 5.82 | 10.10 | 5.84 | 8.94 | 5.71 | 5.89 |
| `focus/ring` on `bg/selected` | 3.0:1 | 4.72 | 7.43 | 4.71 | 6.24 | 4.72 | 5.44 | 4.77 | 8.25 | 4.80 | 7.30 | 4.58 | 5.06 |
| `accent/fill` on `bg/selected` | 3.0:1 | 4.72 | 7.19 | 4.71 | 5.58 | 4.72 | 4.87 | 4.77 | 8.04 | 4.80 | 6.93 | 4.58 | 4.57 |
| `border/control` on `bg/selected` | 3.0:1 | 3.42 | 3.02 | 3.41 | 3.35 | 3.43 | 3.04 | 3.45 | 3.11 | 3.46 | 3.03 | 3.38 | 3.04 |

| Lowest ratio | Cyan Light | Cyan Dark | Blue Light | Blue Dark | Violet Light | Violet Dark | Emerald Light | Emerald Dark | Amber Light | Amber Dark | Rose Light | Rose Dark |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| text pairs (need 4.5) | 5.12 | 4.52 | 5.10 | 5.01 | 5.13 | 4.54 | 5.17 | 4.66 | 5.18 | 4.54 | 5.06 | 4.54 |
| control / non-text pairs (need 3.0) | 3.42 | 3.02 | 3.41 | 3.35 | 3.43 | 3.04 | 3.45 | 3.11 | 3.46 | 3.03 | 3.38 | 3.04 |

