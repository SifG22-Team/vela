//! Dibujo a mano: rectángulos y letras sobre una imagen. Las medidas van en puntos.

use tiny_skia::{Color, FillRule, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};
use ttf_parser::{Face, GlyphId, OutlineBuilder, Tag};

static LETRA: &[u8] = include_bytes!("../../recursos/JetBrainsMono.ttf");

/// Ancho de cada letra y alto de las mayúsculas, en proporción al tamaño.
const ANCHO: f32 = 0.6;
const ALTO: f32 = 0.73;

#[derive(Clone, Copy)]
pub enum Peso {
    Fino,
    Normal,
    Medio,
}

#[derive(Clone, Copy)]
pub enum Lado {
    Izquierda,
    Centro,
    Derecha,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caja {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const fn caja(x: f32, y: f32, w: f32, h: f32) -> Caja {
    Caja { x, y, w, h }
}

impl Caja {
    pub fn contiene(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    pub fn centro_y(&self) -> f32 {
        self.y + self.h / 2.0
    }
}

/// La letra, en los tres gruesos que se usan. Se carga una vez.
pub struct Letras([Face<'static>; 3]);

impl Letras {
    pub fn cargar() -> Self {
        Self([300.0, 400.0, 500.0].map(|grueso| {
            let mut cara = Face::parse(LETRA, 0).expect("la letra va dentro del programa");
            cara.set_variation(Tag::from_bytes(b"wght"), grueso);
            cara
        }))
    }
}

pub struct Lienzo<'a> {
    pub imagen: Pixmap,
    letras: &'a Letras,
    escala: f32,
    /// Dónde ha quedado cada texto, para comprobar que nada se pisa.
    pub textos: Vec<(Caja, String)>,
}

struct Trazo<'a> {
    camino: &'a mut PathBuilder,
    x: f32,
    y: f32,
    e: f32,
}

impl OutlineBuilder for Trazo<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.camino.move_to(self.x + x * self.e, self.y - y * self.e);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.camino.line_to(self.x + x * self.e, self.y - y * self.e);
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.camino.quad_to(self.x + a * self.e, self.y - b * self.e, self.x + x * self.e, self.y - y * self.e);
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.camino.cubic_to(
            self.x + a * self.e,
            self.y - b * self.e,
            self.x + c * self.e,
            self.y - d * self.e,
            self.x + x * self.e,
            self.y - y * self.e,
        );
    }
    fn close(&mut self) {
        self.camino.close();
    }
}

fn pintura(color: u32) -> Paint<'static> {
    let mut pintura = Paint::default();
    pintura.set_color(Color::from_rgba8((color >> 16) as u8, (color >> 8) as u8, color as u8, 255));
    pintura.anti_alias = true;
    pintura
}

fn redondo(c: Caja, r: f32) -> Option<Path> {
    let r = r.min(c.w / 2.0).min(c.h / 2.0);
    let (x, y, x2, y2) = (c.x, c.y, c.x + c.w, c.y + c.h);
    let k = r * 0.447_715_3;
    let mut p = PathBuilder::new();
    p.move_to(x + r, y);
    p.line_to(x2 - r, y);
    p.cubic_to(x2 - k, y, x2, y + k, x2, y + r);
    p.line_to(x2, y2 - r);
    p.cubic_to(x2, y2 - k, x2 - k, y2, x2 - r, y2);
    p.line_to(x + r, y2);
    p.cubic_to(x + k, y2, x, y2 - k, x, y2 - r);
    p.line_to(x, y + r);
    p.cubic_to(x, y + k, x + k, y, x + r, y);
    p.close();
    p.finish()
}

/// El interruptor de la bandeja, sobre 100 × 100 y sin fondo. Sin color para el botón, queda un hueco.
pub fn interruptor(que: super::Icono, lado: u32, color: u32, boton: Option<u32>) -> Option<Vec<u8>> {
    const PASTILLA: Caja = caja(2.0, 21.0, 96.0, 58.0);
    const GRUESO: f32 = 9.0;
    let circulo = |x: f32, r: f32| caja(x - r, 50.0 - r, 2.0 * r, 2.0 * r);

    let mut imagen = Pixmap::new(lado, lado)?;
    let escala = Transform::from_scale(lado as f32 / 100.0, lado as f32 / 100.0);
    let mut pintar = |piezas: &[Caja], color: u32| {
        let mut camino = PathBuilder::new();
        for &pieza in piezas {
            camino.push_path(&redondo(pieza, pieza.h.min(pieza.w) / 2.0)?);
        }
        imagen.fill_path(&camino.finish()?, &pintura(color), FillRule::EvenOdd, escala, None);
        Some(())
    };
    match que {
        super::Icono::Encendido => {
            let circulo = circulo(69.0, 20.0);
            pintar(&[PASTILLA, circulo], color)?;
            if let Some(boton) = boton {
                pintar(&[circulo], boton)?;
            }
        }
        super::Icono::Apagado => {
            let Caja { x, y, w, h } = PASTILLA;
            pintar(&[PASTILLA, caja(x + GRUESO, y + GRUESO, w - 2.0 * GRUESO, h - 2.0 * GRUESO)], color)?;
            pintar(&[circulo(31.0, 13.0)], color)?;
        }
        super::Icono::Pausa => {
            pintar(&[PASTILLA, caja(35.0, 34.0, 11.0, 32.0), caja(54.0, 34.0, 11.0, 32.0)], color)?;
        }
    }
    let puntos = imagen.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    });
    Some(puntos.collect())
}

impl<'a> Lienzo<'a> {
    /// `ancho` y `alto` en puntos de pantalla de verdad.
    pub fn nuevo(ancho: u32, alto: u32, escala: f32, letras: &'a Letras) -> Option<Self> {
        Some(Self { imagen: Pixmap::new(ancho, alto)?, letras, escala, textos: Vec::new() })
    }

    pub fn fondo(&mut self, color: u32) {
        self.imagen.fill(Color::from_rgba8((color >> 16) as u8, (color >> 8) as u8, color as u8, 255));
    }

    fn a_escala(&self) -> Transform {
        Transform::from_scale(self.escala, self.escala)
    }

    pub fn relleno(&mut self, c: Caja, radio: f32, color: u32) {
        if let Some(camino) = redondo(c, radio) {
            let escala = self.a_escala();
            self.imagen.fill_path(&camino, &pintura(color), FillRule::Winding, escala, None);
        }
    }

    /// El borde va por dentro, para que no se salga de la caja.
    pub fn borde(&mut self, c: Caja, radio: f32, grueso: f32, color: u32) {
        let m = grueso / 2.0;
        let dentro = caja(c.x + m, c.y + m, c.w - grueso, c.h - grueso);
        if let Some(camino) = redondo(dentro, radio - m) {
            let trazo = Stroke { width: grueso, ..Stroke::default() };
            let escala = self.a_escala();
            self.imagen.stroke_path(&camino, &pintura(color), &trazo, escala, None);
        }
    }

    /// Una línea quebrada, para los dibujos pequeños.
    pub fn linea(&mut self, puntos: &[(f32, f32)], grueso: f32, color: u32) {
        let mut p = PathBuilder::new();
        for (i, (x, y)) in puntos.iter().enumerate() {
            if i == 0 {
                p.move_to(*x, *y);
            } else {
                p.line_to(*x, *y);
            }
        }
        if let Some(camino) = p.finish() {
            let trazo = Stroke { width: grueso, ..Stroke::default() };
            let escala = self.a_escala();
            self.imagen.stroke_path(&camino, &pintura(color), &trazo, escala, None);
        }
    }

    /// Una línea de texto, centrada en vertical en `y` por el alto de las mayúsculas.
    #[allow(clippy::too_many_arguments)]
    pub fn texto(&mut self, x: f32, y: f32, tam: f32, peso: Peso, junto: f32, lado: Lado, color: u32, texto: &str) {
        let cara = &self.letras.0[peso as usize];
        let paso = tam * ANCHO + junto;
        let ancho = paso * texto.chars().count() as f32 - junto;
        let x = match lado {
            Lado::Izquierda => x,
            Lado::Centro => x - ancho / 2.0,
            Lado::Derecha => x - ancho,
        };
        let alto = tam * ALTO;
        let base = y + alto / 2.0;
        let e = tam / cara.units_per_em() as f32;
        let mut camino = PathBuilder::new();
        for (i, letra) in texto.chars().enumerate() {
            let glifo = cara.glyph_index(letra).unwrap_or(GlyphId(0));
            cara.outline_glyph(glifo, &mut Trazo { camino: &mut camino, x: x + paso * i as f32, y: base, e });
        }
        self.textos.push((caja(x, base - alto, ancho, alto), texto.to_string()));
        if let Some(camino) = camino.finish() {
            let escala = self.a_escala();
            self.imagen.fill_path(&camino, &pintura(color), FillRule::Winding, escala, None);
        }
    }
}

/// Si la letra tiene dibujo para todo ese texto.
#[cfg(test)]
pub fn se_puede_escribir(texto: &str) -> bool {
    let cara = Face::parse(LETRA, 0).unwrap();
    texto.chars().all(|c| cara.glyph_index(c).is_some())
}
