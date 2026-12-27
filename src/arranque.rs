//! Abrirse al iniciar el ordenador. Solo para la persona que lo pide, sin permisos de administrador.

use std::io;

/// Con esto se abre sin enseñar el panel.
pub const OCULTA: &str = "--oculta";

fn orden() -> io::Result<String> {
    let programa = std::env::current_exe()?;
    Ok(programa.to_string_lossy().into_owned())
}

#[cfg(windows)]
mod propio {
    use super::*;
    use std::ptr;
    use windows_sys::Win32::System::Registry::{
        RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
    };

    const RUTA: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    fn ancho(texto: &str) -> Vec<u16> {
        texto.encode_utf16().chain([0]).collect()
    }

    pub fn puesto() -> bool {
        let (ruta, nombre) = (ancho(RUTA), ancho(crate::NOMBRE));
        unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                ruta.as_ptr(),
                nombre.as_ptr(),
                RRF_RT_REG_SZ,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            ) == 0
        }
    }

    pub fn poner(si: bool) -> io::Result<()> {
        let (ruta, nombre) = (ancho(RUTA), ancho(crate::NOMBRE));
        let codigo = if si {
            let valor = ancho(&format!("\"{}\" {OCULTA}", orden()?));
            unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    ruta.as_ptr(),
                    nombre.as_ptr(),
                    REG_SZ,
                    valor.as_ptr().cast(),
                    (valor.len() * 2) as u32,
                )
            }
        } else {
            unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, ruta.as_ptr(), nombre.as_ptr()) }
        };
        if codigo == 0 {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(codigo as i32))
        }
    }
}

#[cfg(unix)]
mod propio {
    use super::*;
    use std::path::PathBuf;
    use std::{env, fs};

    fn archivo() -> Option<PathBuf> {
        let casa = env::var_os("HOME").map(PathBuf::from)?;
        Some(if cfg!(target_os = "macos") {
            casa.join("Library/LaunchAgents/net.sifg.vela.plist")
        } else {
            env::var_os("XDG_CONFIG_HOME")
                .filter(|v| !v.is_empty())
                .map_or(casa.join(".config"), PathBuf::from)
                .join("autostart/vela.desktop")
        })
    }

    pub fn puesto() -> bool {
        archivo().is_some_and(|a| a.exists())
    }

    pub fn poner(si: bool) -> io::Result<()> {
        let archivo = archivo().ok_or_else(|| io::Error::other("no encuentro la carpeta personal"))?;
        if !si {
            return fs::remove_file(archivo);
        }
        if let Some(carpeta) = archivo.parent() {
            fs::create_dir_all(carpeta)?;
        }
        let programa = orden()?;
        fs::write(archivo, if cfg!(target_os = "macos") { plist(&programa) } else { desktop(&programa) })
    }

    fn plist(programa: &str) -> String {
        let programa = programa.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>net.sifg.vela</string>
  <key>ProgramArguments</key><array><string>{programa}</string><string>{OCULTA}</string></array>
  <key>RunAtLoad</key><true/>
</dict>
</plist>
"#
        )
    }

    fn desktop(programa: &str) -> String {
        // Las comillas y la barra se escapan dos veces: por el archivo y por la orden.
        let programa = programa.replace('\\', r"\\\\").replace('"', r#"\\""#).replace('%', "%%");
        format!(
            "[Desktop Entry]\nType=Application\nName={}\nExec=\"{programa}\" {OCULTA}\nTerminal=false\n",
            crate::NOMBRE
        )
    }

    #[cfg(test)]
    mod pruebas {
        use super::*;

        #[test]
        fn rutas_raras() {
            assert!(plist("/a&b/vela").contains("<string>/a&amp;b/vela</string>"));
            assert!(desktop("/mis cosas/100%/vela").contains("Exec=\"/mis cosas/100%%/vela\" --oculta"));
        }
    }
}

pub use propio::{poner, puesto};
