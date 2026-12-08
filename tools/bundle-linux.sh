#!/usr/bin/env bash
# Builds target/SkyEQ-linux-x86_64.tar.gz: the release build with the Qt it
# needs beside it, so it runs on a Linux PC without Qt installed. Needs QMAKE
# (Qt 6.11) and patchelf.
#   bin/skyeq          the app; its run path is ../lib
#   bin/qt.conf        points Qt at lib/, plugins/ and qml/ beside it
#   share/             the .desktop file and the icons (card R-11)
set -euo pipefail
cd "$(dirname "$0")/.."

: "${QMAKE:?set QMAKE to the qmake6 of Qt 6.11}"
cargo build --release -p skyeq-qt

qlib=$("$QMAKE" -query QT_INSTALL_LIBS)
qplugins=$("$QMAKE" -query QT_INSTALL_PLUGINS)
qqml=$("$QMAKE" -query QT_INSTALL_QML)
name=SkyEQ-linux-x86_64
out="target/$name"
rm -rf "$out" "target/$name.tar.gz"
mkdir -p "$out/bin" "$out/lib" "$out/plugins" "$out/qml" "$out/share/applications"

cp target/release/skyeq "$out/bin/skyeq"
patchelf --set-rpath '$ORIGIN/../lib' "$out/bin/skyeq"
printf '[Paths]\nPrefix=..\nLibraries=lib\nPlugins=plugins\nQmlImports=qml\n' > "$out/bin/qt.conf"

for dir in platforms xcbglintegrations wayland-shell-integration wayland-decoration-client \
    wayland-graphics-integration-client platformthemes platforminputcontexts imageformats \
    iconengines egldeviceintegrations; do
    if [ -d "$qplugins/$dir" ]; then
        cp -a "$qplugins/$dir" "$out/plugins/"
    fi
done
mkdir -p "$out/qml/Qt"
cp -a "$qqml/QtQuick" "$qqml/QtQml" "$out/qml/"
cp -a "$qqml/Qt/labs" "$out/qml/Qt/"

copied=1
while [ "$copied" = 1 ]; do
    copied=0
    while IFS= read -r lib; do
        base=$(basename "$lib")
        if [ ! -e "$out/lib/$base" ]; then
            cp -L "$lib" "$out/lib/$base"
            copied=1
        fi
    done < <(find "$out" -type f \( -name '*.so*' -o -path "$out/bin/skyeq" \) -print0 \
        | LD_LIBRARY_PATH="$qlib" xargs -0 ldd 2>/dev/null | awk -v q="$qlib/" 'index($3, q) == 1 { print $3 }' | sort -u)
done

cp packaging/linux/skyeq.desktop "$out/share/applications/"
cp -a packaging/linux/icons "$out/share/"
cp README.md "$out/"

missing=$(LD_LIBRARY_PATH= ldd "$out/bin/skyeq" | grep "not found" || true)
if [ -n "$missing" ]; then
    echo "missing libraries:" >&2
    echo "$missing" >&2
    exit 1
fi
tar -C target -czf "target/$name.tar.gz" "$name"
echo "target/$name.tar.gz"
