//! Capa de tinta: las líneas ya terminadas, dibujadas una vez en una imagen.
//!
//! La GPU de equipos modestos no puede con cientos de trazos por cuadro (15
//! fps con 400 en una Intel HD 3000). La imagen se prepara en segundo plano;
//! mientras tanto se usa la anterior, estirada si cambió el zoom.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{Bounds, Pixels, Point, RenderImage, Window, px, size};
use nucleo::documento::{Caja, Objeto, Tramo};
use nucleo::vista::Vista;
use tiny_skia::{LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

/// Lo que se dibuja más allá de la ventana por cada lado, en píxeles.
const MARGEN: f64 = 256.0;
/// Con este margen restante se rehace: da tiempo antes de que falte dibujo.
const RESERVA: f64 = 96.0;
/// Calma tras el último zoom antes de rehacer.
const CALMA: Duration = Duration::from_millis(120);

#[derive(Default)]
pub struct Capa {
    hecha: Option<Hecha>,
    en_curso: bool,
    /// Para qué modo se dibuja.
    oscuro: bool,
    /// Imágenes que ya no se usan; se sueltan al dibujar, que es cuando hay ventana.
    viejas: Vec<Arc<RenderImage>>,
    escala: Option<(f64, Instant)>,
    /// Milisegundos de cada vez que se rehízo.
    pub tiempos: Vec<f32>,
}

struct Hecha {
    imagen: Arc<RenderImage>,
    encargo: Encargo,
    contiene: HashSet<usize>,
}

/// Todo lo necesario para dibujar la capa en otro hilo.
#[derive(Clone)]
pub struct Encargo {
    pub objetos: Vec<Arc<Objeto>>,
    pub vista: Vista,
    pub factor: f32,
    pub oscuro: bool,
}

pub enum Falta {
    Nada,
    Rehacer(Encargo),
    /// Volver a preguntar pasado ese tiempo.
    Esperar(Duration),
}

/// La imagen y dónde va, en píxeles de la ventana.
pub struct Puesta {
    imagen: Arc<RenderImage>,
    x: f64,
    y: f64,
    ancho: f64,
    alto: f64,
}

fn clave(o: &Arc<Objeto>) -> usize {
    Arc::as_ptr(o) as usize
}

impl Capa {
    /// Decide si hay que rehacerla para mostrar `objetos` en esta vista.
    pub fn revisa(&mut self, objetos: Vec<Arc<Objeto>>, v: &Vista, factor: f32, oscuro: bool) -> Falta {
        let ahora = Instant::now();
        if self.oscuro != oscuro {
            // La tinta de un modo no se lee en el otro: mejor suelta que mal pintada.
            self.oscuro = oscuro;
            self.viejas.extend(self.hecha.take().map(|h| h.imagen));
        }
        if self.escala.is_none_or(|(e, _)| e != v.escala) {
            self.escala = Some((v.escala, ahora));
        }
        if objetos.is_empty() {
            self.viejas.extend(self.hecha.take().map(|h| h.imagen));
            return Falta::Nada;
        }
        if self.en_curso {
            return Falta::Nada;
        }
        if let Some(h) = &self.hecha {
            let b = &h.encargo.vista;
            let mismos = h.encargo.objetos.len() == objetos.len() && h.encargo.objetos.iter().zip(&objetos).all(|(a, b)| Arc::ptr_eq(a, b));
            let mismo_marco = b.ancho == v.ancho && b.alto == v.alto && h.encargo.factor == factor;
            let (dx, dy) = ((b.centro.0 - v.centro.0) * v.escala, (b.centro.1 - v.centro.1) * v.escala);
            let cerca = dx.abs().max(dy.abs()) <= MARGEN - RESERVA;
            if mismos && mismo_marco && b.escala == v.escala && cerca {
                return Falta::Nada;
            }
            let quieta = self.escala.map_or(CALMA, |(_, t)| ahora - t);
            if mismos && mismo_marco && b.escala != v.escala && quieta < CALMA && (0.5..2.0).contains(&(v.escala / b.escala)) {
                return Falta::Esperar(CALMA - quieta);
            }
        }
        self.en_curso = true;
        Falta::Rehacer(Encargo { objetos, vista: *v, factor, oscuro })
    }

    pub fn recibe(&mut self, encargo: Encargo, imagen: Option<Arc<RenderImage>>, tardo: Duration) {
        self.en_curso = false;
        self.tiempos.push(tardo.as_secs_f32() * 1000.0);
        // Si mientras tanto cambió el modo, ya no sirve.
        if let Some(imagen) = imagen.filter(|_| encargo.oscuro == self.oscuro) {
            let contiene = encargo.objetos.iter().map(clave).collect();
            self.viejas.extend(self.hecha.replace(Hecha { imagen, encargo, contiene }).map(|h| h.imagen));
        }
    }

    pub fn contiene(&self, o: &Arc<Objeto>) -> bool {
        self.hecha.as_ref().is_some_and(|h| h.contiene.contains(&clave(o)))
    }

    pub fn puesta(&self, v: &Vista) -> Option<Puesta> {
        let h = self.hecha.as_ref()?;
        let b = &h.encargo.vista;
        let (x0, y0) = b.a_mundo(-MARGEN, -MARGEN);
        let (x, y) = v.a_pantalla(x0, y0);
        let k = v.escala / b.escala;
        Some(Puesta { imagen: h.imagen.clone(), x, y, ancho: (b.ancho + 2.0 * MARGEN) * k, alto: (b.alto + 2.0 * MARGEN) * k })
    }

    pub fn suelta_viejas(&mut self, window: &mut Window) {
        for i in self.viejas.drain(..) {
            let _ = window.drop_image(i);
        }
    }
}

pub fn pinta(c: &Puesta, origen: Point<Pixels>, window: &mut Window) {
    let b = Bounds { origin: crate::pinta::pt(origen, c.x, c.y), size: size(px(c.ancho as f32), px(c.alto as f32)) };
    let _ = window.paint_image(b, b, Default::default(), c.imagen.clone(), 0, false);
}

/// Dibuja el encargo. No usa nada de la ventana: va en un hilo aparte.
pub fn dibuja(e: &Encargo) -> Option<Arc<RenderImage>> {
    let (v, f) = (&e.vista, e.factor as f64);
    let (w, h) = (((v.ancho + 2.0 * MARGEN) * f).round(), ((v.alto + 2.0 * MARGEN) * f).round());
    let mut lienzo = Pixmap::new(w as u32, h as u32)?;
    let esquinas = [v.a_mundo(-MARGEN, -MARGEN), v.a_mundo(v.ancho + MARGEN, v.alto + MARGEN)];
    let visible = Caja::de_puntos(esquinas)?;
    let p = |q: (f64, f64)| {
        let (x, y) = v.a_pantalla(q.0, q.1);
        (((x + MARGEN) * f) as f32, ((y + MARGEN) * f) as f32)
    };
    for o in &e.objetos {
        if !o.forma.caja(None).is_some_and(|c| c.corta(&visible)) {
            continue;
        }
        let mut b = PathBuilder::new();
        for t in o.forma.camino() {
            match t {
                Tramo::Mueve(a) => b.move_to(p(a).0, p(a).1),
                Tramo::Linea(a) => b.line_to(p(a).0, p(a).1),
                Tramo::Cuad(c, a) => b.quad_to(p(c).0, p(c).1, p(a).0, p(a).1),
            }
        }
        let mut tinta = Paint::default();
        let [_, r, g, a] = crate::tema::de_dibujo(o.color, e.oscuro).to_be_bytes();
        tinta.set_color_rgba8(r, g, a, 0xff);
        let ancho = crate::pinta::ancho_visible(o.forma.grosor().unwrap_or(0.0), v) * e.factor;
        let pluma = Stroke { width: ancho, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
        if let Some(camino) = b.finish() {
            lienzo.stroke_path(&camino, &tinta, &pluma, Transform::identity(), None);
        }
    }
    // tiny-skia da RGBA premultiplicado; GPUI espera BGRA sin premultiplicar.
    let mut datos = lienzo.take();
    for p in datos.chunks_exact_mut(4) {
        match p[3] {
            0 => {}
            255 => p.swap(0, 2),
            a => {
                let q = |c: u8| (c as u32 * 255 / a as u32).min(255) as u8;
                (p[0], p[1], p[2]) = (q(p[2]), q(p[1]), q(p[0]));
            }
        }
    }
    let imagen = image::RgbaImage::from_raw(w as u32, h as u32, datos)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(imagen)])))
}
