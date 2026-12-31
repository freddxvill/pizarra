//! Partir textos largos en líneas, como quien llega al borde de la pizarra.

use crate::orden::PIZARRA;

/// Alto de una línea, en tamaños de letra.
pub const LINEA: f64 = 1.3;

pub fn alto(t: &str) -> f64 {
    t.split('\n').count() as f64 * LINEA
}

/// Ancho máximo de un texto con esa letra, en tamaños de letra: el de una
/// pizarra, y al menos 14 para que las letras grandes no queden en columna.
pub fn ancho_maximo(tam: f64) -> f64 {
    ((PIZARRA.0 - 0.4) / tam).max(14.0)
}

/// Pone saltos de línea entre palabras para no pasar de `ancho`. Respeta los
/// saltos que ya había; una palabra más ancha que la línea queda entera.
pub fn envuelve(t: &str, ancho: f64, mide: impl Fn(&str) -> f64) -> String {
    let mut lineas = Vec::new();
    for parrafo in t.split('\n') {
        let mut linea = String::new();
        for trozo in inseparables(parrafo) {
            let junto = if linea.is_empty() { trozo.clone() } else { format!("{linea} {trozo}") };
            if linea.is_empty() || mide(&junto) <= ancho {
                linea = junto;
            } else {
                lineas.push(std::mem::replace(&mut linea, trozo));
            }
        }
        lineas.push(linea);
    }
    lineas.join("\n")
}

/// Las palabras, con «R = 63 Ω» de una pieza: ni el igual ni una unidad se
/// quedan solos en otra línea.
fn inseparables(t: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    let mut antes = "";
    for p in t.split_whitespace() {
        let numero = antes.ends_with(|c: char| c.is_ascii_digit());
        let unidad = numero && p.chars().count() <= 5 && !p.starts_with(|c: char| c.is_ascii_digit());
        match v.last_mut() {
            Some(u) if p == "=" || antes == "=" || unidad => *u = format!("{u} {p}"),
            _ => v.push(p.to_string()),
        }
        antes = p;
    }
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn parte_entre_palabras() {
        let e = |t: &str, n: f64| envuelve(t, n, |s| s.chars().count() as f64);
        assert_eq!(e("la masa se mueve", 7.0), "la masa\nse\nmueve");
        assert_eq!(e("uno\ndos tres", 20.0), "uno\ndos tres");
        assert_eq!(e("amortiguador ñu", 5.0), "amortiguador\nñu");
        assert_eq!(e("con R = 63 Ω: crítico", 12.0), "con\nR = 63 Ω:\ncrítico");
        assert_eq!((e("", 5.0), e("a", 0.0)), (String::new(), "a".into()));
        let largo = e("la recta toca la curva en un punto y ahí tiene su pendiente", 20.0);
        assert!(largo.lines().all(|l| l.chars().count() <= 20));
        assert_eq!(e(&largo.replace('\n', " "), 20.0), largo, "volver a partir da lo mismo");
        assert!(ancho_maximo(0.3) > 20.0 && ancho_maximo(5.0) == 14.0);
    }
}
