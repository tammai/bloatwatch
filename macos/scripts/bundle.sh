#!/usr/bin/env bash
# Builds macos/build/Bloatwatch.app: the SwiftUI shell plus the release `bloatwatch` core as its helper.
# Ad-hoc signed, so notifications and launch at login work on this Mac; not notarized (packaging is out of scope).
set -euo pipefail

here="$(cd "$(dirname "$0")/.." && pwd)"
root="$(cd "$here/.." && pwd)"
app="$here/build/Bloatwatch.app"
version="$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)"

cargo build --release --manifest-path "$root/Cargo.toml" --bin bloatwatch
swift build -c release --package-path "$here"
bin="$(swift build -c release --package-path "$here" --show-bin-path)"

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$bin/Bloatwatch" "$app/Contents/MacOS/Bloatwatch"
cp "$root/target/release/bloatwatch" "$app/Contents/Resources/bloatwatch"
for lang in en vi; do
    cp -R "$here/Sources/Bloatwatch/Resources/$lang.lproj" "$app/Contents/Resources/"
done

cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key><string>io.github.bloatwatch</string>
    <key>CFBundleName</key><string>bloatwatch</string>
    <key>CFBundleDisplayName</key><string>bloatwatch</string>
    <key>CFBundleExecutable</key><string>Bloatwatch</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>${version:-0.0.0}</string>
    <key>CFBundleVersion</key><string>${version:-0.0.0}</string>
    <key>CFBundleDevelopmentRegion</key><string>en</string>
    <key>CFBundleLocalizations</key><array><string>en</string><string>vi</string></array>
    <key>LSMinimumSystemVersion</key><string>14.0</string>
    <key>LSUIElement</key><true/>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
EOF

codesign --force --sign - "$app/Contents/Resources/bloatwatch"
codesign --force --sign - "$app"
echo "$app"
