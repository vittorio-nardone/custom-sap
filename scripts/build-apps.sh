#!/usr/bin/env bash
#
# build-apps.sh — compile Otto example apps, OS stick programs, and Pascal examples
#
# By default uses the current src/kernel/symbols.asm (latest ./generate-all.sh).
# Use --abi to compile against a saved kernel ABI snapshot for hardware that
# still runs an older kernel EEPROM image.
#
# Usage:
#   ./scripts/build-apps.sh
#   ./scripts/build-apps.sh --abi v1.2.101
#   ./scripts/build-apps.sh --abi v1.2.101 --pascal
#   ./scripts/build-apps.sh src/examples/asm/prime.asm
#   ./scripts/build-apps.sh --abi v1.2.101 src/os/bin/edit.asm
#
set -euo pipefail

SCRIPTS_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPTS_DIR}/.." && pwd)"
# shellcheck source=lib/kernel-abi.sh
source "${SCRIPTS_DIR}/lib/kernel-abi.sh"

cd "$REPO_ROOT"

KERNEL_ABI=""
BUILD_PASCAL=0
APP_FILES=()
EXPLICIT_APPS=0

usage() {
    cat <<'EOF'
Usage: ./scripts/build-apps.sh [options] [app.asm ...]

Options:
  --abi VERSION   Compile against roms/abi/v<VERSION>/symbols.asm
  --pascal        Also compile src/pascal/examples/*.pas
  --list-abi      List saved kernel ABI versions
  -h, --help      Show this help

Output directories:
  Examples:         roms/apps/current/asm/  and  roms/apps/current/pascal/
  ABI examples:     roms/apps/v<VERSION>/asm/  and  roms/apps/v<VERSION>/pascal/
  Current OS stick: dist/BIN/  and  dist/GAMES/

Examples:
  ./scripts/build-apps.sh
  ./scripts/build-apps.sh --abi v1.2.101
  ./scripts/build-apps.sh --abi v1.2.101 src/os/games/helloworld.asm
EOF
}

os_stick_dest() {
    local base="$1"
    case "$base" in
        edit) echo "BIN/EDIT.BIN" ;;
        more) echo "BIN/MORE.BIN" ;;
        fcopy) echo "BIN/FCOPY.BIN" ;;
        ren) echo "BIN/REN.BIN" ;;
        find) echo "BIN/FIND.BIN" ;;
        del) echo "BIN/DEL.BIN" ;;
        mkdir) echo "BIN/MKDIR.BIN" ;;
        rmdir) echo "BIN/RMDIR.BIN" ;;
        disasm) echo "BIN/DISASM.BIN" ;;
        tinypascal_ide) echo "BIN/TINYPASCAL.BIN" ;;
        helloworld) echo "GAMES/HELLO.BIN" ;;
        hangman) echo "GAMES/HANGMAN.BIN" ;;
        tetris) echo "GAMES/TETRIS.BIN" ;;
        *) return 1 ;;
    esac
}

is_os_source() {
    local app="$1"
    case "$app" in
        */src/os/*|src/os/*) return 0 ;;
        *) return 1 ;;
    esac
}

compile_asm_app() {
    local app="$1"
    local out="$2"
    if ! customasm "$app" -f binary -o "$out"; then
        if [ -n "$KERNEL_ABI" ]; then
            echo "WARN: skipped $(basename "$app" .asm) (build failed for this kernel ABI)" >&2
            return 1
        fi
        echo "ERROR: failed to assemble $app" >&2
        exit 1
    fi
    local addr
    addr="$(awk '/@load-address/{print $3; exit}' "$app")"
    if [ -n "$addr" ] && [ "$ADD_OT_HEADER" = "1" ]; then
        python3 "${SCRIPTS_DIR}/python/add_header.py" "$out" --address "$addr"
        OT_COUNT=$((OT_COUNT + 1))
    fi
    APP_COUNT=$((APP_COUNT + 1))
    return 0
}

while [ $# -gt 0 ]; do
    case "$1" in
        --abi)
            shift
            KERNEL_ABI="${1:-}"
            if [ -z "$KERNEL_ABI" ]; then
                echo "ERROR: --abi requires a version (e.g. v1.2.101)" >&2
                exit 1
            fi
            shift
            ;;
        --pascal)
            BUILD_PASCAL=1
            shift
            ;;
        --list-abi)
            echo "Saved kernel ABIs:"
            otto_abi_list | sed 's/^/  /' || true
            exit 0
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *.asm)
            APP_FILES+=("$1")
            EXPLICIT_APPS=1
            shift
            ;;
        *)
            echo "Unknown argument: $1" >&2
            usage >&2
            exit 1
            ;;
    esac
done

if [ -n "$KERNEL_ABI" ] && ! otto_abi_exists "$KERNEL_ABI"; then
    echo "ERROR: kernel ABI '${KERNEL_ABI}' not found under roms/abi/" >&2
    echo "       Saved ABIs: $(otto_abi_list | tr '\n' ' ')" >&2
    exit 1
fi

SYMBOLS_BACKUP=""
if [ -n "$KERNEL_ABI" ]; then
    SYMBOLS_BACKUP="$(otto_abi_apply_symbols "$KERNEL_ABI")"
    trap 'otto_abi_restore_symbols "$SYMBOLS_BACKUP"' EXIT
    echo "Using kernel ABI: v${KERNEL_ABI#v}"
fi

ASM_OUT="$(otto_abi_output_dir "$KERNEL_ABI")"
PASCAL_OUT="$(otto_abi_pascal_output_dir "$KERNEL_ABI")"
mkdir -p "$ASM_OUT" "$PASCAL_OUT"

ADD_OT_HEADER=0
if otto_abi_ot_header_supported "$KERNEL_ABI"; then
    ADD_OT_HEADER=1
fi

if [ "$EXPLICIT_APPS" -eq 0 ]; then
    for app in "${REPO_ROOT}/src/examples/asm"/*.asm; do
        [ -e "$app" ] || continue
        APP_FILES+=("$app")
    done
    for app in "${REPO_ROOT}/src/os/bin"/*.asm "${REPO_ROOT}/src/os/games"/*.asm; do
        [ -e "$app" ] || continue
        base="$(basename "$app")"
        [ "$base" = "os_lib.asm" ] && continue
        APP_FILES+=("$app")
    done
fi

APP_COUNT=0
OT_COUNT=0
PASCAL_COUNT=0
CH376_SYNC=0
CH376_STICK="${REPO_ROOT}/dist"

for app in "${APP_FILES[@]}"; do
    if [ ! -f "$app" ]; then
        echo "ERROR: app not found: $app" >&2
        exit 1
    fi
    base="$(basename "$app" .asm)"
    if is_os_source "$app" || os_stick_dest "$base" >/dev/null; then
        if [ -z "$KERNEL_ABI" ]; then
            dest_rel="$(os_stick_dest "$base")" || {
                echo "WARN: OS source ${base} has no stick mapping" >&2
                continue
            }
            mkdir -p "${CH376_STICK}/$(dirname "$dest_rel")"
            tmp_out="$(mktemp "${TMPDIR:-/tmp}/otto-os.XXXXXX")"
            if compile_asm_app "$app" "$tmp_out"; then
                cp "$tmp_out" "${CH376_STICK}/${dest_rel}"
                CH376_SYNC=$((CH376_SYNC + 1))
            fi
            rm -f "$tmp_out"
        else
            # Historical hardware path: keep ABI example trees able to ship OS bins.
            compile_asm_app "$app" "${ASM_OUT}/${base}.bin" || true
        fi
        continue
    fi
    compile_asm_app "$app" "${ASM_OUT}/${base}.bin" || true
done

# Current example catalog must not keep OS binaries that now live on the stick.
if [ -z "$KERNEL_ABI" ]; then
    for stale in edit more fcopy ren find del mkdir rmdir disasm tinypascal_ide \
                 helloworld hangman tetris; do
        rm -f "${ASM_OUT}/${stale}.bin"
    done
fi

if [ "$BUILD_PASCAL" = "1" ]; then
    PASCAL_OT_ARG=""
    if [ "$ADD_OT_HEADER" != "1" ]; then
        PASCAL_OT_ARG="--no-ot-header"
    fi
    SYMBOLS_ARG=""
    if [ -n "$KERNEL_ABI" ]; then
        SYMBOLS_ARG="--symbols $(otto_abi_symbols_asm "$KERNEL_ABI")"
    fi
    for pas in "${REPO_ROOT}"/src/pascal/examples/*.pas; do
        [ -e "$pas" ] || continue
        base="$(basename "$pas" .pas)"
        # shellcheck disable=SC2086
        if ! python3 "${REPO_ROOT}/src/pascal/pascal_compiler.py" $SYMBOLS_ARG $PASCAL_OT_ARG \
            "$pas" -o "${PASCAL_OUT}/${base}.bin"; then
            echo "WARN: skipped ${base} (pascal build failed for this kernel ABI)" >&2
            continue
        fi
        PASCAL_COUNT=$((PASCAL_COUNT + 1))
    done
fi

if [ -z "${KERNEL_ABI}" ] && [ -d "$CH376_STICK" ]; then
    mkdir -p "${CH376_STICK}/BIN" "${CH376_STICK}/GAMES" "${CH376_STICK}/DOCS" "${CH376_STICK}/TMP"
    rm -f "${CH376_STICK}/EDIT.BIN" "${CH376_STICK}/DEMO.BIN" \
          "${CH376_STICK}/BIN/HELLO.BIN" "${CH376_STICK}/BIN/README.TXT"
fi

echo ""
if [ -n "$KERNEL_ABI" ]; then
    echo "=== Apps built for kernel ABI v${KERNEL_ABI#v} ==="
else
    echo "=== Apps built (current kernel symbols) ==="
fi
echo "  Assembly: ${APP_COUNT} compiled (${OT_COUNT} with OT header) -> ${ASM_OUT}/ and dist/"
if [ "$BUILD_PASCAL" = "1" ]; then
    echo "  Pascal:   ${PASCAL_COUNT} compiled -> ${PASCAL_OUT}/"
fi
if [ "$CH376_SYNC" -gt 0 ]; then
    echo "  CH376:    ${CH376_SYNC} stick file(s) refreshed -> ${CH376_STICK}/"
fi

SUMMARY_FILE="${REPO_ROOT}/.otto-build-apps.summary"
cat > "$SUMMARY_FILE" <<EOF
APP_COUNT=${APP_COUNT}
OT_COUNT=${OT_COUNT}
PASCAL_COUNT=${PASCAL_COUNT}
BUILD_PASCAL=${BUILD_PASCAL}
ASM_OUT=${ASM_OUT}
PASCAL_OUT=${PASCAL_OUT}
CH376_SYNC=${CH376_SYNC}
EOF

python3 "${SCRIPTS_DIR}/python/update_app_catalog.py" 2>/dev/null || true
