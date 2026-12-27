use crate::motor::{Energia, Modo};
use std::{fs, io, path::Path};
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::OwnedFd;

pub use super::unix::ahora_del_dia;

/// Una petición en marcha y cómo soltarla.
enum Freno {
    /// `servicio`, `ruta`, `interfaz`, función que suelta y su recibo.
    Escritorio(&'static str, &'static str, &'static str, &'static str, u32),
    /// Se suelta al cerrar el descriptor.
    Systemd(#[allow(dead_code)] OwnedFd),
}

/// Peticiones de energía por D-Bus. El sistema las suelta si se corta la conexión.
pub struct Despertador {
    motivo: String,
    sesion: Option<Connection>,
    frenos: Vec<Freno>,
    puesto: Option<Modo>,
}

const GNOME: (&str, &str, &str) = ("org.gnome.SessionManager", "/org/gnome/SessionManager", "org.gnome.SessionManager");
const ENERGIA: (&str, &str, &str) = (
    "org.freedesktop.PowerManagement",
    "/org/freedesktop/PowerManagement/Inhibit",
    "org.freedesktop.PowerManagement.Inhibit",
);
const PANTALLA: (&str, &str, &str) =
    ("org.freedesktop.ScreenSaver", "/org/freedesktop/ScreenSaver", "org.freedesktop.ScreenSaver");

const GNOME_SUSPENDER: u32 = 4;
const GNOME_INACTIVIDAD: u32 = 8;

fn otro(error: impl std::fmt::Display) -> io::Error {
    io::Error::other(error.to_string())
}

impl Despertador {
    pub fn nuevo(motivo: &str) -> io::Result<Self> {
        Ok(Self { motivo: motivo.into(), sesion: Connection::session().ok(), frenos: vec![], puesto: None })
    }

    fn gnome(&self, sesion: &Connection, modo: Modo) -> zbus::Result<Freno> {
        let que = match modo {
            Modo::Pantalla => GNOME_SUSPENDER | GNOME_INACTIVIDAD,
            Modo::Oled => GNOME_SUSPENDER,
        };
        let (servicio, ruta, interfaz) = GNOME;
        let recibo = Proxy::new(sesion, servicio, ruta, interfaz)?
            .call("Inhibit", &(crate::NOMBRE, 0u32, self.motivo.as_str(), que))?;
        Ok(Freno::Escritorio(servicio, ruta, interfaz, "Uninhibit", recibo))
    }

    /// La forma común de KDE, XFCE y otros: nombre y motivo, y devuelven un recibo.
    fn comun(
        &self,
        sesion: &Connection,
        (servicio, ruta, interfaz): (&'static str, &'static str, &'static str),
    ) -> zbus::Result<Freno> {
        let recibo =
            Proxy::new(sesion, servicio, ruta, interfaz)?.call("Inhibit", &(crate::NOMBRE, self.motivo.as_str()))?;
        Ok(Freno::Escritorio(servicio, ruta, interfaz, "UnInhibit", recibo))
    }

    /// Último recurso, para escritorios sin servicio propio. También impide suspender a mano.
    fn systemd(&self, modo: Modo) -> zbus::Result<Freno> {
        let que = match modo {
            Modo::Pantalla => "sleep:idle",
            Modo::Oled => "sleep",
        };
        let sistema = Connection::system()?;
        let descriptor: OwnedFd = Proxy::new(
            &sistema,
            "org.freedesktop.login1",
            "/org/freedesktop/login1",
            "org.freedesktop.login1.Manager",
        )?
        .call("Inhibit", &(que, crate::NOMBRE, self.motivo.as_str(), "block"))?;
        Ok(Freno::Systemd(descriptor))
    }

    fn pedir(&self, modo: Modo) -> io::Result<Vec<Freno>> {
        if let Some(sesion) = &self.sesion {
            if let Ok(freno) = self.gnome(sesion, modo) {
                return Ok(vec![freno]);
            }
            let energia = self.comun(sesion, ENERGIA);
            let pantalla = match modo {
                Modo::Pantalla => Some(self.comun(sesion, PANTALLA)),
                Modo::Oled => None,
            };
            match (energia, pantalla) {
                (Ok(energia), None) => return Ok(vec![energia]),
                (Ok(energia), Some(Ok(pantalla))) => return Ok(vec![energia, pantalla]),
                // Lo que falte lo cubre systemd, sin soltar lo que sí ha funcionado.
                (energia, pantalla) => {
                    let mut frenos = vec![self.systemd(modo).map_err(otro)?];
                    frenos.extend(energia.ok());
                    frenos.extend(pantalla.and_then(Result::ok));
                    return Ok(frenos);
                }
            }
        }
        Ok(vec![self.systemd(modo).map_err(otro)?])
    }

    fn soltar(&mut self) {
        for freno in self.frenos.drain(..) {
            if let (Freno::Escritorio(servicio, ruta, interfaz, funcion, recibo), Some(sesion)) = (freno, &self.sesion)
            {
                let _ =
                    Proxy::new(sesion, servicio, ruta, interfaz).and_then(|p| p.call::<_, _, ()>(funcion, &(recibo,)));
            }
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
            self.frenos = self.pedir(modo)?;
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
    energia_en(Path::new("/sys/class/power_supply"))
}

fn energia_en(raiz: &Path) -> Energia {
    let mut energia = Energia::default();
    let mut descargando = false;
    let mut hay_corriente = false;
    for aparato in fs::read_dir(raiz).into_iter().flatten().flatten() {
        let leer = |nombre: &str| {
            fs::read_to_string(aparato.path().join(nombre)).map(|t| t.trim().to_string()).unwrap_or_default()
        };
        // Los ratones y mandos también salen aquí, con «Device».
        if leer("scope") == "Device" {
            continue;
        }
        match leer("type").as_str() {
            "Battery" => {
                if let Ok(carga) = leer("capacity").parse::<u8>() {
                    // Con dos baterías manda la más llena.
                    energia.bateria = energia.bateria.max(Some(carga.min(100)));
                }
                descargando |= leer("status") == "Discharging";
            }
            "Mains" | "USB" => hay_corriente |= leer("online") == "1",
            _ => {}
        }
    }
    energia.enchufado = hay_corriente || (energia.bateria.is_some() && !descargando);
    energia
}

pub fn corta_con_bateria() -> bool {
    false
}

pub fn programas() -> Vec<String> {
    let mut nombres = Vec::new();
    for proceso in fs::read_dir("/proc").into_iter().flatten().flatten() {
        if !proceso.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        // El enlace da el nombre entero; `comm` lo corta a quince letras.
        let entero = fs::read_link(proceso.path().join("exe"))
            .ok()
            .and_then(|r| r.file_name().map(|n| n.to_string_lossy().trim_end_matches(" (deleted)").to_string()));
        let corto = fs::read_to_string(proceso.path().join("comm")).ok().map(|n| n.trim().to_string());
        nombres.extend(entero.into_iter().chain(corto).map(|n| n.to_lowercase()));
    }
    nombres.sort();
    nombres.dedup();
    nombres
}

/// Los abiertos que tienen entrada en el menú de aplicaciones.
pub fn programas_a_la_vista() -> Vec<String> {
    let mut carpetas: Vec<_> = ["/usr/share/applications", "/usr/local/share/applications"].map(Into::into).into();
    if let Some(casa) = std::env::var_os("HOME") {
        carpetas.push(Path::new(&casa).join(".local/share/applications"));
    }
    let del_menu: Vec<String> = carpetas
        .iter()
        .filter_map(|c| fs::read_dir(c).ok())
        .flatten()
        .flatten()
        .filter_map(|entrada| fs::read_to_string(entrada.path()).ok())
        .filter_map(|ficha| ejecutable_de(&ficha))
        .collect();
    programas().into_iter().filter(|p| del_menu.contains(p)).collect()
}

/// El ejecutable de un `.desktop`, sin ruta ni argumentos.
fn ejecutable_de(ficha: &str) -> Option<String> {
    let orden = ficha.lines().find_map(|linea| linea.strip_prefix("Exec="))?;
    let programa = orden.split_whitespace().next()?.trim_matches('"');
    programa.rsplit('/').next().filter(|n| !n.is_empty()).map(str::to_lowercase)
}

pub fn diagnostico() -> Vec<(&'static str, String)> {
    let escritorio = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "sin identificar".into());
    vec![("Escritorio", escritorio)]
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn aparato(raiz: &Path, nombre: &str, datos: &[(&str, &str)]) {
        let carpeta = raiz.join(nombre);
        fs::create_dir_all(&carpeta).unwrap();
        for (archivo, valor) in datos {
            fs::write(carpeta.join(archivo), format!("{valor}\n")).unwrap();
        }
    }

    #[test]
    fn saca_el_ejecutable_del_menu() {
        assert_eq!(ejecutable_de("[Desktop Entry]\nExec=/usr/bin/Firefox %u\n").as_deref(), Some("firefox"));
        assert_eq!(ejecutable_de("Exec=\"/opt/x/obs\" --a").as_deref(), Some("obs"));
        assert_eq!(ejecutable_de("Name=Nada"), None);
    }

    #[test]
    fn lee_la_bateria_y_no_la_del_raton() {
        let raiz = std::env::temp_dir().join(format!("vela-energia-{}", std::process::id()));
        aparato(&raiz, "AC", &[("type", "Mains"), ("online", "0")]);
        aparato(&raiz, "BAT0", &[("type", "Battery"), ("capacity", "37"), ("status", "Discharging")]);
        aparato(&raiz, "raton", &[("type", "Battery"), ("capacity", "99"), ("scope", "Device")]);
        assert_eq!(energia_en(&raiz), Energia { bateria: Some(37), enchufado: false });
        aparato(&raiz, "AC", &[("online", "1")]);
        assert_eq!(energia_en(&raiz), Energia { bateria: Some(37), enchufado: true });
        fs::remove_dir_all(&raiz).unwrap();
    }
}
