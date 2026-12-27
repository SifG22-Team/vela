//! Lo que cambia entre Windows, macOS y Linux.

use crate::motor::{Energia, Entorno};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
use linux as propio;
#[cfg(target_os = "macos")]
use macos as propio;
#[cfg(windows)]
use windows as propio;

pub use propio::{diagnostico, Despertador};

/// Segundos desde 1970.
pub fn ahora() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Segundos desde la medianoche, en la hora del ordenador.
pub fn ahora_del_dia() -> u64 {
    propio::ahora_del_dia()
}

pub fn energia() -> Energia {
    propio::energia()
}

/// Con batería, este ordenador corta por su cuenta el modo OLED al cabo de un rato.
pub fn corta_con_bateria() -> bool {
    propio::corta_con_bateria()
}

/// Los programas que la persona reconocería, para ofrecérselos en una lista.
pub fn programas_a_la_vista() -> Vec<String> {
    let mut nombres = propio::programas_a_la_vista();
    nombres.sort();
    nombres.dedup();
    nombres
}

/// `mirar_programas` evita repasar los procesos cuando no hay ninguno que vigilar.
pub fn entorno(mirar_programas: bool) -> Entorno {
    let programas = if mirar_programas { propio::programas() } else { Vec::new() };
    Entorno { ahora: ahora(), energia: energia(), programas }
}
