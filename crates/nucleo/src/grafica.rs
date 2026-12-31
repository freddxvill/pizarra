//! Una gráfica: un cuadro con ejes propios, que se mueve, cambia de tamaño y
//! tiene su propio zoom, aparte del de la pizarra.

use serde::{Deserialize, Serialize};

use crate::curva::Punto;
use crate::documento::Caja;
use crate::expr::{ErrorExpr, Expr};
use crate::vista::Vista;

/// Unidades de x que se ven al crearla: de −6 a 6.
const RANGO: f64 = 12.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Grafica {
    /// Esquina superior izquierda, en la pizarra.
    pub en: Punto,
    pub ancho: f64,
    pub alto: f64,
    /// Tal como se escribieron: «y = x^2», «f(x) = sin(x)» o «x/2».
    pub funciones: Vec<String>,
    /// Lo que se ve en el centro del cuadro, en las unidades de los ejes.
    #[serde(default)]
    pub centro: Punto,
    /// Unidades de la pizarra por cada unidad del eje x.
    pub escala: f64,
    /// Cuánto se estira el eje y respecto al x.
    #[serde(default = "uno")]
    pub aspecto: f64,
    /// El tramo de cada eje que se ve al empezar; sin él, los ejes van
    /// centrados y a la misma escala.
    #[serde(default)]
    pub x: Option<(f64, f64)>,
    #[serde(default)]
    pub y: Option<(f64, f64)>,
    /// Rótulos de los ejes x e y.
    #[serde(default)]
    pub ejes: Option<(String, String)>,
    /// Lo que se lee de cada función en vez de su expresión.
    #[serde(default)]
    pub nombres: Vec<String>,
}

fn uno() -> f64 {
    1.0
}

impl Grafica {
    pub fn new(en: Punto, ancho: f64, funciones: Vec<String>) -> Self {
        Self { en, ancho, alto: ancho * 2.0 / 3.0, funciones, centro: (0.0, 0.0), escala: ancho / RANGO, aspecto: 1.0, x: None, y: None, ejes: None, nombres: Vec::new() }
    }

    pub fn caja(&self) -> Caja {
        Caja { x0: self.en.0, y0: self.en.1 - self.alto, x1: self.en.0 + self.ancho, y1: self.en.1 }
    }

    /// La cámara de dentro, si la pizarra está a `px` píxeles por unidad. Sus
    /// píxeles se cuentan desde la esquina superior izquierda del cuadro.
    pub fn vista(&self, px: f64) -> Vista {
        Vista { aspecto: self.aspecto, ..Vista::new(self.centro, self.escala * px, self.ancho * px, self.alto * px) }
    }

    pub fn pon_vista(&mut self, v: &Vista, px: f64) {
        self.centro = v.centro;
        self.escala = v.escala / px;
    }

    /// Vuelve a los ejes del principio.
    pub fn inicio(&mut self) {
        // El rótulo del eje y va arriba: que no tape la curva.
        let techo = if self.ejes.is_some() { 0.12 } else { 0.0 };
        let (x, y) = (self.x.unwrap_or((-RANGO / 2.0, RANGO / 2.0)), self.y.map(|y| (y.0, y.1 + (y.1 - y.0) * techo)));
        self.centro = ((x.0 + x.1) / 2.0, y.map_or(0.0, |y| (y.0 + y.1) / 2.0));
        // Un poco de aire alrededor de los tramos pedidos, para las cifras.
        let aire = if self.x.is_some() { 1.14 } else { 1.0 };
        self.escala = self.ancho / ((x.1 - x.0) * aire);
        self.aspecto = y.map_or(1.0, |y| self.alto / ((y.1 - y.0) * 1.14) / self.escala);
    }

    /// Elige los tramos que no se han dado: con respuestas en el tiempo, hasta
    /// que se estabilizan; y en vertical, lo que ocupan las curvas. Con
    /// `y_fija`, la altura que ya tiene no se toca.
    pub fn encuadra(&mut self, curvas: &[Expr], y_fija: bool) {
        if self.x.is_none() {
            self.x = hasta_que_se_calma(curvas).map(|t| (0.0, t));
        }
        if let Some(x) = self.x
            && !(y_fija && self.y.is_some())
        {
            self.y = Some(altura(curvas, x));
        }
        if self.x.is_some() || self.y.is_some() {
            self.inicio();
        }
    }

    /// Lo mismo con otras funciones, ya compiladas. Los ejes solo cambian si
    /// ahora hay otra respuesta en el tiempo que enseñar.
    pub fn con_funciones(&self, funciones: Vec<String>, curvas: &[Expr]) -> Self {
        if funciones == self.funciones {
            return self.clone();
        }
        let mut g = Self { funciones, nombres: Vec::new(), ..self.clone() };
        if hasta_que_se_calma(curvas).is_some() {
            (g.x, g.y) = (None, None);
            g.encuadra(curvas, false);
        }
        g
    }

    /// Cambia el tamaño. Lo de dentro crece con el ancho: se ve el mismo
    /// tramo de x y, si se eligió uno, de y.
    pub fn pon_caja(&mut self, c: Caja) {
        let ancho = (c.x1 - c.x0) / self.ancho;
        self.escala *= ancho;
        if self.y.is_some() {
            self.aspecto *= (c.y1 - c.y0) / self.alto / ancho;
        }
        (self.en, self.ancho, self.alto) = ((c.x0, c.y1), c.x1 - c.x0, c.y1 - c.y0);
    }

    /// Lo que puede venir en LaTeX.
    pub fn rotulos(&self) -> impl Iterator<Item = &String> {
        self.nombres.iter().chain(self.ejes.iter().flat_map(|(x, y)| [x, y]))
    }

    /// Lo que se lee de la función `i` sobre la gráfica.
    pub fn nombre(&self, i: usize) -> String {
        let f = &self.funciones[i];
        self.nombres.get(i).cloned().unwrap_or_else(|| if f.contains('=') { f.clone() } else { format!("y = {f}") })
    }

    pub fn texto(&self) -> String {
        self.funciones.join("; ")
    }

    pub(crate) fn valida(&self) -> bool {
        let bien = |n: f64| n.is_finite() && n > 0.0;
        let tramo = |t: Option<(f64, f64)>| t.is_none_or(|(a, b)| a.is_finite() && b.is_finite() && b > a);
        tramo(self.x) && tramo(self.y) && bien(self.aspecto) && [self.en, self.centro].iter().all(|p| p.0.is_finite() && p.1.is_finite()) && bien(self.ancho) && bien(self.alto) && bien(self.escala)
    }
}

/// ¿Es LaTeX lo que hay en un rótulo? «t (s)» se lee como texto y «v_C(t)» no.
pub fn es_latex(t: &str) -> bool {
    t.contains(['\\', '_', '^'])
}

/// Una función, en LaTeX, para leerla como en un libro: «y = x^2/4» con su
/// fracción y su exponente. Se lee lo mismo que se dibuja: 1/x(x+1) es
/// (1/x)·(x+1). Nada si no se sabe escribir así.
pub fn en_latex(funcion: &str) -> Option<String> {
    let c: Vec<char> = funcion.chars().collect();
    // «f(x) =» se queda como está.
    let mut i = c.iter().position(|c| *c == '=').map_or(0, |i| i + 1);
    let mut t: String = c[..i].iter().collect();
    let hasta = |i: usize, vale: fn(&char) -> bool| i + c[i..].iter().take_while(|c| vale(c)).count();
    while i < c.len() {
        if c[i].is_ascii_digit() {
            let mut fin = hasta(i, |c| c.is_ascii_digit() || *c == '.');
            t.extend(&c[i..fin]);
            // 1e-3 se lee 1·10⁻³.
            let signo = usize::from(matches!(c.get(fin + 1), Some('-' | '−' | '+')));
            if matches!(c.get(fin), Some('e' | 'E')) && c.get(fin + 1 + signo).is_some_and(char::is_ascii_digit) {
                let cifras = hasta(fin + 1 + signo, char::is_ascii_digit);
                let exponente: String = c[fin + 1..cifras].iter().filter(|c| **c != '+').collect();
                let numero = t.len() - (fin - i);
                // Es un solo número: 1/2e-3 no es (1/2)·10⁻³.
                let suelto = t[..numero].trim_end().chars().next_back().is_none_or(|c| "=+(,;*·".contains(c)) && c[cifras..].iter().find(|c| !c.is_whitespace()) != Some(&'^');
                t.push_str(&format!("*10^({exponente})"));
                if !suelto {
                    t.insert(numero, '(');
                    t.push(')');
                }
                fin = cifras;
            }
            i = fin;
        } else if c[i].is_alphabetic() {
            let fin = hasta(i, |c| c.is_alphabetic());
            let n: String = c[i..fin].iter().collect();
            let v = crate::expr::separa(&n, &["x", "t", "s"]).unwrap_or(vec![n]);
            t.push_str(&v.join(" ").replace("escalón", "escalon"));
            // x(x+1) es un producto y sen(x) no.
            if c.get(fin) == Some(&'(') && !v.last().is_some_and(|n| crate::expr::es_funcion(n)) {
                t.push(' ');
            }
            i = fin;
        } else {
            t.push(c[i]);
            i += 1;
        }
    }
    crate::natural::a_latex(&t).ok()
}

/// Cuándo dejan de cambiar las respuestas en el tiempo, en segundos redondos.
fn hasta_que_se_calma(curvas: &[Expr]) -> Option<f64> {
    let corto = curvas.iter().filter_map(Expr::tiempo).reduce(f64::min)?;
    let quieta = |f: &Expr, t: f64| {
        let en = |a: f64, b: f64| (0..=80).map(move |i| f.evalua(&[a + (b - a) * i as f64 / 80.0]));
        let (min, max) = en(t / 2.0, t).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), y| (a.min(y), b.max(y)));
        let pico = en(0.0, t).fold(0.0, |m: f64, y| m.max(y.abs()));
        max - min <= 0.04 * pico
    };
    // Las que no se calman (una oscilación pura, una rampa) enseñan un rato.
    let n = (0..=20).find(|n| curvas.iter().all(|f| quieta(f, corto * 1.5f64.powi(*n))));
    let t = n.map_or(corto * 20.0, |n| corto * 1.5f64.powi(n));
    Some([1.0, 1.2, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0].map(|k| k * 10f64.powf(t.log10().floor())).into_iter().find(|r| *r >= t * 0.999).unwrap_or(t))
}

/// El tramo de y que ocupan las curvas, con el cero dentro.
fn altura(curvas: &[Expr], x: (f64, f64)) -> (f64, f64) {
    let mut v: Vec<f64> = curvas.iter().flat_map(|f| (0..=400).map(move |i| f.evalua(&[x.0 + (x.1 - x.0) * i as f64 / 400.0]))).filter(|y| y.is_finite()).collect();
    if v.is_empty() {
        return (-1.0, 1.0);
    }
    v.sort_by(f64::total_cmp);
    let (mut a, mut b) = (v[0], v[v.len() - 1]);
    // Un polo no debe aplastar el resto de la curva.
    let (a5, b5) = (v[v.len() / 20], v[v.len() - 1 - v.len() / 20]);
    if b - a > 8.0 * (b5 - a5) && b5 > a5 {
        (a, b) = (a5 - (b5 - a5) * 0.5, b5 + (b5 - a5) * 0.5);
    }
    let (a, b) = (a.min(0.0), b.max(0.0));
    if b - a > 0.0 { (a, b) } else { (-1.0, 1.0) }
}

/// Analiza lo que se escribe como función: `x^2`, `y = x^2` o `y(t) = e^(-t)`.
/// La variable es la del paréntesis; sin él, x o, si no, t.
pub fn compila_funcion(texto: &str) -> Result<Expr, ErrorExpr> {
    let con = |t: &str, v: &str| Expr::analiza(t, &[v]);
    let x_o_t = |t: &str| con(t, "x").or_else(|e| con(t, "t").map_err(|_| e));
    let Some((izq, der)) = texto.split_once('=') else { return x_o_t(texto) };
    let salto = izq.chars().count() + 1;
    let nombre: String = izq.chars().filter(|c| !c.is_whitespace()).collect();
    let letras = |n: &str| !n.is_empty() && n.chars().all(char::is_alphanumeric);
    let r = match nombre.strip_suffix(')').and_then(|n| n.split_once('(')) {
        Some((f, v)) if letras(f) && letras(v) && !v.starts_with(|c: char| c.is_numeric()) => con(der, v),
        None if nombre == "y" => x_o_t(der),
        _ => return Err(ErrorExpr { posicion: 0, mensaje: "escribe y = … o f(x) = …".into() }),
    };
    r.map_err(|e| ErrorExpr { posicion: e.posicion + salto, ..e })
}

/// Varias funciones separadas por «;». Devuelve cada una limpia y compilada.
pub fn compila_funciones(texto: &str) -> Result<Vec<(String, Expr)>, ErrorExpr> {
    let mut salto = 0;
    let mut v = Vec::new();
    for t in texto.split(';') {
        if !t.trim().is_empty() {
            let e = compila_funcion(t).map_err(|e| ErrorExpr { posicion: e.posicion + salto, ..e })?;
            v.push((t.trim().to_string(), e));
        }
        salto += t.chars().count() + 1;
    }
    Ok(v)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn g() -> Grafica {
        Grafica::new((1.0, 2.0), 6.0, vec!["x".into()])
    }

    #[test]
    fn la_vista_de_dentro_encaja_en_el_cuadro() {
        let g = g();
        let v = g.vista(70.0);
        assert_eq!((v.ancho, v.alto), (420.0, 280.0));
        let (a, b) = v.rango_x();
        assert!((a + 6.0).abs() < 1e-9 && (b - 6.0).abs() < 1e-9);
        // El zoom de la pizarra no cambia qué tramo se ve.
        assert!((g.vista(7.0).rango_x().1 - 6.0).abs() < 1e-9);
        let c = g.caja();
        assert_eq!((c.x0, c.y0, c.x1, c.y1), (1.0, -2.0, 7.0, 2.0));
    }

    #[test]
    fn zoom_propio_y_vuelta_al_inicio() {
        let mut g = g();
        let antes = g.clone();
        let mut v = g.vista(70.0);
        let fijo = v.a_mundo(100.0, 50.0);
        v.zoom_en(100.0, 50.0, 3.0);
        g.pon_vista(&v, 70.0);
        assert!((g.escala - 1.5).abs() < 1e-9 && g.caja() == antes.caja(), "el cuadro no se mueve");
        // El punto bajo el cursor sigue ahí aunque la pizarra esté a otro zoom.
        let p = g.vista(35.0).a_mundo(50.0, 25.0);
        assert!((p.0 - fijo.0).abs() < 1e-9 && (p.1 - fijo.1).abs() < 1e-9);
        g.inicio();
        assert_eq!(g, antes);
    }

    #[test]
    fn cambiar_el_tamano_conserva_el_tramo_de_x() {
        let mut g = g();
        g.centro = (2.0, 1.0);
        let antes = g.vista(70.0).rango_x();
        g.pon_caja(Caja { x0: 0.0, y0: -1.0, x1: 9.0, y1: 3.0 });
        let despues = g.vista(70.0).rango_x();
        assert!((antes.0 - despues.0).abs() < 1e-9 && (antes.1 - despues.1).abs() < 1e-9);
        assert_eq!((g.en, g.ancho, g.alto), ((0.0, 3.0), 9.0, 4.0));
    }

    #[test]
    fn formas_de_escribir_una_funcion() {
        for t in ["x^2", "y = x^2", "y=x^2", "f(x) = x^2", "g (x)=x^2"] {
            assert_eq!(compila_funcion(t).unwrap().evalua(&[3.0]), 9.0, "{t}");
        }
        assert!(compila_funcion("x = 3").is_err() && compila_funcion("y = ").is_err() && compila_funcion("(x) = 1").is_err());
        assert_eq!(compila_funcion("y = 2 + z").unwrap_err().posicion, 8);
    }

    #[test]
    fn se_lee_como_en_un_libro() {
        for (t, l) in [
            ("f(x) = x^2/4", r"f(x)=\frac{x^{2}}{4}"),
            ("y = xsen(x)", r"y=x\operatorname{sen}(x)"),
            ("2πx", r"2\pi\,x"),
            ("y = sen²(x) + |x|", r"y=\operatorname{sen}^{2}(x)+|x|"),
            ("1e-3x", r"1\cdot10^{-3}x"),
            ("raiz(x, 3) + 0,5", r"\sqrt[3]{x}+0{,}5"),
            ("y(t) = escalón(1/(s + 1))", r"y(t)=\operatorname{escalon}\left(\frac{1}{s+1}\right)"),
        ] {
            assert_eq!(en_latex(t).as_deref(), Some(l), "{t}");
        }
        // Todo lo que se puede dibujar se puede leer.
        for t in ["f(t) = t(t + 1)", "2e^-x", "x²(x+1)⁻¹", "asin(x) + floor(x)", "2√x", "tau x", "3*x/2", "u(t - 1)", "2.5E6 x"] {
            assert!(compila_funcion(t).is_ok() && en_latex(t).is_some_and(|l| crate::formula::coloca(&l).is_ok()), "{t}");
        }
    }

    /// Lo que se lee sobre la gráfica vale lo mismo que la curva.
    #[test]
    fn la_formula_significa_lo_que_se_dibuja() {
        let piezas = ["x", "2", "3x", "(x+1)", "xsen(x)", "e", "|x|", "2x^2", "√x", "raiz(x, 3)", "1e-1"];
        let mut n = 0;
        for a in piezas {
            for o in ["+", "-", "/", "^", "", " ", "^-", "/-", "·"] {
                for b in piezas {
                    for fin in ["", "/x", "(x+1)", "^2", " cos(x)", "^-(x+1)", "-x"] {
                        let t = format!("{a}{o}{b}{fin}");
                        let Ok(f) = compila_funcion(&t) else { continue };
                        let l = en_latex(&t).unwrap();
                        let vuelta = crate::natural::de_latex(&l).unwrap();
                        let g = compila_funcion(&vuelta).unwrap_or_else(|e| panic!("{t}: {l}: {vuelta}: {e}"));
                        for x in [0.3, 1.7] {
                            let (y, z) = (f.evalua(&[x]), g.evalua(&[x]));
                            assert!(y == z || y.is_nan() && z.is_nan() || (y - z).abs() < 1e-6 * y.abs().max(1e-3), "{t}: {l}: {vuelta}: {y} {z}");
                        }
                        n += 1;
                    }
                }
            }
        }
        assert!(n > 5000, "{n}");
    }

    #[test]
    fn la_variable_puede_ser_el_tiempo() {
        for t in ["y(t) = t^2", "v(t)=t^2", "y = t^2", "t^2"] {
            assert_eq!(compila_funcion(t).unwrap().evalua(&[3.0]), 9.0, "{t}");
        }
        assert!(compila_funcion("y(t) = x").is_err() && compila_funcion("f(2) = x").is_err() && compila_funcion("x + t").is_err());
    }

    #[test]
    fn una_respuesta_se_encuadra_sola() {
        let nueva = |t: &str| {
            let v = compila_funciones(t).unwrap();
            let (textos, curvas): (Vec<_>, Vec<_>) = v.into_iter().unzip();
            g().con_funciones(textos, &curvas)
        };
        let g = nueva("y(t) = escalon(1/(s^2 + 0.5s + 1))");
        let (x, y) = (g.x.unwrap(), g.y.unwrap());
        assert!(x.0 == 0.0 && (8.0..40.0).contains(&x.1) && y.0 == 0.0 && (1.4..1.5).contains(&y.1), "{x:?} {y:?}");
        let v = g.vista(70.0);
        assert!(v.rango_x().0 < 0.0 && v.rango_x().1 > x.1 && v.rango_y().0 < 0.0 && v.rango_y().1 > y.1);
        // En milisegundos también, y sin calmarse nunca no se queda sin tramo.
        assert!(nueva("escalon(1/(1e-3s + 1))").x.unwrap().1 < 0.02);
        assert!(nueva("escalon(1/(s^2 + 1))").x.unwrap().1 >= 10.0);
        // Una función corriente conserva los ejes de siempre.
        assert_eq!(nueva("x^2").x, None);
        let otra = compila_funciones("escalon(1/(10s + 1))").unwrap();
        assert!(g.con_funciones(vec![otra[0].0.clone()], &[otra[0].1.clone()]).x.unwrap().1 > x.1, "más lenta: más tiempo");
        assert_eq!(g.con_funciones(g.funciones.clone(), &[]), g);
        // Al estirarla se ve lo mismo en los dos ejes.
        let mut h = g.clone();
        h.pon_caja(Caja { x0: 0.0, y0: 0.0, x1: 4.0, y1: 5.0 });
        let w = h.vista(70.0);
        assert!((w.rango_y().1 - v.rango_y().1).abs() < 1e-9 && (w.rango_x().1 - v.rango_x().1).abs() < 1e-9);
        assert!(altura(&[compila_funcion("1/x").unwrap()], (-1.0, 1.0)).1 < 50.0, "un polo no aplasta");
    }

    #[test]
    fn varias_funciones() {
        let v = compila_funciones(" y = x^2 ; 2x;").unwrap();
        assert_eq!(v.iter().map(|(t, e)| (t.as_str(), e.evalua(&[3.0]))).collect::<Vec<_>>(), [("y = x^2", 9.0), ("2x", 6.0)]);
        assert_eq!(compila_funciones("x; 2 + z").unwrap_err().posicion, 7);
        assert!(compila_funciones(" ; ").unwrap().is_empty());
    }
}
