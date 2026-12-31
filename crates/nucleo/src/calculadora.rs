//! Lo que ponen los botones del cuadro de escribir funciones.

use std::ops::Range;

use crate::expr::{respuesta, separa};
use crate::natural;

/// La variable que toca donde está el cursor: s dentro de `escalon(…)`, t si ya
/// se está usando y, si no, x.
fn variable(texto: &str, cursor: usize) -> &'static str {
    let mut dentro = vec![false];
    let mut nombre = String::new();
    for c in texto[..cursor].chars() {
        match c {
            '(' => dentro.push(dentro[dentro.len() - 1] || respuesta(&nombre).is_some()),
            ')' if dentro.len() > 1 => drop(dentro.pop()),
            _ => {}
        }
        if c.is_alphabetic() { nombre.push(c) } else { nombre.clear() }
    }
    if dentro[dentro.len() - 1] {
        return "s";
    }
    // Cada función puede llevar la suya.
    let esta = texto[..cursor].rfind(';').map_or(0, |i| i + 1);
    let fin = texto[cursor..].find(';').map_or(texto.len(), |i| cursor + i);
    let usa = |v: &str| texto[esta..fin].split(|c: char| !c.is_alphabetic()).filter_map(|n| separa(n, &["x", "t", "s"])).flatten().any(|n| n == v);
    if usa("t") && !usa("x") { "t" } else { "x" }
}

/// Pone lo de un botón en lugar de `sel`. Devuelve el texto y la casilla que
/// toca rellenar, o dónde seguir.
pub fn pone(texto: &str, sel: Range<usize>, boton: &str) -> (String, Range<usize>) {
    if !boton.contains('□') {
        // Cifras, letras y signos entran tal cual, como del teclado.
        let mut t = texto.to_string();
        t.replace_range(sel.clone(), boton);
        let fin = sel.start + boton.len();
        return (t, fin..fin);
    }
    let elegido = &texto[sel.clone()];
    let tras = elegido.is_empty() && texto[..sel.start].ends_with(|c: char| c.is_alphanumeric() || ")|".contains(c));
    // Sin nada que elevar, x² es x².
    let boton = if boton.starts_with("□^") && !tras && matches!(elegido, "" | "□") { boton.replacen('□', variable(texto, sel.start), 1) } else { boton.to_string() };
    natural::inserta(texto, sel, &boton, false)
}

/// Empieza otra función en la misma gráfica.
pub fn otra(texto: &str) -> (String, Range<usize>) {
    let t = texto.trim_end();
    let t = if t.is_empty() || t.ends_with(';') { t.to_string() } else { format!("{t};") };
    let t = if t.is_empty() { t } else { t + " " };
    let fin = t.len();
    (t, fin..fin)
}

/// Pone un ejemplo entero. Ocupa el sitio de otro ejemplo sin tocar; lo que se
/// haya escrito no se pierde: el ejemplo se añade detrás.
pub fn ejemplo<'a>(texto: &str, nuevo: &str, mut ejemplos: impl Iterator<Item = &'a str>) -> (String, Range<usize>) {
    let t = if ejemplos.any(|e| e == texto.trim()) { String::new() } else { otra(texto).0 } + nuevo;
    let fin = t.len();
    (t, fin..fin)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::grafica::compila_funciones;

    /// Pulsa varios botones; «→» es el salto a la siguiente casilla.
    fn pulsa(botones: &[&str]) -> String {
        let (mut t, mut sel) = (String::new(), 0..0);
        for b in botones {
            match *b {
                "→" => sel = natural::salta(&t, &sel, false),
                ";" => (t, sel) = otra(&t),
                b => (t, sel) = pone(&t, sel, b),
            }
        }
        t
    }

    #[test]
    fn se_escribe_solo_con_botones() {
        for (botones, esperado) in [
            (&["2", "x", "+", "1"][..], "2x+1"),
            (&["0", ".", "5", "x", "·", "3"], "0.5x·3"),
            (&["□^2", "-", "4"], "x^2-4"),
            (&["3", "x", "□^2"], "3x^2"),
            (&["sen(□)", "2", "x", "→", "□^2"], "sen(2x)^2"),
            (&["sen(□)", "□^2", "→", "+", "1"], "sen(x^2)+1"),
            (&["(□)/(□)", "1", "→", "□^(□)", "3"], "(1)/(x^(3))"),
            (&["x", "sen(□)", "x"], "x sen(x)"),
            (&["2", "π", "x"], "2πx"),
            (&["e^(□)", "-", "x"], "e^(-x)"),
            (&["raiz(□, □)", "x", "→", "3"], "raiz(x, 3)"),
            (&["|□|", "x", "-", "1", "→", "/", "2"], "|x-1|/2"),
            (&["x", ";", ";", "cos(□)", "x"], "x; cos(x)"),
            (&["escalon(□)", "(□)/(□)", "1", "→", "□^2", "+", "1"], "escalon((1)/(s^2+1))"),
            (&["u(t)", "·", "□^2"], "u(t)·t^2"),
            (&["t", ";", "□^3"], "t; x^3"),
        ] {
            let t = pulsa(botones);
            assert_eq!(t, esperado);
            assert!(compila_funciones(&t).is_ok(), "{t}: {:?}", compila_funciones(&t).err());
        }
        assert_eq!(pone("x+1", 0..3, "□^2").0, "(x+1)^2");
        assert_eq!(pone("x+1", 0..3, "sen(□)").0, "sen(x+1)");
        assert_eq!(pone("x+1", 2..3, "7"), ("x+7".into(), 3..3));
    }

    #[test]
    fn un_ejemplo_no_borra_lo_escrito() {
        let e = ["x^2", "sen(x); cos(x)"];
        assert_eq!(ejemplo("", e[0], e.into_iter()).0, "x^2");
        assert_eq!(ejemplo("x^2 ", e[1], e.into_iter()).0, "sen(x); cos(x)");
        assert_eq!(ejemplo("x^2 + 1", e[1], e.into_iter()).0, "x^2 + 1; sen(x); cos(x)");
        assert_eq!(ejemplo("x^3; ", e[0], e.into_iter()).0, "x^3; x^2");
    }
}
