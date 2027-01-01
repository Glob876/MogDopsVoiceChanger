#!/usr/bin/env bash
set -euo pipefail

# Builds a macOS .app bundle with bundled static ffmpeg/ffplay, ad-hoc signs it,
# and packages it into a drag-to-Applications .dmg installer.
#
# Usage:
#   packaging/macos/package_dmg.sh <binary_path> <version> <arch: arm64|x86_64> <output_dir>

if [ "$#" -ne 4 ]; then
  echo "Usage: $0 <binary_path> <version> <arm64|x86_64> <output_dir>" >&2
  exit 1
fi

BINARY_PATH="$1"
VERSION="$2"
ARCH="$3"
OUTPUT_DIR="$4"

APP_NAME="MogDop's Voice Changer"
BUNDLE_NAME="${APP_NAME}.app"
DMG_NAME="MogDopsVoiceChanger-${VERSION}-macos-${ARCH}.dmg"
TAR_NAME="mogdops-voice-changer-macos-${ARCH}.tar.gz"
BUNDLE_ID="com.glob876.mogdops-voice-changer"

case "${ARCH}" in
  arm64)
    FFMPEG_ARCH="arm64"
    FILE_ARCH_PATTERN="arm64"
    ;;
  x86_64)
    FFMPEG_ARCH="amd64"
    FILE_ARCH_PATTERN="x86_64"
    ;;
  *)
    echo "Unsupported macOS arch: ${ARCH}" >&2
    exit 1
    ;;
esac

if [ ! -f "${BINARY_PATH}" ]; then
  echo "Binary not found: ${BINARY_PATH}" >&2
  exit 1
fi

echo "==> Checking binary architecture for ${ARCH}"
file "${BINARY_PATH}"
file "${BINARY_PATH}" | grep -q "${FILE_ARCH_PATTERN}"

WORK_DIR="$(mktemp -d)"
cleanup() {
  rm -rf "${WORK_DIR}"
}
trap cleanup EXIT

APP_DIR="${WORK_DIR}/${BUNDLE_NAME}"
MACOS_DIR="${APP_DIR}/Contents/MacOS"
RESOURCES_DIR="${APP_DIR}/Contents/Resources"
mkdir -p "${MACOS_DIR}" "${RESOURCES_DIR}" "${OUTPUT_DIR}"

echo "==> Copying application binary and metadata"
cp "${BINARY_PATH}" "${MACOS_DIR}/mogdops-voice-changer"
chmod +x "${MACOS_DIR}/mogdops-voice-changer"
cp README.md LICENSE "${RESOURCES_DIR}/"

download_ffmpeg_tool() {
  local tool="$1"
  local zip_path="${WORK_DIR}/${tool}.zip"
  local extract_dir="${WORK_DIR}/${tool}_ext"
  local release_url="https://ffmpeg.martin-riedl.de/redirect/latest/macos/${FFMPEG_ARCH}/release/${tool}.zip"
  local snapshot_url="https://ffmpeg.martin-riedl.de/redirect/latest/macos/${FFMPEG_ARCH}/snapshot/${tool}.zip"

  echo "==> Downloading ${tool} for macOS/${FFMPEG_ARCH}"
  if ! curl -fsSL --retry 4 --retry-delay 3 --retry-all-errors -o "${zip_path}" "${release_url}"; then
    echo "Release URL failed for ${tool}, falling back to snapshot URL"
    curl -fsSL --retry 4 --retry-delay 3 --retry-all-errors -o "${zip_path}" "${snapshot_url}"
  fi

  mkdir -p "${extract_dir}"
  unzip -qo "${zip_path}" -d "${extract_dir}"

  local found_bin
  found_bin="$(find "${extract_dir}" -type f -name "${tool}" | head -n 1)"
  if [ -z "${found_bin}" ]; then
    echo "Failed to locate ${tool} inside downloaded archive" >&2
    exit 1
  fi

  cp "${found_bin}" "${MACOS_DIR}/${tool}"
  chmod +x "${MACOS_DIR}/${tool}"
  file "${MACOS_DIR}/${tool}"
  rm -rf "${zip_path}" "${extract_dir}"
}

download_ffmpeg_tool "ffmpeg"
sleep 2
download_ffmpeg_tool "ffplay"

echo "==> Generating icon.icns"
ICONSET_DIR="${WORK_DIR}/icon.iconset"
mkdir -p "${ICONSET_DIR}"
sips -z 16 16     assets/icon.png --out "${ICONSET_DIR}/icon_16x16.png" >/dev/null
sips -z 32 32     assets/icon.png --out "${ICONSET_DIR}/icon_16x16@2x.png" >/dev/null
sips -z 32 32     assets/icon.png --out "${ICONSET_DIR}/icon_32x32.png" >/dev/null
sips -z 64 64     assets/icon.png --out "${ICONSET_DIR}/icon_32x32@2x.png" >/dev/null
sips -z 128 128   assets/icon.png --out "${ICONSET_DIR}/icon_128x128.png" >/dev/null
sips -z 256 256   assets/icon.png --out "${ICONSET_DIR}/icon_128x128@2x.png" >/dev/null
sips -z 256 256   assets/icon.png --out "${ICONSET_DIR}/icon_256x256.png" >/dev/null
sips -z 512 512   assets/icon.png --out "${ICONSET_DIR}/icon_256x256@2x.png" >/dev/null
sips -z 512 512   assets/icon.png --out "${ICONSET_DIR}/icon_512x512.png" >/dev/null
sips -z 1024 1024 assets/icon.png --out "${ICONSET_DIR}/icon_512x512@2x.png" >/dev/null
iconutil -c icns "${ICONSET_DIR}" -o "${RESOURCES_DIR}/icon.icns"

echo "==> Writing Info.plist"
cat > "${APP_DIR}/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>${APP_NAME}</string>
  <key>CFBundleDisplayName</key>
  <string>${APP_NAME}</string>
  <key>CFBundleIdentifier</key>
  <string>${BUNDLE_ID}</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleExecutable</key>
  <string>mogdops-voice-changer</string>
  <key>CFBundleIconFile</key>
  <string>icon</string>
  <key>LSMinimumSystemVersion</key>
  <string>12.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
</dict>
</plist>
EOF

echo "==> Ad-hoc signing ${BUNDLE_NAME}"
codesign --force --deep --sign - "${APP_DIR}"

echo "==> Creating DMG: ${OUTPUT_DIR}/${DMG_NAME}"
DMG_STAGE="${WORK_DIR}/dmg_stage"
mkdir -p "${DMG_STAGE}"
cp -R "${APP_DIR}" "${DMG_STAGE}/"
ln -s /Applications "${DMG_STAGE}/Applications"

STAGE_SIZE_MB="$(du -sm "${DMG_STAGE}" | awk '{print $1}')"
DMG_SIZE_MB="$((STAGE_SIZE_MB + 128))"
echo "==> Stage size: ${STAGE_SIZE_MB} MB, allocating DMG volume size: ${DMG_SIZE_MB} MB"

hdiutil create \
  -volname "${APP_NAME}" \
  -srcfolder "${DMG_STAGE}" \
  -fs HFS+ \
  -size "${DMG_SIZE_MB}m" \
  -ov \
  -format UDZO \
  "${OUTPUT_DIR}/${DMG_NAME}"

echo "==> Also packaging tar.gz: ${OUTPUT_DIR}/${TAR_NAME}"
TAR_STAGE="${WORK_DIR}/mogdops-voice-changer-macos-${ARCH}"
mkdir -p "${TAR_STAGE}"
cp "${BINARY_PATH}" "${TAR_STAGE}/"
cp "${MACOS_DIR}/ffmpeg" "${MACOS_DIR}/ffplay" "${TAR_STAGE}/"
cp assets/icon.png README.md LICENSE "${TAR_STAGE}/"
tar -C "${WORK_DIR}" -czf "${OUTPUT_DIR}/${TAR_NAME}" "mogdops-voice-changer-macos-${ARCH}"

ls -lh "${OUTPUT_DIR}/${DMG_NAME}" "${OUTPUT_DIR}/${TAR_NAME}"
