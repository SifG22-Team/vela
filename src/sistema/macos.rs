use crate::motor::{Energia, Modo};
use core_foundation::array::{CFArray, CFArrayRef};
use core_foundation::base::{CFType, CFTypeRef, TCFType};
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::number::CFNumber;
use core_foundation::string::{CFString, CFStringRef};
use std::io;

pub use super::unix::ahora_del_dia;

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOPMAssertionCreateWithName(tipo: CFStringRef, nivel: u32, nombre: CFStringRef, id: *mut u32) -> i32;
    fn IOPMAssertionRelease(id: u32) -> i32;
    fn IOPSCopyPowerSourcesInfo() -> CFTypeRef;
    fn IOPSCopyPowerSourcesList(datos: CFTypeRef) -> CFArrayRef;
    fn IOPSGetPowerSourceDescription(datos: CFTypeRef, fuente: CFTypeRef) -> CFDictionaryRef;
}

const ENCENDIDA: u32 = 255; // kIOPMAssertionLevelOn

/// Peticiones de energía. macOS las suelta solas si el programa se cierra o se cae.
pub struct Despertador {
    /// Es lo que se lee en `pmset -g assertions`.
    motivo: CFString,
    peticion: Option<u32>,
    puesto: Option<Modo>,
}

impl Despertador {
    pub fn nuevo(motivo: &str) -> io::Result<Self> {
        Ok(Self { motivo: CFString::new(motivo), peticion: None, puesto: None })
    }

    fn soltar(&mut self) {
        if let Some(id) = self.peticion.take() {
            unsafe { IOPMAssertionRelease(id) };
        }
    }

    /// Deja pedido justo esto. Repetirlo no hace nada.
    pub fn poner(&mut self, modo: Option<Modo>) -> io::Result<()> {
        if self.puesto == modo {
            return Ok(());
        }
        self.soltar();
        self.puesto = None;
        if let Some(modo) = modo {
            // Tener la pantalla encendida ya impide que el Mac se duerma solo.
            let tipo = CFString::from_static_string(match modo {
                Modo::Pantalla => "PreventUserIdleDisplaySleep",
                Modo::Oled => "PreventUserIdleSystemSleep",
            });
            let mut id = 0;
            let codigo = unsafe {
                IOPMAssertionCreateWithName(
                    tipo.as_concrete_TypeRef(),
                    ENCENDIDA,
                    self.motivo.as_concrete_TypeRef(),
                    &mut id,
                )
            };
            if codigo != 0 {
                return Err(io::Error::other(format!("IOKit ha contestado {codigo:#x}")));
            }
            self.peticion = Some(id);
        }
        self.puesto = modo;
        Ok(())
    }
}

impl Drop for Despertador {
    fn drop(&mut self) {
        self.soltar();
    }
}

pub fn energia() -> Energia {
    // Un Mac de sobremesa no tiene fuentes en la lista.
    let mut energia = Energia { bateria: None, enchufado: true };
    unsafe {
        let datos = IOPSCopyPowerSourcesInfo();
        if datos.is_null() {
            return energia;
        }
        let datos = CFType::wrap_under_create_rule(datos);
        let fuentes = IOPSCopyPowerSourcesList(datos.as_CFTypeRef());
        if fuentes.is_null() {
            return energia;
        }
        let fuentes = CFArray::<CFType>::wrap_under_create_rule(fuentes);
        for fuente in fuentes.iter() {
            let ficha = IOPSGetPowerSourceDescription(datos.as_CFTypeRef(), fuente.as_CFTypeRef());
            if ficha.is_null() {
                continue;
            }
            let ficha = CFDictionary::<CFString, CFType>::wrap_under_get_rule(ficha);
            let texto = |clave: &'static str| {
                ficha
                    .find(CFString::from_static_string(clave))
                    .and_then(|v| v.downcast::<CFString>())
                    .map(|t| t.to_string())
                    .unwrap_or_default()
            };
            let numero = |clave: &'static str| {
                ficha
                    .find(CFString::from_static_string(clave))
                    .and_then(|v| v.downcast::<CFNumber>())
                    .and_then(|n| n.to_i64())
            };
            if texto("Type") != "InternalBattery" {
                continue;
            }
            if let (Some(carga), Some(tope @ 1..)) = (numero("Current Capacity"), numero("Max Capacity")) {
                energia.bateria = Some((carga * 100 / tope).clamp(0, 100) as u8);
            }
            energia.enchufado = texto("Power Source State") == "AC Power";
        }
    }
    energia
}

pub fn corta_con_bateria() -> bool {
    false
}

pub fn programas() -> Vec<String> {
    let mut nombres: Vec<String> = rutas().iter().flat_map(|ruta| nombres_de(ruta)).collect();
    nombres.sort();
    nombres.dedup();
    nombres
}

/// Las apps abiertas, sin las piezas internas del sistema.
pub fn programas_a_la_vista() -> Vec<String> {
    rutas()
        .iter()
        .filter(|ruta| !ruta.starts_with("/System/Library/") && !ruta.starts_with("/usr/"))
        .filter_map(|ruta| nombre_de_app(ruta))
        .collect()
}

fn rutas() -> Vec<String> {
    let mut rutas = Vec::new();
    unsafe {
        let cuantos = libc::proc_listallpids(std::ptr::null_mut(), 0).max(0) as usize;
        // Con hueco de sobra, por si se abre algo entre las dos llamadas.
        let mut procesos = vec![0 as libc::pid_t; cuantos + 64];
        let bytes = std::mem::size_of_val(procesos.as_slice()) as libc::c_int;
        let leidos = libc::proc_listallpids(procesos.as_mut_ptr().cast(), bytes).max(0) as usize;
        let mut ruta = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        for &proceso in procesos.iter().take(leidos) {
            let largo = libc::proc_pidpath(proceso, ruta.as_mut_ptr().cast(), ruta.len() as u32);
            if largo > 0 {
                rutas.push(String::from_utf8_lossy(&ruta[..largo as usize]).into_owned());
            }
        }
    }
    rutas
}

fn nombre_de_app(ruta: &str) -> Option<String> {
    ruta.split('/').find_map(|parte| parte.strip_suffix(".app")).map(str::to_lowercase)
}

/// El nombre del ejecutable y, si va dentro de una app, el de la app.
fn nombres_de(ruta: &str) -> Vec<String> {
    let ejecutable = ruta.rsplit('/').next().map(str::to_lowercase);
    ejecutable.into_iter().chain(nombre_de_app(ruta)).filter(|n| !n.is_empty()).collect()
}

pub fn diagnostico() -> Vec<(&'static str, String)> {
    Vec::new()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn saca_el_nombre_de_la_app() {
        assert_eq!(nombres_de("/Applications/OBS.app/Contents/MacOS/obs-bin"), ["obs-bin", "obs"]);
        assert_eq!(nombres_de("/usr/sbin/cupsd"), ["cupsd"]);
    }
}
