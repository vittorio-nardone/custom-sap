#!/usr/bin/env bash
# Build / flash Fase-0 Otto Link spikes for TTGO VGA32.
#
# Usage:
#   ./devices/vga32/spikes/build-spike.sh list
#   ./devices/vga32/spikes/build-spike.sh spike_a_heap compile
#   ./devices/vga32/spikes/build-spike.sh spike_d_link upload
#   PORT=/dev/ttyUSB0 ./devices/vga32/spikes/build-spike.sh spike_b_vga upload
#
# Optional: copy spike_config.h.example -> <sketch>/spike_config.h for WiFi.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
COMMON_LIB="${SCRIPT_DIR}/common"
FQBN="${FQBN:-esp32:esp32:esp32wrover:PartitionScheme=huge_app,UploadSpeed=460800}"
PORT="${PORT:-/dev/cu.usbserial-5B212326931}"

export PATH="/opt/homebrew/bin:/usr/local/bin:${PATH}"

find_arduino_cli() {
  if command -v arduino-cli >/dev/null 2>&1; then
    command -v arduino-cli
    return 0
  fi
  local bundled="/Applications/Arduino IDE.app/Contents/Resources/app/lib/backend/resources/arduino-cli"
  if [[ -x "$bundled" ]]; then
    echo "$bundled"
    return 0
  fi
  echo "arduino-cli not found." >&2
  exit 1
}

ARDUINO_CLI="$(find_arduino_cli)"

list_spikes() {
  find "$SCRIPT_DIR" -mindepth 1 -maxdepth 1 -type d -name 'spike_*' -printf '%f\n' 2>/dev/null \
    | sort || ls -1 "$SCRIPT_DIR" | grep '^spike_' || true
}

usage() {
  cat <<EOF
Usage: $0 <spike_name|list> [compile|upload] [PORT]

Spikes:
$(list_spikes | sed 's/^/  /')

Examples:
  $0 list
  $0 spike_a_heap compile
  PORT=/dev/ttyUSB0 $0 spike_d_link upload
EOF
}

if [[ "${1:-}" == "list" || "${1:-}" == "-h" || "${1:-}" == "--help" || "${1:-}" == "help" ]]; then
  usage
  exit 0
fi

NAME="${1:-}"
ACTION="${2:-compile}"
if [[ -z "$NAME" ]]; then
  usage >&2
  exit 1
fi

SKETCH="${SCRIPT_DIR}/${NAME}"
if [[ ! -d "$SKETCH" ]]; then
  echo "Unknown spike: ${NAME}" >&2
  list_spikes >&2
  exit 1
fi

# Offer shared config example once
if [[ ! -f "${SKETCH}/spike_config.h" && -f "${SCRIPT_DIR}/spike_config.h.example" ]]; then
  echo "Note: no ${NAME}/spike_config.h — WiFi spikes will skip connect unless you copy the example."
fi

compile() {
  echo "-> compile ${SKETCH}"
  echo "   fqbn: ${FQBN}"
  echo "   library: ${COMMON_LIB}"
  "$ARDUINO_CLI" compile --fqbn "$FQBN" --library "$COMMON_LIB" "$SKETCH"
}

upload() {
  local port="${1:-${PORT}}"
  compile
  echo "-> upload to ${port}"
  "$ARDUINO_CLI" upload -p "$port" --fqbn "$FQBN" "$SKETCH"
}

case "$ACTION" in
  compile)
    compile
    ;;
  upload|flash)
    upload "${3:-}"
    ;;
  *)
    echo "Unknown action: ${ACTION}" >&2
    usage >&2
    exit 1
    ;;
esac
