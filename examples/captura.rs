//! Retratos del panel sin abrir ninguna ventana: `cargo run --example captura -- <carpeta>`.

use std::path::Path;
use vela::motor::{Ajustes, Energia, Entorno, Modo, Motor};
use vela::panel::{icono, Accion, Fuera, Icono, Letras, Lienzo, Pagina, Panel, ALTO, ANCHO};

fn main() {
    let carpeta = std::env::args().nth(1).expect("falta la carpeta");
    let letras = Letras::cargar();
    let escala = 2.0;
    let mut fuera = Fuera {
        ahora: 1_000_000,
        del_dia: 19 * 3600 + 26 * 60,
        energia: Energia { bateria: Some(64), enchufado: true },
        corta: true,
        error: None,
    };
    let guardar = |nombre: &str, panel: &Panel, motor: &Motor, fuera: &Fuera| {
        let (w, h) = ((ANCHO * escala) as u32, (ALTO * escala) as u32);
        let mut l = Lienzo::nuevo(w, h, escala, &letras).unwrap();
        panel.pintar(&mut l, motor, fuera);
        l.imagen.save_png(Path::new(&carpeta).join(format!("{nombre}.png"))).unwrap();
    };

    let mut motor = Motor::nuevo(Ajustes { modo: Modo::Oled, ..Ajustes::default() });
    let mut panel = Panel::nuevo(Some(7200));
    panel.mac = false;
    guardar("apagado", &panel, &motor, &fuera);
    panel.hacer(&Accion::Durar(7200), &mut motor, &fuera);
    guardar("encendido", &panel, &motor, &fuera);
    panel.nueva = Some("0.2.0".into());
    guardar("nueva", &panel, &motor, &fuera);
    panel.nueva = None;
    fuera.energia.enchufado = false;
    guardar("aviso", &panel, &motor, &fuera);
    fuera.energia.bateria = Some(18);
    motor.paso(&Entorno { ahora: fuera.ahora, energia: fuera.energia, programas: vec![] });
    guardar("pausa", &panel, &motor, &fuera);
    panel.hacer(&Accion::IrA(Pagina::Hora), &mut motor, &fuera);
    guardar("hora", &panel, &motor, &fuera);
    motor.ajustes.programas = vec!["zoom".into(), "obs64".into()];
    panel.hacer(&Accion::IrA(Pagina::Ajustes), &mut motor, &fuera);
    let abiertos = ["msedge", "code", "spotify", "blender", "steam"].map(String::from).to_vec();
    panel.poner_programas(abiertos, &motor);
    guardar("ajustes", &panel, &motor, &fuera);
    panel.mac = true;
    guardar("ajustes-mac", &panel, &motor, &fuera);

    // Los iconos, a tamaño real y ampliados, sobre barra clara y oscura.
    let mut hoja = Lienzo::nuevo(420, 140, 1.0, &letras).unwrap();
    hoja.fondo(0xeef2f6);
    hoja.relleno(vela::panel::caja(210.0, 0.0, 210.0, 140.0), 0.0, 0x1c1f24);
    for (i, que) in [Icono::Apagado, Icono::Encendido, Icono::Pausa].into_iter().enumerate() {
        for lado_barra in 0..2 {
            for (lado, y) in [(48u32, 16), (24, 84)] {
                let puntos = icono(que, lado, false);
                let imagen = tiny_skia::Pixmap::from_vec(
                    puntos
                        .chunks(4)
                        .flat_map(|p| {
                            let c = tiny_skia::ColorU8::from_rgba(p[0], p[1], p[2], p[3]).premultiply();
                            [c.red(), c.green(), c.blue(), c.alpha()]
                        })
                        .collect(),
                    tiny_skia::IntSize::from_wh(lado, lado).unwrap(),
                )
                .unwrap();
                hoja.imagen.draw_pixmap(
                    16 + 64 * i as i32 + 210 * lado_barra,
                    y,
                    imagen.as_ref(),
                    &tiny_skia::PixmapPaint::default(),
                    tiny_skia::Transform::identity(),
                    None,
                );
            }
        }
    }
    hoja.imagen.save_png(Path::new(&carpeta).join("iconos.png")).unwrap();
}
