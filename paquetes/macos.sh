#!/bin/sh
# Empaqueta lo ya compilado. Uso: paquetes/macos.sh carpeta-de-salida
set -e
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
d=$(mktemp -d)
app="$d/Pizarra.app/Contents"
mkdir -p "$app/MacOS" "$app/Resources" "$1"
cp target/release/pizarra "$app/MacOS/pizarra"
strip "$app/MacOS/pizarra"
cp paquetes/icono.icns "$app/Resources/icono.icns"
cat > "$app/Info.plist" <<FIN
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Pizarra</string>
<key>CFBundleDisplayName</key><string>Pizarra</string>
<key>CFBundleIdentifier</key><string>app.pizarra</string>
<key>CFBundleExecutable</key><string>pizarra</string>
<key>CFBundleIconFile</key><string>icono</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>CFBundleDevelopmentRegion</key><string>es</string>
<key>LSMinimumSystemVersion</key><string>${MACOSX_DEPLOYMENT_TARGET:-13.0}</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
FIN
plutil -lint "$app/Info.plist"
python3 paquetes/licencias.py "$app/Resources"
# Firma local: sin ella los Mac con Apple Silicon no abren nada. No es la de un
# desarrollador registrado, así que la primera vez hay que permitirla en Ajustes.
codesign --force --sign - "$d/Pizarra.app"
codesign --verify --strict "$d/Pizarra.app"
ln -s /Applications "$d/Applications"
hdiutil create -quiet -ov -fs HFS+ -format UDZO -volname Pizarra -srcfolder "$d" "$1/pizarra-$version-macos-$(uname -m).dmg"
rm -r "$d"
