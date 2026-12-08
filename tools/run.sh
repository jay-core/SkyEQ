#!/usr/bin/env bash
# Builds SkyEQ and opens its window (card R-1).
#   tools/run.sh                 build (debug) and open the window
#   tools/run.sh --release       optimised build
#   tools/run.sh --shot FILE     save a screenshot of the window to FILE, then quit
#                                (no display needed: renders offscreen; uses an
#                                empty settings folder, so it never reads or
#                                writes your settings or saved sounds)
#   tools/run.sh --shots DIR     the same for every state of docs/07 §8, one
#                                PNG each in DIR (card R-4)
set -euo pipefail
cd "$(dirname "$0")/.."

profile=debug
args=()
for a in "$@"; do
    case "$a" in
        --release) profile=release ;;
        *) args+=("$a") ;;
    esac
done

if [ "$profile" = release ]; then
    cargo build --release -p skyeq-qt
else
    cargo build -p skyeq-qt
fi

bin="target/$profile/skyeq"
shot=0
for a in "${args[@]}"; do
    if [ "$a" = "--shot" ] || [ "$a" = "--shots" ]; then
        shot=1
    fi
done
if [ "$shot" = 1 ]; then
    export QT_QPA_PLATFORM=offscreen
    XDG_CONFIG_HOME="$(mktemp -d)"
    export XDG_CONFIG_HOME
    trap 'rm -rf "$XDG_CONFIG_HOME"' EXIT
    "$bin" "${args[@]}"
else
    exec "$bin" "${args[@]}"
fi
