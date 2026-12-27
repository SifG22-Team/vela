#!/bin/sh
# Crea el paquete para Debian, Ubuntu y parecidos: empaquetar-deb.sh <carpeta de los programas> <salida.deb>
set -eu
cd "$(dirname "$0")/.."
programas=$1
salida=$2
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
raiz=$(mktemp -d)
trap 'rm -rf "$raiz"' EXIT
chmod 755 "$raiz"
install -Dm755 "$programas/vela" "$raiz/usr/bin/vela"
install -Dm755 "$programas/vela-cli" "$raiz/usr/bin/vela-cli"
install -Dm644 recursos/marca/vela.png "$raiz/usr/share/icons/hicolor/512x512/apps/vela.png"
for archivo in LICENSE-MIT LICENSE-APACHE LICENCIAS.md; do
  install -Dm644 "$archivo" "$raiz/usr/share/doc/sifg-vela/$archivo"
done
mkdir -p "$raiz/usr/share/applications" "$raiz/DEBIAN"
cat > "$raiz/usr/share/applications/vela.desktop" <<FIN
[Desktop Entry]
Type=Application
Name=Vela
Comment=Mantiene el ordenador despierto
Comment[en]=Keeps your computer awake
Exec=/usr/bin/vela
Icon=vela
Categories=Utility;
StartupWMClass=vela
FIN
cat > "$raiz/DEBIAN/control" <<FIN
Package: sifg-vela
Version: $version
Architecture: $(dpkg --print-architecture)
Maintainer: SifG22 <support@sifg.net>
Installed-Size: $(du -sk "$raiz/usr" | cut -f1)
Depends: libc6 (>= 2.34), libgcc-s1, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0
Recommends: curl, pkexec | policykit-1
Section: utils
Priority: optional
Homepage: https://github.com/SifG22-Team/vela
Description: Mantiene el ordenador despierto
 Vela evita que el ordenador se duerma el tiempo que tú digas, con la
 pantalla encendida o dejándola descansar.
FIN
dpkg-deb --root-owner-group --build "$raiz" "$salida"
