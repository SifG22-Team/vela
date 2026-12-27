<div align="center">

<img src="docs/img/vela.png" width="120" alt="Icono de Vela: un interruptor azul encendido">

# Vela

**Tu ordenador se queda despierto el tiempo que tú digas.<br>Windows, macOS y Linux.**

[Instalar](#instalar) &nbsp;·&nbsp; [Usar](#usar) &nbsp;·&nbsp; [Lo que conviene saber](#lo-que-conviene-saber) &nbsp;·&nbsp; [English](README.en.md)

<br>

<img src="docs/img/portada.png" alt="Vela con dos horas por delante en modo OLED y, al lado, sus ajustes">

</div>

Una descarga larga, una compilación, una presentación, música puesta. Pulsas el icono que hay junto al reloj, eliges cuánto tiempo y
el ordenador no se duerme. Cuando se acaba, todo vuelve a ser como antes.

## Dos formas de estar despierto

| | El ordenador | La pantalla | Para |
|---|---|---|---|
| **Pantalla** | no se duerme | siempre encendida | presentaciones, leer, vigilar algo |
| **OLED** | no se duerme | se apaga cuando le toque | descargas, compilaciones, música |

El modo OLED deja descansar la pantalla mientras el ordenador sigue trabajando, y así no se marca el panel.

## Qué más hace

- **El tiempo que quieras.** De 15 minutos a 8 horas, hasta una hora concreta o sin límite. También arrastrando por las rayas: cada una
  es un cuarto de hora.
- **Se enciende solo** mientras esté abierto un programa que elijas, como Zoom u OBS, y se apaga al cerrarlo.
- **Cuida la batería.** Con un 20 % o menos se pone en pausa, y sigue al enchufar. El límite lo pones tú.
- **Un atajo desde cualquier sitio** para encender y apagar.
- **También en la terminal**, con `vela-cli 2h`.
- **Ligera.** Un solo archivo de poco más de 1 MB en Windows. Con el panel cerrado no gasta procesador.
- **Se actualiza sola.** Baja la versión nueva, comprueba que está bien y se cambia cuando no la estás usando. Se puede quitar.
- **Tuya.** Sin cuenta y sin telemetría. Lo único que hace en internet es mirar en GitHub si hay una versión nueva.

<div align="center">
<img src="docs/img/pantallas.png" width="820" alt="Las tres pantallas de Vela: inicio, elegir una hora y ajustes">
</div>

## Usar

Pulsa el icono para abrir el panel. Con el botón derecho sale un menú corto.

| El icono | Quiere decir |
|---|---|
| azul, a la derecha | despierto |
| solo el contorno, a la izquierda | apagado: el ordenador se dormirá cuando le toque |
| con dos barras | en pausa por la batería |

| | Windows y Linux | Mac |
|---|---|---|
| Encender y apagar, desde cualquier programa | `Ctrl` `Alt` `Z` | `⌥` `⌘` `Z` |
| Ajustes | `Ctrl` `,` | `⌘` `,` |
| Cerrar el panel | `Esc` o `Ctrl` `W` | `Esc` o `⌘` `W` |
| Cerrar la app, con el panel abierto | `Ctrl` `Q` | `⌘` `Q` |

`Tab` recorre los botones y `Intro` los pulsa.

### En la terminal

```console
$ vela-cli 1h30
Despierto hasta las 21:26. Quedan 1:30.

$ vela-cli --oled --hasta 23:00      # la pantalla puede apagarse
$ vela-cli --con zoom,obs64          # solo mientras esté abierto alguno
$ vela-cli estado                    # qué ve en este ordenador
```

Se para con `Ctrl` `C`, también en el Mac.

## Instalar

| | Descarga |
|---|---|
| **Windows** | [Instalador](https://github.com/SifG22-Team/vela/releases/latest/download/Vela-Setup.exe) · sin instalar: [Intel o AMD](https://github.com/SifG22-Team/vela/releases/latest/download/vela-windows-x64.exe), [ARM](https://github.com/SifG22-Team/vela/releases/latest/download/vela-windows-arm64.exe) |
| **Mac** | [Vela.dmg](https://github.com/SifG22-Team/vela/releases/latest/download/Vela.dmg), para Apple silicon e Intel |
| **Linux** | Ubuntu, Mint y Debian: [Intel o AMD](https://github.com/SifG22-Team/vela/releases/latest/download/vela-linux-x64.deb), [ARM](https://github.com/SifG22-Team/vela/releases/latest/download/vela-linux-arm64.deb) · los demás, sin instalar: [Intel o AMD](https://github.com/SifG22-Team/vela/releases/latest/download/vela-linux-x64), [ARM](https://github.com/SifG22-Team/vela/releases/latest/download/vela-linux-arm64) |

- **Windows:** el instalador vale para todos y no pide administrador. La primera vez Windows avisa de que no conoce al autor, porque no
  está firmado: pulsa «Más información» y «Ejecutar de todas formas».
- **Mac:** abre el disco, arrastra Vela a Aplicaciones y ábrela desde allí. No está firmada con una cuenta de Apple, así que la primera vez hay que
  permitirla en Ajustes del Sistema → Privacidad y seguridad → «Abrir igualmente».
- **Linux:** abre el `.deb` con doble clic o instálalo con `sudo apt install ./vela-linux-x64.deb`. Vale para Ubuntu 22.04, Debian 12 o
  más nuevos. En los demás, dale permiso al archivo suelto con `chmod +x vela-linux-x64` y ábrelo.

A partir de ahí se actualiza sola. Con el `.deb` te avisa en el panel, porque el sistema tiene que pedirte la contraseña.

La versión para la terminal, `vela-cli`, viene con el `.deb` y dentro de la app del Mac. Para lo demás está en
[la página de descargas](../../releases/latest).

Para que arranque con el ordenador, actívalo en los ajustes de la propia app.

### Compilarla

Tarda un par de minutos y solo pide [Rust](https://rustup.rs) 1.92 o posterior:

```console
$ git clone https://github.com/SifG22-Team/vela
$ cd vela
$ cargo build --release
```

- **Windows:** abre `target\release\vela.exe`. Puedes guardarla donde quieras.
- **macOS:** `sh herramientas/empaquetar-mac.sh` crea `target/Vela.app`; llévala a Aplicaciones.
- **Linux:** `sh herramientas/instalar-linux.sh` la instala en `~/.local` y la añade al menú.

## Lo que conviene saber

- **Windows con batería.** En los portátiles con suspensión moderna (casi todos los recientes), Windows
  [corta el modo OLED](https://learn.microsoft.com/windows/win32/api/winbase/nf-winbase-powersetrequest) unos cinco minutos después de
  cuando tocaría dormirse. Enchufado no pasa. Vela te avisa.
- **Cerrar la tapa** duerme el portátil igualmente. Vela evita que se duerma solo, no que lo duermas tú.
- **GNOME** no enseña iconos junto al reloj sin la extensión
  [AppIndicator](https://extensions.gnome.org/extension/615/appindicator-support/). Ubuntu ya la trae.
- **Wayland** no deja a los programas elegir dónde sale su ventana ni poner atajos para todo el sistema. El resto funciona igual.
- **Está en español.** Otros idiomas, más adelante.

> **Versión 0.1.** Está probada a mano en Windows 11 ARM64. En macOS y Linux pasa las pruebas automáticas, que la abren de verdad, pero
> aún no la hemos usado a diario. Si algo falla, [cuéntanoslo](../../issues).

## Cómo funciona

Vela no mueve el ratón ni simula teclas. Le pide al sistema que no se duerma, con las funciones que cada uno tiene para eso:

| | Qué usa | Cómo comprobarlo |
|---|---|---|
| Windows | `PowerSetRequest` | `powercfg /requests` (como administrador) |
| macOS | `IOPMAssertionCreateWithName` | `pmset -g assertions` |
| Linux | el servicio del escritorio (GNOME, KDE, Xfce) o, si no hay, `systemd-logind` | `systemd-inhibit --list` |

Si Vela se cierra de golpe, el sistema retira la petición solo: nunca se queda despierto por error.

El panel se dibuja con código propio, sin navegador dentro y sin tarjeta gráfica. Por eso es igual en los tres sistemas y gasta tan
poco: medido en Windows, unos 20 MB de memoria, de los que entre 3 y 6 son suyos y el resto, bibliotecas del sistema.

| Archivo | Qué hay |
|---|---|
| `src/motor.rs` | la lógica: tiempos, programas y batería, sin tocar el sistema |
| `src/sistema/` | lo propio de Windows, macOS y Linux |
| `src/panel/` | el panel: qué se ve y qué pasa al pulsar |
| `src/nueva.rs` | las actualizaciones |
| `src/main.rs` | la ventana, el icono y el atajo |

```console
$ cargo test                                 # las pruebas
$ cargo run --example captura -- carpeta     # fotos del panel sin abrir ventanas
```

Una de las pruebas dibuja todas las pantallas y falla si un texto se sale, se pisa con otro o le falta una letra.

## Licencia

[MIT](LICENSE-MIT) o [Apache 2.0](LICENSE-APACHE), la que prefieras. Lo que usa de otros está en [LICENCIAS.md](LICENCIAS.md).

<div align="center"><br>Un programa de <a href="https://github.com/SifG22-Team">SifG22</a> · support@sifg.net</div>
