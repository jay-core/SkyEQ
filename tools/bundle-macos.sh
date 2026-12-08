#!/usr/bin/env bash
# Builds target/SkyEQ.app: the release build, its icon (card R-11), Qt
# copied inside by macdeployqt, signed ad hoc. Apple's command-line tools,
# Qt and Rust only (D37).
#   tools/bundle-macos.sh        QMAKE defaults to ~/Qt/6.11.3/macos/bin/qmake6
set -euo pipefail
cd "$(dirname "$0")/.."

: "${QMAKE:=$HOME/Qt/6.11.3/macos/bin/qmake6}"
export QMAKE
cargo build --release -p skyeq-qt

version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
app=target/SkyEQ.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/skyeq "$app/Contents/MacOS/skyeq"
cp packaging/macos/SkyEQ.icns "$app/Contents/Resources/SkyEQ.icns"
cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key><string>en</string>
    <key>CFBundleDisplayName</key><string>SkyEQ</string>
    <key>CFBundleExecutable</key><string>skyeq</string>
    <key>CFBundleIconFile</key><string>SkyEQ</string>
    <key>CFBundleIdentifier</key><string>io.github.jay-core.skyeq</string>
    <key>CFBundleName</key><string>SkyEQ</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>${version}</string>
    <key>CFBundleVersion</key><string>${version}</string>
    <key>LSMinimumSystemVersion</key><string>13.0</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSMicrophoneUsageDescription</key><string>SkyEQ listens through a microphone only while you measure your speakers or headphones.</string>
    <key>NSAudioCaptureUsageDescription</key><string>SkyEQ equalises the sound your apps play. It reads that sound only to process it, and never records or keeps it.</string>
</dict>
</plist>
EOF
"$(dirname "$QMAKE")/macdeployqt" "$app" -qmldir=crates/skyeq-qt/qml -always-overwrite
codesign --force --deep --sign - "$app"
codesign --verify --deep --strict "$app"
echo "$app"
