//! La lógica, sin tocar el sistema: recibe cómo están las cosas y dice qué hay que pedir.

use crate::tiempo::{DIA, MINUTO};

/// Cuánto tiene que subir la batería sobre el límite para seguir, y así no entrar y salir sin parar.
const MARGEN_BATERIA: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modo {
    /// Ni el ordenador ni la pantalla se apagan.
    Pantalla,
    /// El ordenador sigue trabajando y la pantalla se apaga cuando le toque.
    Oled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fin {
    SinLimite,
    /// Segundos desde 1970.
    Momento(u64),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Energia {
    /// `None` si no hay batería o no se sabe.
    pub bateria: Option<u8>,
    pub enchufado: bool,
}

/// Lo que hay fuera en este momento.
#[derive(Clone, Debug, Default)]
pub struct Entorno {
    pub ahora: u64,
    pub energia: Energia,
    /// Programas abiertos, en minúsculas y sin `.exe`.
    pub programas: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Ajustes {
    pub modo: Modo,
    /// Programas que lo encienden solos mientras estén abiertos.
    pub programas: Vec<String>,
    /// Con esta batería o menos, y sin enchufar, se para. `None` para no parar nunca.
    pub bateria_minima: Option<u8>,
}

impl Default for Ajustes {
    fn default() -> Self {
        Self { modo: Modo::Pantalla, programas: Vec::new(), bateria_minima: Some(20) }
    }
}

/// Lo que merece un aviso.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Suceso {
    Terminado,
    PausaPorBateria(u8),
    SigueTrasBateria,
    EnciendePrograma(String),
    ProgramaCerrado(String),
}

#[derive(Debug)]
pub struct Motor {
    pub ajustes: Ajustes,
    /// Lo que ha pedido la persona.
    sesion: Option<Fin>,
    /// El programa que lo tiene encendido.
    programa: Option<String>,
    /// Apagado a mano con un programa abierto: no volver a encender hasta que se cierre.
    callado: bool,
    en_pausa: bool,
    /// El límite con el que se calculó la pausa: si se cambia a mano, el margen ya no cuenta.
    limite: Option<u8>,
}

impl Motor {
    pub fn nuevo(ajustes: Ajustes) -> Self {
        Self { ajustes, sesion: None, programa: None, callado: false, en_pausa: false, limite: None }
    }

    pub fn encender(&mut self, fin: Fin) {
        self.sesion = Some(fin);
        self.callado = false;
    }

    pub fn apagar(&mut self) {
        self.sesion = None;
        self.callado = self.programa.take().is_some() || self.callado;
    }

    /// Suma tiempo a lo que queda, hasta un día; si está apagado, empieza con ese tiempo.
    pub fn alargar(&mut self, segundos: u64, ahora: u64) {
        match self.sesion {
            Some(Fin::SinLimite) => {}
            Some(Fin::Momento(fin)) => self.encender(Fin::Momento((fin.max(ahora) + segundos).min(ahora + DIA))),
            None => self.encender(Fin::Momento(ahora + segundos)),
        }
    }

    pub fn encendido(&self) -> bool {
        self.sesion.is_some() || self.programa.is_some()
    }

    pub fn en_pausa(&self) -> bool {
        self.encendido() && self.en_pausa
    }

    pub fn fin(&self) -> Option<Fin> {
        self.sesion
    }

    pub fn programa(&self) -> Option<&str> {
        self.programa.as_deref()
    }

    /// Segundos que quedan, si hay un final.
    pub fn resto(&self, ahora: u64) -> Option<u64> {
        match self.sesion? {
            Fin::SinLimite => None,
            Fin::Momento(fin) => Some(fin.saturating_sub(ahora)),
        }
    }

    /// Lo que hay que tener pedido al sistema ahora mismo.
    pub fn peticion(&self) -> Option<Modo> {
        (self.encendido() && !self.en_pausa).then_some(self.ajustes.modo)
    }

    /// Pone el estado al día. Hay que llamarlo cada pocos segundos y tras cada cambio.
    pub fn paso(&mut self, entorno: &Entorno) -> Vec<Suceso> {
        let mut sucesos = Vec::new();

        if matches!(self.sesion, Some(Fin::Momento(fin)) if fin <= entorno.ahora) {
            self.sesion = None;
            sucesos.push(Suceso::Terminado);
        }

        let abierto =
            self.ajustes.programas.iter().find(|buscado| entorno.programas.iter().any(|p| p == *buscado)).cloned();
        match (&self.programa, abierto) {
            (_, None) => {
                self.callado = false;
                if let Some(cerrado) = self.programa.take() {
                    sucesos.push(Suceso::ProgramaCerrado(cerrado));
                }
            }
            (None, Some(nuevo)) if !self.callado => {
                self.programa = Some(nuevo.clone());
                sucesos.push(Suceso::EnciendePrograma(nuevo));
            }
            // Se cerró uno de la lista pero hay otro: sigue encendido, sin avisar.
            (Some(_), Some(otro)) => self.programa = Some(otro),
            (None, Some(_)) => {}
        }

        let estaba = self.en_pausa;
        let mismo_limite = self.limite == self.ajustes.bateria_minima;
        self.limite = self.ajustes.bateria_minima;
        self.en_pausa = match (self.ajustes.bateria_minima, entorno.energia.bateria) {
            (Some(minima), Some(carga)) if !entorno.energia.enchufado => {
                let limite = if estaba && mismo_limite { minima.saturating_add(MARGEN_BATERIA) } else { minima };
                carga <= limite
            }
            _ => false,
        };
        if self.encendido() && estaba != self.en_pausa {
            sucesos.push(match (self.en_pausa, entorno.energia.bateria) {
                (true, Some(carga)) => Suceso::PausaPorBateria(carga),
                _ => Suceso::SigueTrasBateria,
            });
        }
        sucesos
    }

    /// Cuánto se puede esperar hasta el siguiente `paso` sin pasarse del final ni enseñar un minuto de más.
    pub fn espera(&self, ahora: u64) -> u64 {
        const CALMA: u64 = 10;
        match self.resto(ahora) {
            Some(resto) if resto <= MINUTO => 1,
            Some(resto) if resto % MINUTO != 0 => CALMA.min(resto % MINUTO),
            Some(_) => CALMA,
            None => CALMA,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn entorno(ahora: u64) -> Entorno {
        Entorno { ahora, energia: Energia { bateria: Some(80), enchufado: false }, programas: vec![] }
    }

    fn con(programas: &[&str], ahora: u64) -> Entorno {
        Entorno { programas: programas.iter().map(|p| p.to_string()).collect(), ..entorno(ahora) }
    }

    fn a(carga: u8, enchufado: bool) -> Entorno {
        Entorno { energia: Energia { bateria: Some(carga), enchufado }, ..entorno(0) }
    }

    fn motor(programas: &[&str]) -> Motor {
        Motor::nuevo(Ajustes {
            modo: Modo::Oled,
            programas: programas.iter().map(|p| p.to_string()).collect(),
            ..Ajustes::default()
        })
    }

    #[test]
    fn empieza_apagado() {
        let mut m = motor(&[]);
        assert!(m.paso(&entorno(0)).is_empty());
        assert_eq!(m.peticion(), None);
    }

    #[test]
    fn termina_a_su_hora_y_avisa_una_vez() {
        let mut m = motor(&[]);
        m.encender(Fin::Momento(100));
        assert!(m.paso(&entorno(99)).is_empty());
        assert_eq!(m.peticion(), Some(Modo::Oled));
        assert_eq!(m.paso(&entorno(100)), [Suceso::Terminado]);
        assert_eq!(m.peticion(), None);
        assert!(m.paso(&entorno(101)).is_empty());
    }

    #[test]
    fn sin_limite_no_termina() {
        let mut m = motor(&[]);
        m.encender(Fin::SinLimite);
        assert!(m.paso(&entorno(u64::MAX)).is_empty());
        assert_eq!(m.peticion(), Some(Modo::Oled));
        assert_eq!(m.resto(5), None);
    }

    #[test]
    fn alargar() {
        let mut m = motor(&[]);
        m.alargar(900, 100);
        assert_eq!(m.fin(), Some(Fin::Momento(1000)));
        m.alargar(900, 200);
        assert_eq!(m.fin(), Some(Fin::Momento(1900)));
        // Como mucho, un día por delante.
        m.alargar(DIA, 200);
        assert_eq!(m.fin(), Some(Fin::Momento(200 + DIA)));
        m.encender(Fin::SinLimite);
        m.alargar(900, 300);
        assert_eq!(m.fin(), Some(Fin::SinLimite));
    }

    #[test]
    fn un_programa_lo_enciende_y_lo_apaga() {
        let mut m = motor(&["zoom", "obs64"]);
        assert_eq!(m.paso(&con(&["edge", "zoom"], 0)), [Suceso::EnciendePrograma("zoom".into())]);
        assert_eq!(m.peticion(), Some(Modo::Oled));
        // Pasa el relevo a otro de la lista sin apagarse.
        assert!(m.paso(&con(&["obs64"], 1)).is_empty());
        assert_eq!(m.programa(), Some("obs64"));
        assert_eq!(m.paso(&con(&["edge"], 2)), [Suceso::ProgramaCerrado("obs64".into())]);
        assert_eq!(m.peticion(), None);
    }

    #[test]
    fn si_lo_apago_a_mano_no_vuelve_hasta_cerrar_el_programa() {
        let mut m = motor(&["zoom"]);
        m.paso(&con(&["zoom"], 0));
        m.apagar();
        // Apagar dos veces no puede quitarle el silencio.
        m.apagar();
        assert!(m.paso(&con(&["zoom"], 1)).is_empty());
        assert_eq!(m.peticion(), None);
        m.paso(&con(&[], 2));
        assert_eq!(m.paso(&con(&["zoom"], 3)), [Suceso::EnciendePrograma("zoom".into())]);
    }

    #[test]
    fn al_acabar_el_tiempo_sigue_si_hay_un_programa() {
        let mut m = motor(&["zoom"]);
        m.encender(Fin::Momento(10));
        m.paso(&con(&["zoom"], 0));
        assert_eq!(m.paso(&con(&["zoom"], 10)), [Suceso::Terminado]);
        assert_eq!(m.peticion(), Some(Modo::Oled));
    }

    #[test]
    fn la_bateria_baja_pausa_y_enchufar_sigue() {
        let mut m = motor(&[]);
        m.encender(Fin::SinLimite);
        assert!(m.paso(&a(21, false)).is_empty());
        assert_eq!(m.paso(&a(20, false)), [Suceso::PausaPorBateria(20)]);
        assert_eq!(m.peticion(), None);
        assert!(m.en_pausa());
        // Un baile de un punto no lo despierta.
        assert!(m.paso(&a(21, false)).is_empty());
        assert_eq!(m.paso(&a(21, true)), [Suceso::SigueTrasBateria]);
        assert_eq!(m.peticion(), Some(Modo::Oled));
    }

    #[test]
    fn bajar_el_limite_a_mano_quita_la_pausa() {
        let mut m = motor(&[]);
        m.encender(Fin::SinLimite);
        m.ajustes.bateria_minima = Some(25);
        assert_eq!(m.paso(&a(21, false)), [Suceso::PausaPorBateria(21)]);
        m.ajustes.bateria_minima = Some(20);
        assert_eq!(m.paso(&a(21, false)), [Suceso::SigueTrasBateria]);
        assert_eq!(m.peticion(), Some(Modo::Oled));
        // Y ahí se queda.
        assert!(m.paso(&a(21, false)).is_empty());
        assert_eq!(m.paso(&a(20, false)), [Suceso::PausaPorBateria(20)]);
    }

    #[test]
    fn sin_bateria_o_sin_limite_no_pausa() {
        let mut m = motor(&[]);
        m.encender(Fin::SinLimite);
        m.paso(&Entorno::default());
        assert_eq!(m.peticion(), Some(Modo::Oled));
        m.ajustes.bateria_minima = None;
        m.paso(&a(1, false));
        assert_eq!(m.peticion(), Some(Modo::Oled));
    }

    #[test]
    fn apagado_no_avisa_de_la_bateria() {
        let mut m = motor(&[]);
        assert!(m.paso(&a(5, false)).is_empty());
        assert!(!m.en_pausa());
        // Pero si se enciende así, no pide nada.
        m.encender(Fin::SinLimite);
        m.paso(&a(5, false));
        assert_eq!(m.peticion(), None);
        assert!(m.en_pausa());
    }

    #[test]
    fn la_espera_no_se_pasa_del_final() {
        let mut m = motor(&[]);
        assert_eq!(m.espera(0), 10);
        m.encender(Fin::Momento(65));
        // Quedan 1:05: en cinco segundos cambia el minuto.
        assert_eq!(m.espera(0), 5);
        assert_eq!(m.espera(30), 1);
        m.encender(Fin::Momento(3600));
        assert_eq!(m.espera(0), 10);
    }
}
