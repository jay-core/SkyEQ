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
# On the Mac the window runs from target/<profile>/SkyEQ.app, a small bundle
# beside the build, because macOS shows an app's own icon in the Dock only
# for a program inside an app bundle (card R-11).
set -euo pipefail
cd "$(dirname "$0")/.."

if ! command -v cargo > /dev/null && [ -x "$HOME/.cargo/bin/cargo" ]; then
    PATH="$HOME/.cargo/bin:$PATH"
fi
if [ -z "${QMAKE:-}" ] && [ -x "$HOME/Qt/6.11.3/macos/bin/qmake6" ]; then
    export QMAKE="$HOME/Qt/6.11.3/macos/bin/qmake6"
fi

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
for a in ${args[@]+"${args[@]}"}; do
    if [ "$a" = "--shot" ] || [ "$a" = "--shots" ]; then
        shot=1
    fi
done
if [ "$shot" = 1 ]; then
    export QT_QPA_PLATFORM=offscreen
    XDG_CONFIG_HOME="$(mktemp -d)"
    export XDG_CONFIG_HOME
    trap 'rm -rf "$XDG_CONFIG_HOME"' EXIT
    "$bin" ${args[@]+"${args[@]}"}
elif [ "$(uname)" = Darwin ]; then
    app="target/$profile/SkyEQ.app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    cp packaging/macos/SkyEQ.icns "$app/Contents/Resources/SkyEQ.icns"
    cat > "$app/Contents/Info.plist" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key><string>skyeq</string>
    <key>CFBundleIconFile</key><string>SkyEQ</string>
    <key>CFBundleIdentifier</key><string>io.github.jay-core.skyeq.dev</string>
    <key>CFBundleName</key><string>SkyEQ</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSMicrophoneUsageDescription</key><string>SkyEQ listens through a microphone only while you measure your speakers or headphones.</string>
</dict>
</plist>
EOF
    ln -f "$bin" "$app/Contents/MacOS/skyeq"
    exec "$app/Contents/MacOS/skyeq" ${args[@]+"${args[@]}"}
else
    exec "$bin" ${args[@]+"${args[@]}"}
fi
