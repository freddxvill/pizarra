//! Dibuja lo que calcula el núcleo, en la ventana o en una imagen.

use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

use gpui::{
    App, BorderStyle, Bounds, ContentMask, FillOptions, FillRule, FontStyle, FontWeight, Hsla, LineCap, LineJoin, PathBuilder, PathStyle, Pixels, Point, StrokeOptions, TextAlign,
    TextRun, Window, font, point, px, quad, size,
};
use nucleo::curva::{Punto, traza};
use nucleo::documento::Tramo;
use nucleo::expr::Expr;
use nucleo::formula::{Color, DisplayItem, DisplayList, PathCommand};
use nucleo::grafica::{Grafica, en_latex, es_latex};
use nucleo::texto;
use nucleo::vista::{Vista, etiqueta, marcas};
use ttf_parser::{Face, OutlineBuilder};

use crate::tema::{self, rgb, rgba};

/// Letra de los textos y de la interfaz: la del sistema.
pub const LETRA: &str = ".SystemUIFont";

const FUENTES: &[&str] = &[
    "AMS-Regular", "Caligraphic-Regular", "Caligraphic-Bold", "Fraktur-Regular", "Fraktur-Bold", "Main-Regular", "Main-Bold", "Main-Italic",
    "Main-BoldItalic", "Math-Italic", "Math-BoldItalic", "SansSerif-Regular", "SansSerif-Bold", "SansSerif-Italic", "Script-Regular",
    "Size1-Regular", "Size2-Regular", "Size3-Regular", "Size4-Regular", "Typewriter-Regular",
];

pub fn carga_fuentes(cx: &App) {
    let datos = FUENTES.iter().filter_map(|f| ratex_katex_fonts::ttf_bytes(&format!("KaTeX_{f}.ttf"))).collect();
    if let Err(e) = cx.text_system().add_fonts(datos) {
        eprintln!("no se pudieron cargar las fuentes matemáticas: {e}");
    }
}

/// Las fuentes sin letra «m» (símbolos grandes, ℝ, caligráfica): GPUI no las
/// acepta como fuente de texto, así que sus letras se dibujan por el contorno.
fn sin_texto(fuente: &str) -> Option<&'static Face<'static>> {
    cara(fuente).filter(|c| c.glyph_index('m').is_none())
}

/// Una fuente matemática por su nombre: «Main-Regular».
fn cara(fuente: &str) -> Option<&'static Face<'static>> {
    static F: OnceLock<HashMap<&'static str, Face<'static>>> = OnceLock::new();
    let todas = F.get_or_init(|| {
        let lee = |f: &str| match ratex_katex_fonts::ttf_bytes(&format!("KaTeX_{f}.ttf"))? {
            Cow::Borrowed(b) => Face::parse(b, 0).ok(),
            Cow::Owned(b) => Face::parse(b.leak(), 0).ok(),
        };
        FUENTES.iter().filter_map(|f| Some((*f, lee(f)?))).collect()
    });
    todas.get(fuente)
}

/// El contorno de `c` en una fuente matemática, con su base en `base`. Devuelve
/// lo que avanza, o nada si esa fuente no tiene la letra.
pub fn contorno(fuente: &str, c: char, tam: f32, base: Point<Pixels>, color: Hsla, z: &mut dyn Lienzo) -> Option<f32> {
    let cara = cara(fuente)?;
    let g = cara.glyph_index(c)?;
    let k = tam / cara.units_per_em() as f32;
    // Un espacio no tiene nada que dibujar.
    if cara.glyph_bounding_box(g).is_some() {
        z.figura(None, color, &mut |b| {
            cara.outline_glyph(g, &mut Contorno { b, base, k });
        });
    }
    Some(cara.glyph_hor_advance(g).unwrap_or(0) as f32 * k)
}

/// Pasa de las medidas de una fuente, con la y hacia arriba, a píxeles.
struct Contorno<'a> {
    b: &'a mut dyn OutlineBuilder,
    base: Point<Pixels>,
    k: f32,
}

impl Contorno<'_> {
    fn p(&self, x: f32, y: f32) -> (f32, f32) {
        (f32::from(self.base.x) + x * self.k, f32::from(self.base.y) - y * self.k)
    }
}

impl OutlineBuilder for Contorno<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let p = self.p(x, y);
        self.b.move_to(p.0, p.1);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.p(x, y);
        self.b.line_to(p.0, p.1);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (q, p) = (self.p(x1, y1), self.p(x, y));
        self.b.quad_to(q.0, q.1, p.0, p.1);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (q, s, p) = (self.p(x1, y1), self.p(x2, y2), self.p(x, y));
        self.b.curve_to(q.0, q.1, s.0, s.1, p.0, p.1);
    }
    fn close(&mut self) {
        self.b.close();
    }
}

/// Dónde se dibuja: la ventana o una imagen para compartir. Las dos salen del
/// mismo código, así que se ven igual.
pub trait Lienzo {
    /// Un rectángulo relleno, con las esquinas redondeadas y borde de un píxel si se dice.
    fn caja(&mut self, b: Bounds<Pixels>, radio: f32, fondo: Hsla, borde: Option<Hsla>);
    /// Lo que trace `traza`, relleno o, con `linea`, como línea de ese ancho.
    fn figura(&mut self, linea: Option<f32>, color: Hsla, traza: &mut dyn FnMut(&mut dyn OutlineBuilder));
    /// Una línea de texto con su base en `base`.
    fn letras(&mut self, texto: &str, familia: &str, estilo: &str, tam: f32, base: Point<Pixels>, color: Hsla);
    /// Ancho de una línea de texto normal, en tamaños de letra.
    fn ancho(&self, texto: &str) -> f64;
    /// Dibuja sin salirse de `b`.
    fn dentro(&mut self, b: Bounds<Pixels>, dibuja: &mut dyn FnMut(&mut dyn Lienzo));
}

pub struct Ventana<'a> {
    pub window: &'a mut Window,
    pub cx: &'a mut App,
}

struct Camino(PathBuilder);

impl OutlineBuilder for Camino {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(point(px(x), px(y)));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(point(px(x), px(y)));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.curve_to(point(px(x), px(y)), point(px(x1), px(y1)));
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.cubic_bezier_to(point(px(x), px(y)), point(px(x1), px(y1)), point(px(x2), px(y2)));
    }
    fn close(&mut self) {
        self.0.close();
    }
}

impl Lienzo for Ventana<'_> {
    fn caja(&mut self, b: Bounds<Pixels>, radio: f32, fondo: Hsla, borde: Option<Hsla>) {
        let ancho = px(if borde.is_some() { 1.0 } else { 0.0 });
        self.window.paint_quad(quad(b, px(radio), fondo, ancho, borde.unwrap_or(fondo), BorderStyle::Solid));
    }

    fn figura(&mut self, linea: Option<f32>, color: Hsla, traza: &mut dyn FnMut(&mut dyn OutlineBuilder)) {
        let mut b = Camino(linea.map_or_else(relleno, pluma));
        traza(&mut b);
        if let Ok(camino) = b.0.build() {
            self.window.paint_path(camino, color);
        }
    }

    fn letras(&mut self, texto: &str, familia: &str, estilo: &str, tam: f32, base: Point<Pixels>, color: Hsla) {
        let mut f = font(familia.to_string());
        if estilo.contains("Bold") {
            f.weight = FontWeight::BOLD;
        }
        if estilo.contains("Italic") {
            f.style = FontStyle::Italic;
        }
        let run = TextRun { len: texto.len(), font: f, color, background_color: None, underline: None, strikethrough: None };
        let l = self.window.text_system().shape_line(texto.to_string().into(), px(tam), &[run], None);
        let alto = l.ascent + l.descent;
        let _ = l.paint(point(base.x, base.y - l.ascent), alto, TextAlign::Left, None, self.window, self.cx);
    }

    fn ancho(&self, texto: &str) -> f64 {
        ancho_texto(texto, self.window)
    }

    fn dentro(&mut self, b: Bounds<Pixels>, dibuja: &mut dyn FnMut(&mut dyn Lienzo)) {
        let Self { window, cx } = self;
        window.with_content_mask(Some(ContentMask { bounds: b }), |window| dibuja(&mut Ventana { window, cx }));
    }
}

pub fn pt(origen: Point<Pixels>, x: f64, y: f64) -> Point<Pixels> {
    point(origen.x + px(x as f32), origen.y + px(y as f32))
}

/// Cifras de los ejes, con la letra de las fórmulas.
pub fn cifra(t: &str, tam: f32, base: Point<Pixels>, color: Hsla, z: &mut dyn Lienzo) {
    z.letras(t, "KaTeX_Main", "Regular", tam, base, color);
}

/// Texto normal, de una o varias líneas, con su esquina superior izquierda en `en`.
pub fn texto(t: &str, tam: f32, en: Point<Pixels>, color: Hsla, z: &mut dyn Lienzo) {
    for (i, l) in t.split('\n').enumerate().filter(|(_, l)| !l.is_empty()) {
        let base = point(en.x, en.y + px(tam * (1.0 + i as f32 * texto::LINEA as f32)));
        z.letras(l, LETRA, "Regular", tam, base, color);
    }
}

/// El texto partido en líneas que caben en una pizarra, y su ancho y su alto
/// en tamaños de letra.
pub fn parte_texto(t: &str, tam: f64, window: &Window) -> (String, (f64, f64)) {
    let t = texto::envuelve(t, texto::ancho_maximo(tam), |l| ancho_texto(l, window));
    let ancho = t.split('\n').map(|l| ancho_texto(l, window)).fold(0.0, f64::max);
    let alto = texto::alto(&t);
    (t, (ancho, alto))
}

/// Cómo se llama de verdad la letra del sistema.
pub fn familia(window: &Window) -> String {
    let t = window.text_system();
    t.get_font_for_id(t.resolve_font(&font(LETRA))).map_or(LETRA.into(), |f| f.family.to_string())
}

/// Ancho de una línea, en tamaños de letra.
pub fn ancho_texto(t: &str, window: &Window) -> f64 {
    const R: f32 = 32.0;
    let run = TextRun { len: t.len(), font: font(LETRA), color: gpui::black(), background_color: None, underline: None, strikethrough: None };
    let l = window.text_system().shape_line(t.replace('\n', " ").into(), px(R), &[run], None);
    (f32::from(l.width) / R) as f64
}

/// Grosor en pantalla: crece con el zoom, pero nunca desaparece.
pub fn ancho_visible(grosor: f64, v: &Vista) -> f32 {
    ((grosor * v.escala) as f32).max(0.75)
}

pub fn camino(c: &[Tramo], v: &Vista, origen: Point<Pixels>, ancho: f32, color: Hsla, z: &mut dyn Lienzo) {
    let p = |q: Punto| {
        let (x, y) = v.a_pantalla(q.0, q.1);
        xy(origen, x, y)
    };
    z.figura(Some(ancho), color, &mut |b| {
        for t in c {
            match *t {
                Tramo::Mueve(a) => b.move_to(p(a).0, p(a).1),
                Tramo::Linea(a) => b.line_to(p(a).0, p(a).1),
                Tramo::Cuad(q, a) => b.quad_to(p(q).0, p(q).1, p(a).0, p(a).1),
            }
        }
    });
}

fn xy(origen: Point<Pixels>, x: f64, y: f64) -> (f32, f32) {
    let p = pt(origen, x, y);
    (p.x.into(), p.y.into())
}

fn pluma(ancho: f32) -> PathBuilder {
    let o = StrokeOptions { line_width: ancho, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
    PathBuilder::default().with_style(PathStyle::Stroke(o))
}

fn relleno() -> PathBuilder {
    PathBuilder::default().with_style(PathStyle::Fill(FillOptions { fill_rule: FillRule::NonZero }))
}

pub fn trazo(puntos: &[Punto], origen: Point<Pixels>, ancho: f32, color: Hsla, z: &mut dyn Lienzo) {
    let Some((p0, resto)) = puntos.split_first() else { return };
    z.figura(Some(ancho), color, &mut |b| {
        let (x, y) = xy(origen, p0.0, p0.1);
        b.move_to(x, y);
        for p in resto {
            let (x, y) = xy(origen, p.0, p.1);
            b.line_to(x, y);
        }
    });
}

/// Dibuja una fórmula con su esquina superior izquierda en `origen` y letra de
/// `em` píxeles. El negro de LaTeX pasa a ser `tinta`.
pub fn formula(l: &DisplayList, origen: Point<Pixels>, em: f32, tinta: Hsla, z: &mut dyn Lienzo) {
    let e = em as f64;
    let tono = |c: &Color| -> Hsla {
        if c.r == 0.0 && c.g == 0.0 && c.b == 0.0 {
            return tinta;
        }
        let n = |v: f32| (v * 255.0).round() as u32;
        let mut t = tema::tinta(n(c.r) << 16 | n(c.g) << 8 | n(c.b));
        t.a = c.a;
        t.into()
    };
    for item in &l.items {
        match item {
            DisplayItem::GlyphPath { x, y, scale, font, char_code, color } => {
                let Some(c) = char::from_u32(*char_code) else { continue };
                let (tam, base) = (em * *scale as f32, pt(origen, x * e, y * e));
                if sin_texto(font).is_some() {
                    contorno(font, c, tam, base, tono(color), z);
                    continue;
                }
                let (familia, estilo) = font.split_once('-').unwrap_or(("Main", "Regular"));
                z.letras(c.encode_utf8(&mut [0; 4]), &format!("KaTeX_{familia}"), estilo, tam, base, tono(color));
            }
            DisplayItem::Line { x, y, width, thickness, color, .. } => {
                let grosor = ((thickness * e) as f32).max(1.0);
                let arriba = pt(origen, x * e, y * e - grosor as f64 / 2.0);
                z.caja(Bounds { origin: arriba, size: size(px((width * e) as f32), px(grosor)) }, 0.0, tono(color), None);
            }
            DisplayItem::Rect { x, y, width, height, color } => {
                let b = Bounds { origin: pt(origen, x * e, y * e), size: size(px((width * e) as f32), px((height * e) as f32)) };
                z.caja(b, 0.0, tono(color), None);
            }
            DisplayItem::Path { x, y, commands, fill, color } => {
                let linea = (!fill).then(|| (0.04 * em).max(1.0));
                let p = |a: f64, c: f64| xy(origen, (x + a) * e, (y + c) * e);
                z.figura(linea, tono(color), &mut |b| {
                    for k in commands {
                        match *k {
                            PathCommand::MoveTo { x, y } => b.move_to(p(x, y).0, p(x, y).1),
                            PathCommand::LineTo { x, y } => b.line_to(p(x, y).0, p(x, y).1),
                            PathCommand::QuadTo { x1, y1, x, y } => b.quad_to(p(x1, y1).0, p(x1, y1).1, p(x, y).0, p(x, y).1),
                            PathCommand::CubicTo { x1, y1, x2, y2, x, y } => b.curve_to(p(x1, y1).0, p(x1, y1).1, p(x2, y2).0, p(x2, y2).1, p(x, y).0, p(x, y).1),
                            PathCommand::Close => b.close(),
                        }
                    }
                });
            }
        }
    }
}


/// Ancho de una gráfica recién creada, en píxeles.
pub const GRAFICA_PX: f64 = 420.0;
/// La letra de los nombres de las funciones, en una gráfica recién creada.
const ROTULO: f32 = 13.0;
/// La parte del alto de una gráfica que pueden ocupar sin estorbar.
const ROTULOS_MAX: f64 = 0.3;
const REJILLA: u32 = 0xeef0f2;
const EJE: u32 = 0x868e96;

/// Lo que se calcula una vez de cada gráfica.
#[derive(Default)]
pub struct Curvas {
    pub f: Vec<Expr>,
    /// Los rótulos que se dibujan como fórmulas.
    pub rotulos: HashMap<String, DisplayList>,
}

/// Una gráfica lista para dibujar.
pub struct DibujoGrafica {
    pub g: Grafica,
    pub curvas: Rc<Curvas>,
    pub color: u32,
    pub error: Option<String>,
}

/// La primera función lleva el color de la gráfica; las demás, otros.
fn color_de(primero: u32, i: usize) -> u32 {
    let otros = crate::barra::COLORES.iter().filter(|c| **c != primero);
    if i == 0 { primero } else { *otros.cycle().nth(i - 1).expect("hay más de un color") }
}

pub fn grafica(d: &DibujoGrafica, v: &Vista, origen: Point<Pixels>, z: &mut dyn Lienzo) {
    let dentro = d.g.vista(v.escala);
    // Todo lo del cuadro crece con él: letras, curvas y separación de marcas.
    let k = (dentro.ancho / GRAFICA_PX) as f32;
    let (x, y) = v.a_pantalla(d.g.en.0, d.g.en.1);
    let marco = Bounds { origin: pt(origen, x, y), size: size(px(dentro.ancho as f32), px(dentro.alto as f32)) };
    z.caja(marco, 8.0 * k, rgb(0xffffff).into(), Some(rgb(0xced4da).into()));
    let recorte = Bounds { origin: marco.origin + point(px(1.0), px(1.0)), size: marco.size - size(px(2.0), px(2.0)) };
    z.dentro(recorte, &mut |z| {
        ejes(&dentro, k, d.g.x.is_some(), marco.origin, z);
        for (i, f) in d.curvas.f.iter().enumerate() {
            for t in traza(|x| f.evalua(&[x]), &dentro) {
                trazo(&t, marco.origin, (2.5 * k).clamp(1.0, 8.0), tema::tinta(color_de(d.color, i)).into(), z);
            }
        }
        if let Some((ex, ey)) = &d.g.ejes {
            let letra = ROTULO * k;
            let (x, y) = dentro.a_pantalla(0.0, 0.0);
            let n = k as f64;
            let (x, y) = (x.clamp(0.0, dentro.ancho * 0.8), y.clamp(26.0 * n, dentro.alto));
            let gris = rgb(0x495057).into();
            rotulo(ex, true, letra, pt(marco.origin, dentro.ancho - 8.0 * n, y - 22.0 * n), gris, d, z);
            rotulo(ey, false, letra, pt(marco.origin, x + 8.0 * n, 6.0 * n), gris, d, z);
        }
        // Con un tramo elegido, el eje y queda a la izquierda: los nombres van al otro lado.
        let derecha = d.g.x.is_some();
        let nombres = (0..d.g.funciones.len()).map(|i| (d.g.nombre(i), color_de(d.color, i)));
        let mut y = 8.0 * k;
        for (t, c) in nombres.chain(d.error.iter().map(|e| (e.clone(), 0xe03131))) {
            let x = if derecha { dentro.ancho - (10.0 * k) as f64 } else { (10.0 * k) as f64 };
            let alto = rotulo(&t, derecha, ROTULO * k, pt(marco.origin, x, y as f64), tema::tinta(c).into(), d, z);
            // Una fracción ocupa más que una línea.
            y += (alto + 5.0 * k).max(21.0 * k);
        }
    });
}

/// Un letrero sobre la gráfica, con fondo para que se lea encima de las curvas.
/// `en` es su esquina superior izquierda o, con `derecha`, la superior derecha.
/// Devuelve lo que mide de alto.
fn rotulo(t: &str, derecha: bool, letra: f32, en: Point<Pixels>, color: Hsla, d: &DibujoGrafica, z: &mut dyn Lienzo) -> f32 {
    if letra < 4.0 {
        return 0.0;
    }
    let latex = d.curvas.rotulos.get(t);
    let em = if latex.is_some() { letra * 1.15 } else { letra };
    let (w, h) = latex.map_or_else(|| (z.ancho(t) as f32 * em, 1.3 * em), |l| (l.width as f32 * em, l.total_height() as f32 * em));
    let en = if derecha { en - point(px(w), px(0.0)) } else { en };
    let aire = letra * 0.22;
    let fondo = Bounds { origin: en - point(px(aire), px(aire * 0.3)), size: size(px(w + 2.0 * aire), px(h + aire * 0.6)) };
    z.caja(fondo, aire, rgba(0xffffffd9).into(), None);
    match latex {
        Some(l) => formula(l, en, em, color, z),
        None => texto(t, em, en, color, z),
    }
    h
}

/// Los rótulos de una gráfica que hay que componer como fórmulas.
pub fn rotulos(g: &Grafica) -> HashMap<String, DisplayList> {
    let compone = |t: String, latex: &str| Some((t, nucleo::formula::coloca(latex).ok()?));
    let propios = |estilo: &str| {
        let nombres = (g.nombres.len()..g.funciones.len()).map(|i| g.nombre(i));
        nombres.filter_map(|t| en_latex(&t).and_then(|l| compone(t, &format!("{estilo}{l}")))).collect::<Vec<_>>()
    };
    let mut v = propios("");
    // Varias fracciones taparían las curvas: entonces van en pequeño.
    let ocupan: f64 = v.iter().map(|(_, l)| l.total_height() * (ROTULO * 1.15) as f64).sum();
    if ocupan > ROTULOS_MAX * GRAFICA_PX * g.alto / g.ancho {
        v = propios(r"\textstyle ");
    }
    v.into_iter().chain(g.rotulos().filter(|t| es_latex(t)).filter_map(|t| compone(t.clone(), t))).collect()
}

/// Con `lado`, las cifras del eje y van a su izquierda si caben: a la derecha
/// empieza la curva.
fn ejes(v: &Vista, k: f32, lado: bool, o: Point<Pixels>, z: &mut dyn Lienzo) {
    let paso = v.paso_rejilla(58.0 * k as f64);
    // Con la misma escala en los dos ejes, la rejilla es cuadrada.
    let paso_y = if v.aspecto == 1.0 { paso } else { v.paso_rejilla_y(38.0 * k as f64) };
    let (x0, x1) = v.rango_x();
    let (y0, y1) = v.rango_y();
    let (ex, ey) = v.a_pantalla(0.0, 0.0);
    let (xs, ys) = (marcas(x0, x1, paso), marcas(y0, y1, paso_y));
    let mut vertical = |x: f64, c: u32| z.caja(Bounds { origin: pt(o, x, 0.0), size: size(px(1.0), px(v.alto as f32)) }, 0.0, rgb(c).into(), None);
    xs.iter().for_each(|x| vertical(v.a_pantalla(*x, 0.0).0, REJILLA));
    vertical(ex, EJE);
    let mut horizontal = |y: f64, c: u32| z.caja(Bounds { origin: pt(o, 0.0, y), size: size(px(v.ancho as f32), px(1.0)) }, 0.0, rgb(c).into(), None);
    ys.iter().for_each(|y| horizontal(v.a_pantalla(0.0, *y).1, REJILLA));
    horizontal(ey, EJE);
    let letra = 11.0 * k;
    if letra < 4.0 {
        return;
    }
    // Las cifras siguen al eje, pero no salen del cuadro.
    let n = k as f64;
    let (lx, ly) = (ex.clamp(0.0, (v.ancho - 34.0 * n).max(0.0)) + 4.0 * n, ey.clamp(0.0, (v.alto - 17.0 * n).max(0.0)) + 13.0 * n);
    // Una cifra cortada por el borde se lee mal: mejor ninguna.
    let ancho = |t: &str| t.chars().count() as f64 * 0.5 * letra as f64;
    for x in xs {
        let (t, px) = (etiqueta(x, paso), v.a_pantalla(x, 0.0).0 + 3.0 * n);
        if px + ancho(&t) <= v.ancho {
            cifra(&t, letra, pt(o, px, ly), rgb(EJE).into(), z);
        }
    }
    for y in ys.into_iter().filter(|y| y.abs() > paso_y / 2.0) {
        let (t, py) = (etiqueta(y, paso_y), v.a_pantalla(0.0, y).1);
        let izquierda = ex - ancho(&t) - 5.0 * n;
        let (px, py) = if lado && izquierda >= 0.0 && ex <= v.ancho { (izquierda, py - 3.0 * n) } else { (lx, py - 3.0 * n) };
        if py - 8.0 * n >= 0.0 {
            cifra(&t, letra, pt(o, px, py), rgb(EJE).into(), z);
        }
    }
}

/// Una punta de 10 píxeles, hacia abajo o hacia arriba.
pub fn punta(o: Point<Pixels>, abajo: bool, color: Hsla, z: &mut dyn Lienzo) {
    let y = |y: f64| if abajo { y } else { 10.0 - y };
    trazo(&[(1.5, y(3.5)), (5.0, y(7.0)), (8.5, y(3.5))], o, 1.5, color, z);
}

/// Una luna creciente de 16 píxeles.
pub fn luna(o: Point<Pixels>, color: Hsla, window: &mut Window) {
    // El borde de fuera es un arco de 250°, de una punta a la otra.
    let borde = |i: i32| {
        let (s, c) = (100.0 + 10.0 * i as f64).to_radians().sin_cos();
        pt(o, 8.0 + 6.0 * c, 8.0 - 6.0 * s)
    };
    let mut b = pluma(1.6);
    b.move_to(borde(0));
    (1..=25).for_each(|i| b.line_to(borde(i)));
    b.curve_to(borde(0), pt(o, 5.9, 10.1));
    if let Ok(p) = b.build() {
        window.paint_path(p, color);
    }
}

/// Un sol de 16 píxeles.
pub fn sol(o: Point<Pixels>, color: Hsla, window: &mut Window) {
    let en = |radio: f64, i: i32| {
        let (s, c) = (15.0 * i as f64).to_radians().sin_cos();
        pt(o, 8.0 + radio * c, 8.0 - radio * s)
    };
    let mut b = pluma(1.6);
    b.move_to(en(3.2, 0));
    (1..=24).for_each(|i| b.line_to(en(3.2, i)));
    for rayo in 0..8 {
        b.move_to(en(5.6, 3 * rayo));
        b.line_to(en(7.0, 3 * rayo));
    }
    if let Ok(p) = b.build() {
        window.paint_path(p, color);
    }
}

/// Una casa de 16 píxeles, dibujada para no depender de ninguna fuente.
pub fn casa(o: Point<Pixels>, color: Hsla, window: &mut Window) {
    let mut b = pluma(1.6);
    for linea in [&[(1.5, 8.0), (8.0, 2.0), (14.5, 8.0)][..], &[(3.5, 6.8), (3.5, 14.0), (12.5, 14.0), (12.5, 6.8)], &[(6.5, 14.0), (6.5, 10.0), (9.5, 10.0), (9.5, 14.0)]] {
        b.move_to(pt(o, linea[0].0, linea[0].1));
        linea[1..].iter().for_each(|p| b.line_to(pt(o, p.0, p.1)));
    }
    if let Ok(p) = b.build() {
        window.paint_path(p, color);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn varias_fracciones_van_en_pequeno() {
        let alto = |f: &[&str]| {
            let g = Grafica::new((0.0, 0.0), 6.0, f.iter().map(|t| t.to_string()).collect());
            rotulos(&g).values().map(|l| l.total_height()).fold(0.0, f64::max)
        };
        let una = alto(&["escalon(1/(s^2 + s + 1))"]);
        let tres = alto(&["escalon(1/(s^2 + s + 1))", "escalon(1/(s^2 + 2s + 1))", "escalon(1/(s^2 + 3s + 1))"]);
        assert!(una > 1.2 * tres && tres > 1.0, "{una} {tres}");
    }
}
