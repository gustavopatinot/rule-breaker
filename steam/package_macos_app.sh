#!/usr/bin/env bash
set -euo pipefail

APP_DIR="dist/macos/RuleBreaker.app"
mkdir -p "${APP_DIR}/Contents/MacOS"
mkdir -p "${APP_DIR}/Contents/Resources"

INTEL_BIN="target/x86_64-apple-darwin/release/rule-breaker"
ARM_BIN="target/aarch64-apple-darwin/release/rule-breaker"
OUT_BIN="${APP_DIR}/Contents/MacOS/rule-breaker"

if [[ -f "${INTEL_BIN}" && -f "${ARM_BIN}" ]]; then
    echo "Creating Universal macOS binary (Intel x86_64 + Apple Silicon arm64)..."
    lipo -create -output "${OUT_BIN}" "${INTEL_BIN}" "${ARM_BIN}"
elif [[ -f "${ARM_BIN}" ]]; then
    cp "${ARM_BIN}" "${OUT_BIN}"
elif [[ -f "${INTEL_BIN}" ]]; then
    cp "${INTEL_BIN}" "${OUT_BIN}"
else
    cp "target/release/rule-breaker" "${OUT_BIN}"
fi

chmod +x "${OUT_BIN}"
cp steam/steam_appid.txt "${APP_DIR}/Contents/MacOS/steam_appid.txt"

cat > "${APP_DIR}/Contents/Info.plist" << 'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDisplayName</key>
    <string>RULE//BREAKER</string>
    <key>CFBundleExecutable</key>
    <string>rule-breaker</string>
    <key>CFBundleIdentifier</key>
    <string>com.gustavopatinot.rulebreaker</string>
    <key>CFBundleName</key>
    <string>RULE//BREAKER</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>0.1.0</string>
    <key>CFBundleVersion</key>
    <string>1</string>
    <key>LSMinimumSystemVersion</key>
    <string>10.13</string>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
EOF

echo "Packaged ${APP_DIR} successfully."
