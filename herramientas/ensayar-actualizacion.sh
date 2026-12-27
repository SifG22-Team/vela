#!/bin/bash
# Una actualización de verdad, sin publicar nada: pone esta versión, le ofrece otra desde este mismo ordenador y
# comprueba que se cambia y vuelve a abrirse. Para GitHub Actions: instala y quita cosas del sistema.
set -euo pipefail
cd "$(dirname "$0")/.."
raiz=$(mktemp -d)
raiz=$(cd "$raiz" && pwd -P)
sistema=$(uname -s)
web=$raiz/web
mkdir -p "$raiz"/{vieja,nueva,app} "$web/latest/download" "$web/download/v99.0.0"
apaga() { pkill -f "$raiz/app" || true; sudo pkill -x vela || true; kill "$servidor" 2>/dev/null || true; }

# Sin optimizar y con los datos para depurar pasa del tope que Vela pone a las descargas.
aligera() { if [ "$sistema" = Linux ]; then strip "$1/vela" "$1/vela-cli"; fi; }

cargo build --locked
cp target/debug/vela target/debug/vela-cli "$raiz/vieja/"
aligera "$raiz/vieja"
[ "$sistema" = Darwin ] && sh herramientas/empaquetar-mac.sh "$raiz/vieja" "$raiz/app/Vela.app"
[ "$sistema" = Linux ] && sh herramientas/empaquetar-deb.sh "$raiz/vieja" "$raiz/vieja.deb"
cp Cargo.toml Cargo.lock "$raiz/"
perl -0pi -e 's/^version = "[^"]+"/version = "99.0.0"/m' Cargo.toml
cargo build
cp target/debug/vela target/debug/vela-cli "$raiz/nueva/"
aligera "$raiz/nueva"
if [ "$sistema" = Darwin ]; then
  sh herramientas/empaquetar-mac.sh "$raiz/nueva" "$raiz/nueva/Vela.app"
  ditto -ck --keepParent "$raiz/nueva/Vela.app" "$web/download/v99.0.0/vela-macos.zip"
else
  case $(uname -m) in x86_64) tipo=x64 ;; *) tipo=arm64 ;; esac
  cp "$raiz/nueva/vela" "$web/download/v99.0.0/vela-linux-$tipo"
  sh herramientas/empaquetar-deb.sh "$raiz/nueva" "$web/download/v99.0.0/vela-linux-$tipo.deb"
fi
cp "$raiz/Cargo.toml" "$raiz/Cargo.lock" .
(cd "$web/download/v99.0.0"; echo "version = 99.0.0"; shasum -a 256 * | sed 's/^\([0-9a-f]*\)  \(.*\)$/\2 = \1/') > "$web/latest/download/version.txt"
cat "$web/latest/download/version.txt"
python3 -m http.server 8765 --bind 127.0.0.1 --directory "$web" 2> "$raiz/pedidos" & servidor=$!
trap apaga EXIT
sleep 1
export VELA_ORIGEN=http://127.0.0.1:8765

# espera <programa>: hasta que diga que es la nueva y esté abierta otra vez.
espera() {
  for _ in $(seq 60); do
    if [ "$("$1" --version 2>/dev/null)" = "Vela 99.0.0" ] && pgrep -f "$1 --oculta" > /dev/null; then return; fi
    sleep 0.5
  done
  echo "No se ha actualizado: $("$1" --version)"; ps ax | grep -i vela || true; cat "$raiz/pedidos"; exit 1
}

echo "== La suelta se cambia sola"
if [ "$sistema" = Darwin ]; then
  programa=$raiz/app/Vela.app/Contents/MacOS/vela
else
  programa=$raiz/app/vela
  cp "$raiz/vieja/vela" "$programa"
fi
test "$("$programa" --version)" != "Vela 99.0.0"
"$programa" --oculta &
espera "$programa"
sleep 3
test "$(ls "$raiz/app" | wc -l)" -eq 1
if [ "$sistema" = Darwin ]; then codesign --verify --deep "$raiz/app/Vela.app"; fi
pkill -f "$programa"

[ "$sistema" = Linux ] || exit 0
echo "== La del paquete, al pulsar en el panel"
# Aquí no hay quien escriba la contraseña.
mkdir "$raiz/bin"
printf '#!/bin/sh\necho "$@" >> %s/permiso\nexec sudo "$@"\n' "$raiz" > "$raiz/bin/pkexec"
chmod +x "$raiz/bin/pkexec"
export PATH=$raiz/bin:$PATH
sudo dpkg -i "$raiz/vieja.deb"
test "$(/usr/bin/vela --version)" != "Vela 99.0.0"
/usr/bin/vela &
sleep 6
test ! -e "$raiz/permiso"
import -window root "${FOTO:-$raiz/foto.png}"
xdotool mousemove 980 496 click 1
espera /usr/bin/vela
cat "$raiz/permiso"
sudo dpkg -r sifg-vela
test ! -e /usr/bin/vela
