//! Botones para escribir ecuaciones y funciones sin saber LaTeX, como en una
//! calculadora.

use std::sync::OnceLock;

use gpui::{AnyElement, Context, SharedString, canvas, div, point, prelude::*, px};
use nucleo::formula::{DisplayList, coloca};
use nucleo::natural;

use crate::pinta;
use crate::pizarra::Pizarra;
use crate::tema::rgb;

/// Lo que ocupa la caja de escribir ecuaciones, o la de funciones, en píxeles.
pub const fn caja(funcion: bool) -> (f64, f64) {
    (454.0, 92.0 + (filas(funcion) as f32 * FILA) as f64)
}

/// Las filas de botones de cada caja.
const fn filas(funcion: bool) -> usize {
    if funcion { 3 } else { 2 }
}

const ANCHO: f32 = 440.0;
const FILA: f32 = 33.0;
const LETRA: f32 = 17.0;
const PESTANA: f32 = 23.0;

/// Qué pasa al pulsar un botón.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hace {
    /// Pone su plantilla donde está el cursor.
    Pone,
    /// Pone una función entera.
    Ejemplo,
    /// Empieza otra función en la misma gráfica.
    Otra,
    Borra,
    /// Pasa a la siguiente casilla.
    Sigue,
}

enum Dibujo {
    Formula(DisplayList),
    Palabras(&'static str),
}

struct Boton {
    dibujo: Dibujo,
    hace: Hace,
    pone: SharedString,
    pista: SharedString,
}

struct Grupo {
    nombre: &'static str,
    ancho: f32,
    /// Desde qué columna son teclas de calculadora, con fondo.
    teclas: usize,
    botones: Vec<Boton>,
}

impl Grupo {
    fn columnas(&self) -> usize {
        (ANCHO / self.ancho).round() as usize
    }
}

/// Dibujo, plantilla y ayuda.
const BASICO: &[(&str, &str, &str)] = &[
    (r"\frac{\square}{\square}", "(□)/(□)", "Fracción · también se escribe (x+1)/2"),
    (r"x^{\square}", "□^(□)", "Potencia · también se escribe x^2"),
    (r"x_{\square}", "□_(□)", "Subíndice · también se escribe x_1"),
    (r"\sqrt{\square}", "raiz(□)", "Raíz: raiz(x)"),
    (r"\sqrt[n]{\square}", "raiz(□, □)", "Raíz de otro índice: raiz(x, 3)"),
    (r"\int_a^b", "integral(□, □, □, □)", "Integral definida: desde, hasta, función, variable"),
    (r"\int", "integral(□, □)", "Integral: función, variable"),
    (r"\frac{dy}{dx}", "derivada(□, □)", "Derivada · también se escribe dy/dx"),
    (r"\frac{\partial y}{\partial x}", "parcial(□, □)", "Derivada parcial: parcial(u, t)"),
    (r"\sum", "suma(n=□, □, □)", "Sumatoria: desde, hasta, término"),
    (r"\lim", "limite(□, □, □)", "Límite: variable, a dónde tiende, función"),
    (r"\vec{v}", "vec(□)", "Vector: vec(F)"),
    (r"\dot{x}", "punto(□)", "Derivada respecto al tiempo: punto(x)"),
    (r"\ddot{x}", "puntos(□)", "Segunda derivada respecto al tiempo: puntos(x)"),
    (r"|x|", "|□|", "Valor absoluto: |x|"),
    (r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}", "matriz(□, □; □, □)", "Matriz: la coma cambia de columna y el punto y coma de fila"),
    (r"\begin{cases} a \\ b \end{cases}", "casos(□, □; □, □)", "Función a trozos: valor, condición; valor, condición"),
    (r"\begin{aligned} a &= b \\ &= c \end{aligned}", "pasos(□ = □; □ = □)", "Pasos, uno debajo de otro y alineados por el ="),
    (r"\boxed{x}", "recuadro(□)", "Recuadro, para el resultado"),
    (r"\text{Aa}", "\"□\"", "Palabras dentro de la ecuación, entre comillas"),
];
const GRIEGO: &str = "αβγδεζηθκλμνξπρστφχψωΓΔΘΛΞΠΣΦΨΩ";
const SIMBOLOS: &str = "±·×÷≠≈≡≤≥≪≫→⇒⇔∞°∂∇∈∉⊂∪∩∀∃ℝ∝⊥∥∠…ℏ";
const FUNCIONES: &[&str] = &["sen", "cos", "tan", "ln", "log", "exp", "max", "min", "arcsen", "arccos", "arctan", "senh", "cosh", "tanh", "sec", "csc"];

/// La primera pestaña de las funciones: tres filas de doce.
const CALCULADORA: &[(&str, &str, &str)] = &[
    ("x", "x", "La variable x"),
    ("x^2", "□^2", "Al cuadrado · también se escribe x^2"),
    (r"\sqrt{\square}", "raiz(□)", "Raíz cuadrada: raiz(x)"),
    (r"\operatorname{sen}", "sen(□)", "Seno, en radianes: sen(x)"),
    (r"\ln", "ln(□)", "Logaritmo natural: ln(x)"),
    (r"(\square)", "(□)", "Paréntesis"),
    ("7", "7", ""),
    ("8", "8", ""),
    ("9", "9", ""),
    ("+", "+", "Suma"),
    ("-", "-", "Resta"),
    ("⌫", "⌫", "Borrar"),
    ("t", "t", "La variable t, para el tiempo"),
    (r"x^{\square}", "□^(□)", "Potencia · también se escribe x^5"),
    (r"\sqrt[n]{\square}", "raiz(□, □)", "Raíz de otro índice: raiz(x, 3)"),
    (r"\cos", "cos(□)", "Coseno, en radianes: cos(x)"),
    (r"\log", "log(□)", "Logaritmo en base 10: log(x)"),
    ("|x|", "|□|", "Valor absoluto: |x|"),
    ("4", "4", ""),
    ("5", "5", ""),
    ("6", "6", ""),
    (r"\times", "·", "Multiplicación · 2x no la necesita"),
    (r"\div", "/", "División"),
    (r"\to", "→", "Siguiente casilla, o salir del paréntesis · tecla Tab"),
    (r"\frac{\square}{\square}", "(□)/(□)", "Fracción · también se escribe (x+1)/2"),
    (r"e^{\square}", "e^(□)", "Exponencial: e^(-x)"),
    ("e", "e", "El número e = 2.718…"),
    (r"\tan", "tan(□)", "Tangente, en radianes: tan(x)"),
    (r"\pi", "π", "El número π · también se escribe pi"),
    ("x^3", "□^3", "Al cubo · también se escribe x^3"),
    ("1", "1", ""),
    ("2", "2", ""),
    ("3", "3", ""),
    ("0", "0", ""),
    (r"\mathbf{.}", ".", "Punto decimal"),
    ("+f_2", ";", "Otra función en la misma gráfica · se separan con ;"),
];
const MAS: &[(&str, &str)] = &[
    ("arcsen", "Arcoseno, la inversa del seno"),
    ("arccos", "Arcocoseno, la inversa del coseno"),
    ("arctan", "Arcotangente, la inversa de la tangente"),
    ("sec", "Secante: 1/cos(x)"),
    ("csc", "Cosecante: 1/sen(x)"),
    ("cot", "Cotangente: 1/tan(x)"),
    ("exp", "Exponencial: e^x"),
    ("senh", "Seno hiperbólico"),
    ("cosh", "Coseno hiperbólico"),
    ("tanh", "Tangente hiperbólica"),
    ("signo", "−1, 0 o 1, según el signo"),
    ("piso", "Redondea hacia abajo"),
    ("techo", "Redondea hacia arriba"),
];
/// Con letras en vez de un dibujo si el nombre empieza por mayúscula o cifra.
const SISTEMAS: &[(&str, &str, &str)] = &[
    ("s", "s", "La variable de una función de transferencia, dentro de escalon( )"),
    ("s^2", "s^2", "s al cuadrado"),
    ("t", "t", "La variable t, para el tiempo"),
    ("u(t)", "u(t)", "Escalón unitario: 0 antes de t = 0 y 1 después"),
    ("u(t-a)", "u(t - □)", "Escalón unitario que empieza en t = a"),
    ("e^{-at}", "e^(-□t)", "Exponencial que se apaga"),
    ("Escalón", "escalon(□)", "Respuesta al escalón de G(s): escalon(1/(s + 1))"),
    ("Impulso", "impulso(□)", "Respuesta al impulso de G(s): impulso(1/(s + 1))"),
    ("Rampa", "rampa(□)", "Respuesta a la rampa de G(s): rampa(1/(s + 1))"),
    ("1.er orden", "escalon(□/(□s + 1))", "Respuesta al escalón: ganancia y constante de tiempo"),
    ("2.º orden", "escalon(□/(s^2 + □s + □))", "Respuesta al escalón de un sistema de segundo orden"),
    (r"\frac{\square}{\square}", "(□)/(□)", "Fracción"),
];
const EJEMPLOS: &[(&str, &str)] = &[
    ("Recta", "2x + 1"),
    ("Parábola", "x^2 - 4"),
    ("Seno", "2sen(x)"),
    ("Seno y coseno", "sen(x); cos(x)"),
    ("Exponencial", "e^x"),
    ("Logaritmo", "ln(x)"),
    ("Valor absoluto", "|x| - 2"),
    ("Hipérbola", "1/x"),
    ("Campana", "3e^(-x^2)"),
    ("Onda que se apaga", "y(t) = 3e^(-t/2)cos(4t)u(t)"),
    ("Primer orden", "y(t) = escalon(1/(s + 1)); 1"),
    ("Segundo orden", "y(t) = escalon(1/(s^2 + 0.5s + 1)); 1"),
];

pub fn ejemplos() -> impl Iterator<Item = &'static str> {
    EJEMPLOS.iter().map(|e| e.1)
}

fn grupos(funcion: bool) -> &'static [Grupo] {
    if funcion { de_funciones() } else { de_ecuaciones() }
}

fn boton(dibujo: &'static str, pone: &str, pista: &str) -> Option<Boton> {
    let hace = match pone {
        "⌫" => Hace::Borra,
        "→" => Hace::Sigue,
        ";" => Hace::Otra,
        _ => Hace::Pone,
    };
    let palabras = pone == "⌫" || pone.contains('□') && dibujo.starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit());
    let dibujo = if palabras { Dibujo::Palabras(dibujo) } else { Dibujo::Formula(coloca(dibujo).ok()?) };
    Some(Boton { dibujo, hace, pone: pone.to_string().into(), pista: pista.to_string().into() })
}

fn de_funciones() -> &'static [Grupo] {
    static G: OnceLock<Vec<Grupo>> = OnceLock::new();
    G.get_or_init(|| {
        let mas = |(f, pista): &(&str, &str)| Some(Boton { dibujo: Dibujo::Formula(coloca(&natural::a_latex(f).ok()?).ok()?), hace: Hace::Pone, pone: format!("{f}(□)").into(), pista: format!("{pista}: {f}(x)").into() });
        let ejemplo = |(nombre, f): &(&'static str, &'static str)| Boton { dibujo: Dibujo::Palabras(nombre), hace: Hace::Ejemplo, pone: (*f).into(), pista: (*f).into() };
        vec![
            Grupo { nombre: "Calculadora", ancho: ANCHO / 12.0, teclas: 6, botones: CALCULADORA.iter().filter_map(|b| boton(b.0, b.1, b.2)).collect() },
            Grupo { nombre: "Más funciones", ancho: ANCHO / 7.0, teclas: usize::MAX, botones: MAS.iter().filter_map(mas).collect() },
            Grupo { nombre: "Sistemas", ancho: ANCHO / 6.0, teclas: usize::MAX, botones: SISTEMAS.iter().filter_map(|b| boton(b.0, b.1, b.2)).collect() },
            Grupo { nombre: "Ejemplos", ancho: ANCHO / 4.0, teclas: usize::MAX, botones: EJEMPLOS.iter().map(ejemplo).collect() },
        ]
    })
}

fn de_ecuaciones() -> &'static [Grupo] {
    static G: OnceLock<Vec<Grupo>> = OnceLock::new();
    G.get_or_init(|| {
        let boton = |latex: &str, pone: String, pista: String| coloca(latex).ok().map(|l| Boton { dibujo: Dibujo::Formula(l), hace: Hace::Pone, pone: pone.into(), pista: pista.into() });
        let sueltos = |t: &str| {
            t.chars()
                .filter_map(|c| {
                    let otra = natural::como_se_teclea(c).map_or(String::new(), |n| format!(" · también se escribe {n}"));
                    boton(&natural::a_latex(&c.to_string()).ok()?, c.into(), format!("{c}{otra}"))
                })
                .collect()
        };
        vec![
            Grupo { nombre: "Básico", ancho: ANCHO / 11.0, teclas: usize::MAX, botones: BASICO.iter().filter_map(|b| boton(b.0, b.1.into(), b.2.into())).collect() },
            Grupo { nombre: "Griego", ancho: ANCHO / 16.0, teclas: usize::MAX, botones: sueltos(GRIEGO) },
            Grupo { nombre: "Símbolos", ancho: ANCHO / 16.0, teclas: usize::MAX, botones: sueltos(SIMBOLOS) },
            Grupo {
                nombre: "Funciones",
                ancho: ANCHO / 8.0,
                teclas: usize::MAX,
                botones: FUNCIONES.iter().filter_map(|f| boton(&natural::a_latex(f).ok()?, format!("{f}(□)"), format!("{f}(x)"))).collect(),
            },
        ]
    })
}

/// Las pestañas y los botones de la elegida.
pub fn botonera(funcion: bool, elegido: usize, cx: &mut Context<Pizarra>) -> Vec<AnyElement> {
    let g = grupos(funcion);
    let pestanas = div().flex().gap(px(2.0)).children(g.iter().enumerate().map(|(i, g)| {
        let marcada = i == elegido;
        div()
            .id(g.nombre)
            .h(px(PESTANA))
            .px(px(9.0))
            .py(px(1.0))
            .rounded(px(5.0))
            .cursor_pointer()
            .when(marcada, |d| d.bg(rgb(0xd0ebff)).text_color(rgb(0x1864ab)))
            .when(!marcada, |d| d.text_color(rgb(0x868e96)).hover(|s| s.bg(rgb(0xf1f3f5))))
            .child(g.nombre)
            .on_click(cx.listener(move |p, _, _, cx| p.elige_grupo(i, cx)))
    }));
    let g = &g[elegido.min(g.len() - 1)];
    let boton = |(i, b): (usize, &'static Boton), cx: &mut Context<Pizarra>| {
        div()
            .id((g.nombre, i))
            .w(px(g.ancho))
            .h(px(FILA))
            .rounded(px(5.0))
            .cursor_pointer()
            .when(i % g.columnas() >= g.teclas, |d| d.bg(rgb(0xf1f3f5)).border_1().border_color(rgb(0xffffff)))
            .hover(|s| s.bg(rgb(0xe7f5ff)))
            .map(|d| match &b.dibujo {
                Dibujo::Formula(l) => d.child(canvas(|_, _, _| {}, move |caja, _, window, cx| dibuja(l, caja, window, cx)).size_full()),
                Dibujo::Palabras(t) => d.flex().items_center().justify_center().text_size(px(12.5)).text_color(rgb(0x343a40)).child(*t),
            })
            .when(!b.pista.is_empty(), |d| d.on_hover(cx.listener(move |p, dentro, _, cx| p.pon_pista(&b.pista, *dentro, cx))))
            .on_click(cx.listener(move |p, _, window, cx| p.pulsa_boton(&b.pone, b.hace, window, cx)))
    };
    // Siempre las mismas filas, puestas a mano: con la pantalla al 125 % los anchos
    // se redondean y, si se partieran solas, a veces saldría una más.
    let todos: Vec<_> = g.botones.iter().enumerate().collect();
    let filas = todos.chunks(g.columnas()).map(|f| div().flex().h(px(FILA)).children(f.iter().map(|b| boton(*b, cx)).collect::<Vec<_>>())).collect::<Vec<_>>();
    let botones = div().flex().flex_col().w(px(ANCHO)).h(px(self::filas(funcion) as f32 * FILA)).children(filas);
    vec![pestanas.into_any_element(), botones.into_any_element()]
}

/// Dónde está un botón dentro de la caja, para la autoprueba.
pub fn centro(funcion: bool, grupo: usize, pone: &str) -> Option<(f32, f32)> {
    let g = grupos(funcion).get(grupo)?;
    let i = g.botones.iter().position(|b| b.pone == pone)?;
    let (columna, fila) = (i % g.columnas(), i / g.columnas());
    Some((6.0 + g.ancho * (columna as f32 + 0.5), 6.0 + PESTANA + 3.0 + FILA * (fila as f32 + 0.5)))
}

/// Centrado en su botón y encogido si no cabe.
fn dibuja(l: &DisplayList, caja: gpui::Bounds<gpui::Pixels>, window: &mut gpui::Window, cx: &mut gpui::App) {
    let (w, h) = (f32::from(caja.size.width), f32::from(caja.size.height));
    let em = LETRA.min((w - 6.0) / l.width as f32).min((h - 5.0) / l.total_height() as f32);
    let margen = |lado: f32, ocupa: f64| px((lado - em * ocupa as f32) / 2.0);
    pinta::formula(l, caja.origin + point(margen(w, l.width), margen(h, l.total_height())), em, rgb(0x343a40).into(), &mut pinta::Ventana { window, cx });
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use nucleo::calculadora;
    use nucleo::grafica::compila_funciones;

    #[test]
    fn todos_los_botones_se_dibujan_y_lo_que_ponen_se_entiende() {
        let g = grupos(false);
        assert_eq!(g.iter().map(|g| g.botones.len()).collect::<Vec<_>>(), [BASICO.len(), GRIEGO.chars().count(), SIMBOLOS.chars().count(), FUNCIONES.len()]);
        for g in g {
            assert!(g.botones.len() <= 2 * g.columnas(), "«{}» no cabe en dos filas", g.nombre);
            for b in &g.botones {
                for latex in [false, true] {
                    let (t, casilla) = natural::inserta("", 0..0, &b.pone, latex);
                    assert_eq!(b.pone.contains('□'), &t[casilla] == "□", "{t}");
                    let t = t.replace('□', "x");
                    let l = if latex { t.clone() } else { natural::a_latex(&t).unwrap() };
                    assert!(coloca(&l).is_ok(), "{t}: {l} {:?}", coloca(&l).err());
                }
            }
        }
    }

    #[test]
    fn lo_que_ponen_los_de_funciones_se_puede_dibujar() {
        let g = grupos(true);
        assert_eq!(g.iter().map(|g| g.botones.len()).collect::<Vec<_>>(), [CALCULADORA.len(), MAS.len(), SISTEMAS.len(), EJEMPLOS.len()]);
        for g in g {
            assert!(g.botones.len() <= 3 * g.columnas(), "«{}» no cabe en tres filas", g.nombre);
            // Más larga, la ayuda ensancharía la caja.
            assert!(g.botones.iter().all(|b| b.pista.chars().count() <= 76));
            for b in g.botones.iter().filter(|b| matches!(b.hace, Hace::Pone | Hace::Ejemplo)) {
                let (t, casilla) = calculadora::pone("", 0..0, &b.pone);
                assert_eq!(t.contains('□'), &t[casilla] == "□", "{t}");
                // Un signo necesita algo a los lados y s solo existe dentro de un sistema.
                let t = match &*b.pone {
                    "+" | "-" | "·" | "/" => format!("x{t}2"),
                    "." => format!("1{t}5"),
                    "s" | "s^2" => format!("escalon(1/({t} + 1))"),
                    p if p.contains("(□)") && !p.contains('/') && ["escalon", "impulso", "rampa"].iter().any(|n| p.starts_with(n)) => t.replace('□', "1/(s + 2)"),
                    "e^(-□t)" => t.replace('□', "2"),
                    p if p.starts_with("escalon") || p.starts_with("u(") => t.replace('□', "2"),
                    _ => t.replace('□', "x"),
                };
                let r = compila_funciones(&t);
                assert!(r.as_ref().is_ok_and(|v| !v.is_empty()), "{t}: {:?}", r.err());
            }
        }
    }
}
