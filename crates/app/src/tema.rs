//! Modo claro y modo oscuro.
//!
//! En el código y en las pizarras los colores son siempre los del modo claro;
//! solo se cambian aquí, al mostrarlos. Así una pizarra se guarda igual en los
//! dos modos y se lee bien en ambos.

use std::cell::Cell;

use gpui::Rgba;

// Cada hilo tiene el suyo: solo se dibuja en el principal, y las pruebas no se estorban.
thread_local! {
    static OSCURO: Cell<bool> = const { Cell::new(false) };
}

/// Los colores para dibujar, en claro y en oscuro.
const TINTAS: [(u32, u32); 6] = [
    (0x1e1e1e, 0xe9ecef),
    (0x1971c2, 0x6cb6ff),
    (0xe03131, 0xff8080),
    (0x2f9e44, 0x63d487),
    (0xe8590c, 0xffa94d),
    (0x5f3dc4, 0xb9a3ff),
];

/// Los de la ventana.
const VENTANA: [(u32, u32); 17] = [
    // Fondos: la pizarra, los paneles y gráficas, y lo señalado.
    (0xf9f9f6, 0x17181a),
    (0xffffff, 0x242629),
    (0xf1f3f5, 0x32363b),
    (0xe7f5ff, 0x21405a),
    (0xd0ebff, 0x1f4a70),
    (0xffe3e3, 0x4d2023),
    // Líneas.
    (0xeef0f2, 0x303337),
    (0xe9ecef, 0x33373b),
    (0xdee2e6, 0x3a3e43),
    (0xced4da, 0x43484e),
    (0x74c0fc, 0x3d8ecb),
    // Letras.
    (0x343a40, 0xdde1e5),
    (0x495057, 0xc4cad0),
    (0x868e96, 0x9aa2aa),
    (0xadb5bd, 0x737b83),
    (0x1864ab, 0xa5d8ff),
    (0xc92a2a, 0xffa8a8),
];

pub fn oscuro() -> bool {
    OSCURO.get()
}

pub fn pon(oscuro: bool) {
    OSCURO.set(oscuro);
}

/// Hace `f` como si el modo fuera ese; después sigue el que había.
pub fn con<T>(oscuro: bool, f: impl FnOnce() -> T) -> T {
    let habia = OSCURO.replace(oscuro);
    let r = f();
    OSCURO.set(habia);
    r
}

/// Un color de la ventana, tal como se ve en el modo actual.
pub fn rgb(c: u32) -> Rgba {
    gpui::rgb(de_ventana(c, oscuro()))
}

/// Lo mismo, con su transparencia al final: 0xrrggbbaa.
pub fn rgba(c: u32) -> Rgba {
    gpui::rgba(de_ventana(c >> 8, oscuro()) << 8 | c & 0xff)
}

/// El color de algo dibujado, tal como se ve en el modo actual.
pub fn tinta(c: u32) -> Rgba {
    gpui::rgb(de_dibujo(c, oscuro()))
}

fn de_ventana(c: u32, oscuro: bool) -> u32 {
    if !oscuro {
        return c;
    }
    TINTAS.iter().chain(&VENTANA).find(|t| t.0 == c).map_or(c, |t| t.1)
}

pub fn de_dibujo(c: u32, oscuro: bool) -> u32 {
    if !oscuro {
        return c;
    }
    TINTAS.iter().find(|t| t.0 == c).map_or_else(|| legible(c), |t| t.1)
}

/// Otro color, puesto por un agente: del mismo tono, pero que se lea sobre lo
/// oscuro. El negro pasa a ser casi blanco; el amarillo se queda como está.
fn legible(c: u32) -> u32 {
    let [_, r, g, b] = c.to_be_bytes().map(|n| n as f32 / 255.0);
    let (alto, bajo) = (r.max(g).max(b), r.min(g).min(b));
    let luz = (alto + bajo) / 2.0;
    // Se invierte la claridad de los oscuros sin cambiar lo que separa sus tres componentes.
    let sube = if luz < 0.5 { 0.93 - 1.86 * luz } else { 0.0 };
    let mezcla = |k: f32| {
        let n = |v: f32| (((v + sube).clamp(0.0, 1.0) * (1.0 - k) + k) * 255.0).round() as u32;
        n(r) << 16 | n(g) << 8 | n(b)
    };
    (0..=20).map(|k| mezcla(k as f32 / 20.0)).find(|c| contraste(*c, PAPEL) >= LEGIBLE).unwrap_or(0xffffff)
}

/// El fondo oscuro más claro sobre el que se dibuja: el de las gráficas.
const PAPEL: u32 = 0x242629;
/// Lo que piden las pautas de accesibilidad (WCAG AA) para un texto normal.
const LEGIBLE: f32 = 4.5;

fn contraste(a: u32, b: u32) -> f32 {
    let luminancia = |c: u32| {
        let [_, r, g, b] = c.to_be_bytes().map(|n| {
            let v = n as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (a, b) = (luminancia(a), luminancia(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn oscuro(c: u32) -> u32 {
        de_ventana(c, true)
    }

    #[test]
    fn todo_se_lee_en_oscuro() {
        for (c, _) in TINTAS {
            for fondo in [0xf9f9f6, 0xffffff] {
                let k = contraste(oscuro(c), oscuro(fondo));
                assert!(k >= LEGIBLE, "{c:06x} sobre {fondo:06x}: {k}");
            }
        }
        // Cada letra, sobre los fondos en los que se usa.
        for (letra, fondos) in [
            (0x343a40, &[0xffffff, 0xf1f3f5, 0xe7f5ff][..]),
            (0x495057, &[0xffffff, 0xf1f3f5]),
            (0x868e96, &[0xffffff]),
            (0x1864ab, &[0xd0ebff]),
            (0xc92a2a, &[0xffffff, 0xffe3e3]),
        ] {
            for fondo in fondos {
                let k = contraste(oscuro(letra), oscuro(*fondo));
                assert!(k >= LEGIBLE, "{letra:06x} sobre {fondo:06x}: {k}");
            }
        }
        assert_eq!(oscuro(0xffffff), PAPEL);
    }

    #[test]
    fn cualquier_color_de_un_agente_se_lee() {
        for r in (0..=255).step_by(15) {
            for g in (0..=255).step_by(15) {
                for b in (0..=255).step_by(15) {
                    let c = r << 16 | g << 8 | b;
                    assert_eq!(de_dibujo(c, false), c);
                    assert!(contraste(de_dibujo(c, true), PAPEL) >= LEGIBLE, "{c:06x} -> {:06x}", de_dibujo(c, true));
                }
            }
        }
        assert!(contraste(de_dibujo(0x000000, true), PAPEL) > 12.0);
        assert_eq!(de_dibujo(0xffd43b, true), 0xffd43b);
        // El azul sigue siendo azul.
        let [_, r, g, b] = de_dibujo(0x0000ff, true).to_be_bytes();
        assert!(b > r && b > g, "{r} {g} {b}");
    }

    /// Un color escrito en la ventana y olvidado aquí se quedaría claro.
    #[test]
    fn no_falta_ningun_color() {
        for (archivo, t) in [("barra", include_str!("barra.rs")), ("botones", include_str!("botones.rs")), ("entrada", include_str!("entrada.rs")), ("pinta", include_str!("pinta.rs")), ("pizarra", include_str!("pizarra.rs"))] {
            assert!(!t.contains("gpui::rgb") && !t.contains("gpui::white"), "{archivo} no pasa por aquí");
            for trozo in t.split("0x").skip(1) {
                let n: String = trozo.chars().take_while(char::is_ascii_hexdigit).collect();
                let c = match n.len() {
                    6 => u32::from_str_radix(&n, 16).unwrap(),
                    8 => u32::from_str_radix(&n, 16).unwrap() >> 8,
                    _ => continue,
                };
                assert!(TINTAS.iter().chain(&VENTANA).any(|t| t.0 == c), "{archivo}: {c:06x}");
            }
        }
        assert_eq!(TINTAS.map(|t| t.0), crate::barra::COLORES);
    }
}
