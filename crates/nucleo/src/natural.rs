//! Ecuaciones escritas como en una calculadora: `(x+1)/2`, `raiz(3x)`, `alfa`.
//!
//! Se guardan siempre en LaTeX: `a_latex` las traduce y `de_latex` las trae de
//! vuelta para editarlas. Lo que no se puede traer sin cambiarlo da `None`.

use std::ops::Range;

use Clase::*;

use crate::formula::{self, DisplayItem, DisplayList};

/// Un hueco por rellenar.
pub const CASILLA: char = '□';

/// La coma de «0,25» mientras se traduce: dentro de `matriz(…)` la coma separa.
const DECIMAL: char = '\u{1}';
const HONDO_MAX: usize = 60;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Clase {
    Operando,
    /// Lo siguiente es suyo: `sen`, `∑`, `∂`.
    Prefijo,
    Signo,
    Por,
    Relacion,
    Otro,
}

/// Carácter, LaTeX y nombres con los que se escribe.
const LETRAS: &[(char, &str, &str)] = &[
    ('α', r"\alpha", "alfa alpha"),
    ('β', r"\beta", "beta"),
    ('γ', r"\gamma", "gamma"),
    ('δ', r"\delta", "delta"),
    ('ε', r"\varepsilon", "epsilon"),
    ('ϵ', r"\epsilon", ""),
    ('ζ', r"\zeta", "zeta"),
    ('η', r"\eta", "eta"),
    ('θ', r"\theta", "theta tita"),
    ('ϑ', r"\vartheta", ""),
    ('ι', r"\iota", "iota"),
    ('κ', r"\kappa", "kappa"),
    ('λ', r"\lambda", "lambda"),
    ('μ', r"\mu", "mu"),
    ('ν', r"\nu", "nu"),
    ('ξ', r"\xi", "xi"),
    ('π', r"\pi", "pi"),
    ('ρ', r"\rho", "rho"),
    ('σ', r"\sigma", "sigma"),
    ('τ', r"\tau", "tau"),
    ('υ', r"\upsilon", "upsilon"),
    ('φ', r"\varphi", "phi fi"),
    ('ϕ', r"\phi", ""),
    ('χ', r"\chi", "chi"),
    ('ψ', r"\psi", "psi"),
    ('ω', r"\omega", "omega"),
    ('Γ', r"\Gamma", "Gamma"),
    ('Δ', r"\Delta", "Delta"),
    ('Θ', r"\Theta", "Theta"),
    ('Λ', r"\Lambda", "Lambda"),
    ('Ξ', r"\Xi", "Xi"),
    ('Π', r"\Pi", "Pi"),
    ('Σ', r"\Sigma", "Sigma"),
    ('Φ', r"\Phi", "Phi Fi"),
    ('Ψ', r"\Psi", "Psi"),
    ('Ω', r"\Omega", "Omega"),
    ('∞', r"\infty", "inf infinito"),
    ('∂', r"\partial", "parcial"),
    ('∇', r"\nabla", "nabla"),
    ('ℏ', r"\hbar", "hbar"),
    ('ℓ', r"\ell", ""),
    ('∅', r"\varnothing", ""),
    ('ℝ', r"\mathbb{R}", "reales"),
    ('ℂ', r"\mathbb{C}", ""),
    ('ℤ', r"\mathbb{Z}", ""),
    ('ℕ', r"\mathbb{N}", ""),
    ('ℚ', r"\mathbb{Q}", ""),
];

const SIGNOS: &[(char, &str, Clase)] = &[
    ('+', "+", Signo),
    ('-', "-", Signo),
    ('±', r"\pm", Signo),
    ('∓', r"\mp", Signo),
    ('∪', r"\cup", Signo),
    ('∩', r"\cap", Signo),
    ('·', r"\cdot", Por),
    ('×', r"\times", Por),
    ('÷', r"\div", Por),
    ('∗', "*", Por),
    ('∘', r"\circ", Por),
    ('∕', "/", Por),
    ('=', "=", Relacion),
    ('<', "<", Relacion),
    ('>', ">", Relacion),
    ('≤', r"\le", Relacion),
    ('≥', r"\ge", Relacion),
    ('≠', r"\ne", Relacion),
    ('≈', r"\approx", Relacion),
    ('≡', r"\equiv", Relacion),
    ('∼', r"\sim", Relacion),
    ('∝', r"\propto", Relacion),
    ('≪', r"\ll", Relacion),
    ('≫', r"\gg", Relacion),
    ('→', r"\to", Relacion),
    ('⇒', r"\Rightarrow", Relacion),
    ('⇔', r"\Leftrightarrow", Relacion),
    ('∈', r"\in", Relacion),
    ('∉', r"\notin", Relacion),
    ('⊂', r"\subset", Relacion),
    ('⊥', r"\perp", Relacion),
    ('∥', r"\parallel", Relacion),
    (',', ",", Otro),
    (';', ";", Otro),
    (':', ":", Otro),
    ('∀', r"\forall", Otro),
    ('∃', r"\exists", Otro),
    ('∠', r"\angle", Otro),
    ('…', r"\ldots", Operando),
    ('⋯', r"\cdots", Operando),
    ('‖', r"\|", Operando),
    ('%', r"\%", Operando),
    ('#', r"\#", Operando),
    ('$', r"\$", Operando),
];

/// Lo que se teclea en su lugar; primero lo más largo.
const TECLEADOS: &[(&str, char)] = &[
    ("<=>", '⇔'),
    ("...", '…'),
    ("<=", '≤'),
    (">=", '≥'),
    ("!=", '≠'),
    ("~=", '≈'),
    ("=>", '⇒'),
    ("->", '→'),
    ("+-", '±'),
    ("<<", '≪'),
    (">>", '≫'),
    ("*", '·'),
    ("⋅", '·'),
    ("−", '-'),
    ("~", '∼'),
    ("÷", '÷'),
];

/// Otros nombres de LaTeX para lo mismo.
const SINONIMOS: &[(&str, char)] = &[
    (r"\leq", '≤'),
    (r"\geq", '≥'),
    (r"\neq", '≠'),
    (r"\rightarrow", '→'),
    (r"\dots", '…'),
    (r"\emptyset", '∅'),
    (r"\ast", '∗'),
];

const FUNCIONES: &[(&str, &str)] = &[
    ("sen", r"\operatorname{sen}"),
    ("sin", r"\sin"),
    ("cos", r"\cos"),
    ("tan", r"\tan"),
    ("tg", r"\operatorname{tg}"),
    ("cot", r"\cot"),
    ("sec", r"\sec"),
    ("csc", r"\csc"),
    ("arcsen", r"\operatorname{arcsen}"),
    ("arcsin", r"\arcsin"),
    ("arccos", r"\arccos"),
    ("arctan", r"\arctan"),
    ("senh", r"\operatorname{senh}"),
    ("sinh", r"\sinh"),
    ("cosh", r"\cosh"),
    ("tanh", r"\tanh"),
    ("ln", r"\ln"),
    ("log", r"\log"),
    ("exp", r"\exp"),
    ("ctg", r"\operatorname{ctg}"),
    ("signo", r"\operatorname{signo}"),
    ("piso", r"\operatorname{piso}"),
    ("techo", r"\operatorname{techo}"),
    ("escalon", r"\operatorname{escalon}"),
    ("impulso", r"\operatorname{impulso}"),
    ("rampa", r"\operatorname{rampa}"),
    ("max", r"\max"),
    ("min", r"\min"),
    ("det", r"\det"),
    ("sgn", r"\operatorname{sgn}"),
    ("grad", r"\operatorname{grad}"),
    ("rot", r"\operatorname{rot}"),
    ("div", r"\operatorname{div}"),
];

const GRANDES: &[(char, &str, &str)] = &[
    ('∫', r"\int", "integral int"),
    ('∬', r"\iint", "iint"),
    ('∮', r"\oint", "oint"),
    ('∑', r"\sum", "suma sum"),
    ('∏', r"\prod", "producto prod"),
    ('\0', r"\lim", "limite lim"),
];

/// Nombres con paréntesis. Los primeros también valen sin ellos: `raiz 2`.
const SUELTAS: &[&str] = &["raiz", "sqrt", "vec", "vector", "punto", "puntos", "gorro", "barra", "negrita"];
const ESTRUCTURAS: &[&str] = &["abs", "norma", "matriz", "determinante", "casos", "pasos", "recuadro", "derivada", "parcial"];

const CON_GORRO: &str = "ÂÊÎÔÛĈĜĤĴŜŴŶẐâêîôûĉĝĥĵŝŵŷẑ";
const SIN_GORRO: &str = "AEIOUCGHJSWYZaeioucghjswyz";

fn sin_gorro(c: char) -> Option<char> {
    CON_GORRO.chars().position(|g| g == c).and_then(|i| SIN_GORRO.chars().nth(i))
}

/// El texto con los exponentes puestos con `^`, y de dónde sale cada carácter.
///
/// En muchos teclados `^` es tecla muerta y se junta con lo siguiente: «x^2»
/// llega como «x²», «x^(» como «x⁽» y «e^s» como «eŝ».
pub(crate) fn llano(texto: &str) -> Vec<(usize, char)> {
    const VOLADOS: &str = "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁿⁱ";
    let mut v: Vec<(usize, char)> = Vec::new();
    let (mut volado, mut comillas) = (false, false);
    for (i, c) in texto.chars().enumerate() {
        comillas ^= c == '"';
        let alto = VOLADOS.chars().position(|e| e == c).and_then(|n| "0123456789+-=()ni".chars().nth(n));
        let tras = v.last().is_some_and(|(_, a)| a.is_alphanumeric() || ")]}'□".contains(*a));
        match (alto, sin_gorro(c)) {
            (Some(d), _) if !comillas => {
                if !volado {
                    v.push((i, '^'));
                }
                v.push((i, d));
            }
            (_, Some(d)) if !comillas && tras => v.extend([(i, '^'), (i, d)]),
            _ => v.push((i, c)),
        }
        volado = alto.is_some();
    }
    v
}

fn es_letra(c: char) -> bool {
    c.is_alphabetic() || c == CASILLA || LETRAS.iter().any(|l| l.0 == c)
}

fn es_latina(c: char) -> bool {
    c.is_ascii_alphabetic() || "áéíóúüñÁÉÍÓÚÜÑ".contains(c)
}

fn sin_tildes(t: &str) -> String {
    t.chars().map(|c| "áéíóúüÁÉÍÓÚÜ".chars().position(|a| a == c).and_then(|i| "aeiouuAEIOUU".chars().nth(i)).unwrap_or(c)).collect()
}

fn entre(nombres: &str, n: &str) -> bool {
    nombres.split(' ').any(|x| x == n && !n.is_empty())
}

fn letra_por_nombre(n: &str) -> Option<&'static str> {
    LETRAS.iter().find(|l| entre(l.2, n)).map(|l| l.1)
}

/// Añade LaTeX sin que un nombre se trague la letra siguiente, o la que irá en
/// la casilla: `\pi x`.
fn pega(a: &mut String, b: &str) {
    let nombre = a.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    if nombre.len() < a.len() && nombre.ends_with('\\') && b.starts_with(|c: char| c.is_ascii_alphabetic() || c == CASILLA) {
        a.push(' ');
    }
    a.push_str(b);
}

fn pegado(a: &str, b: &str) -> String {
    let mut a = a.to_string();
    pega(&mut a, b);
    a
}

fn encierra(abre: &str, t: &str, cierra: &str, alto: bool) -> String {
    let mut s = if alto { format!(r"\left{abre}") } else { abre.to_string() };
    pega(&mut s, t);
    pega(&mut s, &if alto { format!(r"\right{cierra}") } else { cierra.to_string() });
    s
}

// ---- de natural a LaTeX ----

struct Parte {
    tex: String,
    clase: Clase,
    /// Más alto que una línea: los paréntesis de alrededor crecen.
    alto: bool,
    /// Lo de dentro, si es un paréntesis: sobra en una fracción o un exponente.
    dentro: Option<String>,
    /// Letras: `V_i(s)` es una sola cosa debajo de una fracción.
    palabra: bool,
    /// Espacios que lleva delante.
    antes: usize,
    sub: bool,
    sup: bool,
}

impl Parte {
    fn new(tex: impl Into<String>, clase: Clase) -> Self {
        Self { tex: tex.into(), clase, alto: false, dentro: None, palabra: false, antes: 0, sub: false, sup: false }
    }

    fn alta(tex: String, alto: bool) -> Self {
        Self { alto, ..Self::new(tex, Operando) }
    }

    fn suelta(self) -> String {
        self.dentro.unwrap_or(self.tex)
    }

    fn eleva(&mut self, e: &str) {
        if self.sup {
            self.tex = format!("{{{}}}", self.tex);
        }
        self.tex.push_str(&format!("^{{{e}}}"));
        self.sup = true;
    }
}

fn une(v: &[Parte]) -> String {
    let mut s = String::new();
    for (i, p) in v.iter().enumerate() {
        match p.antes {
            0 => {}
            _ if i == 0 => {}
            6.. => pega(&mut s, r"\qquad"),
            3.. => pega(&mut s, r"\quad"),
            _ if v[i - 1].clase == Operando && p.clase == Operando => s.push_str(r"\,"),
            _ => {}
        }
        pega(&mut s, &p.tex);
    }
    s
}

struct Arg {
    tex: String,
    /// Una suma: detrás de ∫ o ∑ necesita paréntesis.
    suma: bool,
    alto: bool,
    simple: bool,
}

impl Arg {
    fn de(v: &[Parte]) -> Self {
        Self {
            tex: if v.is_empty() { CASILLA.to_string() } else { une(v) },
            suma: v.iter().skip(1).any(|p| p.clase == Signo),
            alto: v.iter().any(|p| p.alto),
            simple: v.iter().all(|p| matches!(p.clase, Operando | Prefijo) && p.antes == 0 && !p.alto),
        }
    }

    fn cuerpo(&self) -> String {
        if self.suma { encierra("(", &self.tex, ")", self.alto) } else { self.tex.clone() }
    }
}

struct Lector {
    c: Vec<char>,
    i: usize,
    hondo: usize,
    /// La coma separa argumentos; si no, «0,25» es un decimal.
    separa: bool,
    /// `&` marca dónde se alinean los pasos.
    alinea: bool,
}

impl Lector {
    fn new(t: &str) -> Self {
        Self { c: llano(t).into_iter().map(|(_, c)| c).collect(), i: 0, hondo: 0, separa: false, alinea: false }
    }

    fn mira(&self, n: usize) -> Option<char> {
        self.c.get(self.i + n).copied()
    }

    fn toma(&mut self) -> Option<char> {
        let c = self.mira(0);
        self.i += c.is_some() as usize;
        c
    }

    fn espacios(&mut self) -> usize {
        let n = self.c[self.i..].iter().take_while(|c| c.is_whitespace()).count();
        self.i += n;
        n
    }

    fn mientras(&mut self, f: impl Fn(char) -> bool) -> String {
        let s: String = self.c[self.i..].iter().take_while(|c| f(**c)).collect();
        self.i += s.chars().count();
        s
    }

    /// ¿Está `c` más adelante, antes de que se cierre lo que hay abierto?
    fn hay(&self, c: char) -> bool {
        let (mut nivel, mut comillas) = (0i32, false);
        for &x in &self.c[self.i..] {
            comillas ^= x == '"';
            match x {
                _ if comillas => {}
                _ if x == c && nivel == 0 => return true,
                ',' | ';' if self.separa && nivel == 0 => return false,
                '(' | '[' | '{' => nivel += 1,
                ')' | ']' | '}' => nivel -= 1,
                _ => {}
            }
            if nivel < 0 {
                return false;
            }
        }
        false
    }

    fn secuencia(&mut self, fin: &[char]) -> Result<Vec<Parte>, String> {
        self.hondo += 1;
        if self.hondo > HONDO_MAX {
            return Err("la ecuación está demasiado anidada".into());
        }
        let mut v: Vec<Parte> = Vec::new();
        loop {
            let antes = self.espacios();
            let Some(c) = self.mira(0) else { break };
            let tras = v.last().is_some_and(|p| p.clase == Operando);
            // Una barra detrás de algo cierra el valor absoluto; si no, abre otro.
            if fin.contains(&c) && (c != '|' || tras) {
                break;
            }
            if c != '/' {
                let p = self.parte(tras)?;
                v.push(Parte { antes, ..p });
                continue;
            }
            self.i += 1;
            let chica = self.mira(0) == Some('/');
            self.i += chica as usize;
            // Arriba va todo lo que está pegado: `3sen(x)/x`.
            let mut n = v.len();
            while n > 0 && matches!(v[n - 1].clase, Operando | Prefijo) {
                n -= 1;
                if v[n].antes > 0 {
                    break;
                }
            }
            let mut arriba = v.split_off(n);
            let antes = arriba.first().map_or(antes, |p| p.antes);
            let num = match arriba.len() {
                0 => CASILLA.to_string(),
                1 => arriba.remove(0).suelta(),
                _ => une(&arriba),
            };
            let den = self.factor(true)?;
            v.push(Parte { antes, ..Parte::alta(format!(r"\{}frac{{{num}}}{{{den}}}", if chica { "t" } else { "" }), true) });
        }
        self.hondo -= 1;
        Ok(v)
    }

    fn empieza_operando(&self) -> bool {
        self.mira(0).is_some_and(|c| {
            c.is_ascii_digit()
                || es_letra(c)
                || "([{\"√".contains(c)
                || c == '.' && self.mira(1).is_some_and(|d| d.is_ascii_digit())
                || c == '|' && Lector { c: self.c.clone(), i: self.i + 1, ..*self }.hay('|')
                || GRANDES.iter().any(|g| g.0 == c)
        })
    }

    /// Una sola cosa: lo que va debajo de una fracción o en un exponente.
    fn factor(&mut self, absorbe: bool) -> Result<String, String> {
        self.espacios();
        let mut v = Vec::new();
        while let Some(c @ ('-' | '−' | '+')) = self.mira(0) {
            self.i += 1;
            v.push(Parte::new(if c == '+' { "+" } else { "-" }, Signo));
        }
        loop {
            let i = self.i;
            self.espacios();
            if !self.empieza_operando() {
                self.i = i;
                if v.last().is_none_or(|p| p.clase == Signo) {
                    v.push(Parte::new(CASILLA, Operando));
                }
                break;
            }
            let p = self.parte(false)?;
            let (sigue, palabra) = (p.clase == Prefijo && !p.palabra, p.palabra);
            v.push(p);
            if sigue {
                continue;
            }
            if absorbe && palabra && self.mira(0) == Some('(') {
                let p = self.parte(true)?;
                v.push(p);
            }
            break;
        }
        Ok(if v.len() == 1 { v.remove(0).suelta() } else { une(&v) })
    }

    fn parte(&mut self, tras: bool) -> Result<Parte, String> {
        let c = self.mira(0).unwrap_or(CASILLA);
        let mut p = match c {
            '"' => {
                self.i += 1;
                let t = self.mientras(|c| c != '"');
                self.i += 1;
                self.i = self.i.min(self.c.len());
                Parte::new(if t.trim() == "□" || t.is_empty() { CASILLA.to_string() } else { como_texto(&t) }, Operando)
            }
            '(' | '[' | '{' => self.grupo()?,
            '|' if !tras && Lector { c: self.c.clone(), i: self.i + 1, ..*self }.hay('|') => {
                self.i += 1;
                let v = self.secuencia(&['|'])?;
                self.toma();
                let a = Arg::de(&v);
                Parte::alta(encierra("|", &a.tex, "|", a.alto), a.alto)
            }
            _ if c.is_ascii_digit() || c == '.' && self.mira(1).is_some_and(|d| d.is_ascii_digit()) => self.numero(),
            _ if es_letra(c) || c == '√' || GRANDES.iter().any(|g| g.0 == c) => self.palabra()?,
            _ => self.signo(),
        };
        self.sufijos(&mut p)?;
        Ok(p)
    }

    fn numero(&mut self) -> Parte {
        let mut s = self.mientras(|c| c.is_ascii_digit());
        loop {
            let digito = |n| self.mira(n).is_some_and(|c| c.is_ascii_digit());
            let (salta, pone) = match self.mira(0) {
                Some('.') if digito(1) => (1, "."),
                Some(',') if digito(1) && !self.separa => (1, "{,}"),
                Some(DECIMAL) if digito(1) => (1, "{,}"),
                Some('{') if self.mira(1) == Some(',') && self.mira(2) == Some('}') && digito(3) => (3, "{,}"),
                _ => return Parte::new(s, Operando),
            };
            self.i += salta;
            s.push_str(pone);
            s.push_str(&self.mientras(|c| c.is_ascii_digit()));
        }
    }

    fn grupo(&mut self) -> Result<Parte, String> {
        let abre = self.toma().unwrap_or('(');
        let (separa, alinea) = (std::mem::take(&mut self.separa), std::mem::take(&mut self.alinea));
        let p = if abre == '[' && self.hay(';') {
            // Una matriz como en MATLAB: `[a, b; c, d]`.
            let f = self.filas(true)?;
            Parte::alta(tabla("bmatrix", &f), true)
        } else {
            let v = self.secuencia(if abre == '{' { &['}'] } else { &[')', ']'] })?;
            // Sin cerrar, como en una calculadora: se cierra solo al final.
            let cierra = self.toma().unwrap_or(match abre { '(' => ')', '[' => ']', _ => '}' });
            let (t, alto) = (une(&v), v.iter().any(|p| p.alto));
            let marca = |c: char| if "{}".contains(c) { format!("\\{c}") } else { c.to_string() };
            let dentro = (abre == '(' && cierra == ')').then(|| if t.is_empty() { CASILLA.to_string() } else { t.clone() });
            Parte { dentro, ..Parte::alta(encierra(&marca(abre), &t, &marca(cierra), alto), alto) }
        };
        (self.separa, self.alinea) = (separa, alinea);
        Ok(p)
    }

    /// Lo que hay hasta el cierre, en filas (`;`) y, si `comas`, columnas (`,`).
    fn filas(&mut self, comas: bool) -> Result<Vec<Vec<Arg>>, String> {
        let separa = std::mem::replace(&mut self.separa, comas);
        let mut filas = vec![Vec::new()];
        loop {
            let v = self.secuencia(if comas { &[',', ';', ')', ']'] } else { &[';', ')', ']'] })?;
            let cierre = self.toma();
            let vacia = v.is_empty() && filas.len() > 1 && filas.last().is_some_and(|f: &Vec<Arg>| f.is_empty());
            // `[a, b;]`: el último «;» no abre otra fila.
            if vacia && !matches!(cierre, Some(',' | ';')) {
                filas.pop();
                break;
            }
            if let Some(f) = filas.last_mut() {
                f.push(Arg::de(&if self.alinea { alineada(v) } else { v }));
            }
            match cierre {
                Some(',') => {}
                Some(';') => filas.push(Vec::new()),
                _ => break,
            }
        }
        self.separa = separa;
        Ok(filas)
    }

    /// Letras seguidas, o una función si es un nombre conocido.
    fn palabra(&mut self) -> Result<Parte, String> {
        if let Some(g) = self.mira(0).and_then(|c| GRANDES.iter().find(|g| g.0 == c)) {
            self.i += 1;
            return Ok(Parte { alto: true, ..Parte::new(g.1, Prefijo) });
        }
        if self.mira(0) == Some('√') {
            self.i += 1;
            return self.estructura("raiz");
        }
        let mut tex = String::new();
        let mut prefijo = false;
        while let Some(c) = self.mira(0).filter(|c| es_letra(*c)) {
            let primera = tex.is_empty();
            if !es_latina(c) {
                self.i += 1;
                prefijo = primera && "∂∇Δ".contains(c);
                match (LETRAS.iter().find(|l| l.0 == c), sin_gorro(c)) {
                    (Some(l), _) => pega(&mut tex, l.1),
                    (_, Some(s)) => pega(&mut tex, &format!(r"\hat{{{s}}}")),
                    _ if c == CASILLA => pega(&mut tex, "□"),
                    _ => pega(&mut tex, &format!(r"\text{{{c}}}")),
                }
                continue;
            }
            let i = self.i;
            let s = self.mientras(es_latina);
            let n = sin_tildes(&s);
            let m = n.to_lowercase();
            let abre = self.mira(0) == Some('(');
            let funcion = FUNCIONES.iter().find(|f| f.0 == m);
            let grande = GRANDES.iter().find(|g| entre(g.2, &m));
            let forma = SUELTAS.contains(&m.as_str()) || abre && ESTRUCTURAS.contains(&m.as_str());
            if funcion.is_some() || grande.is_some() || forma {
                if !primera {
                    self.i = i;
                    break;
                }
                return match (funcion, grande) {
                    (Some(f), _) => Ok(Parte::new(f.1, Prefijo)),
                    (_, Some(g)) if abre => self.grande(g.1),
                    (_, Some(g)) => Ok(Parte { alto: true, ..Parte::new(g.1, Prefijo) }),
                    _ => self.estructura(&m),
                };
            }
            match letra_por_nombre(&n) {
                Some(l) => {
                    prefijo = primera && [r"\partial", r"\nabla", r"\Delta"].contains(&l);
                    pega(&mut tex, l);
                }
                None if s.is_ascii() => {
                    prefijo = false;
                    pega(&mut tex, &s);
                }
                None => pega(&mut tex, &format!(r"\text{{{s}}}")),
            }
        }
        Ok(Parte { palabra: true, ..Parte::new(tex, if prefijo { Prefijo } else { Operando }) })
    }

    fn estructura(&mut self, n: &str) -> Result<Parte, String> {
        if self.mira(0) != Some('(') {
            let i = self.i;
            let t = self.factor(false)?;
            debug_assert!(self.i >= i);
            return Ok(con_adorno(n, &t, false));
        }
        self.i += 1;
        if n == "recuadro" {
            self.i -= 1;
            let p = self.grupo()?;
            return Ok(Parte::alta(format!(r"\boxed{{{}}}", p.suelta()), true));
        }
        let alinea = std::mem::replace(&mut self.alinea, n == "pasos");
        let filas = self.filas(n != "pasos")?;
        self.alinea = alinea;
        let a: Vec<&Arg> = filas.iter().flatten().collect();
        let alto = a.iter().any(|a| a.alto);
        let tex = match n {
            "matriz" => tabla("pmatrix", &filas),
            "determinante" => tabla("vmatrix", &filas),
            "casos" => tabla("cases", &filas),
            "pasos" => tabla("aligned", &filas),
            "abs" => return Ok(Parte::alta(encierra("|", &a[0].tex, "|", alto), alto)),
            "norma" => return Ok(Parte::alta(encierra(r"\|", &a[0].tex, r"\|", alto), alto)),
            "derivada" | "parcial" => {
                let d = if n == "parcial" { r"\partial" } else { "d" };
                let orden = a.get(2).map_or(String::new(), |n| format!("^{{{}}}", n.tex));
                let x = a.get(1).map_or("□", |x| x.tex.as_str());
                let abajo = pegado(d, x) + &orden;
                if a[0].simple {
                    format!(r"\frac{{{}}}{{{abajo}}}", pegado(&format!("{d}{orden}"), &a[0].tex))
                } else {
                    format!(r"\frac{{{d}{orden}}}{{{abajo}}}{}", encierra("(", &a[0].tex, ")", alto))
                }
            }
            _ if a.len() > 1 && matches!(n, "raiz" | "sqrt") => {
                // RaTeX toma un índice que empieza por llave como si acabara en ella.
                let i = &a[1].tex;
                let i = if i.contains(']') { format!(r"\relax{{{i}}}") } else if i.starts_with('{') { format!(r"\relax{i}") } else { i.clone() };
                format!(r"\sqrt[{i}]{{{}}}", a[0].tex)
            }
            _ => return Ok(con_adorno(n, &a[0].tex, alto)),
        };
        Ok(Parte::alta(tex, true))
    }

    /// `integral(0, 1, x^2, x)`, `suma(n=1, inf, 1/n^2)`, `limite(x, 0, f(x))`.
    fn grande(&mut self, orden: &str) -> Result<Parte, String> {
        self.i += 1;
        let alinea = std::mem::take(&mut self.alinea);
        let filas = self.filas(true)?;
        self.alinea = alinea;
        let a: Vec<&Arg> = filas.iter().flatten().collect();
        let mut s = orden.to_string();
        let mut clase = Operando;
        let limites = |s: &mut String, a: &Arg, b: &Arg| s.push_str(&format!("_{{{}}}^{{{}}}", a.tex, b.tex));
        if orden == r"\lim" {
            let cuerpo = if a[0].tex.contains(r"\to") || a.len() == 1 {
                s.push_str(&format!("_{{{}}}", a[0].tex));
                a.get(1)
            } else {
                s.push_str(&format!("_{{{}}}", pegado(&pegado(&a[0].tex, r"\to"), &a[1].tex)));
                a.get(2)
            };
            match cuerpo {
                Some(c) => pega(&mut s, &c.cuerpo()),
                None => clase = Prefijo,
            }
        } else if [r"\sum", r"\prod"].contains(&orden) {
            if a.len() > 1 {
                limites(&mut s, a[0], a[1]);
            }
            match a.get(2).or(a.first().filter(|_| a.len() == 1)) {
                Some(c) => pega(&mut s, &c.cuerpo()),
                None => clase = Prefijo,
            }
        } else {
            if a.len() > 2 {
                limites(&mut s, a[0], a[1]);
            }
            pega(&mut s, &a[if a.len() > 2 { 2 } else { 0 }].cuerpo());
            if let Some(x) = a.get(3).or(a.get(1).filter(|_| a.len() == 2)) {
                s.push_str(r"\,");
                let ya = x.tex.strip_prefix('d').is_some_and(|r| r.starts_with(|c: char| c.is_ascii_alphabetic() || c == '\\'));
                s.push_str(&if ya { x.tex.clone() } else { pegado("d", &x.tex) });
            }
        }
        Ok(Parte { alto: true, ..Parte::new(s, clase) })
    }

    fn signo(&mut self) -> Parte {
        let c = self.mira(0).unwrap_or(' ');
        // Un exponente o un subíndice sin nada delante.
        if matches!(c, '^' | '_') {
            return Parte::new("{}", Operando);
        }
        if let Some((t, s)) = TECLEADOS.iter().find(|(t, _)| t.chars().enumerate().all(|(n, c)| self.mira(n) == Some(c))) {
            self.i += t.chars().count();
            let (_, tex, clase) = SIGNOS.iter().find(|x| x.0 == *s).copied().unwrap_or((*s, "", Otro));
            return Parte::new(tex, clase);
        }
        self.i += 1;
        if let Some((_, tex, clase)) = SIGNOS.iter().find(|x| x.0 == c) {
            return Parte::new(*tex, *clase);
        }
        match c {
            '&' if self.alinea => Parte::new("&", Otro),
            '&' => Parte::new(r"\&", Operando),
            '{' | '}' => Parte::new(format!("\\{c}"), Operando),
            '°' => Parte { sup: true, ..Parte::new(r"{}^{\circ}", Operando) },
            // Primas sueltas: el fin de algo que ya no está.
            '\'' | '’' | '′' | '´' | '″' => Parte::new("{}'", Operando),
            '.' | '|' | '!' | '?' | '@' | ')' | ']' => Parte::new(c, Operando),
            _ if c.is_control() || c == '\\' => Parte::new("", Otro),
            _ => Parte::new(format!(r"\text{{{c}}}"), Operando),
        }
    }

    fn sufijos(&mut self, p: &mut Parte) -> Result<(), String> {
        if !matches!(p.clase, Operando | Prefijo) {
            return Ok(());
        }
        loop {
            let hueco = self.c[self.i..].iter().take_while(|c| c.is_whitespace()).count();
            match self.mira(0) {
                Some(c @ ('\'' | '’' | '′' | '´' | '″')) => {
                    self.i += 1;
                    if p.sup {
                        p.tex = format!("{{{}}}", p.tex);
                        p.sup = false;
                    }
                    p.tex.push_str(if c == '″' { "''" } else { "'" });
                }
                Some('!') if self.mira(1) != Some('=') => {
                    self.i += 1;
                    p.tex.push('!');
                }
                Some('°') => {
                    self.i += 1;
                    p.eleva(r"\circ");
                }
                _ => match self.mira(hueco) {
                    Some('^') => {
                        self.i += hueco + 1;
                        let e = self.exponente()?;
                        p.eleva(&e);
                    }
                    Some('_') => {
                        self.i += hueco + 1;
                        let s = self.subindice()?;
                        if p.sub {
                            p.tex = format!("{{{}}}", p.tex);
                            p.sup = false;
                        }
                        p.tex.push_str(&format!("_{{{s}}}"));
                        p.sub = true;
                    }
                    _ => return Ok(()),
                },
            }
            p.dentro = None;
        }
    }

    /// `{…}` agrupa sin verse, como en LaTeX, solo tras `^` o `_`.
    fn llaves(&mut self) -> Result<String, String> {
        self.i += 1;
        let v = self.secuencia(&['}'])?;
        self.toma();
        Ok(Arg::de(&v).tex)
    }

    fn exponente(&mut self) -> Result<String, String> {
        self.espacios();
        match self.mira(0) {
            Some('{') => self.llaves(),
            Some(c @ ('*' | '∗' | '+' | '-' | '−')) if { self.i += 1; !self.empieza_operando() } => Ok(match c { '∗' => '*', '−' => '-', _ => c }.to_string()),
            Some('*' | '∗') => Ok("*".into()),
            Some('+' | '-' | '−') => {
                self.i -= 1;
                self.factor(false)
            }
            Some('∘') => {
                self.i += 1;
                Ok(r"\circ".into())
            }
            _ => self.factor(false),
        }
    }

    fn subindice(&mut self) -> Result<String, String> {
        self.espacios();
        Ok(match self.mira(0) {
            Some('{') => self.llaves()?,
            Some('(') => self.grupo()?.suelta(),
            Some('"') => {
                let i = self.i;
                self.i += 1;
                self.mientras(|c| c != '"');
                self.i = (self.i + 1).min(self.c.len());
                a_partir(&self.c[i..self.i])?
            }
            Some(c) if c.is_ascii_digit() => self.mientras(|c| c.is_ascii_digit()),
            Some(c) if es_letra(c) => letras(&self.mientras(|c| es_letra(c) || c.is_ascii_digit())),
            Some(c @ ('+' | '-' | '*')) => {
                self.i += 1;
                c.to_string()
            }
            _ => CASILLA.to_string(),
        })
    }
}

fn a_partir(c: &[char]) -> Result<String, String> {
    convierte(&c.iter().collect::<String>())
}

/// Letra recta. Los símbolos, que LaTeX no admite dentro de un texto, se dejan fuera.
fn como_texto(t: &str) -> String {
    let mut s = String::from(r"\text{");
    for c in t.chars() {
        let simbolo = (!c.is_ascii()).then(|| LETRAS.iter().map(|l| (l.0, l.1)).chain(SIGNOS.iter().map(|x| (x.0, x.1))).chain(GRANDES.iter().map(|g| (g.0, g.1))).find(|x| x.0 == c)).flatten();
        match simbolo {
            Some((_, orden)) => s.push_str(&format!(r"}}{orden}\text{{")),
            None if c == CASILLA => s.push_str(r"}□\text{"),
            None if "{}$%&#_".contains(c) => s.extend(['\\', c]),
            None if "\\^~".contains(c) => s.push(' '),
            None => s.push(c),
        }
    }
    s.push('}');
    s.replace(r"\text{}", "")
}

/// Letras de un subíndice: `n`, `max`, `C2`.
fn letras(t: &str) -> String {
    let mut s = String::new();
    let c: Vec<char> = t.chars().collect();
    for v in c.chunk_by(|a, b| es_latina(*a) && es_latina(*b)) {
        let v: String = v.iter().collect();
        let n = sin_tildes(&v);
        let conocida = letra_por_nombre(&n).or(["max", "min"].contains(&n.as_str()).then(|| if n == "max" { r"\max" } else { r"\min" }));
        let simbolo = v.chars().next().and_then(|c| LETRAS.iter().find(|l| l.0 == c)).map(|l| l.1);
        match conocida.or(simbolo) {
            Some(l) => pega(&mut s, l),
            None if v.is_ascii() || v == "□" => pega(&mut s, &v),
            None => pega(&mut s, &format!(r"\text{{{v}}}")),
        }
    }
    s
}

/// Una sola letra o símbolo.
fn es_una(tex: &str) -> bool {
    tex.chars().count() == 1 || tex.starts_with('\\') && tex[1..].chars().all(|c| c.is_ascii_alphabetic())
}

fn con_adorno(n: &str, t: &str, alto: bool) -> Parte {
    let una = es_una(t);
    let orden = match n {
        "vec" | "vector" => if una { "vec" } else { "overrightarrow" },
        "punto" => "dot",
        "puntos" => "ddot",
        "gorro" => if una { "hat" } else { "widehat" },
        "barra" => if una { "bar" } else { "overline" },
        "negrita" => "mathbf",
        _ => "sqrt",
    };
    Parte::alta(format!(r"\{orden}{{{t}}}"), alto)
}

/// Pone la marca de alinear ante la primera relación, si nadie la puso.
fn alineada(mut v: Vec<Parte>) -> Vec<Parte> {
    if !v.iter().any(|p| p.tex == "&")
        && let Some(i) = v.iter().position(|p| p.clase == Relacion)
    {
        v.insert(i, Parte::new("&", Otro));
    }
    v
}

fn tabla(clase: &str, filas: &[Vec<Arg>]) -> String {
    let filas: Vec<String> = filas.iter().map(|f| f.iter().map(|a| a.tex.as_str()).collect::<Vec<_>>().join(" & ")).collect();
    format!(r"\begin{{{clase}}} {} \end{{{clase}}}", filas.join(r" \\ "))
}

/// Como `a_latex`, pero con las casillas tal cual.
fn convierte(t: &str) -> Result<String, String> {
    let mut l = Lector::new(t);
    let v = l.secuencia(&[])?;
    Ok(une(&v))
}

/// Cómo se escribe un símbolo sin su botón: `alfa`, `<=`.
pub fn como_se_teclea(c: char) -> Option<&'static str> {
    let letra = LETRAS.iter().find(|l| l.0 == c).and_then(|l| l.2.split(' ').next()).filter(|n| !n.is_empty());
    letra.or_else(|| TECLEADOS.iter().find(|t| t.1 == c && t.0.is_ascii()).map(|t| t.0))
}

/// ¿Está escrito en LaTeX? Es lo único que lleva barras invertidas.
pub fn es_latex(t: &str) -> bool {
    t.contains('\\')
}

/// Las casillas sin rellenar, como las entiende LaTeX.
pub fn con_casillas(latex: &str) -> String {
    latex.replace(CASILLA, r"\square ")
}

pub fn a_latex(t: &str) -> Result<String, String> {
    convierte(t).map(|t| con_casillas(&t))
}

// ---- de LaTeX a natural ----

#[derive(Clone, PartialEq, Debug)]
enum Token {
    Orden(String),
    C(char),
}

struct Grande {
    nombre: &'static str,
    sub: Option<String>,
    sup: Option<String>,
}

struct Pieza {
    t: String,
    clase: Clase,
    antes: usize,
    grande: Option<Grande>,
    fraccion: bool,
}

impl Pieza {
    fn new(t: impl Into<String>, clase: Clase) -> Self {
        Self { t: t.into(), clase, antes: 0, grande: None, fraccion: false }
    }
}

struct Tex {
    c: Vec<char>,
    i: usize,
    hondo: usize,
    /// Usa `suma(…)` e `integral(…)` en vez de `suma_(n=1)^3 …`.
    formas: bool,
}

/// Como argumento, donde la coma separa.
fn arg(t: &str) -> String {
    t.replace(DECIMAL, "{,}")
}

/// `antes` + `t` + `despues` si basta para que se lea igual; si no, `t` entre paréntesis.
fn sin_sobrar(t: &str, antes: &str, tex: impl Fn(&str) -> String) -> String {
    let basta = convierte(t).is_ok_and(|solo| convierte(&antes.replace('@', t)).is_ok_and(|x| x == tex(&solo)));
    if basta && !t.is_empty() { t.to_string() } else { format!("({t})") }
}

impl Tex {
    fn token(&mut self) -> Option<Token> {
        let c = *self.c.get(self.i)?;
        self.i += 1;
        if c != '\\' {
            return Some(Token::C(c));
        }
        let n = self.c[self.i..].iter().take_while(|c| c.is_ascii_alphabetic()).count();
        let s: String = self.c[self.i..].iter().take(n.max(1)).collect();
        self.i += s.chars().count();
        if n > 0 {
            self.espacios();
        }
        Some(Token::Orden(s))
    }

    fn ve(&mut self) -> Option<Token> {
        let i = self.i;
        let t = self.token();
        self.i = i;
        t
    }

    fn espacios(&mut self) -> bool {
        let n = self.c[self.i..].iter().take_while(|c| c.is_whitespace()).count();
        self.i += n;
        n > 0
    }

    fn espera(&mut self, t: Token) -> Option<()> {
        self.espacios();
        (self.token()? == t).then_some(())
    }

    fn lista(&mut self, fin: &dyn Fn(&Token) -> bool) -> Option<Vec<Pieza>> {
        self.hondo += 1;
        if self.hondo > HONDO_MAX {
            return None;
        }
        let mut v = Vec::new();
        let mut antes = 0;
        loop {
            antes = antes.max(self.espacios() as usize);
            let Some(t) = self.ve() else { break };
            if fin(&t) {
                break;
            }
            let hueco = match &t {
                Token::C('~') => 1,
                Token::Orden(o) => match o.as_str() {
                    "," | ":" | ";" | " " | ">" => 1,
                    "quad" => 3,
                    "qquad" => 6,
                    _ => 0,
                },
                _ => 0,
            };
            if hueco > 0 {
                self.token();
                antes = antes.max(hueco);
                continue;
            }
            let mut p = self.atomo()?;
            p.antes = std::mem::take(&mut antes);
            v.push(p);
        }
        self.hondo -= 1;
        Some(v)
    }

    /// Una pieza con sus exponentes, subíndices y primas.
    fn atomo(&mut self) -> Option<Pieza> {
        let mut p = match self.ve()? {
            Token::C('^' | '_') => Pieza::new("", Operando),
            _ => self.pieza()?,
        };
        let (mut primas, mut sub, mut sup) = (0, None, None);
        loop {
            let i = self.i;
            self.espacios();
            match self.ve() {
                Some(Token::C('^')) if sup.is_none() => {
                    self.token();
                    sup = Some(self.argumento()?);
                }
                Some(Token::C('_')) if sub.is_none() => {
                    self.token();
                    sub = Some(self.argumento()?);
                }
                Some(Token::C('\'')) if sup.is_none() => {
                    self.token();
                    primas += 1;
                }
                Some(Token::Orden(o)) if o == "limits" => {
                    self.token();
                }
                _ => {
                    self.i = i;
                    break;
                }
            }
        }
        p.t.push_str(&"'".repeat(primas));
        if let Some(s) = &sub {
            p.t.push('_');
            p.t.push_str(&sin_sobrar(s, "x_@", |t| format!("x_{{{t}}}")));
        }
        match &sup {
            Some(s) if s == "∘" => p.t.push('°'),
            Some(s) => {
                p.t.push('^');
                // e^(-t) se lee mejor que e^-t.
                let negativo = s.len() > 1 && s.starts_with(['-', '+']);
                p.t.push_str(&if negativo { format!("({s})") } else { sin_sobrar(s, "x^@", |t| format!("x^{{{t}}}")) });
            }
            None => {}
        }
        if let Some(g) = &mut p.grande {
            (g.sub, g.sup) = (sub, sup);
        }
        Some(p)
    }

    /// Lo que una orden toma: `{…}`, o una sola cosa.
    fn argumento(&mut self) -> Option<String> {
        self.espacios();
        let v = match self.ve()? {
            Token::C('{') => {
                self.token();
                let v = self.lista(&|t| *t == Token::C('}'))?;
                self.token()?;
                v
            }
            Token::C(c) if c.is_ascii_digit() => {
                self.token();
                vec![Pieza::new(c, Operando)]
            }
            _ => vec![self.pieza()?],
        };
        Some(self.une(v))
    }

    /// Texto sin nada raro dentro.
    fn crudo(&mut self) -> Option<String> {
        self.espera(Token::C('{'))?;
        let s: String = self.c[self.i..].iter().take_while(|c| **c != '}').collect();
        self.i += s.chars().count() + 1;
        (self.i <= self.c.len() && !s.contains(['\\', '{', '"', '$', CASILLA])).then_some(s)
    }

    fn pieza(&mut self) -> Option<Pieza> {
        let o = match self.token()? {
            Token::Orden(o) => o,
            Token::C(c) => {
                return Some(match c {
                    '{' => {
                        let mut v = self.lista(&|t| *t == Token::C('}'))?;
                        self.token()?;
                        if v.len() == 1 { v.remove(0) } else { Pieza::new(self.une(v), Operando) }
                    }
                    '(' | '[' => {
                        let v = self.lista(&|t| matches!(t, Token::C(')' | ']')))?;
                        let Token::C(cierra) = self.token()? else { return None };
                        Pieza::new(format!("{c}{}{cierra}", self.une(v)), Operando)
                    }
                    _ if c.is_ascii_digit() => {
                        self.i -= 1;
                        Pieza::new(self.numero(), Operando)
                    }
                    _ if c.is_ascii_alphabetic() => Pieza::new(c, Operando),
                    '|' | '!' | '.' | '?' => Pieza::new(c, Operando),
                    '*' => Pieza::new('∗', Por),
                    '/' => Pieza::new('∕', Por),
                    _ => Pieza::new(c, SIGNOS.iter().find(|s| s.0 == c && s.1.len() == 1)?.2),
                });
            }
        };
        let orden = format!("\\{o}");
        if let Some(l) = LETRAS.iter().find(|l| l.1 == orden) {
            return Some(Pieza::new(l.0, if "∂∇Δ".contains(l.0) { Prefijo } else { Operando }));
        }
        if let Some(s) = SIGNOS.iter().find(|s| s.1 == orden || SINONIMOS.iter().any(|x| x.0 == orden && x.1 == s.0)) {
            return Some(Pieza::new(s.0, s.2));
        }
        if let Some(l) = SINONIMOS.iter().find(|x| x.0 == orden) {
            return Some(Pieza::new(l.1, Operando));
        }
        if let Some(f) = FUNCIONES.iter().find(|f| f.1 == orden) {
            return Some(Pieza::new(f.0, Prefijo));
        }
        if let Some(g) = GRANDES.iter().find(|g| g.1 == orden) {
            let nombre = g.2.split(' ').next()?;
            return Some(Pieza { grande: Some(Grande { nombre, sub: None, sup: None }), ..Pieza::new(nombre, Prefijo) });
        }
        let llama = |n: &str, t: String| Some(Pieza::new(format!("{n}({})", arg(&t)), Operando));
        match o.as_str() {
            "square" => Some(Pieza::new(CASILLA, Operando)),
            "{" => {
                let v = self.lista(&|t| *t == Token::Orden("}".into()))?;
                self.token()?;
                Some(Pieza::new(format!("{{{}}}", self.une(v)), Operando))
            }
            "frac" | "dfrac" | "tfrac" => {
                let (a, b) = (self.argumento()?, self.argumento()?);
                let a = sin_sobrar(&a, "@/2", |t| format!(r"\frac{{{t}}}{{2}}"));
                let b = sin_sobrar(&b, "2/@", |t| format!(r"\frac{{2}}{{{t}}}"));
                Some(Pieza { fraccion: true, ..Pieza::new(format!("{a}{}{b}", if o == "tfrac" { "//" } else { "/" }), Operando) })
            }
            "sqrt" => {
                self.espacios();
                if self.ve()? != Token::C('[') {
                    let t = self.argumento()?;
                    return llama("raiz", t);
                }
                self.token();
                let v = self.lista(&|t| *t == Token::C(']'))?;
                self.token()?;
                let n = self.une(v);
                let t = self.argumento()?;
                Some(Pieza::new(format!("raiz({}, {})", arg(&t), arg(&n)), Operando))
            }
            "vec" | "overrightarrow" => { let t = self.argumento()?; llama("vec", t) }
            "dot" => { let t = self.argumento()?; llama("punto", t) }
            "ddot" => { let t = self.argumento()?; llama("puntos", t) }
            "hat" | "widehat" => { let t = self.argumento()?; llama("gorro", t) }
            "bar" | "overline" => { let t = self.argumento()?; llama("barra", t) }
            "mathbf" => { let t = self.argumento()?; llama("negrita", t) }
            "boxed" => { let t = self.argumento()?; Some(Pieza::new(format!("recuadro({t})"), Operando)) }
            "text" | "mathrm" | "textrm" => Some(Pieza::new(format!("\"{}\"", self.crudo()?), Operando)),
            "operatorname" => {
                let n = self.crudo()?;
                Some(FUNCIONES.iter().find(|f| f.0 == n).map_or(Pieza::new(format!("\"{n}\""), Operando), |f| Pieza::new(f.0, Prefijo)))
            }
            "mathbb" => {
                let n = self.crudo()?;
                LETRAS.iter().find(|l| l.1 == format!(r"\mathbb{{{n}}}")).map(|l| Pieza::new(l.0, Operando))
            }
            "left" => {
                let abre = self.token()?;
                let v = self.lista(&|t| *t == Token::Orden("right".into()))?;
                self.token()?;
                let cierra = self.token()?;
                let t = self.une(v);
                match (abre, cierra) {
                    (Token::C('|'), Token::C('|')) => Some(Pieza::new(format!("|{t}|"), Operando)),
                    (Token::C(a @ ('(' | '[')), Token::C(b @ (')' | ']'))) => Some(Pieza::new(format!("{a}{t}{b}"), Operando)),
                    (Token::Orden(a), Token::Orden(b)) if a == "{" && b == "}" => Some(Pieza::new(format!("{{{t}}}"), Operando)),
                    (Token::Orden(a), Token::Orden(b)) if a == "|" && b == "|" => llama("norma", t),
                    _ => None,
                }
            }
            "begin" => self.tabla(),
            _ => None,
        }
    }

    fn numero(&mut self) -> String {
        let mut s = String::new();
        loop {
            let c = |n: usize| self.c.get(self.i + n).copied();
            let digito = |n| c(n).is_some_and(|c| c.is_ascii_digit());
            match c(0) {
                Some(d) if d.is_ascii_digit() || d == '.' && digito(1) => {
                    s.push(d);
                    self.i += 1;
                }
                Some('{') if c(1) == Some(',') && c(2) == Some('}') && digito(3) => {
                    s.push(DECIMAL);
                    self.i += 3;
                }
                _ => return s,
            }
        }
    }

    fn tabla(&mut self) -> Option<Pieza> {
        let clase = self.crudo()?;
        let mut filas = vec![Vec::new()];
        loop {
            let v = self.lista(&|t| match t {
                Token::C(c) => *c == '&',
                Token::Orden(o) => o == "\\" || o == "end",
            })?;
            let t = self.une(v);
            filas.last_mut()?.push(t);
            match self.token()? {
                Token::C(_) => {}
                Token::Orden(o) if o == "\\" => filas.push(Vec::new()),
                _ => break,
            }
        }
        (self.crudo()? == clase).then_some(())?;
        if filas.len() > 1 && filas.last().is_some_and(|f| f.iter().all(|t| t.is_empty())) {
            filas.pop();
        }
        if clase == "aligned" {
            let filas: Vec<String> = filas
                .iter()
                .map(|f| {
                    let (junta, marcada) = (f.join(" "), f.join(" & "));
                    let igual = convierte(&format!("pasos({junta})")) == convierte(&format!("pasos({marcada})"));
                    if igual { junta } else { marcada }
                })
                .collect();
            return Some(Pieza::new(format!("pasos({})", filas.join("; ").replace("  ", " ")), Operando));
        }
        let t = filas.iter().map(|f| f.iter().map(|t| arg(t)).collect::<Vec<_>>().join(", ")).collect::<Vec<_>>().join("; ");
        let t = match clase.as_str() {
            "pmatrix" => format!("matriz({t})"),
            "vmatrix" => format!("determinante({t})"),
            "cases" => format!("casos({t})"),
            "bmatrix" if filas.len() == 1 => format!("[{t};]"),
            "bmatrix" => format!("[{t}]"),
            _ => return None,
        };
        Some(Pieza::new(t, Operando))
    }

    /// Reconoce `∑` con sus límites y lo que suma, `∫ … dx` y los límites.
    fn con_formas(&self, mut v: Vec<Pieza>) -> Vec<Pieza> {
        for i in (0..v.len()).rev() {
            let Some(g) = v[i].grande.take() else { continue };
            let resto = &v[i + 1..];
            let hasta = resto.iter().position(|p| matches!(p.clase, Signo | Relacion | Otro) || p.antes >= 3).unwrap_or(resto.len());
            let texto = |v: &[Pieza]| arg(&self.junta(v));
            let (t, n) = match (g.nombre, &g.sub, &g.sup) {
                ("integral", a, b) if a.is_some() == b.is_some() => {
                    let Some(d) = resto[..hasta].iter().position(|p| p.t == "d" && p.antes > 0).filter(|d| *d > 0 && *d + 1 < hasta) else { continue };
                    let limites = a.iter().chain(b).map(|t| arg(t) + ", ").collect::<String>();
                    (format!("integral({limites}{}, {})", texto(&resto[..d]), arg(&resto[d + 1].t)), d + 2)
                }
                ("suma" | "producto", Some(a), Some(b)) if hasta > 0 => (format!("{}({}, {}, {})", g.nombre, arg(a).replace(" = ", "="), arg(b), texto(&resto[..hasta])), hasta),
                ("limite", Some(a), None) if hasta > 0 => {
                    let Some((x, a)) = a.split_once(" → ") else { continue };
                    (format!("limite({}, {}, {})", arg(x), arg(a), texto(&resto[..hasta])), hasta)
                }
                _ => continue,
            };
            v[i].t = t;
            v[i].clase = Operando;
            v.drain(i + 1..i + 1 + n);
        }
        v
    }

    fn une(&self, v: Vec<Pieza>) -> String {
        let v = if self.formas { self.con_formas(v) } else { v };
        self.junta(&v)
    }

    fn junta(&self, v: &[Pieza]) -> String {
        let mut s = String::new();
        // Qué había antes, y si era un signo pegado a lo suyo: «-x».
        let (mut previa, mut unario) = (None, false);
        for (i, p) in v.iter().enumerate() {
            let ahora_unario = p.clase == Signo && previa != Some(Operando);
            let coma = p.clase == Otro && matches!(p.t.as_str(), "," | ";" | ":");
            let espacio = match previa {
                None => false,
                _ if p.antes >= 3 => false,
                _ if coma => false,
                Some(Operando | Prefijo) if matches!(p.clase, Operando | Prefijo) => {
                    let pegan = || {
                        let (a, b, c) = (convierte(&s), convierte(&p.t), convierte(&format!("{s}{}", p.t)));
                        matches!((a, b, c), (Ok(a), Ok(b), Ok(c)) if pegado(&a, &b) == c)
                    };
                    // Sin confundirse al leer: `R/2 raiz(x)`, `cos ω t`.
                    let claro = v[i - 1].fraccion || previa == Some(Prefijo) && s.ends_with(es_latina) && !p.t.starts_with(['(', '[']);
                    p.antes > 0 || claro || !pegan()
                }
                _ => !unario,
            };
            if p.antes >= 3 && previa.is_some() {
                s.push_str(&" ".repeat(p.antes));
            } else if espacio {
                s.push(' ');
            }
            s.push_str(&p.t);
            (previa, unario) = (Some(p.clase), ahora_unario);
        }
        s
    }
}

/// ¿Se ven igual? Solo se perdonan los espacios y el tamaño de los paréntesis.
fn misma(a: &DisplayList, b: &DisplayList) -> bool {
    let resumen = |l: &DisplayList| {
        let mut v = Vec::new();
        for i in &l.items {
            match i {
                DisplayItem::GlyphPath { y, scale, char_code, .. } => v.push((*char_code, *scale, *y - l.height)),
                DisplayItem::Line { y, .. } => v.push((1, 0.0, *y - l.height)),
                DisplayItem::Rect { .. } => v.push((2, 0.0, 0.0)),
                DisplayItem::Path { .. } => v.push((3, 0.0, 0.0)),
            }
        }
        v
    };
    let (a, b) = (resumen(a), resumen(b));
    let delimita = |c: u32| char::from_u32(c).is_some_and(|c| "()[]{}|".contains(c));
    a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| a.0 == b.0 && (delimita(a.0) || (a.1 - b.1).abs() < 0.01 && (a.2 - b.2).abs() < 0.2))
}

/// La ecuación como se escribiría a mano, o `None` si al volver a LaTeX no se
/// vería igual.
pub fn de_latex(latex: &str) -> Option<String> {
    let original = formula::coloca(latex).ok()?;
    [true, false].into_iter().find_map(|formas| {
        let mut l = Tex { c: llano(latex).into_iter().map(|c| c.1).collect(), i: 0, hondo: 0, formas };
        let v = l.lista(&|_| false)?;
        let t = l.une(v).replace(DECIMAL, ",");
        let otra = formula::coloca(&a_latex(&t).ok()?).ok()?;
        (!t.trim().is_empty() && misma(&original, &otra)).then_some(t)
    })
}

// ---- botones y casillas ----

/// Lo último de `t` que está al mismo nivel que el cursor.
fn cola(t: &str) -> &str {
    let mut nivel = 0;
    for (i, c) in t.char_indices().rev() {
        match c {
            ')' | ']' | '}' => nivel += 1,
            '(' | '[' | '{' if nivel == 0 => return &t[i + c.len_utf8()..],
            '(' | '[' | '{' => nivel -= 1,
            ',' | ';' if nivel == 0 => return &t[i + c.len_utf8()..],
            _ => {}
        }
    }
    t
}

fn se_pegan(a: &str, b: &str) -> bool {
    matches!((convierte(a), convierte(b), convierte(&format!("{a}{b}"))), (Ok(a), Ok(b), Ok(c)) if pegado(&a, &b) == c)
}

/// ¿Se puede elevar tal cual, o antes necesita paréntesis?
fn es_base(t: &str) -> bool {
    let Ok(v) = Lector::new(t).secuencia(&[]) else { return false };
    let [p] = &v[..] else { return false };
    let letra = t.split(['_', '\'']).next().unwrap_or_default();
    (!p.palabra || convierte(letra).is_ok_and(|l| es_una(&l))) && convierte(&format!("{t}^2")).is_ok_and(|x| x == format!("{}^{{2}}", p.tex))
}

/// Pone `plantilla` en lugar de `sel`; lo seleccionado pasa a su primera
/// casilla. Devuelve el texto y la siguiente casilla, o dónde seguir.
pub fn inserta(texto: &str, sel: Range<usize>, plantilla: &str, latex: bool) -> (String, Range<usize>) {
    let (antes, elegido, despues) = (&texto[..sel.start], &texto[sel.clone()], &texto[sel.end..]);
    let en_casilla = elegido == "□";
    let elegido = if en_casilla { "" } else { elegido.trim() };
    let mut p = match latex {
        false => plantilla.to_string(),
        true if plantilla == "\"□\"" => r"\text{□}".into(),
        true => convierte(plantilla).unwrap_or_default(),
    };
    let tras = !en_casilla && antes.ends_with(|c: char| c.is_ascii_digit() || es_letra(c) || ")]}'\"!°".contains(c));
    let exponente = plantilla.starts_with("□^") || plantilla.starts_with("□_");
    if !elegido.is_empty() {
        let base = match (exponente, latex) {
            (true, true) => format!("{{{elegido}}}"),
            (true, false) if !es_base(elegido) => format!("({elegido})"),
            _ => elegido.to_string(),
        };
        p = p.replacen(CASILLA, &base, 1);
    } else if exponente && tras {
        p = p.replacen(CASILLA, "", 1);
    }
    let mut s = antes.to_string();
    if latex {
        s.clear();
        s.push_str(&pegado(antes, ""));
        if pegado(antes, &p).len() > antes.len() + p.len() {
            s.push(' ');
        }
    } else if tras && !p.starts_with(['^', '_']) && !se_pegan(cola(antes), &p) {
        s.push(' ');
    }
    let inicio = s.len();
    s.push_str(&p);
    let fin = s.len();
    let sigue: String = despues.chars().take_while(|c| c.is_alphanumeric() || es_letra(*c) || *c == '(').collect();
    if latex && pegado(&p, &sigue).len() > p.len() + sigue.len() || !latex && !sigue.is_empty() && !se_pegan(&p, &sigue) {
        s.push(' ');
    }
    s.push_str(despues);
    let casilla = s[inicio..fin].find(CASILLA).map(|i| inicio + i..inicio + i + CASILLA.len_utf8());
    (s, casilla.unwrap_or(fin..fin))
}

/// A dónde lleva Tab: la casilla siguiente (o anterior) o, si no quedan, fuera
/// del paréntesis.
pub fn salta(texto: &str, sel: &Range<usize>, atras: bool) -> Range<usize> {
    let casilla = |i: usize| i..i + CASILLA.len_utf8();
    if atras {
        return texto[..sel.start].rfind(CASILLA).map_or(0..0, casilla);
    }
    if let Some(i) = texto[sel.end..].find(CASILLA) {
        return casilla(sel.end + i);
    }
    let i = texto[sel.end..].find([')', ']', '}']).map_or(texto.len(), |i| sel.end + i + 1);
    i..i
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn tex(t: &str) -> String {
        convierte(t).unwrap()
    }

    #[test]
    fn se_escribe_como_en_una_calculadora() {
        for (t, esperado) in [
            ("(x+1)/(x-2)", r"\frac{x+1}{x-2}"),
            ("x^2 + raiz(3x)", r"x^{2}+\sqrt{3x}"),
            ("x^-(a+b) + 2^-(3) + e^-x", r"x^{-(a+b)}+2^{-(3)}+e^{-x}"),
            ("integral(0, 1, x^2, x)", r"\int_{0}^{1}x^{2}\,dx"),
            ("integral(0, pi, sen(t) + 1, t)", r"\int_{0}^{\pi}(\operatorname{sen}(t)+1)\,dt"),
            ("integral(x^2, x)", r"\int x^{2}\,dx"),
            ("suma(n=1, inf, 1/n^2)", r"\sum_{n=1}^{\infty}\frac{1}{n^{2}}"),
            ("limite(x, 0, sen(x)/x)", r"\lim_{x\to0}\frac{\operatorname{sen}(x)}{x}"),
            ("límite(h -> 0, (f(x+h) - f(x))/h)", r"\lim_{h\to0}\frac{f(x+h)-f(x)}{h}"),
            ("x'' + 2 zeta omega_n x'", r"x''+2\,\zeta\,\omega_{n}\,x'"),
            ("puntos(x) = -punto(x)", r"\ddot{x}=-\dot{x}"),
            ("mc^2", r"mc^{2}"),
            ("2x/3", r"\frac{2x}{3}"),
            ("1/2x", r"\frac{1}{2}x"),
            ("1/RC", r"\frac{1}{RC}"),
            ("a b/c d", r"a\,\frac{b}{c}\,d"),
            ("a - b/c", r"a-\frac{b}{c}"),
            ("G(s) = V_C(s)/V_i(s)", r"G(s)=\frac{V_{C}(s)}{V_{i}(s)}"),
            ("1/(LC s^2 + RC s + 1)", r"\frac{1}{LC\,s^{2}+RC\,s+1}"),
            ("d^2y/dx^2", r"\frac{d^{2}y}{dx^{2}}"),
            ("derivada(y, x)", r"\frac{dy}{dx}"),
            ("derivada(x^2 + 1, x, 2)", r"\frac{d^{2}}{dx^{2}}(x^{2}+1)"),
            ("parcial(u, t)", r"\frac{\partial u}{\partial t}"),
            ("∂^2u/∂t^2", r"\frac{\partial^{2}u}{\partial t^{2}}"),
            ("e^(-x^2/2)", r"e^{-\frac{x^{2}}{2}}"),
            ("e^-t/2", r"\frac{e^{-t}}{2}"),
            ("2^3^2", r"2^{3^{2}}"),
            ("e^sen(x)", r"e^{\operatorname{sen}(x)}"),
            ("x_1^2 + x_(n+1) + x_max", r"x_{1}^{2}+x_{n+1}+x_{\max}"),
            ("(1/2)^n", r"\left(\frac{1}{2}\right)^{n}"),
            ("|x/2| <= 3", r"\left|\frac{x}{2}\right|\le3"),
            ("P(A|B)", r"P(A|B)"),
            ("raiz(x, 3)", r"\sqrt[3]{x}"),
            ("√2", r"\sqrt{2}"),
            ("raiz(x, n^2)", r"\sqrt[n^{2}]{x}"),
            ("raiz(50%, 3)", r"\sqrt[3]{50\%}"),
            ("raiz(x, ^2)", r"\sqrt[\relax{}^{2}]{x}"),
            ("raiz(x, (a]b)", r"\sqrt[\relax{(a]b}]{x}"),
            ("sen^2(x) + cos^2 x", r"\operatorname{sen}^{2}(x)+\cos^{2}x"),
            ("x = 0,25", r"x=0{,}25"),
            ("matriz(1,0; 0,1)", r"\begin{pmatrix} 1 & 0 \\ 0 & 1 \end{pmatrix}"),
            ("[a, b; c, d]", r"\begin{bmatrix} a & b \\ c & d \end{bmatrix}"),
            ("[0, 1)", r"[0,1)"),
            ("casos(x, x >= 0; -x, x < 0)", r"\begin{cases} x & x\ge0 \\ -x & x<0 \end{cases}"),
            ("pasos(2x + 3 = 7; x = 2)", r"\begin{aligned} 2x+3&=7 \\ x&=2 \end{aligned}"),
            ("vec(F) = m vec(a)", r"\vec{F}=m\,\vec{a}"),
            ("vec(AB)", r"\overrightarrow{AB}"),
            ("a -> b => c != d +- e", r"a\to b\Rightarrow c\ne d\pm e"),
            ("90° = pi/2 rad", r"90^{\circ}=\frac{\pi}{2}\,rad"),
            ("n!/(k!(n-k)!)", r"\frac{n!}{k!(n-k)!}"),
            ("v = d/t   \"velocidad media\"", r"v=\frac{d}{t}\quad\text{velocidad media}"),
            ("Δx/Δt", r"\frac{\Delta x}{\Delta t}"),
            ("Raíz(2) + Límite(x, 1, x)", r"\sqrt{2}+\lim_{x\to1}x"),
        ] {
            assert_eq!(tex(t), esperado, "«{t}»");
            formula::coloca(&a_latex(t).unwrap()).unwrap_or_else(|e| panic!("«{t}»: {e}"));
        }
    }

    #[test]
    fn a_medio_escribir_tambien_se_ve() {
        for (t, esperado) in [("x/", r"\frac{x}{□}"), ("/2", r"\frac{□}{2}"), ("x^", r"x^{□}"), ("raiz(3x", r"\sqrt{3x}"), ("raiz(", r"\sqrt{□}"), ("(x+1", r"(x+1)"), ("integral(0, 1", r"\int0\,d1"), ("suma", r"\sum"), ("^2", r"{}^{2}"), ("e^-", r"e^{-}")] {
            assert_eq!(tex(t), esperado, "«{t}»");
        }
    }

    #[test]
    fn el_acento_circunflejo_que_el_teclado_junta() {
        for (tecleado, igual) in [("x²", "x^2"), ("x⁽n+1)", "x^(n+1)"), ("e⁻x", "e^-x"), ("x²3", "x^23"), ("xî", "x^i"), ("eŝen(x)", "e^sen(x)"), ("(x+1)⁻¹", "(x+1)^-1")] {
            assert_eq!(tex(tecleado), tex(igual), "«{tecleado}»");
        }
        assert_eq!(tex("î + ĵ"), r"\hat{i}+\hat{j}");
        assert_eq!(tex("\"x²\""), r"\text{x²}");
    }

    #[test]
    fn todos_los_simbolos_van_y_vuelven() {
        let mut v: Vec<String> = LETRAS.iter().map(|l| l.0.to_string()).chain(SIGNOS.iter().map(|s| format!("a {} b", s.0))).collect();
        v.extend(LETRAS.iter().flat_map(|l| l.2.split(' ')).filter(|n| !n.is_empty()).map(String::from));
        v.extend(FUNCIONES.iter().map(|f| format!("{}(x)", f.0)));
        v.extend(GRANDES.iter().flat_map(|g| g.2.split(' ')).map(|g| format!("{g}_(a)^b x")));
        v.push("□^2".into());
        let malos: Vec<_> = v.iter().filter(|t| de_latex(&a_latex(t).unwrap()).is_none()).collect();
        assert!(malos.is_empty(), "{malos:?}");
    }

    /// Lo que se guarda se vuelve a abrir como se escribió.
    #[test]
    fn se_reabre_como_se_escribio() {
        for t in [
            "(x + 1)/(x - 2)",
            "x^2 + raiz(3x)",
            "raiz(x, 3)",
            "integral(0, 1, x^2, x)",
            "integral(x^2, x)",
            "integral(0, π, (sen(t) + 1), t)",
            "suma(n=1, ∞, 1/n^2)",
            "limite(x, 0, sen(x)/x)",
            "x'' + 2ζω_n x' + ω_n^2 x = 0",
            "dy/dx + d^2y/dx^2",
            "∂u/∂t = c^2 ∂^2u/∂x^2",
            "G(s) = V_C(s)/V_i(s) = 1/(LC s^2 + RC s + 1)",
            "e^(-x^2/2)",
            "e^(-t)",
            "x_(n + 1) - x_n^2",
            "matriz(1, 0; 0, 1)",
            "[a, b; c, d]",
            "casos(x, x ≥ 0; -x, x < 0)",
            "pasos(2x + 3 = 7; x = 2)",
            "recuadro(F = m a)",
            "|x/2| ≤ 3",
            "ζ = 0,25",
            "v = d/t   \"velocidad media\"",
            "f^((n))(a)",
            "((x + 1))/2",
            "p i + s e n",
            "2 1/3 + 1/R C",
            "raiz(□) + □/□",
        ] {
            assert_eq!(de_latex(&a_latex(t).unwrap()).as_deref(), Some(t), "{}", tex(t));
        }
    }

    #[test]
    fn las_de_los_agentes_se_abren_sin_latex() {
        for (latex, esperado) in [
            (r"\boxed{\,LC\,\frac{d^2v_C}{dt^2} + RC\,\frac{dv_C}{dt} + v_C = v_i(t)\,}", "recuadro(LC d^2v_C/dt^2 + RC dv_C/dt + v_C = v_i(t))"),
            (r"\boxed{\,G(s) = \frac{X(s)}{F(s)} = \frac{1}{m s^2 + b s + k}\,}", "recuadro(G(s) = X(s)/F(s) = 1/(m s^2 + b s + k))"),
            (r"\left(m s^2 + b s + k\right) X(s) = F(s)", "(m s^2 + b s + k) X(s) = F(s)"),
            (r"m\,\ddot{x} = F(t) - b\,\dot{x} - k\,x", "m puntos(x) = F(t) - b punto(x) - k x"),
            (r"v_i = R\,i + L\,\frac{di}{dt} + v_C \qquad i = C\,\frac{dv_C}{dt}", "v_i = R i + L di/dt + v_C      i = C dv_C/dt"),
            (r"f'(x) = \lim_{h \to 0} \frac{f(x+h) - f(x)}{h}", "f'(x) = limite(h, 0, (f(x + h) - f(x))/h)"),
            (r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}", "x = (-b ± raiz(b^2 - 4ac))/(2a)"),
            (r"f(x) = \sum_{n=0}^{\infty} \frac{f^{(n)}(a)}{n!}(x-a)^n", "f(x) = suma(n=0, ∞, f^((n))(a)/n! (x - a)^n)"),
            (r"\int_{-\infty}^{\infty} e^{-x^2}\,dx = \sqrt{\pi}", "integral(-∞, ∞, e^(-x^2), x) = raiz(π)"),
            (r"\int_a^b f(x)\,dx = F(b) - F(a)", "integral(a, b, f(x), x) = F(b) - F(a)"),
            (r"M_p=e^{-\pi\zeta/\sqrt{1-\zeta^2}}\approx 0.605\ \Rightarrow\ \mathrm{pico}\approx 1.60\ \mathrm{V}", "M_p = e^(-πζ ∕ raiz(1 - ζ^2)) ≈ 0.605 ⇒ \"pico\" ≈ 1.60 \"V\""),
            (r"\omega_n = \sqrt{\frac{k}{m}} = 1\ \tfrac{\mathrm{rad}}{\mathrm{s}} \qquad \zeta = \frac{R}{2}\sqrt{\frac{C}{L}}", "ω_n = raiz(k/m) = 1 \"rad\"//\"s\"      ζ = R/2 raiz(C/L)"),
            (r"e^{-\zeta\omega_n t}\left(\cos\omega_d t+\frac{\zeta}{2}\sin\omega_d t\right)", "e^(-ζω_n t)(cos ω_d t + ζ/2 sin ω_d t)"),
            (r"\begin{aligned} (s + 1) V(s) &= U(s) \\ G(s) = \frac{V(s)}{U(s)} &= \frac{1}{s + 1} \end{aligned}", "pasos((s + 1) V(s) = U(s); G(s) = V(s)/U(s) & = 1/(s + 1))"),
            ("x^2 + x³", "x^2 + x^3"),
        ] {
            assert_eq!(de_latex(latex).as_deref(), Some(esperado), "{latex}");
        }
        // Lo que no tiene traducción se queda en LaTeX.
        for t in [r"\textcolor{red}{a} + b", r"\underbrace{1 + 1}_{n}", r"\frac{\cancel{x}}{2}", r"\frac{1"] {
            assert_eq!(de_latex(t), None, "{t}");
        }
    }

    /// Escriba lo que escriba, la vista previa sale; y al reabrirlo se ve igual.
    #[test]
    fn nada_de_lo_que_se_teclee_da_error() {
        let trozos = [
            "x", "y", "2", "10", "0,5", " ", "   ", "+", "-", "*", "/", "//", "^", "_", "(", ")", "[", "]", "{", "}", ",", ";", "=", "<=", "->", "!", "'", "|", "\"", "&", "%", "#", "$", "~", "°", ".", "...", "□", "²", "⁽", "â", "ñ", "é",
            "raiz(", "integral(", "suma(", "limite(", "matriz(", "casos(", "pasos(", "derivada(", "recuadro(", "vec(", "sen", "sen(", "alfa", "π", "∂", "∑", "∫", "√", "lim", "ln", "€",
        ];
        let mut n: u64 = 7;
        let mut azar = |k: usize| {
            n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (n >> 33) as usize % k
        };
        let (mut malos, mut vuelven) = (Vec::new(), 0);
        for _ in 0..3000 {
            let t: String = (0..1 + azar(9)).map(|_| trozos[azar(trozos.len())]).collect();
            let l = a_latex(&t).unwrap();
            match formula::coloca(&l) {
                Err(e) => malos.push(format!("«{t}» -> {l}: {e}")),
                Ok(_) => vuelven += (de_latex(&l).is_some() || l.is_empty()) as usize,
            }
            // Y los botones no se salen de una letra.
            let cortes: Vec<usize> = t.char_indices().map(|c| c.0).chain([t.len()]).collect();
            let (a, b) = (cortes[azar(cortes.len())], cortes[azar(cortes.len())]);
            for latex in [false, true] {
                let (s, r) = inserta(&t, a.min(b)..a.max(b), "(□)/(□)", latex);
                assert!(s.get(r).is_some());
            }
        }
        println!("de 3000, {vuelven} se reabren en natural");
        assert!(malos.is_empty(), "{} malos: {:#?}", malos.len(), &malos[..malos.len().min(30)]);
    }

    #[test]
    fn los_botones_ponen_casillas() {
        // «‹›» es la selección.
        let marca = |t: &str| {
            let (a, b) = (t.find('‹').unwrap(), t.find('›').unwrap() - '‹'.len_utf8());
            (t.replace(['‹', '›'], ""), a..b)
        };
        for (t, plantilla, esperado) in [
            ("‹›", "(□)/(□)", "(‹□›)/(□)"),
            ("2‹›", "(□)/(□)", "2 (‹□›)/(□)"),
            ("‹x+1›", "(□)/(□)", "(x+1)/(‹□›)"),
            ("raiz(‹□›)", "(□)/(□)", "raiz((‹□›)/(□))"),
            ("x‹›", "□^(□)", "x^(‹□›)"),
            ("‹›", "□^(□)", "‹□›^(□)"),
            ("a + ‹x+1›", "□^(□)", "a + (x+1)^(‹□›)"),
            ("‹x›", "□^(□)", "x^(‹□›)"),
            ("‹x_1›", "□^(□)", "x_1^(‹□›)"),
            ("‹mc›", "□^(□)", "(mc)^(‹□›)"),
            ("‹1/2›", "□^(□)", "(1/2)^(‹□›)"),
            ("(‹□›)/(2)", "□^(□)", "(‹□›^(□))/(2)"),
            ("x‹›", "raiz(□)", "x raiz(‹□›)"),
            ("2‹›", "raiz(□)", "2raiz(‹□›)"),
            ("2‹›x", "π", "2π‹›x"),
            ("x_n‹›", "π", "x_n π‹›"),
            ("raiz(3‹›", "sen(□)", "raiz(3sen(‹□›)"),
            ("‹x›", "raiz(□)", "raiz(x)‹›"),
        ] {
            let (a, r) = marca(t);
            assert_eq!(inserta(&a, r, plantilla, false), marca(esperado), "«{t}» + {plantilla}");
        }
        let (a, r) = marca(r"\pi‹›");
        assert_eq!(inserta(&a, r, "(□)/(□)", true), marca(r"\pi\frac{‹□›}{□}"));
        let (a, r) = marca(r"\pi‹›x");
        assert_eq!(inserta(&a, r, "ω", true), marca(r"\pi\omega‹› x"));
        assert_eq!(inserta("", 0..0, "integral(□, □)", true).0, r"\int □\,d□");
        // Tab va de casilla en casilla y luego sale del paréntesis.
        let (t, r) = marca("(x+1‹›)/(□)");
        let r = salta(&t, &r, false);
        assert_eq!(&t[r.clone()], "□");
        assert_eq!(salta(&t, &r, false), t.len()..t.len());
        assert_eq!(salta("raiz(x) + 1", &(6..6), false), 7..7);
        assert_eq!(salta("□ + □", &(6..9), true), 0..3);
    }
}
