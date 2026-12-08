#!/usr/bin/env bash
# Every Phase 1 check in one script (concept card P1-1). Exit code 0 = all pass.
#   tools/check.sh          all checks
#   tools/check.sh --quick  host target only, no cross-target pass
set -euo pipefail
cd "$(dirname "$0")/.."

TARGETS=(x86_64-unknown-linux-gnu x86_64-pc-windows-msvc aarch64-apple-darwin aarch64-apple-ios)
# Crates that must never mention an operating system (ADR-002 §1, D9).
AGNOSTIC=(skyeq-rt skyeq-core skyeq-engine skyeq-backend-api skyeq-app skyeq-ffi skyeq-cli)

step() { printf '\n== %s\n' "$*"; }

# The exact compiler version every result was checked with (P1-1). rust-toolchain.toml
# uses the installed "stable"; if stable has moved on, stop here instead of building
# with a different compiler without anyone noticing.
PINNED_RUSTC="1.100.1"
step "compiler version (pinned $PINNED_RUSTC)"
found=$(rustc --version | awk '{print $2}')
if [ "$found" != "$PINNED_RUSTC" ]; then
    echo "FAIL: rustc is $found, but SkyEQ is pinned to $PINNED_RUSTC."
    echo "      Re-run every check on $found and update PINNED_RUSTC, or install $PINNED_RUSTC."
    exit 1
fi
echo "ok: rustc $found"

step "format"
cargo fmt --all --check

step "clippy (host, all lints as errors)"
cargo clippy --workspace --all-targets -- -D warnings

step "docs (warnings as errors)"
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --document-private-items --quiet

step "tests"
cargo test --workspace --quiet

step "C ABI from C (include/skyeq.h, card R-5)"
cargo build -p skyeq-ffi --lib --quiet
ctest="$(mktemp -d)"
cc -std=c11 -Wall -Wextra -Werror -Iinclude crates/skyeq-ffi/tests/c/abi.c \
    target/debug/libskyeq_ffi.a -lgcc_s -lutil -lrt -lpthread -lm -ldl -lc -o "$ctest/abi"
"$ctest/abi"
rm -rf "$ctest"

step "OS-agnostic check"
fail=0
for c in "${AGNOSTIC[@]}"; do
    # target_arch (CPU) is allowed; target_os / family / vendor (OS) is not.
    if grep -rnE 'cfg!?\([^)]*(target_os|target_family|target_vendor|windows|unix)' "crates/$c" --include='*.rs'; then
        echo "FAIL: OS-specific cfg in agnostic crate $c"; fail=1
    fi
done
# skyeq-core must stay allocation-free: no alloc crate, no std.
if grep -rnE 'extern crate (alloc|std)' crates/skyeq-core crates/skyeq-rt --include='*.rs'; then
    echo "FAIL: alloc or std pulled into a no_std crate"; fail=1
fi
[ "$fail" -eq 0 ] && echo "ok: no OS-specific code in ${#AGNOSTIC[@]} agnostic crates"
[ "$fail" -eq 0 ] || exit 1

if [ "${1:-}" != "--quick" ]; then
    for t in "${TARGETS[@]}"; do
        step "cross-target check: $t"
        # skyeq-qt links this PC's Qt, and skyeq-backend-pipewire this PC's
        # PipeWire: both exist for the host only and are built and checked on
        # each OS by that OS's own build (card R-1).
        cargo clippy --workspace --exclude skyeq-qt --exclude skyeq-backend-pipewire \
            --target "$t" --quiet -- -D warnings
    done
    for t in x86_64-pc-windows-gnu x86_64-pc-windows-msvc; do
        step "Windows static library for the APO: $t (card R-5)"
        cargo build -p skyeq-ffi --lib --target "$t" --quiet
        lib=$(find "target/$t/debug" -maxdepth 1 \( -name libskyeq_ffi.a -o -name skyeq_ffi.lib \) | head -1)
        exported=$(nm --defined-only "$lib" 2>/dev/null | grep -cE " T skyeq_(abi_version|create|set_params|process|latency_frames|destroy)$" || true)
        if [ "$exported" -ne 6 ]; then
            echo "FAIL: $lib exports $exported of the 6 C functions"; exit 1
        fi
        echo "ok: $lib exports the 6 C functions"
    done
    for t in aarch64-apple-darwin x86_64-apple-darwin aarch64-apple-ios; do
        step "Apple static library: $t (card R-7)"
        cargo build -p skyeq-ffi --lib --target "$t" --quiet
        lib="target/$t/debug/libskyeq_ffi.a"
        exported=$(ar p "$lib" __.SYMDEF 2>/dev/null | grep -aoE '_skyeq_(abi_version|create|set_params|process|latency_frames|destroy)\b' | sort -u | wc -l)
        if [ "$exported" -ne 6 ]; then
            echo "FAIL: $lib exports $exported of the 6 C functions"; exit 1
        fi
        echo "ok: $lib exports the 6 C functions"
    done
fi

printf '\nALL CHECKS PASSED\n'
