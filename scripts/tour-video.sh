#!/usr/bin/env bash
# Make a short video of one in-app tour: every step as the app draws it, one after the other.
#
#   scripts/tour-video.sh <tour> [out.mp4]
#   scripts/tour-video.sh pins
#   TOUR_LANG=pt TOUR_THEME=light scripts/tour-video.sh ai-tools /tmp/ai-tools-pt.mp4
#   scripts/tour-video.sh --list            # the tours and their steps
#
# Each step is rendered with `--screenshot` and the tour hooks of docs/dev/testing.md
# (`CLIPCRAFT_OPEN_TOUR=<tour>:<n>`), first as it waits and then, when that looks different,
# as it is after "Show me" (`CLIPCRAFT_TOUR_PHASE=shown`). FFmpeg joins the pictures with a
# short cross-fade. Nothing here reads or writes your data: the app runs on sample data, with
# `CLIPCRAFT_DATA_DIR` and `HOME` in a fresh temporary folder that is removed at the end.
#
# Options, as environment variables:
#   TOUR_LANG    en (default), pt, es, de or fr
#   TOUR_THEME   dark (default) or light
#   TOUR_SIZE    the window in points, WxH (default 1100x680; the picture is twice that)
#   TOUR_HOLD    seconds a step stays on screen (default 4)
#   TOUR_RESULT  seconds its result stays, after Show me (default 2.5)
#   TOUR_FADE    seconds of cross-fade between pictures (default 0.4)
#   TOUR_KEEP    a folder to keep the PNGs in (default: they are removed)
#   CLIPCRAFT_BIN  the app to run (default: target/debug/clipcraft, built when it is missing)
#
# Needs FFmpeg. The video is H.264, 30 fps, no sound. It is not committed: put it in a PR
# description or on the website's media by hand.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

if [[ "${1:-}" == "--list" ]]; then
    # The table of docs/dev/testing.md: | `tour` | kind | `step`, … |
    sed -n '/^  | Tour | Kind | Steps |/,/^$/p' "$root/docs/dev/testing.md" | sed -n '3,$p'
    exit 0
fi

tour="${1:-}"
if [[ -z "$tour" || "$tour" == -* ]]; then
    sed -n '2,6p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//' >&2
    exit 2
fi
out="${2:-tour-$tour.mp4}"

lang="${TOUR_LANG:-en}"
theme="${TOUR_THEME:-dark}"
size="${TOUR_SIZE:-1100x680}"
hold="${TOUR_HOLD:-4}"
result="${TOUR_RESULT:-2.5}"
fade="${TOUR_FADE:-0.4}"

command -v ffmpeg >/dev/null || {
    echo "tour-video: FFmpeg is needed (ffmpeg was not found)" >&2
    exit 1
}

bin="${CLIPCRAFT_BIN:-${CARGO_TARGET_DIR:-$root/target}/debug/clipcraft}"
if [[ ! -x "$bin" ]]; then
    echo "tour-video: building the app…" >&2
    (cd "$root" && cargo build --locked -p clipcraft)
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
frames="${TOUR_KEEP:-$work/frames}"
mkdir -p "$frames" "$work/home"

# One picture: step $1 in phase $2, written to $3. What the app says goes to $work/log.
shot() {
    HOME="$work/home" APPDATA="$work/home" LOCALAPPDATA="$work/home" \
        XDG_CONFIG_HOME="$work/home" XDG_DATA_HOME="$work/home" XDG_CACHE_HOME="$work/home" \
        CLIPCRAFT_DATA_DIR="$work/data" \
        CLIPCRAFT_LANG="$lang" CLIPCRAFT_THEME="$theme" CLIPCRAFT_SIZE="$size" \
        CLIPCRAFT_OPEN_TOUR="$tour:$1" CLIPCRAFT_TOUR_PHASE="$2" \
        "$bin" --screenshot "$3" >"$work/log" 2>&1
}

pictures=()
seconds=()
step=1
while :; do
    waiting="$frames/$(printf '%02d' "$step")-a-waiting.png"
    shot "$step" waiting "$waiting"
    if grep -q 'CLIPCRAFT_OPEN_TOUR: no tour' "$work/log"; then
        echo "tour-video: there is no tour \"$tour\" (see: $0 --list)" >&2
        exit 1
    fi
    if grep -q 'not shown in this state' "$work/log"; then
        echo "tour-video: \"$tour\" is not shown on sample data: $(grep 'not shown' "$work/log")" >&2
        exit 1
    fi
    if grep -q 'has no step' "$work/log"; then
        rm -f "$waiting"
        break
    fi
    pictures+=("$waiting")
    seconds+=("$hold")
    # After Show me: kept only when the screen changed (a Look step looks the same).
    shown="$frames/$(printf '%02d' "$step")-b-shown.png"
    shot "$step" shown "$shown"
    if cmp -s "$waiting" "$shown"; then
        rm -f "$shown"
    else
        pictures+=("$shown")
        seconds+=("$result")
    fi
    echo "tour-video: step $step" >&2
    step=$((step + 1))
    if ((step > 40)); then
        echo "tour-video: more than 40 steps, stopping" >&2
        exit 1
    fi
done

n=${#pictures[@]}
if ((n == 0)); then
    echo "tour-video: \"$tour\" has no step to show" >&2
    exit 1
fi

# FFmpeg: each picture is a clip of its own length (plus the fade it shares with the next),
# scaled to even sides for H.264, then cross-faded in a chain.
inputs=()
filter=""
for ((i = 0; i < n; i++)); do
    length="$(awk -v s="${seconds[$i]}" -v f="$fade" 'BEGIN { printf "%.3f", s + f }')"
    inputs+=(-loop 1 -t "$length" -i "${pictures[$i]}")
    filter+="[$i:v]scale=trunc(iw/2)*2:trunc(ih/2)*2,fps=30,format=yuv420p,setsar=1[v$i];"
done
last="v0"
at=0
for ((i = 1; i < n; i++)); do
    at="$(awk -v a="$at" -v s="${seconds[$((i - 1))]}" 'BEGIN { printf "%.3f", a + s }')"
    filter+="[${last}][v$i]xfade=transition=fade:duration=$fade:offset=${at}[x$i];"
    last="x$i"
done
filter="${filter%;}"

mkdir -p "$(dirname "$out")"
ffmpeg -hide_banner -loglevel error -y "${inputs[@]}" \
    -filter_complex "$filter" -map "[$last]" \
    -c:v libx264 -preset slow -crf 20 -pix_fmt yuv420p -movflags +faststart -an "$out"

echo "tour-video: $out ($((step - 1)) steps, $n pictures)" >&2
