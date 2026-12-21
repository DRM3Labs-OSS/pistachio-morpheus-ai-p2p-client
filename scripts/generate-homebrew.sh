#!/usr/bin/env bash
# Generate versioned Homebrew Formula + Cask manifests from SHA256SUMS.txt.
#
# Usage:
#   ./scripts/generate-homebrew.sh <version> <sha256sums-file> <out-dir>
set -euo pipefail

if [[ $# -ne 3 ]]; then
  echo "Usage: $0 <version> <sha256sums-file> <out-dir>" >&2
  exit 1
fi

VERSION="${1#v}"
SUMS_FILE="$2"
OUT_DIR="$3"
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"

lookup_sha() {
  local fname="$1"
  awk -v f="${fname}" '$2 == f || $2 == ("*" f) { print $1; exit }' "${SUMS_FILE}"
}

SHA_MAC_ARM="$(lookup_sha "pistachio-v${VERSION}-aarch64-apple-darwin.tar.gz")"
SHA_MAC_X64="$(lookup_sha "pistachio-v${VERSION}-x86_64-apple-darwin.tar.gz")"
SHA_LIN_ARM="$(lookup_sha "pistachio-v${VERSION}-aarch64-unknown-linux-gnu.tar.gz")"
SHA_LIN_X64="$(lookup_sha "pistachio-v${VERSION}-x86_64-unknown-linux-gnu.tar.gz")"
SHA_DMG_ARM="$(lookup_sha "Pistachio-v${VERSION}-macos-arm64.dmg")"
SHA_DMG_X64="$(lookup_sha "Pistachio-v${VERSION}-macos-x86_64.dmg")"

for var in SHA_MAC_ARM SHA_MAC_X64 SHA_LIN_ARM SHA_LIN_X64 SHA_DMG_ARM SHA_DMG_X64; do
  if [[ -z "${!var}" ]]; then
    echo "WARN: missing checksum for ${var} in ${SUMS_FILE}" >&2
  fi
done

mkdir -p "${OUT_DIR}/Formula" "${OUT_DIR}/Casks"

sed \
  -e "s/version \"[^\"]*\"/version \"${VERSION}\"/" \
  -e "s/REPLACE_WITH_SHA256_MACOS_ARM64/${SHA_MAC_ARM:-MISSING}/" \
  -e "s/REPLACE_WITH_SHA256_MACOS_X86_64/${SHA_MAC_X64:-MISSING}/" \
  -e "s/REPLACE_WITH_SHA256_LINUX_ARM64/${SHA_LIN_ARM:-MISSING}/" \
  -e "s/REPLACE_WITH_SHA256_LINUX_X86_64/${SHA_LIN_X64:-MISSING}/" \
  "${ROOT_DIR}/packaging/homebrew/pistachio.rb" \
  > "${OUT_DIR}/Formula/pistachio.rb"

sed \
  -e "s/version \"[^\"]*\"/version \"${VERSION}\"/" \
  -e "s/REPLACE_WITH_SHA256_DMG_ARM64/${SHA_DMG_ARM:-MISSING}/" \
  -e "s/REPLACE_WITH_SHA256_DMG_X86_64/${SHA_DMG_X64:-MISSING}/" \
  "${ROOT_DIR}/packaging/homebrew/Casks/pistachio.rb" \
  > "${OUT_DIR}/Casks/pistachio.rb"

echo "Generated Homebrew Formula & Cask in ${OUT_DIR} for v${VERSION}"
