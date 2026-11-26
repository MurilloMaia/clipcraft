#!/bin/sh
# Build the command script and run it in FigCraft (headless).
# Usage: tools/run.sh [scratch-dir] [page keys...]   (the scratch dir must be inside the repository)
set -e
cd "$(dirname "$0")"
S="${1:-../../../.claude/figcraft-out/slate}"; shift 2>/dev/null || true
mkdir -p "$S"
python3 tokens.py
run() { figcraft-cli run "$1" --out "$2" > "$S/run.log" 2>&1 || { grep -v '"ok":true' "$S/run.log" | cut -c1-900 | head; exit 1; }; }
sizes() { figcraft-cli info "$1" | python3 -c '
import sys, re, json
mode, out = sys.argv[1], {}
for line in sys.stdin:
    m = re.search(r"FRAME \"(\d\d-[^\"]+)\" ([\d.]+)×([\d.]+)", line)
    if not m:
        continue
    if mode == "heights" and m.group(1).startswith("04-"):
        out[m.group(1)] = max(600, int(float(m.group(3))) - 128 - 28)   # minus the artboard padding and the title bar
    if mode == "sizes":
        out[m.group(1)] = [int(float(m.group(2))) + 1, int(float(m.group(3))) + 1]
json.dump(out, open(mode + ".json", "w"), indent=1)' "$2"; }
# Pass 1: let FigCraft lay the Settings sections out and measure how tall each one is.
rm -f heights.json sizes.json
python3 main.py "$S/measure.json" settings > /dev/null
run "$S/measure.json" "$S/measure.figcraft"
sizes "$S/measure.figcraft" heights
# Pass 2: everything, to measure every artboard; pass 3 places them so that none overlap.
python3 main.py "$S/out.json" "$@" > /dev/null
run "$S/out.json" "$S/out.figcraft"
sizes "$S/out.figcraft" sizes
python3 main.py "$S/out.json" "$@"
run "$S/out.json" "$S/out.figcraft"
echo "ok: $S/out.figcraft"
