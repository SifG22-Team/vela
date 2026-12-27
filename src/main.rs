// Sin consola detrás en Windows. Para la terminal está `vela-cli`.
#![cfg_attr(windows, windows_subsystem = "windows")]

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::error::Error;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, Rect, TrayIcon, TrayIconBuilder, TrayIconEvent};
use vela::ajustes::{self, Guardado};
use vela::arranque;
use vela::motor::{Fin, Motor};
use vela::nueva::{self, Lista};
use vela::panel::{icono, Accion, Efecto, Fuera, Icono, Letras, Lienzo, Pagina, Panel, Zona};
use vela::sistema::{self, Despertador};
use vela::tiempo;
use vela::unica::{self, Turno};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{CursorIcon, Window, WindowId, WindowLevel};

const MAC: bool = cfg!(target_os = "macos");
/// Separación entre el panel y la barra de tareas o de menús.
const AIRE: f64 = 10.0;
/// Cada cuánto se buscan versiones nuevas; la primera vez, al poco de abrir.
const ENTRE_BUSQUEDAS: Duration = Duration::from_secs(6 * 3600);
const PRIMERA_BUSQUEDA: Duration = Duration::from_secs(if cfg!(debug_assertions) { 1 } else { 20 });
/// Seguir como estaba al cambiar de versión: `--seguir=siempre` o los segundos desde 1970 del final.
const SEGUIR: &str = "--seguir=";

enum Aviso {
    Bandeja(TrayIconEvent),
    Menu(MenuEvent),
    Atajo,
    /// Alguien ha abierto la app otra vez.
    Abrir,
    /// Ha terminado de buscar versiones nuevas.
    Buscado(Option<Lista>),
    /// La nueva ya está en su sitio o, si no se ha podido, sigue pendiente.
    Puesta(Result<(), Lista>),
}

struct Ventana {
    ventana: Rc<Window>,
    superficie: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    zonas: Vec<Zona>,
    raton: (f32, f32),
    arrastra: bool,
    /// Ya ha tenido el foco alguna vez: a partir de ahí, perderlo la cierra.
    atendida: bool,
}

struct Bandeja {
    icono: TrayIcon,
    alternar: MenuItem,
    alargar: MenuItem,
    ajustes: MenuItem,
    salir: MenuItem,
    /// Lo último que se le ha puesto, para no repetirlo.
    puesto: Option<(Icono, String, String)>,
}

struct App {
    motor: Motor,
    panel: Panel,
    despertador: Result<Despertador, String>,
    error: Option<String>,
    letras: Letras,
    bandeja: Option<Bandeja>,
    atajos: Option<GlobalHotKeyManager>,
    ventana: Option<Ventana>,
    /// Pulsar el icono con el panel abierto primero le quita el foco, y no debe volver a abrirlo.
    cerrada: Option<Instant>,
    teclas: ModifiersState,
    abrir_al_empezar: bool,
    enchufado: bool,
    avisos: EventLoopProxy<Aviso>,
    nueva: Option<Lista>,
    /// Cuándo toca buscar. `None` mientras se busca.
    busqueda: Option<Instant>,
    /// Al salir, volver a abrirse: ya hay otra versión en su sitio.
    renacer: bool,
}

impl App {
    fn fuera(&self) -> Fuera {
        Fuera {
            ahora: sistema::ahora(),
            del_dia: sistema::ahora_del_dia(),
            energia: sistema::energia(),
            corta: sistema::corta_con_bateria(),
            error: self.error.clone(),
        }
    }

    /// Pone al día el motor, lo pedido al sistema, la bandeja y el panel.
    fn poner_al_dia(&mut self, bucle: &ActiveEventLoop) {
        let vigila = !self.motor.ajustes.programas.is_empty();
        let entorno = sistema::entorno(vigila);
        self.motor.paso(&entorno);
        // Con batería, Windows puede haber anulado lo pedido: al enchufar se pide otra vez.
        if entorno.energia.enchufado && !std::mem::replace(&mut self.enchufado, entorno.energia.enchufado) {
            if let Ok(despertador) = &mut self.despertador {
                let _ = despertador.poner(None);
            }
        }
        self.enchufado = entorno.energia.enchufado;
        self.error = match &mut self.despertador {
            Ok(despertador) => despertador.poner(self.motor.peticion()).err().map(|e| e.to_string()),
            Err(error) => Some(error.clone()),
        };
        self.poner_bandeja();
        if let Some(v) = &self.ventana {
            v.ventana.request_redraw();
        }
        self.buscar_nueva();
        // Sola, únicamente cuando no se nota: apagada y con el panel cerrado.
        if self.nueva.is_some() && !self.motor.encendido() && self.ventana.is_none() && !nueva::con_paquete() {
            self.poner_nueva();
        }

        // Apagada, cerrada y sin programas que vigilar no hay nada que hacer: a dormir del todo.
        let pronto = (self.motor.encendido() || vigila || self.ventana.is_some())
            .then(|| Instant::now() + Duration::from_secs(self.motor.espera(sistema::ahora())));
        let busqueda = self.busqueda.filter(|_| self.busca());
        bucle.set_control_flow(match pronto.into_iter().chain(busqueda).min() {
            Some(cuando) => ControlFlow::WaitUntil(cuando),
            None => ControlFlow::Wait,
        });
    }

    fn busca(&self) -> bool {
        self.panel.actualizar && self.panel.actualizable && self.nueva.is_none()
    }

    /// Si toca, busca en otro hilo: la app no se para mientras tanto.
    fn buscar_nueva(&mut self) {
        if !self.busca() || self.busqueda.is_none_or(|cuando| cuando > Instant::now()) {
            return;
        }
        self.busqueda = None;
        let avisos = self.avisos.clone();
        std::thread::spawn(move || {
            // Sin conexión no pasa nada: ya se buscará a la próxima.
            let _ = avisos.send_event(Aviso::Buscado(nueva::buscar().ok().flatten()));
        });
    }

    /// En otro hilo, porque puede quedarse esperando a que se escriba la contraseña.
    fn poner_nueva(&mut self) {
        let Some(lista) = self.nueva.take() else { return };
        self.panel.nueva = None;
        self.busqueda = None;
        let avisos = self.avisos.clone();
        std::thread::spawn(move || {
            let _ = avisos.send_event(Aviso::Puesta(nueva::poner(&lista).map_err(|_| lista)));
        });
    }

    fn guardar(&self) {
        let guardado = Guardado {
            ajustes: self.motor.ajustes.clone(),
            duracion: self.panel.duracion,
            actualizar: self.panel.actualizar,
        };
        // Si no se puede escribir, esta vez funciona igual; solo no se recuerda.
        let _ = ajustes::guardar(&guardado);
    }

    fn crear_bandeja(&mut self) -> Result<(), Box<dyn Error>> {
        let alternar = MenuItem::new("Encender o apagar", true, None);
        let alargar = MenuItem::new("+15 min", true, None);
        let ajustes = MenuItem::new("Ajustes", true, None);
        let salir = MenuItem::new("Cerrar la app", true, None);
        let menu = Menu::new();
        menu.append_items(&[&alternar, &alargar, &ajustes, &PredefinedMenuItem::separator(), &salir])?;
        let icono = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip(vela::NOMBRE)
            .build()?;
        self.bandeja = Some(Bandeja { icono, alternar, alargar, ajustes, salir, puesto: None });
        Ok(())
    }

    fn dibujo(&self, que: Icono) -> Result<Icon, tray_icon::BadIcon> {
        const LADO: u32 = 48;
        Icon::from_rgba(icono(que, LADO, MAC), LADO, LADO)
    }

    fn poner_bandeja(&mut self) {
        let que = match (self.motor.encendido(), self.motor.en_pausa()) {
            (false, _) => Icono::Apagado,
            (true, false) => Icono::Encendido,
            (true, true) => Icono::Pausa,
        };
        let resto = self.motor.resto(sistema::ahora());
        let frase = match (que, self.motor.fin(), self.motor.programa()) {
            (Icono::Apagado, ..) => "Apagado".to_string(),
            (Icono::Pausa, ..) => "En pausa por la batería".to_string(),
            (_, Some(Fin::Momento(_)), _) => {
                let hora = sistema::ahora_del_dia() + resto.unwrap_or(0);
                format!("Despierto hasta las {}", tiempo::escribir_hora(hora))
            }
            (_, None, Some(programa)) => format!("Despierto mientras esté abierto {programa}"),
            _ => "Despierto sin límite".to_string(),
        };
        // El tiempo junto al icono solo cabe en la barra de menús del Mac.
        let junto = match resto {
            Some(resto) if MAC => tiempo::escribir_resto(resto),
            _ => String::new(),
        };
        let nuevo = (que, frase, junto);
        if self.bandeja.as_ref().is_none_or(|b| b.puesto.as_ref() == Some(&nuevo)) {
            return;
        }
        let dibujo = self.dibujo(que).ok();
        let Some(bandeja) = &mut self.bandeja else { return };
        if bandeja.puesto.as_ref().is_none_or(|p| p.0 != que) {
            // En el Mac el sistema lo tiñe según la barra de menús.
            #[cfg(target_os = "macos")]
            let _ = bandeja.icono.set_icon_templated(dibujo);
            #[cfg(not(target_os = "macos"))]
            let _ = bandeja.icono.set_icon(dibujo);
        }
        let _ = bandeja.icono.set_tooltip(Some(&nuevo.1));
        if MAC {
            bandeja.icono.set_title(Some(&nuevo.2));
        }
        bandeja.puesto = Some(nuevo);
    }

    fn poner_atajo(&mut self) {
        // En Wayland los atajos de todo el sistema los pone el escritorio, no los programas.
        if cfg!(target_os = "linux") && std::env::var_os("WAYLAND_DISPLAY").is_some() {
            self.panel.atajo = false;
            return;
        }
        let teclas = if MAC { Modifiers::ALT | Modifiers::META } else { Modifiers::ALT | Modifiers::CONTROL };
        self.atajos =
            GlobalHotKeyManager::new().and_then(|m| m.register(HotKey::new(Some(teclas), Code::KeyZ)).map(|()| m)).ok();
        self.panel.atajo = self.atajos.is_some();
    }

    fn abrir(&mut self, bucle: &ActiveEventLoop, pagina: Pagina, junto_a: Option<Rect>) {
        if self.ventana.is_none() {
            self.panel.recoger();
            self.panel.arranque = arranque::puesto();
            let junto_a = junto_a.or_else(|| self.bandeja.as_ref().and_then(|b| b.icono.rect()));
            match crear_ventana(bucle, junto_a.filter(|r| r.size.width > 0)) {
                Ok(ventana) => self.ventana = Some(ventana),
                Err(error) => {
                    self.error = Some(error.to_string());
                    return;
                }
            }
        }
        if pagina != Pagina::Inicio {
            self.hacer(bucle, &Accion::IrA(pagina));
        }
        self.poner_al_dia(bucle);
        // Primero se dibuja y luego se enseña, para que no parpadee en blanco.
        self.dibujar();
        if let Some(v) = &self.ventana {
            v.ventana.set_visible(true);
            v.ventana.focus_window();
        }
    }

    fn cerrar(&mut self, bucle: &ActiveEventLoop) {
        if self.ventana.take().is_some() {
            self.cerrada = Some(Instant::now());
        }
        // Sin icono en la bandeja no habría forma de volver a ella.
        if self.bandeja.is_none() {
            bucle.exit();
        }
        self.poner_al_dia(bucle);
    }

    fn dibujar(&mut self) {
        let fuera = self.fuera();
        let Some(v) = &mut self.ventana else { return };
        let medida = v.ventana.inner_size();
        let (Some(ancho), Some(alto)) = (NonZeroU32::new(medida.width), NonZeroU32::new(medida.height)) else {
            return;
        };
        let escala = v.ventana.scale_factor() as f32;
        let Some(mut lienzo) = Lienzo::nuevo(medida.width, medida.height, escala, &self.letras) else { return };
        v.zonas = self.panel.pintar(&mut lienzo, &self.motor, &fuera);
        if v.superficie.resize(ancho, alto).is_err() {
            return;
        }
        if let Ok(mut puntos) = v.superficie.buffer_mut() {
            for (punto, p) in puntos.iter_mut().zip(lienzo.imagen.pixels()) {
                *punto = u32::from_be_bytes([0, p.red(), p.green(), p.blue()]);
            }
            v.ventana.pre_present_notify();
            let _ = puntos.present();
        }
    }

    fn hacer(&mut self, bucle: &ActiveEventLoop, accion: &Accion) {
        let fuera = self.fuera();
        match self.panel.hacer(accion, &mut self.motor, &fuera) {
            Some(Efecto::Guardar) => self.guardar(),
            Some(Efecto::Actualizarse) => {
                self.guardar();
                if self.busqueda.is_some() {
                    self.busqueda = Some(Instant::now());
                }
                if !self.panel.actualizar {
                    self.nueva = None;
                    self.panel.nueva = None;
                }
            }
            Some(Efecto::PonerNueva) => {
                self.poner_nueva();
                if nueva::con_paquete() {
                    // Que el panel no tape la ventana de la contraseña.
                    if let Some(v) = &self.ventana {
                        v.ventana.set_window_level(WindowLevel::Normal);
                    }
                    if self.bandeja.is_some() {
                        self.cerrar(bucle);
                    }
                }
            }
            Some(Efecto::Arranque(si)) => {
                let _ = arranque::poner(si);
                // Se enseña lo que ha quedado de verdad.
                self.panel.arranque = arranque::puesto();
            }
            Some(Efecto::MirarProgramas) => {
                self.panel.poner_programas(sistema::programas_a_la_vista(), &self.motor);
            }
            Some(Efecto::Salir) => bucle.exit(),
            None => {}
        }
        self.poner_al_dia(bucle);
    }

    fn zona_bajo_el_raton(&self) -> Option<Accion> {
        let v = self.ventana.as_ref()?;
        let (x, y) = v.raton;
        v.zonas.iter().find(|z| z.caja.contiene(x, y)).map(|z| z.accion.clone())
    }

    fn mover_raton(&mut self, bucle: &ActiveEventLoop, donde: PhysicalPosition<f64>) {
        let Some(v) = &mut self.ventana else { return };
        let escala = v.ventana.scale_factor();
        v.raton = ((donde.x / escala) as f32, (donde.y / escala) as f32);
        let arrastra = v.arrastra;
        let encima = self.zona_bajo_el_raton();
        if self.panel.encima == encima {
            return;
        }
        self.panel.encima = encima.clone();
        if let Some(v) = &self.ventana {
            v.ventana.set_cursor(if encima.is_some() { CursorIcon::Pointer } else { CursorIcon::Default });
            v.ventana.request_redraw();
        }
        if let (true, Some(raya @ Accion::Raya(_))) = (arrastra, &encima) {
            self.hacer(bucle, raya);
        }
    }

    fn pulsar(&mut self, bucle: &ActiveEventLoop, estado: ElementState) {
        let accion = self.zona_bajo_el_raton();
        let Some(v) = &mut self.ventana else { return };
        v.arrastra = estado.is_pressed() && matches!(accion, Some(Accion::Raya(_)));
        self.panel.foco = None;
        if let (true, Some(accion)) = (estado.is_pressed(), accion) {
            self.hacer(bucle, &accion);
        }
    }

    fn rueda(&mut self, bucle: &ActiveEventLoop, cuanto: MouseScrollDelta) {
        let sube = match cuanto {
            MouseScrollDelta::LineDelta(_, y) => y,
            MouseScrollDelta::PixelDelta(p) => p.y as f32 / 20.0,
        };
        if self.panel.pagina == Pagina::Hora && sube.abs() >= 0.5 {
            self.hacer(bucle, &Accion::MoverHora(if sube > 0.0 { 5 } else { -5 }));
        }
    }

    fn tecla(&mut self, bucle: &ActiveEventLoop, tecla: &Key) {
        // ⌘ en el Mac, Ctrl en los demás.
        let orden = if MAC { self.teclas.super_key() } else { self.teclas.control_key() };
        match tecla {
            Key::Character(letra) if orden => match letra.to_lowercase().as_str() {
                "q" => bucle.exit(),
                "w" => self.cerrar(bucle),
                "," => self.hacer(bucle, &Accion::IrA(Pagina::Ajustes)),
                _ => {}
            },
            Key::Named(NamedKey::Escape) => {
                if self.panel.pagina == Pagina::Inicio {
                    self.cerrar(bucle);
                } else {
                    self.hacer(bucle, &Accion::IrA(Pagina::Inicio));
                }
            }
            Key::Named(NamedKey::Tab) => {
                if let Some(v) = &self.ventana {
                    self.panel.mover_foco(&v.zonas, self.teclas.shift_key());
                    v.ventana.request_redraw();
                }
            }
            Key::Named(NamedKey::Enter | NamedKey::Space) => {
                // Sin nada marcado: el interruptor, o «listo» al elegir la hora.
                let accion = self.panel.foco.clone().or(match self.panel.pagina {
                    Pagina::Inicio => Some(Accion::Alternar),
                    Pagina::Hora => Some(Accion::PonerHora),
                    Pagina::Ajustes => None,
                });
                if let Some(accion) = accion {
                    self.hacer(bucle, &accion);
                }
            }
            _ => {}
        }
    }
}

fn crear_ventana(bucle: &ActiveEventLoop, junto_a: Option<Rect>) -> Result<Ventana, Box<dyn Error>> {
    let medida = LogicalSize::new(vela::panel::ANCHO as f64, vela::panel::ALTO as f64);
    let atributos = Window::default_attributes()
        .with_title(vela::NOMBRE)
        .with_inner_size(medida)
        .with_resizable(false)
        .with_window_level(WindowLevel::AlwaysOnTop)
        .with_visible(false);

    #[cfg(windows)]
    let atributos = {
        use winit::platform::windows::{Color, CornerPreference, WindowAttributesExtWindows};
        atributos
            .with_decorations(false)
            .with_skip_taskbar(true)
            .with_undecorated_shadow(true)
            .with_corner_preference(CornerPreference::Round)
            .with_border_color(Some(Color::from_rgb(0x1f, 0x24, 0x2b)))
    };
    // Con la barra de título invisible, el Mac redondea las esquinas él solo.
    #[cfg(target_os = "macos")]
    let atributos = {
        use winit::platform::macos::WindowAttributesExtMacOS;
        atributos
            .with_titlebar_transparent(true)
            .with_title_hidden(true)
            .with_titlebar_buttons_hidden(true)
            .with_fullsize_content_view(true)
    };
    #[cfg(target_os = "linux")]
    let atributos = {
        use winit::platform::wayland::WindowAttributesExtWayland;
        use winit::platform::x11::{WindowAttributesExtX11, WindowType};
        let atributos = WindowAttributesExtX11::with_name(atributos, "vela", "vela");
        WindowAttributesExtWayland::with_name(atributos, "vela", "vela")
            .with_decorations(false)
            .with_x11_window_type(vec![WindowType::Utility])
    };

    let ventana = Rc::new(bucle.create_window(atributos)?);
    // En Wayland decide el escritorio, y esto no hace nada.
    if let Some(sitio) = sitio(&ventana, junto_a) {
        ventana.set_outer_position(sitio);
    }
    let contexto = softbuffer::Context::new(ventana.clone())?;
    let superficie = softbuffer::Surface::new(&contexto, ventana.clone())?;
    Ok(Ventana { ventana, superficie, zonas: Vec::new(), raton: (-1.0, -1.0), arrastra: false, atendida: false })
}

/// Pegado al icono; si no se sabe dónde está, en la esquina donde suele estar.
fn sitio(ventana: &Window, junto_a: Option<Rect>) -> Option<PhysicalPosition<i32>> {
    let centro = junto_a.map(|r| (r.position.x + r.size.width as f64 / 2.0, r.position.y + r.size.height as f64 / 2.0));
    let pantalla = ventana
        .available_monitors()
        .find(|m| {
            centro.is_some_and(|(x, y)| {
                let (p, t) = (m.position(), m.size());
                x >= p.x as f64
                    && x < p.x as f64 + t.width as f64
                    && y >= p.y as f64
                    && y < p.y as f64 + t.height as f64
            })
        })
        .or_else(|| ventana.primary_monitor())
        .or_else(|| ventana.available_monitors().next())?;
    let (origen, total) = (pantalla.position(), pantalla.size());
    let pantalla_entera = [origen.x as f64, origen.y as f64, total.width as f64, total.height as f64];
    let icono = junto_a.map(|r| [r.position.x, r.position.y, r.size.width as f64, r.size.height as f64]);
    let (x, y) = esquina(pantalla_entera, pantalla.scale_factor(), icono, std::env::consts::OS);
    Some(PhysicalPosition::new(x as i32, y as i32))
}

/// Dónde va la esquina del panel. La pantalla y el icono, como `[x, y, ancho, alto]`.
fn esquina([px, py, pw, ph]: [f64; 4], escala: f64, icono: Option<[f64; 4]>, sistema: &str) -> (f64, f64) {
    let (w, h) = (vela::panel::ANCHO as f64 * escala, vela::panel::ALTO as f64 * escala);
    let aire = AIRE * escala;
    let abajo = |[_, y, _, alto]: [f64; 4]| y + alto / 2.0 > py + ph / 2.0;
    // Recién abierta, el Mac aún no ha puesto el icono en la barra y dice que está abajo del todo.
    let (x, y) = match icono.filter(|&i| sistema != "macos" || !abajo(i)) {
        Some(i) => {
            let [x, y, ancho, alto] = i;
            (x + ancho / 2.0 - w / 2.0, if abajo(i) { y - h - aire } else { y + alto + aire })
        }
        None if sistema == "windows" => (px + pw - w - aire, py + ph - h - aire - 48.0 * escala),
        None => (px + pw - w - aire, py + aire + 32.0 * escala),
    };
    let x = x.clamp(px + aire, (px + pw - w - aire).max(px + aire));
    let y = y.clamp(py + aire, (py + ph - h - aire).max(py + aire));
    (x, y)
}

impl ApplicationHandler<Aviso> for App {
    fn new_events(&mut self, bucle: &ActiveEventLoop, causa: StartCause) {
        match causa {
            StartCause::Init => {
                if let Err(error) = self.crear_bandeja() {
                    eprintln!("Sin icono en la bandeja: {error}");
                    self.abrir_al_empezar = true;
                }
                self.poner_atajo();
                self.poner_al_dia(bucle);
            }
            StartCause::ResumeTimeReached { .. } => self.poner_al_dia(bucle),
            _ => {}
        }
    }

    fn resumed(&mut self, bucle: &ActiveEventLoop) {
        if std::mem::take(&mut self.abrir_al_empezar) {
            self.abrir(bucle, Pagina::Inicio, None);
        }
    }

    fn user_event(&mut self, bucle: &ActiveEventLoop, aviso: Aviso) {
        match aviso {
            Aviso::Bandeja(TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                rect,
                ..
            }) => {
                let recien = self.cerrada.is_some_and(|c| c.elapsed() < Duration::from_millis(300));
                if self.ventana.is_some() {
                    self.cerrar(bucle);
                } else if !recien {
                    self.abrir(bucle, Pagina::Inicio, Some(rect));
                }
            }
            Aviso::Bandeja(_) => {}
            Aviso::Atajo => self.hacer(bucle, &Accion::Alternar),
            Aviso::Abrir => self.abrir(bucle, Pagina::Inicio, None),
            Aviso::Buscado(lista) => {
                self.busqueda = Some(Instant::now() + ENTRE_BUSQUEDAS);
                // Mientras se descargaba, puede haber dicho que no quiere.
                self.nueva = lista.filter(|_| self.panel.actualizar);
                self.panel.nueva = self.nueva.as_ref().map(|l| l.version.clone());
                self.poner_al_dia(bucle);
            }
            Aviso::Puesta(Ok(())) => {
                self.renacer = true;
                bucle.exit();
            }
            Aviso::Puesta(Err(lista)) => {
                self.busqueda = Some(Instant::now() + ENTRE_BUSQUEDAS);
                // Si ha cancelado la contraseña, que pueda volver a pulsarlo.
                if nueva::con_paquete() && self.panel.actualizar {
                    self.panel.nueva = Some(lista.version.clone());
                    self.nueva = Some(lista);
                }
                self.poner_al_dia(bucle);
            }
            Aviso::Menu(menu) => {
                let Some(b) = &self.bandeja else { return };
                if menu.id == *b.alternar.id() {
                    self.hacer(bucle, &Accion::Alternar);
                } else if menu.id == *b.alargar.id() {
                    self.hacer(bucle, &Accion::Alargar);
                } else if menu.id == *b.ajustes.id() {
                    self.abrir(bucle, Pagina::Ajustes, None);
                } else if menu.id == *b.salir.id() {
                    bucle.exit();
                }
            }
        }
    }

    fn window_event(&mut self, bucle: &ActiveEventLoop, cual: WindowId, suceso: WindowEvent) {
        if self.ventana.as_ref().is_none_or(|v| v.ventana.id() != cual) {
            return;
        }
        match suceso {
            WindowEvent::RedrawRequested => self.dibujar(),
            WindowEvent::CloseRequested => self.cerrar(bucle),
            WindowEvent::Focused(true) => {
                if let Some(v) = &mut self.ventana {
                    v.atendida = true;
                }
            }
            WindowEvent::Focused(false) => {
                // Sin bandeja se queda abierta: cerrarla sería cerrar la app.
                if self.bandeja.is_some() && self.ventana.as_ref().is_some_and(|v| v.atendida) {
                    self.cerrar(bucle);
                }
            }
            WindowEvent::ModifiersChanged(teclas) => self.teclas = teclas.state(),
            WindowEvent::CursorMoved { position, .. } => self.mover_raton(bucle, position),
            // El sitio no se olvida: si el ratón vuelve al mismo punto, no llega ningún movimiento y se
            // perdería el siguiente clic.
            WindowEvent::CursorLeft { .. } => {
                self.panel.encima = None;
                if let Some(v) = &self.ventana {
                    v.ventana.request_redraw();
                }
            }
            WindowEvent::CursorEntered { .. } => {
                self.panel.encima = self.zona_bajo_el_raton();
                if let Some(v) = &self.ventana {
                    v.ventana.request_redraw();
                }
            }
            WindowEvent::MouseInput { state, button: winit::event::MouseButton::Left, .. } => self.pulsar(bucle, state),
            WindowEvent::MouseWheel { delta, .. } => self.rueda(bucle, delta),
            WindowEvent::KeyboardInput { event, .. } if event.state.is_pressed() && !event.repeat => {
                self.tecla(bucle, &event.logical_key)
            }
            WindowEvent::ScaleFactorChanged { .. } | WindowEvent::Resized(_) => {
                if let Some(v) = &self.ventana {
                    v.ventana.request_redraw();
                }
            }
            _ => {}
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let argumentos: Vec<String> = std::env::args().skip(1).collect();
    if argumentos.iter().any(|a| a == "--version") {
        println!("{}", nueva::presentacion(nueva::VERSION));
        return Ok(());
    }

    #[allow(unused_mut)]
    let mut constructor = EventLoop::<Aviso>::with_user_event();
    // Vive en la barra de menús, sin icono en el Dock.
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        constructor.with_activation_policy(ActivationPolicy::Accessory);
    }
    let bucle = constructor.build()?;
    let avisos = bucle.create_proxy();
    let de_otra = avisos.clone();
    let Turno::Primera(turno) = unica::pedir_turno(move || drop(de_otra.send_event(Aviso::Abrir))) else {
        return Ok(());
    };
    let de_bandeja = avisos.clone();
    TrayIconEvent::set_event_handler(Some(move |e| drop(de_bandeja.send_event(Aviso::Bandeja(e)))));
    let de_menu = avisos.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |e| drop(de_menu.send_event(Aviso::Menu(e))))));
    let de_atajo = avisos.clone();
    GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
        if e.state() == HotKeyState::Pressed {
            let _ = de_atajo.send_event(Aviso::Atajo);
        }
    }));

    // Se apunta ahora: al cambiar de versión, el sistema puede dar el nombre de la vieja.
    let programa = std::env::current_exe();
    nueva::limpiar();
    #[cfg(windows)]
    nueva::anotar_version();
    let guardado = ajustes::leer();
    let mut motor = Motor::nuevo(guardado.ajustes);
    match argumentos.iter().find_map(|a| a.strip_prefix(SEGUIR)) {
        Some("siempre") => motor.encender(Fin::SinLimite),
        Some(fin) => {
            if let Ok(fin) = fin.parse() {
                motor.encender(Fin::Momento(fin));
            }
        }
        None => {}
    }
    let mut panel = Panel::nuevo(guardado.duracion);
    panel.actualizar = guardado.actualizar;
    panel.actualizable = nueva::se_puede();
    let mut app = App {
        motor,
        panel,
        despertador: Despertador::nuevo("Lo has pedido desde Vela").map_err(|e| e.to_string()),
        error: None,
        letras: Letras::cargar(),
        bandeja: None,
        atajos: None,
        ventana: None,
        cerrada: None,
        teclas: ModifiersState::empty(),
        enchufado: false,
        abrir_al_empezar: !argumentos.iter().any(|a| a == arranque::OCULTA),
        avisos,
        nueva: None,
        busqueda: Some(Instant::now() + PRIMERA_BUSQUEDA),
        renacer: false,
    };
    bucle.run_app(&mut app)?;

    if app.renacer {
        let seguir = app.motor.fin().map(|fin| match fin {
            Fin::SinLimite => format!("{SEGUIR}siempre"),
            Fin::Momento(fin) => format!("{SEGUIR}{fin}"),
        });
        // Primero se suelta todo, para que la nueva encuentre el sitio libre.
        drop(app);
        drop(turno);
        std::process::Command::new(programa?).arg(arranque::OCULTA).args(seguir).spawn()?;
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_panel_sale_junto_al_icono_y_dentro_de_la_pantalla() {
        let pantalla = [0.0, 0.0, 1920.0, 1080.0];
        // Barra de tareas abajo, y barra de menús arriba.
        assert_eq!(esquina(pantalla, 1.0, Some([1600.0, 1040.0, 24.0, 40.0]), "windows"), (1432.0, 482.0));
        assert_eq!(esquina(pantalla, 1.0, Some([1500.0, 0.0, 30.0, 24.0]), "macos"), (1335.0, 34.0));
        // El Mac, antes de colocar el icono: a la esquina de arriba, no abajo a la izquierda.
        assert_eq!(esquina(pantalla, 1.0, Some([0.0, 1056.0, 30.0, 24.0]), "macos"), (1550.0, 42.0));
        assert_eq!(esquina(pantalla, 1.0, None, "linux"), (1550.0, 42.0));
        assert_eq!(esquina(pantalla, 1.0, None, "windows"), (1550.0, 474.0));
        // Segunda pantalla, a la izquierda y al doble de tamaño, con el icono pegado al borde.
        let (x, y) = esquina([-2880.0, 0.0, 2880.0, 1800.0], 2.0, Some([-40.0, 0.0, 40.0, 48.0]), "macos");
        assert_eq!((x, y), (-740.0, 68.0));
    }
}
