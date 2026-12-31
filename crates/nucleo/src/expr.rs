//! Expresiones matemáticas: `sin(a x)/x`, `x^2 - 3x + 2`, `e^(-x^2)`.
//!
//! Las variables se resuelven a posiciones al analizar, así que evaluar no
//! busca nombres: es lo que permite recalcular una curva en cada cuadro.

use std::fmt;
use std::sync::Arc;

use crate::natural::llano;
use crate::sistema::{self, Fraccion, Respuesta};

/// Anidamiento máximo: el texto puede venir de fuera y no debe agotar la pila.
const PROFUNDIDAD_MAX: usize = 200;

#[derive(Debug, Clone, PartialEq)]
pub struct ErrorExpr {
    pub posicion: usize,
    pub mensaje: String,
}

impl fmt::Display for ErrorExpr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (posición {})", self.mensaje, self.posicion + 1)
    }
}

impl std::error::Error for ErrorExpr {}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Func {
    Sin, Cos, Tan, Asin, Acos, Atan, Sinh, Cosh, Tanh,
    Sec, Csc, Cot,
    Exp, Ln, Log10, Raiz, Abs, Piso, Techo, Signo, Escalon,
}

/// Los nombres que no son variables ni funciones.
const CONSTANTES: [(&str, f64); 5] = [("pi", std::f64::consts::PI), ("π", std::f64::consts::PI), ("tau", std::f64::consts::TAU), ("τ", std::f64::consts::TAU), ("e", std::f64::consts::E)];
/// Un nombre más largo no se intenta separar.
const NOMBRE_MAX: usize = 60;

/// Las respuestas de un sistema, por las veces que integran.
pub(crate) fn respuesta(n: &str) -> Option<usize> {
    match n {
        "impulso" => Some(0),
        "escalon" | "escalón" => Some(1),
        "rampa" => Some(2),
        _ => None,
    }
}

pub(crate) fn es_funcion(n: &str) -> bool {
    Func::por_nombre(n).is_some() || respuesta(n).is_some()
}

/// Las piezas de «xsen» o «2πx»: variables y constantes pegadas, y al final
/// quizá una función. Nada si sobra algo que no se conoce.
pub(crate) fn separa(nombre: &str, variables: &[&str]) -> Option<Vec<String>> {
    let c: Vec<char> = nombre.chars().collect();
    if c.is_empty() || c.len() > NOMBRE_MAX {
        return None;
    }
    let valor = |n: &str| variables.contains(&n) || CONSTANTES.iter().any(|k| k.0 == n);
    // Desde cada letra, lo que mide la pieza más larga que deja un resto entendible.
    let mut mide = vec![0; c.len()];
    for i in (0..c.len()).rev() {
        mide[i] = (i + 1..=c.len())
            .rev()
            .find(|fin| {
                let n: String = c[i..*fin].iter().collect();
                if *fin == c.len() { valor(&n) || es_funcion(&n) } else { mide[*fin] > 0 && valor(&n) }
            })
            .map_or(0, |fin| fin - i);
    }
    let mut v = Vec::new();
    let mut i = 0;
    while i < c.len() {
        if mide[i] == 0 {
            return None;
        }
        v.push(c[i..i + mide[i]].iter().collect());
        i += mide[i];
    }
    Some(v)
}

impl Func {
    fn por_nombre(n: &str) -> Option<Self> {
        Some(match n {
            "sin" | "sen" => Self::Sin,
            "cos" => Self::Cos,
            "tan" | "tg" => Self::Tan,
            "asin" | "arcsin" | "arcsen" => Self::Asin,
            "acos" | "arccos" => Self::Acos,
            "atan" | "arctan" => Self::Atan,
            "sinh" | "senh" => Self::Sinh,
            "cosh" => Self::Cosh,
            "tanh" => Self::Tanh,
            "sec" => Self::Sec,
            "csc" => Self::Csc,
            "cot" | "ctg" => Self::Cot,
            "exp" => Self::Exp,
            "ln" => Self::Ln,
            "log" => Self::Log10,
            "sqrt" | "raiz" => Self::Raiz,
            "abs" => Self::Abs,
            "floor" | "piso" => Self::Piso,
            "ceil" | "techo" => Self::Techo,
            "sign" | "signo" => Self::Signo,
            "u" => Self::Escalon,
            _ => return None,
        })
    }

    fn aplica(self, v: f64) -> f64 {
        match self {
            Self::Sin => v.sin(),
            Self::Cos => v.cos(),
            Self::Tan => v.tan(),
            Self::Asin => v.asin(),
            Self::Acos => v.acos(),
            Self::Atan => v.atan(),
            Self::Sinh => v.sinh(),
            Self::Cosh => v.cosh(),
            Self::Tanh => v.tanh(),
            Self::Sec => 1.0 / v.cos(),
            Self::Csc => 1.0 / v.sin(),
            Self::Cot => v.cos() / v.sin(),
            Self::Exp => v.exp(),
            Self::Ln => v.ln(),
            Self::Log10 => v.log10(),
            Self::Raiz => v.sqrt(),
            Self::Abs => v.abs(),
            Self::Piso => v.floor(),
            Self::Techo => v.ceil(),
            Self::Escalon => if v >= 0.0 { 1.0 } else { 0.0 },
            // f64::signum(0.0) es 1; en matemáticas sgn(0) = 0.
            Self::Signo => if v == 0.0 { 0.0 } else { v.signum() },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Nodo {
    Num(f64),
    Var(usize),
    Neg(Box<Nodo>),
    Suma(Box<Nodo>, Box<Nodo>),
    Resta(Box<Nodo>, Box<Nodo>),
    Mult(Box<Nodo>, Box<Nodo>),
    Div(Box<Nodo>, Box<Nodo>),
    Pot(Box<Nodo>, Box<Nodo>),
    Llama(Func, Box<Nodo>),
    /// `raiz(x, 3)`: el radicando y el índice.
    Raiz(Box<Nodo>, Box<Nodo>),
    /// `escalon(G(s))` y compañía, en el instante que diga la primera variable.
    Respuesta(Arc<Respuesta>),
}

impl Nodo {
    /// La expresión como cociente de polinomios en la primera variable.
    fn fraccion(&self) -> Result<Fraccion, String> {
        let f = |num, den| Fraccion { num, den };
        let g = match self {
            Self::Num(x) => f(vec![*x], vec![1.0]),
            Self::Var(_) => f(vec![0.0, 1.0], vec![1.0]),
            Self::Neg(a) => {
                let a = a.fraccion()?;
                f(a.num.iter().map(|c| -c).collect(), a.den)
            }
            Self::Suma(a, b) | Self::Resta(a, b) => {
                let (a, mut b) = (a.fraccion()?, b.fraccion()?);
                if let Self::Resta(..) = self {
                    b.num.iter_mut().for_each(|c| *c = -*c);
                }
                if a.den == b.den {
                    f(sistema::suma(&a.num, &b.num), a.den)
                } else {
                    f(sistema::suma(&sistema::por(&a.num, &b.den), &sistema::por(&b.num, &a.den)), sistema::por(&a.den, &b.den))
                }
            }
            Self::Mult(a, b) => {
                let (a, b) = (a.fraccion()?, b.fraccion()?);
                f(sistema::por(&a.num, &b.num), sistema::por(&a.den, &b.den))
            }
            Self::Div(a, b) => {
                let (a, b) = (a.fraccion()?, b.fraccion()?);
                f(sistema::por(&a.num, &b.den), sistema::por(&a.den, &b.num))
            }
            Self::Pot(a, b) => {
                let e = match b.fraccion()? {
                    Fraccion { num, den } if num.len() == 1 && den == [1.0] && num[0].fract() == 0.0 && num[0].abs() <= sistema::GRADO_MAX as f64 => num[0] as i32,
                    _ => return Err("las potencias de s deben ser enteras y pequeñas".into()),
                };
                let a = a.fraccion()?;
                let a = if e < 0 { f(a.den, a.num) } else { a };
                (0..e.abs()).fold(f(vec![1.0], vec![1.0]), |p, _| f(sistema::por(&p.num, &a.num), sistema::por(&p.den, &a.den)))
            }
            Self::Llama(..) | Self::Raiz(..) | Self::Respuesta(_) => return Err("la función de transferencia solo lleva sumas, productos, cocientes y potencias de s".into()),
        };
        if g.num.len().max(g.den.len()) > 4 * sistema::GRADO_MAX {
            return Err("la función de transferencia es demasiado grande".into());
        }
        Ok(g)
    }
}

/// Una expresión lista para evaluarse muchas veces.
#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    raiz: Nodo,
    variables: Vec<String>,
}

impl Expr {
    /// Analiza `texto`. `variables` fija el orden de los valores que recibe
    /// [`Expr::evalua`]; cualquier otro nombre es un error.
    pub fn analiza(texto: &str, variables: &[&str]) -> Result<Self, ErrorExpr> {
        let mut a = Analizador { c: llano(texto), i: 0, variables, profundidad: 0, en_barras: false, con_comas: false };
        let raiz = a.suma().and_then(|n| {
            a.espacios();
            match a.c.get(a.i) {
                Some((_, c)) => Err(a.error(format!("no esperaba «{c}»"))),
                None => Ok(n),
            }
        });
        // La posición, en el texto tal como se escribió.
        let raiz = raiz.map_err(|e| ErrorExpr { posicion: a.c.get(e.posicion).map_or(texto.chars().count(), |c| c.0), ..e })?;
        Ok(Self { raiz, variables: variables.iter().map(|v| v.to_string()).collect() })
    }

    pub fn variables(&self) -> &[String] {
        &self.variables
    }

    /// Evalúa con los valores en el orden dado al analizar. Fuera del dominio
    /// devuelve NaN o infinito, nunca un pánico.
    pub fn evalua(&self, valores: &[f64]) -> f64 {
        fn ev(n: &Nodo, v: &[f64]) -> f64 {
            match n {
                Nodo::Num(x) => *x,
                Nodo::Var(i) => v.get(*i).copied().unwrap_or(f64::NAN),
                Nodo::Neg(a) => -ev(a, v),
                Nodo::Suma(a, b) => ev(a, v) + ev(b, v),
                Nodo::Resta(a, b) => ev(a, v) - ev(b, v),
                Nodo::Mult(a, b) => ev(a, v) * ev(b, v),
                Nodo::Div(a, b) => ev(a, v) / ev(b, v),
                Nodo::Pot(a, b) => {
                    let e = ev(b, v);
                    let base = ev(a, v);
                    if e.fract() == 0.0 && e.abs() <= 64.0 { base.powi(e as i32) } else { base.powf(e) }
                }
                Nodo::Llama(f, a) => f.aplica(ev(a, v)),
                Nodo::Raiz(a, n) => {
                    let (a, n) = (ev(a, v), ev(n, v));
                    // Las de índice impar también existen para números negativos.
                    let r = if n == 3.0 { a.abs().cbrt() } else { a.abs().powf(1.0 / n) };
                    if a >= 0.0 { r } else if n.rem_euclid(2.0) == 1.0 { -r } else { f64::NAN }
                }
                Nodo::Respuesta(r) => r.en(v.first().copied().unwrap_or(f64::NAN)),
            }
        }
        ev(&self.raiz, valores)
    }

    /// El tiempo más corto de los sistemas que contiene, si hay alguno.
    pub fn tiempo(&self) -> Option<f64> {
        fn busca(n: &Nodo) -> Option<f64> {
            match n {
                Nodo::Num(_) | Nodo::Var(_) => None,
                Nodo::Neg(a) | Nodo::Llama(_, a) => busca(a),
                Nodo::Suma(a, b) | Nodo::Resta(a, b) | Nodo::Mult(a, b) | Nodo::Div(a, b) | Nodo::Pot(a, b) | Nodo::Raiz(a, b) => [busca(a), busca(b)].into_iter().flatten().reduce(f64::min),
                Nodo::Respuesta(r) => Some(r.tiempo()),
            }
        }
        busca(&self.raiz)
    }
}

struct Analizador<'a> {
    c: Vec<(usize, char)>,
    i: usize,
    variables: &'a [&'a str],
    profundidad: usize,
    /// Dentro de |…|: la siguiente barra la cierra.
    en_barras: bool,
    /// En raiz(x, 3) la coma separa; en lo demás, 0,5 es medio.
    con_comas: bool,
}

impl Analizador<'_> {
    fn error(&self, mensaje: impl Into<String>) -> ErrorExpr {
        ErrorExpr { posicion: self.i.min(self.c.len()), mensaje: mensaje.into() }
    }

    fn espacios(&mut self) {
        while self.c.get(self.i).is_some_and(|(_, c)| c.is_whitespace()) {
            self.i += 1;
        }
    }

    fn mira(&mut self) -> Option<char> {
        self.espacios();
        self.c.get(self.i).map(|(_, c)| *c)
    }

    fn come(&mut self, opciones: &[char]) -> Option<char> {
        let c = self.mira()?;
        opciones.contains(&c).then(|| { self.i += 1; c })
    }

    /// Lo que hay entre paréntesis, ya abiertos, sin cerrarlos.
    fn dentro(&mut self, en_barras: bool, con_comas: bool) -> Result<Nodo, ErrorExpr> {
        let fuera = (self.en_barras, self.con_comas);
        (self.en_barras, self.con_comas) = (en_barras, con_comas);
        let n = self.suma();
        (self.en_barras, self.con_comas) = fuera;
        n
    }

    fn cierra(&mut self) -> Result<(), ErrorExpr> {
        self.come(&[')']).map(|_| ()).ok_or_else(|| self.error("falta «)»"))
    }

    fn suma(&mut self) -> Result<Nodo, ErrorExpr> {
        self.profundidad += 1;
        if self.profundidad > PROFUNDIDAD_MAX {
            return Err(self.error("expresión demasiado anidada"));
        }
        let mut izq = self.producto()?;
        while let Some(op) = self.come(&['+', '-', '−']) {
            let der = self.producto()?;
            izq = if op == '+' { Nodo::Suma(izq.into(), der.into()) } else { Nodo::Resta(izq.into(), der.into()) };
        }
        self.profundidad -= 1;
        Ok(izq)
    }

    fn producto(&mut self) -> Result<Nodo, ErrorExpr> {
        let mut izq = self.signo()?;
        loop {
            if let Some(op) = self.come(&['*', '·', '×', '/', '÷']) {
                let der = self.signo()?;
                izq = if matches!(op, '/' | '÷') { Nodo::Div(izq.into(), der.into()) } else { Nodo::Mult(izq.into(), der.into()) };
            } else if self.mira().is_some_and(|c| c.is_alphanumeric() || "(.√".contains(c) || c == '|' && !self.en_barras) {
                // Producto implícito: 2x, 3sin(x), (x+1)(x-1), 2|x|.
                let der = self.potencia()?;
                izq = Nodo::Mult(izq.into(), der.into());
            } else {
                return Ok(izq);
            }
        }
    }

    /// El signo liga menos que la potencia: -x^2 es -(x^2).
    fn signo(&mut self) -> Result<Nodo, ErrorExpr> {
        let mut negativo = false;
        while let Some(op) = self.come(&['-', '−', '+']) {
            negativo ^= op != '+';
        }
        let n = self.potencia()?;
        Ok(if negativo { Nodo::Neg(n.into()) } else { n })
    }

    fn potencia(&mut self) -> Result<Nodo, ErrorExpr> {
        let base = self.atomo()?;
        if self.come(&['^']).is_none() {
            return Ok(base);
        }
        self.profundidad += 1;
        if self.profundidad > PROFUNDIDAD_MAX {
            return Err(self.error("expresión demasiado anidada"));
        }
        // Asocia a la derecha: 2^3^2 = 2^(3^2).
        let exponente = self.signo()?;
        self.profundidad -= 1;
        Ok(Nodo::Pot(base.into(), exponente.into()))
    }

    fn atomo(&mut self) -> Result<Nodo, ErrorExpr> {
        match self.mira() {
            None => Err(self.error("la expresión está incompleta")),
            Some('(') => {
                self.i += 1;
                let n = self.dentro(false, false)?;
                self.cierra()?;
                Ok(n)
            }
            Some('|') => {
                self.i += 1;
                let n = self.dentro(true, false)?;
                self.come(&['|']).ok_or_else(|| self.error("falta «|»"))?;
                Ok(Nodo::Llama(Func::Abs, n.into()))
            }
            Some('√') => {
                self.i += 1;
                self.profundidad += 1;
                if self.profundidad > PROFUNDIDAD_MAX {
                    return Err(self.error("expresión demasiado anidada"));
                }
                let n = self.atomo()?;
                self.profundidad -= 1;
                Ok(Nodo::Llama(Func::Raiz, n.into()))
            }
            Some(c) if c.is_ascii_digit() || c == '.' => self.numero(),
            Some(c) if c.is_alphabetic() => self.nombre(),
            Some(c) => Err(self.error(format!("no esperaba «{c}»"))),
        }
    }

    fn numero(&mut self) -> Result<Nodo, ErrorExpr> {
        let inicio = self.i;
        while self.c.get(self.i).is_some_and(|(_, c)| c.is_ascii_digit() || *c == '.') {
            self.i += 1;
        }
        let mira = |i: usize| self.c.get(i).map(|(_, c)| *c);
        // 0,5 es lo mismo que 0.5.
        let sin_punto = self.c[inicio..self.i].iter().all(|(_, c)| *c != '.');
        if !self.con_comas && sin_punto && mira(self.i) == Some(',') && mira(self.i + 1).is_some_and(|c| c.is_ascii_digit()) {
            self.i += 1;
            while mira(self.i).is_some_and(|c| c.is_ascii_digit()) {
                self.i += 1;
            }
        }
        // 1e-3 y 2.2E6 son notación científica; el número e se escribe 2e o 2 e - 3.
        if matches!(mira(self.i), Some('e' | 'E')) {
            let cifras = self.i + if matches!(mira(self.i + 1), Some('-' | '−' | '+')) { 2 } else { 1 };
            if mira(cifras).is_some_and(|c| c.is_ascii_digit()) {
                self.i = cifras;
                while self.c.get(self.i).is_some_and(|(_, c)| c.is_ascii_digit()) {
                    self.i += 1;
                }
            }
        }
        let t: String = self.c[inicio..self.i].iter().map(|(_, c)| match c { '−' => '-', ',' => '.', c => *c }).collect();
        t.parse().map(Nodo::Num).map_err(|_| ErrorExpr { posicion: inicio, mensaje: format!("«{t}» no es un número") })
    }

    fn nombre(&mut self) -> Result<Nodo, ErrorExpr> {
        let inicio = self.i;
        while self.c.get(self.i).is_some_and(|(_, c)| c.is_alphanumeric() || *c == '_') {
            self.i += 1;
        }
        let todo: String = self.c[inicio..self.i].iter().map(|(_, c)| *c).collect();
        // «xsen(x)» es x·sen(x): se lee la primera pieza y lo demás la multiplica.
        let Some(t) = separa(&todo, self.variables).map(|mut v| v.swap_remove(0)) else {
            let letras = todo.trim_end_matches(|c: char| c.is_ascii_digit());
            let mensaje = match separa(letras, self.variables) {
                Some(_) => format!("«{todo}» no se entiende: ¿{letras}^{0} o {0}{letras}?", &todo[letras.len()..]),
                None => format!("no conozco «{todo}»; las variables son: {}", self.variables.join(", ")),
            };
            return Err(ErrorExpr { posicion: inicio, mensaje });
        };
        self.i = inicio + t.chars().count();
        if let Some(p) = self.variables.iter().position(|v| *v == t) {
            return Ok(Nodo::Var(p));
        }
        if let Some((_, n)) = CONSTANTES.iter().find(|k| k.0 == t) {
            return Ok(Nodo::Num(*n));
        }
        if let Some(k) = respuesta(&t) {
            self.come(&['(']).ok_or_else(|| self.error(format!("«{t}» necesita una función de transferencia: {t}(1/(s+1))")))?;
            // Dentro, la única variable es s.
            let fuera = std::mem::replace(&mut self.variables, &["s"]);
            let g = self.dentro(false, false);
            self.variables = fuera;
            let g = g?;
            self.cierra()?;
            let r = g.fraccion().and_then(|g| Respuesta::new(&g, k)).map_err(|mensaje| ErrorExpr { posicion: inicio, mensaje })?;
            return Ok(Nodo::Respuesta(r.into()));
        }
        if let Some(f) = Func::por_nombre(&t) {
            // sen²(x), como en los libros.
            let exponente = match self.come(&['^']) {
                Some(_) => {
                    let inversa = || ErrorExpr { posicion: inicio, mensaje: "la función inversa se escribe arcsen(x), arccos(x) o arctan(x)".into() };
                    if matches!(self.mira(), Some('-' | '−')) {
                        return Err(inversa());
                    }
                    Some(self.atomo()?).map(|n| if n == Nodo::Neg(Nodo::Num(1.0).into()) { Err(inversa()) } else { Ok(n) }).transpose()?
                }
                None => None,
            };
            self.come(&['(']).ok_or_else(|| self.error(format!("«{t}» necesita paréntesis: {t}(x)")))?;
            let n = self.dentro(false, f == Func::Raiz)?;
            let n = if f == Func::Raiz && self.come(&[',']).is_some() {
                Nodo::Raiz(n.into(), self.dentro(false, false)?.into())
            } else {
                Nodo::Llama(f, n.into())
            };
            self.cierra()?;
            return Ok(match exponente {
                Some(e) => Nodo::Pot(n.into(), e.into()),
                None => n,
            });
        }
        unreachable!("separa solo da nombres conocidos")
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn v(t: &str, x: f64) -> f64 {
        Expr::analiza(t, &["x"]).unwrap_or_else(|e| panic!("{t}: {e}")).evalua(&[x])
    }

    #[track_caller]
    fn igual(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-12, "{a} ≠ {b}");
    }

    #[test]
    fn respuestas_de_sistemas() {
        let e = std::f64::consts::E;
        let cerca = |t: &str, x: f64, y: f64| assert!((v(t, x) - y).abs() < 1e-9, "{t}: {} ≠ {y}", v(t, x));
        cerca("escalon(1/(s+1))", 1.0, 1.0 - 1.0 / e);
        cerca("5*escalón(1/(s+1)) - 1", 1.0, 4.0 - 5.0 / e);
        cerca("impulso(1/(s+1)^2)", 1.0, 1.0 / e);
        cerca("rampa(1/(s+1))", 1.0, 1.0 / e);
        // Lazo cerrado: G/(1+G) con G = 1/s.
        cerca("escalon((1/s)/(1 + 1/s))", 1.0, 1.0 - 1.0 / e);
        cerca("escalon(1/(s² + 2s + 1))", 2.0, 1.0 - 3.0 / (e * e));
        cerca("u(x - 1)", 0.5, 0.0);
        // Valores de componentes: 1e-3 no es 1·e − 3.
        cerca("2.5e-3 x", 2.0, 0.005);
        cerca("1E6 + 2e+1", 0.0, 1_000_020.0);
        cerca("2e - 3", 0.0, 2.0 * e - 3.0);
        cerca("2e^x", 1.0, 2.0 * e);
        cerca("escalon(1/(1e-3s + 1))", 1e-3, 1.0 - 1.0 / e);
        assert!(Expr::analiza("x", &["x"]).unwrap().tiempo().is_none());
        assert!((Expr::analiza("2 escalon(1/(0.5s+1))", &["x"]).unwrap().tiempo().unwrap() - 0.5).abs() < 1e-9);
        for (t, dice) in [("escalon(x)", "s"), ("escalon(s^2)", "grado"), ("escalon(sin(s))", "transferencia"), ("escalon", "función de transferencia"), ("escalon(1/(s+1)", ")"), ("escalon(1/s^0.5)", "enteras"), ("s", "no conozco")] {
            let e = Expr::analiza(t, &["x"]).unwrap_err().mensaje;
            assert!(e.contains(dice), "{t}: {e}");
        }
    }

    #[test]
    fn precedencia_y_signos() {
        igual(v("1+2*3", 0.0), 7.0);
        igual(v("-x^2", 3.0), -9.0);
        igual(v("-x²", 3.0), -9.0);
        igual(v("2x²(x+1)⁻¹", 3.0), 4.5);
        // Como llega «^(», «^-» y «^s» de un teclado con ^ muerta.
        igual(v("2⁽x+1)", 3.0), 16.0);
        igual(v("2⁻x", 3.0), 0.125);
        igual(v("2ŝen(x)", 0.0), 1.0);
        assert_eq!(Expr::analiza("x² + z", &["x"]).unwrap_err().posicion, 5);
        assert!(Expr::analiza("²", &["x"]).is_err() && Expr::analiza("x⁻", &["x"]).is_err());
        igual(v("(-x)^2", 3.0), 9.0);
        igual(v("2^3^2", 0.0), 512.0);
        igual(v("2^-1", 0.0), 0.5);
        igual(v("8/4/2", 0.0), 1.0);
        igual(v("5 - -2", 0.0), 7.0);
        igual(v("10-3-2", 0.0), 5.0);
    }

    #[test]
    fn producto_implicito() {
        igual(v("2x", 4.0), 8.0);
        igual(v("3sin(x)", 1.0), 3.0 * 1f64.sin());
        igual(v("(x+1)(x-1)", 5.0), 24.0);
        igual(v("2x^2", 3.0), 18.0);
        igual(v("2 pi x", 1.0), std::f64::consts::TAU);
        igual(v("x^2 - 3x + 2", 2.0), 0.0);
    }

    #[test]
    fn funciones_y_constantes() {
        igual(v("sen(pi/2)", 0.0), 1.0);
        igual(v("ln(e)", 0.0), 1.0);
        igual(v("log(1000)", 0.0), 3.0);
        igual(v("raiz(x)", 9.0), 3.0);
        igual(v("e^(-x^2)", 1.0), (-1f64).exp());
        igual(v("signo(x)", 0.0), 0.0);
        igual(v("abs(-3)", 0.0), 3.0);
    }

    /// Lo que se escribe a mano o como en los libros, sin aprender nada.
    #[test]
    fn escritura_natural() {
        igual(v("|x|", -3.0), 3.0);
        igual(v("2|x - 1| + 1", -1.0), 5.0);
        igual(v("||x| - 5|", -3.0), 2.0);
        igual(v("|x|(x+1)|x|", -2.0), -4.0);
        igual(v("|(|x|)|/|2|", -4.0), 2.0);
        igual(v("√x", 9.0), 3.0);
        igual(v("2√(x+7)", 9.0), 8.0);
        igual(v("raiz(x, 3)", -27.0), -3.0);
        igual(v("raiz(x+1,4)", 15.0), 2.0);
        igual(v("raiz(2)", 0.0), 2f64.sqrt());
        assert!(v("raiz(x, 4)", -16.0).is_nan() && v("raiz(x, 2)", -1.0).is_nan());
        igual(v("0,5x + 1,25", 2.0), 2.25);
        igual(v("raiz(0,25)", 0.0), 0.0);
        igual(v("raiz((0,25), 2)", 0.0), 0.5);
        igual(v("sen²(x) + cos^2(x)", 0.7), 1.0);
        igual(v("2sen^2(x)", 0.7), 2.0 * 0.7f64.sin().powi(2));
        igual(v("xsen(x)", 2.0), 2.0 * 2f64.sin());
        igual(v("2πx", 1.0), std::f64::consts::TAU);
        igual(v("pix + xe", 1.0), std::f64::consts::PI + std::f64::consts::E);
        igual(v("xx", 3.0), 9.0);
        igual(v("tan(x)exp(x)", 1.0), 1f64.tan() * 1f64.exp());
        igual(v("sec(x)cos(x) + csc(x)sen(x) + ctg(x)tan(x)", 1.0), 3.0);
        assert!((Expr::analiza("t escalon(1/(s+1))", &["t"]).unwrap().evalua(&[1.0]) - (1.0 - (-1f64).exp())).abs() < 1e-9);
        for (t, dice) in [("x2", "¿x^2 o 2x?"), ("|x", "falta «|»"), ("sen^-1(x)", "arcsen"), ("sen^(-1)(x)", "arcsen"), ("xsen x", "necesita paréntesis"), ("foo(x)", "no conozco «foo»"), ("xz", "no conozco «xz»"), ("raiz(x, 3, 2)", ")"), ("cos(x, 3)", ")"), ("1,2,3", ","), ("√", "incompleta"), ("||", "incompleta"), ("|x|)", "no esperaba")] {
            let e = Expr::analiza(t, &["x"]).err().map_or(String::new(), |e| e.mensaje);
            assert!(e.contains(dice), "{t}: {e}");
        }
        assert!(Expr::analiza(&"√".repeat(100_000), &["x"]).is_err() && Expr::analiza(&"|".repeat(100_000), &["x"]).is_err());
        assert!(Expr::analiza(&"x".repeat(100_000), &["x"]).is_err());
    }

    #[test]
    fn varias_variables_en_orden() {
        let e = Expr::analiza("a x + b", &["x", "a", "b"]).unwrap();
        igual(e.evalua(&[2.0, 3.0, 4.0]), 10.0);
    }

    #[test]
    fn fuera_de_dominio_no_entra_en_panico() {
        assert!(v("sqrt(x)", -1.0).is_nan());
        assert!(v("ln(x)", -1.0).is_nan());
        assert!(v("1/x", 0.0).is_infinite());
        assert!(Expr::analiza("x", &["x"]).unwrap().evalua(&[]).is_nan());
    }

    #[test]
    fn errores_claros() {
        for t in ["", "2+", "(x", "x)", "sin x", "foo(x)", "2..3", "x $ 2", "*x", "y"] {
            assert!(Expr::analiza(t, &["x"]).is_err(), "«{t}» debería fallar");
        }
        let e = Expr::analiza("2 + z", &["x"]).unwrap_err();
        assert_eq!(e.posicion, 4);
    }

    #[test]
    fn anidamiento_excesivo_es_error_no_desborde() {
        assert!(Expr::analiza(&"(".repeat(100_000), &["x"]).is_err());
        assert!(Expr::analiza(&"2^".repeat(100_000), &["x"]).is_err());
    }
}
