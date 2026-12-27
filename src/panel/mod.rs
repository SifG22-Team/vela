//! El panel: qué se ve, dónde se puede pulsar y qué pasa al hacerlo. No sabe nada de ventanas.

mod lienzo;

pub use lienzo::{caja, Caja, Letras, Lienzo};
use lienzo::{Lado, Peso};

use crate::motor::{Energia, Fin, Modo, Motor};
use crate::tiempo::{self, DIA, HORA, MINUTO};

pub const ANCHO: f32 = 360.0;
pub const ALTO: f32 = 548.0;
const MARGEN: f32 = 24.0;
const DENTRO: f32 = ANCHO - 2.0 * MARGEN;

const NEGRO: u32 = 0x000000;
const AZUL: u32 = 0x4d9fff;
const AZUL_HONDO: u32 = 0x0a1c33;
const BLANCO: u32 = 0xffffff;
const CLARO: u32 = 0xd5dce4;
const GRIS: u32 = 0x8a95a3;
const APAGADO: u32 = 0x5d6773;
const RAYA: u32 = 0x252b33;
const BOTON: u32 = 0x14181d;
const BOTON_ENCIMA: u32 = 0x1e242c;
const AVISO: u32 = 0xffb454;

const CUARTO: u64 = 15 * MINUTO;
const RAYAS: u64 = 32;
const FILAS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pagina {
    Inicio,
    Hora,
    Ajustes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Accion {
    Alternar,
    Modo(Modo),
    Durar(u64),
    SinLimite,
    /// Pulsar o arrastrar por las rayas: tantos cuartos de hora.
    Raya(u64),
    Alargar,
    IrA(Pagina),
    /// Mueve la hora elegida tantos minutos.
    MoverHora(i64),
    PonerHora,
    Bateria(i8),
    Arranque,
    /// El interruptor de buscar versiones nuevas.
    Actualizarse,
    /// Poner ya la que está lista.
    PonerNueva,
    Programa(String),
    Hoja,
    Salir,
}

/// Lo que el panel no puede hacer por su cuenta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Efecto {
    Guardar,
    Arranque(bool),
    Actualizarse,
    PonerNueva,
    MirarProgramas,
    Salir,
}

pub struct Zona {
    pub caja: Caja,
    pub accion: Accion,
}

/// Lo que se sabe del ordenador al dibujar.
#[derive(Clone, Debug, Default)]
pub struct Fuera {
    pub ahora: u64,
    pub del_dia: u64,
    pub energia: Energia,
    /// Con batería, el sistema corta el modo OLED por su cuenta.
    pub corta: bool,
    pub error: Option<String>,
}

pub struct Panel {
    pub pagina: Pagina,
    pub encima: Option<Accion>,
    /// Solo se marca al moverse con el teclado.
    pub foco: Option<Accion>,
    /// El último tiempo elegido, para el interruptor. `None`: sin límite.
    pub duracion: Option<u64>,
    pub arranque: bool,
    /// Si el atajo de todo el sistema ha quedado puesto.
    pub atajo: bool,
    pub mac: bool,
    /// Con una línea alrededor, donde el sistema no la pone.
    pub borde: bool,
    pub actualizar: bool,
    /// Si esta copia puede cambiarse a sí misma.
    pub actualizable: bool,
    /// La versión que está lista para ponerse.
    pub nueva: Option<String>,
    programas: Vec<String>,
    marcado: Option<Accion>,
    hora: u64,
    hoja: usize,
}

/// El atajo de todo el sistema, como se escribe en cada uno.
pub fn nombre_del_atajo(mac: bool) -> &'static str {
    if mac {
        "⌥ ⌘ Z"
    } else {
        "Ctrl+Alt+Z"
    }
}

fn recortar(texto: &str, letras: usize) -> String {
    if texto.chars().count() <= letras {
        return texto.to_string();
    }
    texto.chars().take(letras - 1).chain(['…']).collect()
}

impl Panel {
    pub fn nuevo(duracion: Option<u64>) -> Self {
        Self {
            pagina: Pagina::Inicio,
            encima: None,
            foco: None,
            duracion,
            arranque: false,
            atajo: true,
            mac: cfg!(target_os = "macos"),
            borde: cfg!(target_os = "linux"),
            actualizar: true,
            actualizable: true,
            nueva: None,
            programas: Vec::new(),
            marcado: None,
            hora: 0,
            hoja: 0,
        }
    }

    /// Como al abrirlo por primera vez, pero recordando lo elegido.
    pub fn recoger(&mut self) {
        self.pagina = Pagina::Inicio;
        self.encima = None;
        self.foco = None;
        self.hoja = 0;
    }

    fn encender(&mut self, duracion: Option<u64>, motor: &mut Motor, fuera: &Fuera) {
        motor.encender(duracion.map_or(Fin::SinLimite, |d| Fin::Momento(fuera.ahora + d)));
        self.duracion = duracion;
        self.marcado = Some(duracion.map_or(Accion::SinLimite, Accion::Durar));
    }

    /// La hora elegida en la segunda página, en segundos del día.
    fn hora_elegida(&self) -> u64 {
        self.hora
    }

    pub fn hacer(&mut self, accion: &Accion, motor: &mut Motor, fuera: &Fuera) -> Option<Efecto> {
        match accion {
            Accion::Alternar => {
                if motor.encendido() {
                    motor.apagar();
                } else {
                    self.encender(self.duracion, motor, fuera);
                }
                None
            }
            Accion::Modo(modo) => {
                motor.ajustes.modo = *modo;
                if !motor.encendido() {
                    self.encender(self.duracion, motor, fuera);
                }
                Some(Efecto::Guardar)
            }
            Accion::Durar(d) => {
                self.encender(Some(*d), motor, fuera);
                Some(Efecto::Guardar)
            }
            Accion::SinLimite => {
                self.encender(None, motor, fuera);
                Some(Efecto::Guardar)
            }
            Accion::Raya(cuartos) => {
                self.encender(Some(cuartos.clamp(&1, &RAYAS) * CUARTO), motor, fuera);
                Some(Efecto::Guardar)
            }
            Accion::Alargar => {
                motor.alargar(CUARTO, fuera.ahora);
                if motor.fin() != Some(Fin::SinLimite) {
                    self.marcado = None;
                }
                None
            }
            Accion::IrA(pagina) => {
                self.pagina = *pagina;
                self.encima = None;
                self.foco = None;
                match pagina {
                    Pagina::Hora => {
                        // La siguiente hora en punto que deje al menos media hora.
                        self.hora = (fuera.del_dia + 30 * MINUTO).div_ceil(HORA) * HORA % DIA;
                        None
                    }
                    Pagina::Ajustes => {
                        self.hoja = 0;
                        Some(Efecto::MirarProgramas)
                    }
                    Pagina::Inicio => None,
                }
            }
            Accion::MoverHora(minutos) => {
                let movida = self.hora as i64 + minutos * MINUTO as i64;
                self.hora = movida.rem_euclid(DIA as i64) as u64;
                None
            }
            Accion::PonerHora => {
                let falta = tiempo::falta_para(self.hora_elegida(), fuera.del_dia);
                motor.encender(Fin::Momento(fuera.ahora + falta));
                self.marcado = Some(Accion::IrA(Pagina::Hora));
                self.hacer(&Accion::IrA(Pagina::Inicio), motor, fuera)
            }
            Accion::Bateria(paso) => {
                let nueva = (motor.ajustes.bateria_minima.unwrap_or(0) as i8 + paso).clamp(0, 90) as u8;
                motor.ajustes.bateria_minima = (nueva > 0).then_some(nueva);
                Some(Efecto::Guardar)
            }
            Accion::Arranque => Some(Efecto::Arranque(!self.arranque)),
            Accion::Actualizarse => {
                self.actualizar = !self.actualizar;
                Some(Efecto::Actualizarse)
            }
            Accion::PonerNueva => Some(Efecto::PonerNueva),
            Accion::Programa(nombre) => {
                let elegidos = &mut motor.ajustes.programas;
                match elegidos.iter().position(|p| p == nombre) {
                    Some(i) => drop(elegidos.remove(i)),
                    None => elegidos.push(nombre.clone()),
                }
                Some(Efecto::Guardar)
            }
            Accion::Hoja => {
                self.hoja += 1;
                None
            }
            Accion::Salir => Some(Efecto::Salir),
        }
    }

    /// Dibuja la página y devuelve dónde se puede pulsar, en el orden del teclado.
    pub fn pintar(&self, l: &mut Lienzo, motor: &Motor, fuera: &Fuera) -> Vec<Zona> {
        l.fondo(NEGRO);
        let zonas = match self.pagina {
            Pagina::Inicio => self.inicio(l, motor, fuera),
            Pagina::Hora => self.pagina_hora(l, fuera),
            Pagina::Ajustes => self.pagina_ajustes(l, motor),
        };
        if self.borde {
            l.borde(caja(0.0, 0.0, ANCHO, ALTO), 0.0, 1.0, RAYA);
        }
        if let Some(zona) = zonas.iter().find(|z| Some(&z.accion) == self.foco.as_ref()) {
            let c = zona.caja;
            l.borde(caja(c.x - 3.0, c.y - 3.0, c.w + 6.0, c.h + 6.0), 10.0, 2.0, BLANCO);
        }
        zonas
    }

    fn fondo_de_boton(&self, accion: &Accion) -> u32 {
        if self.encima.as_ref() == Some(accion) {
            BOTON_ENCIMA
        } else {
            BOTON
        }
    }

    fn boton(&self, l: &mut Lienzo, zonas: &mut Vec<Zona>, c: Caja, texto: &str, marcado: bool, accion: Accion) {
        let (fondo, letra) = if marcado { (AZUL, 0x00101f) } else { (self.fondo_de_boton(&accion), CLARO) };
        l.relleno(c, 8.0, fondo);
        l.texto(c.x + c.w / 2.0, c.centro_y(), 13.0, Peso::Normal, 0.0, Lado::Centro, letra, texto);
        zonas.push(Zona { caja: c, accion });
    }

    /// Texto que se pulsa, sin fondo.
    #[allow(clippy::too_many_arguments)]
    fn enlace(
        &self,
        l: &mut Lienzo,
        zonas: &mut Vec<Zona>,
        c: Caja,
        lado: Lado,
        color: u32,
        texto: &str,
        accion: Accion,
    ) {
        let color = if self.encima.as_ref() == Some(&accion) { BLANCO } else { color };
        let x = match lado {
            Lado::Izquierda => c.x,
            Lado::Centro => c.x + c.w / 2.0,
            Lado::Derecha => c.x + c.w,
        };
        l.texto(x, c.centro_y(), 13.0, Peso::Normal, 0.0, lado, color, texto);
        zonas.push(Zona { caja: c, accion });
    }

    fn interruptor(&self, l: &mut Lienzo, zonas: &mut Vec<Zona>, y: f32, si: bool, accion: Accion) {
        let c = caja(ANCHO - MARGEN - 52.0, y, 52.0, 28.0);
        l.relleno(c, 14.0, if si { AZUL } else { 0x39414b });
        l.relleno(caja(c.x + if si { 28.0 } else { 4.0 }, y + 4.0, 20.0, 20.0), 10.0, BLANCO);
        zonas.push(Zona { caja: c, accion });
    }

    fn inicio(&self, l: &mut Lienzo, motor: &Motor, fuera: &Fuera) -> Vec<Zona> {
        let mut zonas = Vec::new();
        let (encendido, pausa) = (motor.encendido(), motor.en_pausa());
        let resto = motor.resto(fuera.ahora);

        let (estado, color) = match (encendido, pausa) {
            (true, true) => ("en pausa", AVISO),
            (true, false) => ("despierto", AZUL),
            (false, _) => ("dormirá normal", GRIS),
        };
        l.texto(MARGEN, 38.0, 14.0, Peso::Normal, 0.0, Lado::Izquierda, color, estado);
        self.interruptor(l, &mut zonas, 24.0, encendido, Accion::Alternar);

        let grande = match (encendido, resto) {
            (false, _) => "off".to_string(),
            (true, None) => "∞".to_string(),
            (true, Some(resto)) => tiempo::escribir_resto(resto),
        };
        let color = if encendido && !pausa { BLANCO } else { APAGADO };
        l.texto(MARGEN - 4.0, 114.0, 84.0, Peso::Fino, -5.0, Lado::Izquierda, color, &grande);

        let debajo = match (motor.fin(), motor.programa()) {
            (Some(Fin::Momento(_)), _) => {
                format!("hasta las {}", tiempo::escribir_hora(fuera.del_dia + resto.unwrap_or(0)))
            }
            (Some(Fin::SinLimite), _) => "hasta que lo apagues".into(),
            (None, Some(programa)) => format!("mientras esté abierto {}", recortar(programa, 16)),
            (None, None) => "el PC se dormirá cuando le toque".into(),
        };
        let debajo = if self.mac { debajo.replace("el PC", "el Mac") } else { debajo };
        l.texto(MARGEN, 172.0, 13.0, Peso::Normal, 0.0, Lado::Izquierda, GRIS, &debajo);

        // Cada raya es un cuarto de hora.
        let llenas = match (encendido, resto) {
            (false, _) => 0,
            (true, None) => RAYAS,
            (true, Some(resto)) => resto.div_ceil(CUARTO).min(RAYAS),
        };
        let hueco = (DENTRO - 4.0) / (RAYAS - 1) as f32;
        for i in 0..RAYAS {
            let alto = if i % 4 == 0 { 28.0 } else { 18.0 };
            let color = match (i < llenas, pausa) {
                (true, false) => AZUL,
                (true, true) => APAGADO,
                (false, _) => RAYA,
            };
            let x = MARGEN + hueco * i as f32;
            l.relleno(caja(x, 227.0 - alto, 4.0, alto), 0.0, color);
            zonas.push(Zona { caja: caja(x - (hueco - 4.0) / 2.0, 193.0, hueco, 40.0), accion: Accion::Raya(i + 1) });
        }

        let ancho = (DENTRO - 8.0) / 2.0;
        for (i, (modo, nombre, nota)) in
            [(Modo::Pantalla, "Pantalla", "siempre encendida"), (Modo::Oled, "OLED", "la pantalla duerme")]
                .into_iter()
                .enumerate()
        {
            let c = caja(MARGEN + (ancho + 8.0) * i as f32, 247.0, ancho, 68.0);
            let (marcado, accion) = (motor.ajustes.modo == modo, Accion::Modo(modo));
            let encima = self.encima.as_ref() == Some(&accion);
            l.relleno(
                c,
                8.0,
                if marcado {
                    AZUL_HONDO
                } else if encima {
                    BOTON
                } else {
                    NEGRO
                },
            );
            l.borde(c, 8.0, 1.0, if marcado { AZUL } else { RAYA });
            l.texto(c.x + 13.0, 272.0, 13.0, Peso::Medio, 0.0, Lado::Izquierda, CLARO, nombre);
            l.texto(c.x + 13.0, 292.0, 11.0, Peso::Normal, 0.0, Lado::Izquierda, 0x97a3b2, nota);
            zonas.push(Zona { caja: c, accion });
        }

        let ancho = (DENTRO - 24.0) / 4.0;
        let tiempos = [
            ("15 min", Accion::Durar(15 * MINUTO)),
            ("30 min", Accion::Durar(30 * MINUTO)),
            ("1 h", Accion::Durar(HORA)),
            ("2 h", Accion::Durar(2 * HORA)),
            ("4 h", Accion::Durar(4 * HORA)),
            ("8 h", Accion::Durar(8 * HORA)),
            ("∞", Accion::SinLimite),
            ("hasta…", Accion::IrA(Pagina::Hora)),
        ];
        for (i, (nombre, accion)) in tiempos.into_iter().enumerate() {
            let c = caja(MARGEN + (ancho + 8.0) * (i % 4) as f32, 335.0 + 52.0 * (i / 4) as f32, ancho, 44.0);
            let marcado = motor.fin().is_some() && self.marcado.as_ref() == Some(&accion);
            self.boton(l, &mut zonas, c, nombre, marcado, accion);
        }

        // Como mucho un aviso, el más importante.
        let oled_cortado = motor.ajustes.modo == Modo::Oled && fuera.corta && !fuera.energia.enchufado;
        let aviso = if let Some(error) = &fuera.error {
            Some(recortar(error, 42))
        } else if let (true, Some(carga)) = (pausa, fuera.energia.bateria) {
            Some(format!("batería al {carga} %: enchúfalo para seguir"))
        } else if encendido && oled_cortado {
            Some("enchúfalo: con batería, Windows lo corta".into())
        } else {
            None
        };
        if let Some(aviso) = aviso {
            l.texto(MARGEN, 454.0, 12.0, Peso::Normal, 0.0, Lado::Izquierda, AVISO, &aviso);
        } else if let Some(version) = &self.nueva {
            let texto = format!("poner la versión {version}");
            let c = caja(MARGEN, 436.0, DENTRO, 36.0);
            self.enlace(l, &mut zonas, c, Lado::Izquierda, AZUL, &texto, Accion::PonerNueva);
        }

        self.enlace(l, &mut zonas, caja(MARGEN, 480.0, 72.0, 44.0), Lado::Izquierda, AZUL, "+15 min", Accion::Alargar);
        let ajustes = Accion::IrA(Pagina::Ajustes);
        let encima = self.encima.as_ref() == Some(&ajustes);
        let bateria = match motor.ajustes.bateria_minima {
            Some(minima) => format!("pausa al {minima} %"),
            None => "sin pausa".into(),
        };
        let color = if encima { BLANCO } else { GRIS };
        l.texto(ANCHO - MARGEN - 30.0, 502.0, 12.0, Peso::Normal, 0.0, Lado::Derecha, color, &bateria);
        // Dos mandos deslizantes: «ajustes».
        let x = ANCHO - MARGEN - 18.0;
        for (y, tope) in [(498.0, 12.0), (507.0, 6.0)] {
            l.linea(&[(x, y), (x + 18.0, y)], 1.5, color);
            l.relleno(caja(x + tope - 3.0, y - 3.0, 6.0, 6.0), 3.0, color);
        }
        zonas.push(Zona { caja: caja(ANCHO - MARGEN - 140.0, 480.0, 140.0, 44.0), accion: ajustes });
        zonas
    }

    fn cabecera(&self, l: &mut Lienzo, zonas: &mut Vec<Zona>, titulo: &str) {
        let volver = Accion::IrA(Pagina::Inicio);
        l.texto(MARGEN, 38.0, 14.0, Peso::Normal, 0.0, Lado::Izquierda, AZUL, titulo);
        self.enlace(l, zonas, caja(ANCHO - MARGEN - 80.0, 16.0, 80.0, 44.0), Lado::Derecha, GRIS, "volver", volver);
    }

    fn pagina_hora(&self, l: &mut Lienzo, fuera: &Fuera) -> Vec<Zona> {
        let mut zonas = Vec::new();
        self.cabecera(l, &mut zonas, "despierto hasta las");
        let hora = self.hora_elegida();
        l.texto(MARGEN - 4.0, 114.0, 84.0, Peso::Fino, -5.0, Lado::Izquierda, BLANCO, &tiempo::escribir_hora(hora));
        let falta = tiempo::falta_para(hora, fuera.del_dia);
        let cuando = if hora > fuera.del_dia { "" } else { ", mañana" };
        let nota = format!("dentro de {}{cuando}", tiempo::escribir_resto(falta));
        l.texto(MARGEN, 172.0, 13.0, Peso::Normal, 0.0, Lado::Izquierda, GRIS, &nota);
        let ancho = (DENTRO - 24.0) / 4.0;
        for (i, (nombre, minutos)) in
            [("−1 h", -60), ("+1 h", 60), ("−5 min", -5), ("+5 min", 5)].into_iter().enumerate()
        {
            let c = caja(MARGEN + (ancho + 8.0) * i as f32, 203.0, ancho, 44.0);
            self.boton(l, &mut zonas, c, nombre, false, Accion::MoverHora(minutos));
        }
        self.boton(l, &mut zonas, caja(MARGEN, 263.0, DENTRO, 48.0), "listo", true, Accion::PonerHora);
        zonas
    }

    /// Los elegidos primero, aunque estén cerrados, y luego los abiertos. El orden se queda fijo mientras se
    /// mira la lista: si no, al marcar uno saltaría de sitio bajo el ratón.
    pub fn poner_programas(&mut self, abiertos: Vec<String>, motor: &Motor) {
        let elegidos = &motor.ajustes.programas;
        let abiertos = abiertos.into_iter().filter(|p| !elegidos.contains(p));
        self.programas = elegidos.iter().cloned().chain(abiertos).collect();
    }

    fn pagina_ajustes(&self, l: &mut Lienzo, motor: &Motor) -> Vec<Zona> {
        let mut zonas = Vec::new();
        self.cabecera(l, &mut zonas, "ajustes");
        let version = crate::nueva::VERSION;
        l.texto(MARGEN + 72.0, 38.0, 12.0, Peso::Normal, 0.0, Lado::Izquierda, APAGADO, version);
        let nombre = |l: &mut Lienzo, y: f32, texto: &str| {
            l.texto(MARGEN, y, 13.0, Peso::Normal, 0.0, Lado::Izquierda, CLARO, texto);
        };

        nombre(l, 90.0, "pausar con batería");
        let minima = motor.ajustes.bateria_minima;
        self.boton(l, &mut zonas, caja(204.0, 74.0, 32.0, 32.0), "−", false, Accion::Bateria(-5));
        let texto = minima.map_or("nunca".into(), |m| format!("{m} %"));
        l.texto(270.0, 90.0, 13.0, Peso::Normal, 0.0, Lado::Centro, BLANCO, &texto);
        self.boton(l, &mut zonas, caja(304.0, 74.0, 32.0, 32.0), "+", false, Accion::Bateria(5));

        nombre(l, 134.0, if self.mac { "abrir al iniciar el Mac" } else { "abrir al iniciar el PC" });
        self.interruptor(l, &mut zonas, 120.0, self.arranque, Accion::Arranque);

        nombre(l, 178.0, "encender y apagar");
        let (texto, color) = if self.atajo { (nombre_del_atajo(self.mac), GRIS) } else { ("no disponible", AVISO) };
        l.texto(ANCHO - MARGEN, 178.0, 13.0, Peso::Normal, 0.0, Lado::Derecha, color, texto);

        nombre(l, 222.0, "actualizarse sola");
        if self.actualizable {
            self.interruptor(l, &mut zonas, 208.0, self.actualizar, Accion::Actualizarse);
        } else {
            l.texto(ANCHO - MARGEN, 222.0, 13.0, Peso::Normal, 0.0, Lado::Derecha, GRIS, "no en esta copia");
        }

        l.relleno(caja(MARGEN, 248.0, DENTRO, 1.0), 0.0, RAYA);
        l.texto(MARGEN, 269.0, 12.0, Peso::Normal, 0.0, Lado::Izquierda, GRIS, "se enciende solo si está abierto:");

        let lista = &self.programas;
        let hojas = lista.len().div_ceil(FILAS).max(1);
        let hoja = self.hoja % hojas;
        if lista.is_empty() {
            l.texto(MARGEN, 305.0, 13.0, Peso::Normal, 0.0, Lado::Izquierda, APAGADO, "no hay programas abiertos");
        }
        for (i, programa) in lista.iter().skip(hoja * FILAS).take(FILAS).enumerate() {
            let c = caja(MARGEN, 285.0 + 44.0 * i as f32, DENTRO, 40.0);
            let accion = Accion::Programa(programa.clone());
            let elegido = motor.ajustes.programas.contains(programa);
            l.relleno(c, 8.0, self.fondo_de_boton(&accion));
            let marca = caja(c.x + 12.0, c.y + 12.0, 16.0, 16.0);
            if elegido {
                l.relleno(marca, 4.0, AZUL);
                let (x, y) = (marca.x, marca.y);
                l.linea(&[(x + 3.5, y + 8.5), (x + 6.7, y + 11.5), (x + 12.5, y + 4.8)], 2.0, 0x00101f);
            } else {
                l.borde(marca, 4.0, 1.5, APAGADO);
            }
            let color = if elegido { BLANCO } else { CLARO };
            l.texto(c.x + 40.0, c.centro_y(), 13.0, Peso::Normal, 0.0, Lado::Izquierda, color, &recortar(programa, 32));
            zonas.push(Zona { caja: c, accion });
        }

        self.enlace(
            l,
            &mut zonas,
            caja(MARGEN, 480.0, 130.0, 44.0),
            Lado::Izquierda,
            GRIS,
            "cerrar la app",
            Accion::Salir,
        );
        if hojas > 1 {
            let texto = format!("más ({}/{hojas})", hoja + 1);
            let c = caja(ANCHO - MARGEN - 110.0, 480.0, 110.0, 44.0);
            self.enlace(l, &mut zonas, c, Lado::Derecha, AZUL, &texto, Accion::Hoja);
        }
        zonas
    }

    /// Pasa a la zona siguiente o a la anterior con el teclado. Las rayas se saltan.
    pub fn mover_foco(&mut self, zonas: &[Zona], atras: bool) {
        let paradas: Vec<_> = zonas.iter().filter(|z| !matches!(z.accion, Accion::Raya(_))).collect();
        if paradas.is_empty() {
            return;
        }
        let n = paradas.len();
        let actual = paradas.iter().position(|z| Some(&z.accion) == self.foco.as_ref());
        let nueva = match (actual, atras) {
            (None, false) => 0,
            (None, true) => n - 1,
            (Some(i), false) => (i + 1) % n,
            (Some(i), true) => (i + n - 1) % n,
        };
        self.foco = Some(paradas[nueva].accion.clone());
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icono {
    Apagado,
    Encendido,
    Pausa,
}

/// El icono de la bandeja: un interruptor. Encendida va lleno y con el botón a la derecha, apagada es solo el
/// contorno con el botón a la izquierda y en pausa lleva las dos barras, para que se distinga por la forma y no
/// solo por el color. En RGBA, de `lado` × `lado`. En el Mac va en negro, y el sistema lo tiñe según la barra.
pub fn icono(que: Icono, lado: u32, mac: bool) -> Vec<u8> {
    let color = match que {
        _ if mac => NEGRO,
        Icono::Encendido => AZUL,
        Icono::Apagado => GRIS,
        Icono::Pausa => AVISO,
    };
    lienzo::interruptor(que, lado, color, (!mac).then_some(BLANCO)).unwrap_or_default()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::motor::{Ajustes, Entorno};

    fn fuera() -> Fuera {
        Fuera {
            ahora: 1_000_000,
            del_dia: 19 * HORA + 26 * MINUTO,
            energia: Energia { bateria: Some(64), enchufado: false },
            corta: true,
            error: None,
        }
    }

    fn se_pisan(a: &Caja, b: &Caja) -> bool {
        a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
    }

    /// Nada se sale, nada se pisa y todas las letras tienen dibujo.
    fn revisar(panel: &Panel, motor: &Motor, fuera: &Fuera, caso: &str) -> Vec<Zona> {
        let letras = Letras::cargar();
        let mut l = Lienzo::nuevo(360, 548, 1.0, &letras).unwrap();
        let zonas = panel.pintar(&mut l, motor, fuera);
        for (i, (c, texto)) in l.textos.iter().enumerate() {
            assert!(c.x >= 16.0 && c.x + c.w <= ANCHO - 16.0, "{caso}: «{texto}» se sale ({c:?})");
            assert!(c.y >= 16.0 && c.y + c.h <= ALTO - 16.0, "{caso}: «{texto}» se sale ({c:?})");
            assert!(lienzo::se_puede_escribir(texto), "{caso}: falta alguna letra de «{texto}»");
            for (otro, t) in &l.textos[i + 1..] {
                assert!(!se_pisan(c, otro), "{caso}: «{texto}» y «{t}» se pisan");
            }
        }
        for (i, z) in zonas.iter().enumerate() {
            for otra in &zonas[i + 1..] {
                let (a, b) = (z.caja, otra.caja);
                // Las rayas se tocan entre sí; solo cuenta pisarse de verdad.
                let mas = caja(a.x + 0.01, a.y + 0.01, a.w - 0.02, a.h - 0.02);
                assert!(!se_pisan(&mas, &b), "{caso}: {:?} y {:?} se pisan", z.accion, otra.accion);
            }
        }
        zonas
    }

    #[test]
    fn todas_las_vistas_caben() {
        let mut f = fuera();
        for mac in [false, true] {
            let mut motor = Motor::nuevo(Ajustes { modo: Modo::Oled, ..Ajustes::default() });
            let mut p = Panel::nuevo(Some(2 * HORA));
            p.mac = mac;
            f.error = None;
            revisar(&p, &motor, &f, "apagado");
            for resto in [1, 59, 60, 15 * MINUTO, 10 * HORA, DIA] {
                motor.encender(Fin::Momento(f.ahora + resto));
                revisar(&p, &motor, &f, &format!("quedan {resto}"));
            }
            motor.encender(Fin::SinLimite);
            f.error = Some("el sistema no me deja: acceso denegado por el administrador".into());
            revisar(&p, &motor, &f, "con error");
            f.error = None;
            f.energia.enchufado = true;
            p.nueva = Some("10.20.30".into());
            let zonas = revisar(&p, &motor, &f, "con versión nueva");
            assert!(zonas.iter().any(|z| z.accion == Accion::PonerNueva));
            f.energia.enchufado = false;
            let e = Entorno { energia: Energia { bateria: Some(9), enchufado: false }, ..Entorno::default() };
            motor.paso(&e);
            f.energia = Energia { bateria: Some(100), enchufado: false };
            revisar(&p, &motor, &f, "en pausa");

            let largo = "un-programa-con-un-nombre-larguísimo-de-verdad".to_string();
            let mut motor = Motor::nuevo(Ajustes { programas: vec![largo.clone()], ..Ajustes::default() });
            motor.paso(&Entorno { programas: vec![largo.clone()], ..Entorno::default() });
            revisar(&p, &motor, &f, "por un programa");

            p.poner_programas((0..12).map(|i| format!("{largo}{i}")).collect(), &motor);
            assert_eq!(p.programas.len(), 13);
            p.pagina = Pagina::Ajustes;
            for atajo in [true, false] {
                p.atajo = atajo;
                p.actualizable = atajo;
                revisar(&p, &motor, &f, "ajustes");
            }
            p.programas.clear();
            motor.ajustes.programas.clear();
            motor.ajustes.bateria_minima = None;
            revisar(&p, &motor, &f, "ajustes sin programas");
            p.hacer(&Accion::IrA(Pagina::Hora), &mut motor, &f);
            revisar(&p, &motor, &f, "hora");
        }
    }

    #[test]
    fn en_el_mac_no_sale_ctrl() {
        assert_eq!(nombre_del_atajo(true), "⌥ ⌘ Z");
        assert_eq!(nombre_del_atajo(false), "Ctrl+Alt+Z");
    }

    #[test]
    fn los_botones_hacen_lo_que_dicen() {
        let f = fuera();
        let mut motor = Motor::nuevo(Ajustes::default());
        let mut p = Panel::nuevo(Some(2 * HORA));
        p.hacer(&Accion::Alternar, &mut motor, &f);
        assert_eq!(motor.resto(f.ahora), Some(2 * HORA));
        assert_eq!(p.hacer(&Accion::Durar(HORA), &mut motor, &f), Some(Efecto::Guardar));
        p.hacer(&Accion::Alargar, &mut motor, &f);
        assert_eq!(motor.resto(f.ahora), Some(HORA + CUARTO));
        p.hacer(&Accion::Raya(32), &mut motor, &f);
        assert_eq!(motor.resto(f.ahora), Some(8 * HORA));
        p.hacer(&Accion::Alternar, &mut motor, &f);
        assert!(!motor.encendido());
        // El interruptor recuerda lo último.
        p.hacer(&Accion::Alternar, &mut motor, &f);
        assert_eq!(motor.resto(f.ahora), Some(8 * HORA));
    }

    #[test]
    fn elegir_la_hora() {
        let f = fuera();
        let mut motor = Motor::nuevo(Ajustes::default());
        let mut p = Panel::nuevo(None);
        p.hacer(&Accion::IrA(Pagina::Hora), &mut motor, &f);
        assert_eq!(p.hora_elegida(), 20 * HORA);
        p.hacer(&Accion::MoverHora(60), &mut motor, &f);
        p.hacer(&Accion::MoverHora(-5), &mut motor, &f);
        p.hacer(&Accion::PonerHora, &mut motor, &f);
        assert_eq!(p.pagina, Pagina::Inicio);
        assert_eq!(motor.resto(f.ahora), Some(89 * MINUTO));
        // Da la vuelta a medianoche en los dos sentidos.
        p.hora = 0;
        p.hacer(&Accion::MoverHora(-5), &mut motor, &f);
        assert_eq!(p.hora_elegida(), DIA - 5 * MINUTO);
        p.hacer(&Accion::MoverHora(5), &mut motor, &f);
        assert_eq!(p.hora_elegida(), 0);
    }

    #[test]
    fn ajustes() {
        let f = fuera();
        let mut motor = Motor::nuevo(Ajustes::default());
        let mut p = Panel::nuevo(None);
        assert_eq!(p.hacer(&Accion::IrA(Pagina::Ajustes), &mut motor, &f), Some(Efecto::MirarProgramas));
        for _ in 0..9 {
            p.hacer(&Accion::Bateria(-5), &mut motor, &f);
        }
        assert_eq!(motor.ajustes.bateria_minima, None);
        for _ in 0..50 {
            p.hacer(&Accion::Bateria(5), &mut motor, &f);
        }
        assert_eq!(motor.ajustes.bateria_minima, Some(90));
        let zoom = Accion::Programa("zoom".into());
        p.hacer(&zoom, &mut motor, &f);
        assert_eq!(motor.ajustes.programas, ["zoom"]);
        p.hacer(&zoom, &mut motor, &f);
        assert!(motor.ajustes.programas.is_empty());
    }

    #[test]
    fn el_teclado_recorre_todo_y_vuelve() {
        let f = fuera();
        let motor = Motor::nuevo(Ajustes::default());
        let mut p = Panel::nuevo(None);
        let zonas = revisar(&p, &motor, &f, "teclado");
        p.mover_foco(&zonas, false);
        assert_eq!(p.foco, Some(Accion::Alternar));
        p.mover_foco(&zonas, true);
        assert_eq!(p.foco, Some(Accion::IrA(Pagina::Ajustes)));
        p.mover_foco(&zonas, false);
        assert_eq!(p.foco, Some(Accion::Alternar));
    }

    #[test]
    fn los_iconos_tienen_el_tamano_justo() {
        for que in [Icono::Apagado, Icono::Encendido, Icono::Pausa] {
            assert_eq!(icono(que, 32, false).len(), 32 * 32 * 4);
        }
    }
}
