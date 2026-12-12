#!/usr/bin/env sh
set -eu

INSTALL_DIR="${TERMATE_INSTALL_DIR:-$HOME/.local/bin}"
PURGE="${TERMATE_PURGE:-0}"

for arg in "$@"; do
  case "$arg" in
    --purge) PURGE="1" ;;
    -h|--help)
      echo "Usage: uninstall.sh [--purge]"
      echo "  --purge   Also remove termate config and stats directories"
      exit 0
      ;;
  esac
done

TARGET_BIN="${INSTALL_DIR}/termate"
if [ -f "$TARGET_BIN" ] || [ -L "$TARGET_BIN" ]; then
  rm -f "$TARGET_BIN"
  echo "Removed binary: $TARGET_BIN"
else
  echo "No termate binary found at $TARGET_BIN"
fi

if [ "$PURGE" = "1" ]; then
  CFG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/termate"
  DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/termate"
  MAC_DIR="$HOME/Library/Application Support/termate"
  for d in "$CFG_DIR" "$DATA_DIR" "$MAC_DIR"; do
    if [ -d "$d" ]; then
      rm -rf "$d"
      echo "Removed data directory: $d"
    fi
  done
fi

echo "termate uninstalled."
