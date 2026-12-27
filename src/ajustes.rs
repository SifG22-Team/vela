//! Lo que se recuerda entre una vez y otra, en un archivo de texto `clave = valor`.

use crate::motor::{Ajustes, Modo};
use std::path::PathBuf;
use std::{env, fs, io};

#[derive(Clone, Debug)]
pub struct Guardado {
    pub ajustes: Ajustes,
    /// El último tiempo elegido, en segundos. `None`: sin límite.
    pub duracion: Option<u64>,
    /// Buscar versiones nuevas y ponerlas.
    pub actualizar: bool,
}

impl Default for Guardado {
    fn default() -> Self {
        Self { ajustes: Ajustes::default(), duracion: Some(2 * crate::tiempo::HORA), actualizar: true }
    }
}

pub fn carpeta() -> Option<PathBuf> {
    let de = |variable: &str| env::var_os(variable).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        de("APPDATA").map(|c| c.join(crate::NOMBRE))
    } else if cfg!(target_os = "macos") {
        de("HOME").map(|c| c.join("Library/Application Support").join(crate::NOMBRE))
    } else {
        de("XDG_CONFIG_HOME")
            .or_else(|| de("HOME").map(|c| c.join(".config")))
            .map(|c| c.join(crate::NOMBRE.to_lowercase()))
    }
}

pub fn leer() -> Guardado {
    carpeta()
        .and_then(|c| fs::read_to_string(c.join("ajustes.txt")).ok())
        .map_or_else(Guardado::default, |texto| de_texto(&texto))
}

pub fn guardar(guardado: &Guardado) -> io::Result<()> {
    let carpeta = carpeta().ok_or_else(|| io::Error::other("no encuentro la carpeta de ajustes"))?;
    fs::create_dir_all(&carpeta)?;
    // Primero aparte: si se corta a medias, el bueno sigue entero.
    let nuevo = carpeta.join("ajustes.nuevo");
    fs::write(&nuevo, a_texto(guardado))?;
    fs::rename(nuevo, carpeta.join("ajustes.txt"))
}

fn a_texto(g: &Guardado) -> String {
    format!(
        "modo = {}\nbateria = {}\nduracion = {}\nactualizar = {}\nprogramas = {}\n",
        match g.ajustes.modo {
            Modo::Pantalla => "pantalla",
            Modo::Oled => "oled",
        },
        g.ajustes.bateria_minima.unwrap_or(0),
        g.duracion.unwrap_or(0),
        if g.actualizar { "si" } else { "no" },
        g.ajustes.programas.join(", "),
    )
}

/// Lo que no se entiende se queda como viene de serie.
fn de_texto(texto: &str) -> Guardado {
    let mut g = Guardado::default();
    for linea in texto.lines() {
        let Some((clave, valor)) = linea.split_once('=') else { continue };
        let valor = valor.trim();
        match clave.trim() {
            "modo" if valor == "pantalla" => g.ajustes.modo = Modo::Pantalla,
            "modo" if valor == "oled" => g.ajustes.modo = Modo::Oled,
            "bateria" => {
                if let Some(minima) = valor.parse::<u8>().ok().filter(|m| *m <= 100) {
                    g.ajustes.bateria_minima = (minima > 0).then_some(minima);
                }
            }
            "duracion" => {
                if let Some(duracion) = valor.parse::<u64>().ok().filter(|d| *d <= crate::tiempo::DIA) {
                    g.duracion = (duracion > 0).then_some(duracion);
                }
            }
            "actualizar" if valor == "si" => g.actualizar = true,
            "actualizar" if valor == "no" => g.actualizar = false,
            "programas" => {
                g.ajustes.programas =
                    valor.split(',').map(|p| p.trim().to_lowercase()).filter(|p| !p.is_empty()).collect();
            }
            _ => {}
        }
    }
    g
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn va_y_vuelve() {
        let g = Guardado {
            ajustes: Ajustes { modo: Modo::Oled, programas: vec!["zoom".into(), "obs64".into()], bateria_minima: None },
            duracion: None,
            actualizar: false,
        };
        let otra = de_texto(&a_texto(&g));
        assert_eq!(a_texto(&otra), a_texto(&g));
        assert_eq!(otra.ajustes.programas, ["zoom", "obs64"]);
        assert_eq!((otra.ajustes.bateria_minima, otra.duracion, otra.actualizar), (None, None, false));
    }

    #[test]
    fn un_archivo_roto_no_molesta() {
        let g = de_texto("modo = cuadrado\nbateria = 900\nduracion = -3\nbasura\n=\nprogramas = ,, Zoom ,\n");
        assert_eq!(g.ajustes.modo, Modo::Pantalla);
        assert_eq!(g.ajustes.bateria_minima, Some(20));
        assert_eq!(g.duracion, Some(7200));
        assert_eq!(g.ajustes.programas, ["zoom"]);
    }
}
