#!/bin/sh
# Crea la app a partir de lo compilado con «cargo build --release». Se puede decir de dónde y a dónde.
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
programas=${1:-target/release}
app=${2:-target/Vela.app}
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$programas/vela" "$programas/vela-cli" "$app/Contents/MacOS/"
cp recursos/marca/vela.icns "$app/Contents/Resources/"
cat > "$app/Contents/Info.plist" <<FIN
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Vela</string>
  <key>CFBundleIdentifier</key><string>net.sifg.vela</string>
  <key>CFBundleExecutable</key><string>vela</string>
  <key>CFBundleIconFile</key><string>vela</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleDevelopmentRegion</key><string>es</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSUIElement</key><true/>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
FIN
# Firma local, sin cuenta de Apple: en Apple silicon hace falta para que se abra.
codesign --force --deep --sign - "$app"
echo "Lista en $app"
