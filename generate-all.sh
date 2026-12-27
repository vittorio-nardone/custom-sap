#!/bin/bash
#
# generate-all.sh — Project OTTO full build script
#
# Generates microcode ROMs, lookup tables, unified ROM binary, symbols,
# and compiles example apps plus the Otto OS stick
#
# Usage:
#   ./generate-all.sh                  Build release (no tests, includes TinyPascal)
#   ./generate-all.sh --self-test      Build hardware self-test ROM (tests, no P-Machine)
#   ./generate-all.sh --save-abi       Also snapshot symbols to roms/abi/v<version>/
#   ./generate-all.sh --abi v1.2.101   Compile apps for a saved kernel ABI
#
set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib/kernel-abi.sh
source "${SCRIPT_DIR}/scripts/lib/kernel-abi.sh"

# ── Parse arguments ───────────────────────────────────────────────
BUILD_MODE="release"
SAVE_ABI=0
KERNEL_ABI=""
while [ $# -gt 0 ]; do
    case "$1" in
        --self-test)
            BUILD_MODE="self-test"
            shift
            ;;
        --save-abi)
            SAVE_ABI=1
            shift
            ;;
        --abi)
            shift
            KERNEL_ABI="${1:-}"
            if [ -z "$KERNEL_ABI" ]; then
                echo "ERROR: --abi requires a version argument" >&2
                exit 1
            fi
            shift
            ;;
        *)
            echo "Unknown argument: $1" >&2
            exit 1
            ;;
    esac
done

# Portable in-place sed (BSD sed needs '' after -i; GNU sed does not).
otto_sed_inplace() {
    if sed --version >/dev/null 2>&1; then
        sed -i "$@"
    else
        sed -i '' "$@"
    fi
}

otto_set_selftest() {
    otto_sed_inplace "s/^#const BUILD_SELFTEST = .*/#const BUILD_SELFTEST = $1/" src/kernel/build_config.asm
}

otto_restore_release_config() {
    otto_set_selftest 0
}

otto_rom_size() {
    local path="$1"
    if stat -c%s "$path" >/dev/null 2>&1; then
        stat -c%s "$path"
    else
        stat -f%z "$path"
    fi
}

ROM_CAP=24576   # 24 KB (3 x 8 KB ROM chips)

# ── Self-test ROM: separate output, leave the release image untouched ─
if [ "$BUILD_MODE" = "self-test" ]; then
    trap otto_restore_release_config EXIT
    otto_set_selftest 1
    mkdir -p roms/selftest
    customasm src/kernel/kernel.asm -f binary -o roms/selftest/kernel-rom.bin
    customasm src/kernel/kernel.asm -f intelhex -o roms/selftest/kernel-rom.hex
    split -b 8k -d ./roms/selftest/kernel-rom.bin ./roms/selftest/kernel-rom.bin.

    UNIFIED_SIZE=$(otto_rom_size roms/selftest/kernel-rom.bin)
    ROM_FREE=$((ROM_CAP - UNIFIED_SIZE))
    ROM_PCT=$((UNIFIED_SIZE * 100 / ROM_CAP))
    if [ "$UNIFIED_SIZE" -gt "$ROM_CAP" ]; then
        echo ""
        echo "ERROR: Self-test ROM exceeds capacity by $((UNIFIED_SIZE - ROM_CAP)) bytes!"
        exit 1
    fi

    KERNEL_VER=$(grep -o '"v[0-9.]*"' src/kernel/kernel.asm | head -1 | tr -d '"')
    echo "=== Build complete (self-test) ==="
    echo "  ROM:       Kernel ${KERNEL_VER} self-test — ${UNIFIED_SIZE} / ${ROM_CAP} bytes (${ROM_PCT}%) — ${ROM_FREE} bytes free"
    echo "  Output:    roms/selftest/kernel-rom.bin"
    echo ""
    exit 0
fi

# ── Step 1: Generate microcode and lookup tables ─────────────────────
python3 scripts/python/microcode.py
python3 scripts/python/lookup_tables.py

# ── Step 2: Set build configuration ──────────────────────────────────
otto_restore_release_config

# ── Step 3: Build unified ROM binary ────────────────────────────────
python3 scripts/python/build_version.py --symbols roms/system/symbols.txt src/kernel/kernel.asm roms/system/kernel-rom.bin
python3 scripts/python/symbols.py

UNIFIED_SIZE=$(otto_rom_size roms/system/kernel-rom.bin)

# Intel HEX output (for EEPROM programmer)
customasm src/kernel/kernel.asm -f intelhex -o roms/system/kernel-rom.hex

# Split unified binary into 8 KB ROM chips for EEPROM programming
split -b 8k -d ./roms/system/kernel-rom.bin ./roms/system/kernel-rom.bin.

# ── Step 4: Verify ROM sizes against capacity ────────────────────────
ROM_FREE=$((ROM_CAP - UNIFIED_SIZE))
ROM_PCT=$((UNIFIED_SIZE * 100 / ROM_CAP))

if [ "$UNIFIED_SIZE" -gt "$ROM_CAP" ]; then
    echo ""
    echo "ERROR: Unified ROM exceeds capacity by $((UNIFIED_SIZE - ROM_CAP)) bytes!"
    exit 1
fi

# ── Step 5: Snapshot kernel ABI (optional) ───────────────────────────
if [ "$SAVE_ABI" = "1" ]; then
    if otto_abi_save "" "0"; then
        :
    else
        echo "NOTE: ABI snapshot already exists (use ./scripts/save-kernel-abi.sh --force to overwrite)"
    fi
fi

# ── Step 6: Compile applications ─────────────────────────────────────
BUILD_APPS_ARGS=()
if [ -n "$KERNEL_ABI" ]; then
    BUILD_APPS_ARGS+=(--abi "$KERNEL_ABI")
fi
BUILD_APPS_ARGS+=(--pascal)
"${SCRIPT_DIR}/scripts/build-apps.sh" "${BUILD_APPS_ARGS[@]}"

SUMMARY_FILE="${SCRIPT_DIR}/.otto-build-apps.summary"
if [ -f "$SUMMARY_FILE" ]; then
    # shellcheck source=/dev/null
    source "$SUMMARY_FILE"
else
    echo "ERROR: build-apps summary not found: ${SUMMARY_FILE}" >&2
    exit 1
fi

# ── Step 7: Build summary ───────────────────────────────────────────
KERNEL_VER=$(grep -o '"v[0-9.]*"' src/kernel/kernel.asm | head -1 | tr -d '"')
PMACHINE_VER=$(grep -o '"v[0-9.]*"' src/pascal/pmachine.asm | head -1 | tr -d '"')

INSTR_COUNT=$(grep -c '^\.OPCODE_0x[0-9A-Fa-f][0-9A-Fa-f]:' src/asm/istructions.asm)
INSTR_CAP=256  # 8-bit opcode space
INSTR_PCT=$((INSTR_COUNT * 100 / INSTR_CAP))
INSTR_FREE=$((INSTR_CAP - INSTR_COUNT))

if [ -n "$KERNEL_ABI" ]; then
    echo "=== Build complete (${BUILD_MODE}) — apps for kernel ABI v${KERNEL_ABI#v} ==="
else
    echo "=== Build complete (${BUILD_MODE}) ==="
fi
echo "  ROM:       Kernel ${KERNEL_VER} + Pascal ${PMACHINE_VER} — ${UNIFIED_SIZE} / ${ROM_CAP} bytes (${ROM_PCT}%) — ${ROM_FREE} bytes free"
echo "  CPU:       ${INSTR_COUNT} / ${INSTR_CAP} instructions (${INSTR_PCT}%) — ${INSTR_FREE} available"
echo "  Apps:      ${APP_COUNT} compiled (${OT_COUNT} with OT header) -> ${ASM_OUT}/"
if [ "${BUILD_PASCAL:-0}" = "1" ]; then
    echo "  Pascal:    ${PASCAL_COUNT} compiled -> ${PASCAL_OUT}/"
fi
if [ "${CH376_SYNC:-0}" -gt 0 ]; then
    echo "  CH376:     ${CH376_SYNC} stick file(s) refreshed -> dist/"
fi
echo ""
