# Licencias de lo que usa Vela

El código, el icono y las imágenes de Vela son de SifG22 y se pueden usar con licencia MIT o Apache 2.0, a elegir.

| Qué | Autor | Licencia |
|---|---|---|
| [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono) (la letra, sin cambios) | © 2020 The JetBrains Mono Project Authors | SIL OFL 1.1 (`recursos/JetBrainsMono-OFL.txt`) |
| [winit](https://github.com/rust-windowing/winit) (la ventana) | Los autores de winit | Apache 2.0 |
| [softbuffer](https://github.com/rust-windowing/softbuffer) (llevar el dibujo a la pantalla) | Los autores de softbuffer | MIT o Apache 2.0 |
| [tiny-skia](https://github.com/linebender/tiny-skia) (las formas) | Yevhenii Reizner y otros | BSD de 3 cláusulas |
| [ttf-parser](https://github.com/harfbuzz/ttf-parser) (leer la letra) | Yevhenii Reizner y otros | MIT o Apache 2.0 |
| [sha2](https://github.com/RustCrypto/hashes) (comprobar las descargas) | RustCrypto | MIT o Apache 2.0 |
| [tray-icon](https://github.com/tauri-apps/tray-icon) y [global-hotkey](https://github.com/tauri-apps/global-hotkey) (el icono y el atajo) | Tauri Programme | MIT o Apache 2.0 |
| [ksni](https://github.com/iovxw/ksni) (el icono en Linux) | iovxw | Unlicense |
| [zbus](https://github.com/z-galaxy/zbus) (hablar con el escritorio en Linux) | Zeeshan Ali Khan y otros | MIT |
| [core-foundation](https://github.com/servo/core-foundation-rs) (hablar con macOS) | The Servo Project Developers | MIT o Apache 2.0 |
| [windows-sys](https://github.com/microsoft/windows-rs) (hablar con Windows) | Microsoft | MIT o Apache 2.0 |
| [Inno Setup](https://jrsoftware.org/isinfo.php) (solo el instalador de Windows) | Jordan Russell y Martijn Laan | Licencia de Inno Setup, de uso libre |

Estas bibliotecas traen otras más pequeñas, todas con licencias abiertas de uso libre. La lista completa y exacta sale con
`cargo tree -e normal --prefix none --format "{p} {l}"`.
