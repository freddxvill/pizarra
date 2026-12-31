//! La pizarra en una imagen o en una copia, para compartirla.
//!
//! La ventana solo reúne lo que hay que dibujar, en SVG; pasarlo a PNG y
//! escribir el archivo tarda más y va en otro hilo.

use std::fmt::Write;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use gpui::{Bounds, Hsla, Pixels, Point, Rgba};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree, fontdb};
use ttf_parser::OutlineBuilder;

use crate::archivo;
use crate::pinta::{self, Lienzo};

/// Al doble de lo que se ve al 100 %: nítida al ampliarla o imprimirla.
pub const NITIDEZ: f64 = 2.0;
/// Hasta dónde puede llegar una imagen, para que quepa en memoria y otros
/// programas la abran.
const PUNTOS_MAX: f64 = 48e6;
const LADO_MAX: f64 = 16_000.0;

/// Un dibujo en SVG. Las fórmulas van como contornos y no dependen de ninguna
/// fuente instalada; el texto normal, sí.
pub struct Imagen<'a> {
    svg: String,
    familia: String,
    mide: &'a dyn Fn(&str) -> f64,
    recortes: usize,
}

/// El color y su opacidad.
fn color(c: Hsla) -> (String, f32) {
    let c = Rgba::from(c);
    let n = |v: f32| (v * 255.0).round() as u8;
    (format!("#{:02x}{:02x}{:02x}", n(c.r), n(c.g), n(c.b)), c.a)
}

impl<'a> Imagen<'a> {
    /// `familia` es la letra de los textos y `mide`, su ancho en tamaños de letra.
    pub fn new(ancho: f64, alto: f64, fondo: Hsla, familia: String, mide: &'a dyn Fn(&str) -> f64) -> Self {
        let mut svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{ancho:.2}" height="{alto:.2}">"#);
        let _ = write!(svg, r#"<rect width="100%" height="100%" fill="{}"/>"#, color(fondo).0);
        Self { svg, familia, mide, recortes: 0 }
    }

    pub fn termina(mut self) -> String {
        self.svg.push_str("</svg>");
        self.svg
    }
}

struct Trazos<'a>(&'a mut String);

impl OutlineBuilder for Trazos<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let _ = write!(self.0, "M{x:.2} {y:.2}");
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let _ = write!(self.0, "L{x:.2} {y:.2}");
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let _ = write!(self.0, "Q{x1:.2} {y1:.2} {x:.2} {y:.2}");
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let _ = write!(self.0, "C{x1:.2} {y1:.2} {x2:.2} {y2:.2} {x:.2} {y:.2}");
    }
    fn close(&mut self) {
        self.0.push('Z');
    }
}

impl Lienzo for Imagen<'_> {
    fn caja(&mut self, b: Bounds<Pixels>, radio: f32, fondo: Hsla, borde: Option<Hsla>) {
        // En la ventana el borde va por dentro; en SVG, a caballo del límite.
        let d = if borde.is_some() { 0.5 } else { 0.0 };
        let [x, y, w, h] = [b.origin.x, b.origin.y, b.size.width, b.size.height].map(f32::from);
        let (c, a) = color(fondo);
        let _ = write!(
            self.svg,
            r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" rx="{:.2}" fill="{c}" fill-opacity="{a:.3}""#,
            x + d,
            y + d,
            (w - 2.0 * d).max(0.0),
            (h - 2.0 * d).max(0.0),
            (radio - d).max(0.0)
        );
        if let Some(l) = borde {
            let (c, a) = color(l);
            let _ = write!(self.svg, r#" stroke="{c}" stroke-opacity="{a:.3}""#);
        }
        self.svg.push_str("/>");
    }

    fn figura(&mut self, linea: Option<f32>, tinta: Hsla, traza: &mut dyn FnMut(&mut dyn OutlineBuilder)) {
        self.svg.push_str(r#"<path d=""#);
        traza(&mut Trazos(&mut self.svg));
        let (c, a) = color(tinta);
        let _ = match linea {
            Some(l) => write!(self.svg, r#"" fill="none" stroke="{c}" stroke-opacity="{a:.3}" stroke-width="{l:.2}" stroke-linecap="round" stroke-linejoin="round"/>"#),
            None => write!(self.svg, r#"" fill="{c}" fill-opacity="{a:.3}"/>"#),
        };
    }

    fn letras(&mut self, texto: &str, familia: &str, estilo: &str, tam: f32, mut base: Point<Pixels>, tinta: Hsla) {
        if let Some(f) = familia.strip_prefix("KaTeX_") {
            let fuente = format!("{f}-{estilo}");
            for (i, c) in texto.char_indices() {
                match pinta::contorno(&fuente, c, tam, base, tinta, self) {
                    Some(avance) => base.x += gpui::px(avance),
                    // Las letras con tilde no están: van con la de los textos.
                    None => return self.letras(&texto[i..], pinta::LETRA, estilo, tam, base, tinta),
                }
            }
            return;
        }
        let (c, a) = color(tinta);
        let (x, y) = (f32::from(base.x), f32::from(base.y));
        let _ = write!(self.svg, r#"<text x="{x:.2}" y="{y:.2}" font-family="'{}', sans-serif" font-size="{tam:.2}" fill="{c}" fill-opacity="{a:.3}" xml:space="preserve">"#, limpia(&self.familia));
        self.svg.push_str(&limpia(texto));
        self.svg.push_str("</text>");
    }

    fn ancho(&self, texto: &str) -> f64 {
        (self.mide)(texto)
    }

    fn dentro(&mut self, b: Bounds<Pixels>, dibuja: &mut dyn FnMut(&mut dyn Lienzo)) {
        self.recortes += 1;
        let n = self.recortes;
        let [x, y, w, h] = [b.origin.x, b.origin.y, b.size.width, b.size.height].map(f32::from);
        let _ = write!(self.svg, r#"<clipPath id="r{n}"><rect x="{x:.2}" y="{y:.2}" width="{w:.2}" height="{h:.2}"/></clipPath><g clip-path="url(#r{n})">"#);
        dibuja(self);
        self.svg.push_str("</g>");
    }
}

/// Un texto cualquiera, dentro de un XML.
fn limpia(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    for c in t.chars() {
        match c {
            '&' => s.push_str("&amp;"),
            '<' => s.push_str("&lt;"),
            '>' => s.push_str("&gt;"),
            '"' => s.push_str("&quot;"),
            // XML no los admite de ninguna forma.
            c if c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}') => s.push(' '),
            c => s.push(c),
        }
    }
    s
}

/// Lo que se va a compartir, que ya no depende de la ventana.
pub struct Encargo {
    /// Cómo se llama la pizarra.
    pub nombre: String,
    pub que: Que,
}

pub enum Que {
    Imagen { svg: String, ancho: f64, alto: f64, nitidez: f64 },
    /// Otra pizarra, en el formato de siempre.
    Copia(String),
}

pub struct Png {
    pub datos: Vec<u8>,
    /// Era tan grande que las letras salen más pequeñas que en la ventana.
    pub reducida: bool,
}

impl Que {
    pub fn png(&self) -> Result<Png, String> {
        let Self::Imagen { svg, ancho, alto, nitidez } = self else { return Err("una copia no es una imagen".into()) };
        let k = nitidez.min((PUNTOS_MAX / (ancho * alto)).sqrt()).min(LADO_MAX / ancho.max(*alto));
        let arbol = Tree::from_str(svg, &Options { fontdb: letras(), ..Default::default() }).map_err(|e| format!("no se pudo dibujar la imagen: {e}"))?;
        let lado = |l: f64| (l * k).round().max(1.0) as u32;
        let mut lienzo = Pixmap::new(lado(*ancho), lado(*alto)).ok_or("la imagen es demasiado grande")?;
        resvg::render(&arbol, Transform::from_scale(k as f32, k as f32), &mut lienzo.as_mut());
        let datos = lienzo.encode_png().map_err(|e| format!("no se pudo hacer el PNG: {e}"))?;
        Ok(Png { datos, reducida: k < 1.0 })
    }
}

impl Encargo {
    /// Lo escribe en la carpeta de lo compartido, sin pisar nada. Dice dónde y
    /// si la imagen salió reducida.
    pub fn guarda(&self) -> Result<(PathBuf, bool), String> {
        let (extension, datos, reducida) = match &self.que {
            Que::Copia(t) => (archivo::EXTENSION, t.clone().into_bytes(), false),
            imagen => {
                let p = imagen.png()?;
                ("png", p.datos, p.reducida)
            }
        };
        Ok((archivo::comparte(&self.nombre, extension, &datos)?, reducida))
    }
}

/// La letra de las ventanas en macOS, en Windows y, si no están, otras claras.
const DEL_SISTEMA: [&str; 7] = [".SF NS", "System Font", "Segoe UI", "Helvetica Neue", "DejaVu Sans", "Noto Sans", "Arial"];

/// Las letras instaladas. Leerlas tarda un poco: se hace una vez.
fn letras() -> Arc<fontdb::Database> {
    static L: OnceLock<Arc<fontdb::Database>> = OnceLock::new();
    L.get_or_init(|| {
        let mut d = fontdb::Database::new();
        d.load_system_fonts();
        // En Windows y macOS, la ventana solo sabe el alias de la suya, que no
        // es el nombre de ninguna: ahí el texto sale con la de «sans-serif».
        let esta = |f: &&str| d.faces().any(|c| c.families.iter().any(|(n, _)| n == f));
        if let Some(f) = DEL_SISTEMA.iter().copied().find(esta) {
            d.set_sans_serif_family(f);
        }
        d.into()
    })
    .clone()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::tema;
    use gpui::{point, px, size};
    use nucleo::formula::coloca;
    use nucleo::grafica::{Grafica, compila_funcion};
    use nucleo::vista::Vista;

    /// Un dibujo de 400 × 300 con lo que ponga `f`, ya en puntos.
    fn dibuja(oscuro: bool, f: impl Fn(&mut dyn Lienzo)) -> Pixmap {
        let svg = tema::con(oscuro, || {
            let mide = |t: &str| t.chars().count() as f64 * 0.6;
            let mut z = Imagen::new(400.0, 300.0, tema::rgb(0xf9f9f6).into(), "DejaVu Sans".into(), &mide);
            f(&mut z);
            z.termina()
        });
        let png = Que::Imagen { svg, ancho: 400.0, alto: 300.0, nitidez: NITIDEZ }.png().unwrap();
        assert!(!png.reducida);
        Pixmap::decode_png(&png.datos).unwrap()
    }

    fn cuantos(p: &Pixmap, c: u32) -> usize {
        let [_, r, g, b] = c.to_be_bytes();
        p.pixels().iter().filter(|q| (q.red(), q.green(), q.blue()) == (r, g, b)).count()
    }

    fn en(x: f32, y: f32) -> Point<Pixels> {
        point(px(x), px(y))
    }

    #[test]
    fn sale_al_doble_y_con_su_fondo() {
        for (oscuro, fondo) in [(false, 0xf9f9f6), (true, 0x17181a)] {
            let p = dibuja(oscuro, |_| {});
            assert_eq!((p.width(), p.height()), (800, 600));
            assert_eq!(cuantos(&p, fondo), 800 * 600);
        }
        assert!(!tema::oscuro(), "el modo de la ventana no cambia");
    }

    #[test]
    fn se_ve_cada_cosa() {
        for oscuro in [false, true] {
            let ve = |que: &str, c: u32, f: &dyn Fn(&mut dyn Lienzo, Hsla)| {
                let p = dibuja(oscuro, |z| f(z, tema::tinta(c).into()));
                let n = cuantos(&p, tema::de_dibujo(c, oscuro));
                assert!(n > 60, "{que}, oscuro: {oscuro}: solo {n} puntos");
            };
            // Con raíz, fracción, símbolos sin letra de texto y una letra con tilde.
            let l = coloca(r"\sqrt{\frac{a}{b}} + \sum_{n} \mathbb{R} \text{ según}").unwrap();
            ve("fórmula", 0x1971c2, &|z, c| pinta::formula(&l, en(20.0, 20.0), 40.0, c, z));
            ve("cifra", 0x1971c2, &|z, c| pinta::cifra("−0,25", 40.0, en(20.0, 60.0), c, z));
            ve("trazo", 0xe03131, &|z, c| pinta::trazo(&[(10.0, 10.0), (200.0, 90.0)], en(0.0, 0.0), 4.0, c, z));
            ve("caja", 0x2f9e44, &|z, c| z.caja(Bounds { origin: en(5.0, 5.0), size: size(px(50.0), px(30.0)) }, 6.0, c, None));
        }
    }

    #[test]
    fn el_texto_sale_con_la_letra_de_la_ventana() {
        let d = letras();
        let hay: Vec<_> = d.faces().flat_map(|c| c.families.iter().map(|(n, _)| n.as_str())).filter(|n| n.starts_with(['.', 'S'])).collect();
        let usa = d.family_name(&fontdb::Family::SansSerif);
        let espera: &[&str] = if cfg!(windows) {
            &["Segoe UI"]
        } else if cfg!(target_os = "macos") {
            &[".SF NS", "System Font"]
        } else {
            &DEL_SISTEMA
        };
        assert!(espera.contains(&usa), "usa «{usa}»; hay {hay:?}");
        // El alias de la ventana da lo mismo que el nombre de verdad, y no es
        // la letra con remates que se pone cuando no se encuentra ninguna.
        let con = |familia: &str| {
            let mut z = Imagen::new(400.0, 60.0, tema::rgb(0xf9f9f6).into(), familia.into(), &|_| 1.0);
            pinta::texto("Ley de voltajes", 30.0, en(10.0, 10.0), gpui::black(), &mut z);
            Que::Imagen { svg: z.termina(), ancho: 400.0, alto: 60.0, nitidez: 1.0 }.png().unwrap().datos
        };
        assert!(con(pinta::LETRA) == con(usa));
    }

    #[test]
    fn el_texto_no_rompe_la_imagen() {
        for t in ["año < 3 & «sí» > \"no\"", "</text><rect/>", "tab\ty \u{1} \u{ffff}", "漢字 🙂", ""] {
            dibuja(false, |z| pinta::texto(t, 20.0, en(10.0, 10.0), gpui::black(), z));
        }
        assert_eq!(limpia("a<b & \"c\"\u{1}"), "a&lt;b &amp; &quot;c&quot; ");
    }

    #[test]
    fn una_grafica_no_se_sale_de_su_cuadro() {
        let mut g = Grafica::new((-2.0, 1.5), 4.0, vec!["x^3".into(), "1/x".into()]);
        g.ejes = Some(("t".into(), "y(t)".into()));
        let curvas = pinta::Curvas { f: g.funciones.iter().map(|f| compila_funcion(f).unwrap()).collect(), rotulos: pinta::rotulos(&g) };
        let d = pinta::DibujoGrafica { g: g.clone(), curvas: curvas.into(), color: 0xe03131, error: None };
        let v = Vista::new((0.0, 0.0), 70.0, 400.0, 300.0);
        let p = dibuja(false, |z| pinta::grafica(&d, &v, en(0.0, 0.0), z));
        assert!(cuantos(&p, 0xe03131) > 300 && cuantos(&p, 0x1971c2) + cuantos(&p, 0x1e1e1e) > 300);
        let (x0, y0) = v.a_pantalla(g.en.0, g.en.1);
        let (x1, y1) = (x0 + g.ancho * 70.0, y0 + g.alto * 70.0);
        let fondo = (0xf9, 0xf9, 0xf6);
        for (i, q) in p.pixels().iter().enumerate() {
            let (x, y) = ((i as u32 % p.width()) as f64 / 2.0, (i as u32 / p.width()) as f64 / 2.0);
            if x < x0 - 1.0 || x > x1 + 1.0 || y < y0 - 1.0 || y > y1 + 1.0 {
                assert_eq!((q.red(), q.green(), q.blue()), fondo, "fuera del cuadro, en ({x}, {y})");
            }
        }
    }

    #[test]
    fn lo_enorme_se_reduce() {
        let mide = |_: &str| 0.0;
        let (ancho, alto) = (40_000.0, 900.0);
        let svg = Imagen::new(ancho, alto, gpui::white(), String::new(), &mide).termina();
        let p = Que::Imagen { svg, ancho, alto, nitidez: NITIDEZ }.png().unwrap();
        assert!(p.reducida);
        assert_eq!(Pixmap::decode_png(&p.datos).unwrap().width(), LADO_MAX as u32);
    }
}
