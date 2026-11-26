#!/bin/sh
# Build the command script and run it in FigCraft (headless).
# Usage: tools/run.sh [scratch-dir] [page keys...]
set -e
cd "$(dirname "$0")"
S="${1:-/tmp/clipcraft-slate}"; shift 2>/dev/null || true
mkdir -p "$S"
python3 tokens.py
# Pass 1: let FigCraft lay the Settings sections out and measure how tall each one is.
rm -f heights.json
python3 main.py "$S/measure.json" settings > /dev/null
figcraft-cli run "$S/measure.json" --out "$S/measure.figcraft" > "$S/measure.log" 2>&1 || { grep -v '"ok":true' "$S/measure.log" | cut -c1-900 | head; exit 1; }
figcraft-cli info "$S/measure.figcraft" | python3 -c '
import sys, re, json
h = {}
for line in sys.stdin:
    m = re.search(r"FRAME \"(04-[^\"]+)\" [\d.]+×([\d.]+)", line)
    if m:
        h[m.group(1)] = max(600, int(float(m.group(2))) - 80 - 28)
json.dump(h, open("heights.json", "w"), indent=1)'
# Pass 2: everything.
python3 main.py "$S/out.json" "$@"
figcraft-cli run "$S/out.json" --out "$S/out.figcraft" > "$S/run.log" 2>&1 || { grep -v '"ok":true' "$S/run.log" | cut -c1-900 | head; exit 1; }
echo "ok: $S/out.figcraft"
