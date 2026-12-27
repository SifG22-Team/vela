#!/bin/sh
# Instala lo compilado con «cargo build --release» en ~/.local, sin permisos de administrador.
set -eu
cd "$(dirname "$0")/.."
datos="${XDG_DATA_HOME:-$HOME/.local/share}"
install -Dm755 target/release/vela "$HOME/.local/bin/vela"
install -Dm755 target/release/vela-cli "$HOME/.local/bin/vela-cli"
install -Dm644 recursos/marca/vela.png "$datos/icons/hicolor/512x512/apps/vela.png"
mkdir -p "$datos/applications"
cat > "$datos/applications/vela.desktop" <<FIN
[Desktop Entry]
Type=Application
Name=Vela
Comment=Mantiene el ordenador despierto
Exec="$HOME/.local/bin/vela"
Icon=vela
Categories=Utility;
StartupWMClass=vela
FIN
echo "Lista. Está en el menú de aplicaciones."
