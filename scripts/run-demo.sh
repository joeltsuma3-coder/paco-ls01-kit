#!/usr/bin/env bash
set -euo pipefail

BOARD="${BOARD:-qemu_virt_aarch64}"
BUILD_DIR="${BUILD_DIR:-build}"
IMAGE_PATH="${BUILD_DIR}/loader.img"
TRACE_OUT="${BUILD_DIR}/actual_trace.log"
QEMU_TIMEOUT="${QEMU_TIMEOUT:-15}"

echo "[1/4] Checking host gates in scripts/..."
for cmd in python3 cargo rustc; do
    command -v "$cmd" >/dev/null 2>&1 || { echo "ERROR: missing $cmd" >&2; exit 1; }
done

[ -f scripts/check_contract.py ] && python3 scripts/check_contract.py
[ -f scripts/check_rust_gate.py ] && python3 scripts/check_rust_gate.py

echo "[2/4] Running workspace tests..."
cargo test --workspace --locked

echo "[3/4] Checking Microkit build contract..."
if [ ! -f Makefile ] || [ -z "${MICROKIT_SDK:-}" ] || [ ! -d "${MICROKIT_SDK:-}" ]; then
    echo "SKIP: No root Makefile or MICROKIT_SDK not set; stopping at host/contract gates (DRAFT_UNVERIFIED)."
    exit 0
fi

mkdir -p "$BUILD_DIR"
make MICROKIT_SDK="$MICROKIT_SDK" BOARD="$BOARD" BUILD_DIR="$BUILD_DIR"
sha256sum "$IMAGE_PATH"

if ! command -v qemu-system-aarch64 >/dev/null 2>&1; then
    echo "SKIP: qemu-system-aarch64 not installed."
    exit 0
fi

echo "[4/4] Booting QEMU ARM64 and checking trace markers..."
timeout --foreground "${QEMU_TIMEOUT}s" qemu-system-aarch64 \
    -machine virt,virtualization=on \
    -cpu cortex-a53 \
    -m 1024 \
    -nographic \
    -serial mon:stdio \
    -device loader,file="$IMAGE_PATH",addr=0x70000000,cpu-num=0 \
    | tr -d '\r' | tee "$TRACE_OUT" || true

grep -Eq 'PHASE_1.*ADMITTED' "$TRACE_OUT"
grep -Eq 'PHASE_2.*REJECTED' "$TRACE_OUT"
grep -Eq 'PHASE_3.*(FAULT|DENIED|CAPABILITY)' "$TRACE_OUT"
echo "PASS: Host gates and QEMU trace invariants verified."
