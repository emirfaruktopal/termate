#!/usr/bin/env sh
set -eu

REPO="${TERMATE_REPO:-emirfaruktopal/termate}"
VERSION="${TERMATE_VERSION:-latest}"
INSTALL_DIR="${TERMATE_INSTALL_DIR:-$HOME/.local/bin}"

case "$REPO" in
  *"emirfaruktopal"*)
    echo "Hata: TERMATE_REPO ayarlanmamış. Örnek: TERMATE_REPO=kullanici/termate sh install.sh" >&2
    exit 1
    ;;
esac

OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS" in
  Linux)
    case "$ARCH" in
      x86_64|amd64) TARGET="x86_64-unknown-linux-gnu" ;;
      aarch64|arm64) TARGET="aarch64-unknown-linux-gnu" ;;
      *) echo "Desteklenmeyen Linux mimarisi: $ARCH" >&2; exit 1 ;;
    esac
    ;;
  Darwin)
    case "$ARCH" in
      x86_64) TARGET="x86_64-apple-darwin" ;;
      arm64|aarch64) TARGET="aarch64-apple-darwin" ;;
      *) echo "Desteklenmeyen macOS mimarisi: $ARCH" >&2; exit 1 ;;
    esac
    ;;
  *)
    echo "Bu kurulum betiği Linux ve macOS içindir (Windows için install.ps1 kullanın)." >&2
    exit 1
    ;;
esac

ARCHIVE="termate-${TARGET}.tar.gz"
if [ "$VERSION" = "latest" ]; then
  BASE_URL="https://github.com/${REPO}/releases/latest/download"
else
  BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}"
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "İndiriliyor: ${BASE_URL}/${ARCHIVE}..."
if command -v curl >/dev/null 2>&1; then
  curl -fsSL "${BASE_URL}/${ARCHIVE}" -o "${TMP_DIR}/${ARCHIVE}"
  curl -fsSL "${BASE_URL}/SHA256SUMS.txt" -o "${TMP_DIR}/SHA256SUMS.txt" 2>/dev/null || true
elif command -v wget >/dev/null 2>&1; then
  wget -qO "${TMP_DIR}/${ARCHIVE}" "${BASE_URL}/${ARCHIVE}"
  wget -qO "${TMP_DIR}/SHA256SUMS.txt" "${BASE_URL}/SHA256SUMS.txt" 2>/dev/null || true
else
  echo "Hata: curl veya wget gerekli." >&2
  exit 1
fi

if [ -s "${TMP_DIR}/SHA256SUMS.txt" ]; then
  EXPECTED="$(grep " ${ARCHIVE}\$" "${TMP_DIR}/SHA256SUMS.txt" | awk '{print $1}' || true)"
  if [ -n "$EXPECTED" ]; then
    if command -v sha256sum >/dev/null 2>&1; then
      ACTUAL="$(sha256sum "${TMP_DIR}/${ARCHIVE}" | awk '{print $1}')"
    elif command -v shasum >/dev/null 2>&1; then
      ACTUAL="$(shasum -a 256 "${TMP_DIR}/${ARCHIVE}" | awk '{print $1}')"
    else
      ACTUAL=""
    fi
    if [ -n "$ACTUAL" ] && [ "$ACTUAL" != "$EXPECTED" ]; then
      echo "SHA256 doğrulaması başarısız! Beklenen: $EXPECTED, Gelen: $ACTUAL" >&2
      exit 1
    fi
  fi
fi

mkdir -p "$INSTALL_DIR"
tar -xzf "${TMP_DIR}/${ARCHIVE}" -C "$TMP_DIR"
mv "${TMP_DIR}/termate" "${INSTALL_DIR}/termate"
chmod +x "${INSTALL_DIR}/termate"

echo "termate kuruldu: ${INSTALL_DIR}/termate"
case ":${PATH}:" in
  *":${INSTALL_DIR}:"*) ;;
  *)
    echo "Not: '${INSTALL_DIR}' PATH içinde değil. Eklemek için:"
    echo "  export PATH=\"${INSTALL_DIR}:\$PATH\""
    ;;
esac
echo "Başlatmak için: termate"
