//! Piezas de esquemas de mecánica y circuitos. Van de un punto a otro, así
//! que basta con decir sus extremos.

use serde::{Deserialize, Serialize};

use crate::curva::Punto;
use crate::documento::Tramo::{self, Cuad, Linea, Mueve};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Clase {
    Resorte,
    Amortiguador,
    /// Línea con rayado a la derecha según se va de `de` a `a`.
    Pared,
    Resistencia,
    Inductor,
    Capacitor,
    /// Con el + del lado de `a`.
    Fuente,
    /// El símbolo queda en `a`.
    Tierra,
    Interruptor,
}

impl Clase {
    pub fn por_nombre(n: &str) -> Option<Self> {
        serde_json::from_value(n.into()).ok()
    }

    pub fn camino(self, de: Punto, a: Punto) -> Vec<Tramo> {
        let largo = (a.0 - de.0).hypot(a.1 - de.1);
        if largo == 0.0 {
            return Vec::new();
        }
        let (ux, uy) = ((a.0 - de.0) / largo, (a.1 - de.1) / largo);
        // `s` a lo largo y `w` hacia la izquierda, en unidades de la pizarra.
        let p = |s: f64, w: f64| (de.0 + ux * s - uy * w, de.1 + uy * s + ux * w);
        let m = largo / 2.0;
        // El cuerpo crece con la pieza, pero sin pasarse: el resto son cables.
        let cuerpo = |proporcion: f64, tope: f64| (largo * proporcion).min(tope);
        let cables = |medio: f64| [Mueve(p(0.0, 0.0)), Linea(p(m - medio, 0.0)), Mueve(p(m + medio, 0.0)), Linea(p(largo, 0.0))];
        let zigzag = |medio: f64, alto: f64, puntas: usize| {
            let paso = 2.0 * medio / puntas as f64;
            let mut c = vec![Mueve(p(0.0, 0.0)), Linea(p(m - medio, 0.0))];
            c.extend((0..puntas).map(|i| Linea(p(m - medio + (i as f64 + 0.5) * paso, if i % 2 == 0 { alto } else { -alto }))));
            c.extend([Linea(p(m + medio, 0.0)), Linea(p(largo, 0.0))]);
            c
        };
        match self {
            Self::Resorte => zigzag(largo * 0.36, cuerpo(0.12, 0.22), 10),
            Self::Resistencia => zigzag(cuerpo(0.5, 1.0) / 2.0, cuerpo(0.1, 0.16), 6),
            Self::Amortiguador => {
                let (b, h) = (cuerpo(0.4, 0.8), cuerpo(0.13, 0.24));
                let (fondo, boca, piston) = (m - b / 2.0, m + b / 2.0, m + b * 0.1);
                vec![
                    Mueve(p(0.0, 0.0)), Linea(p(fondo, 0.0)),
                    Mueve(p(boca, h)), Linea(p(fondo, h)), Linea(p(fondo, -h)), Linea(p(boca, -h)),
                    Mueve(p(piston, h * 0.75)), Linea(p(piston, -h * 0.75)),
                    Mueve(p(piston, 0.0)), Linea(p(largo, 0.0)),
                ]
            }
            Self::Pared => {
                let n = (largo / 0.2).round().clamp(2.0, 200.0);
                let paso = largo / n;
                let rayas = (0..n as usize).flat_map(|i| {
                    let s = (i as f64 + 1.0) * paso;
                    [Mueve(p(s, 0.0)), Linea(p(s - paso * 0.8, -0.18))]
                });
                [Mueve(p(0.0, 0.0)), Linea(p(largo, 0.0))].into_iter().chain(rayas).collect()
            }
            Self::Inductor => {
                let medio = cuerpo(0.6, 1.2) / 2.0;
                let r = medio / 4.0;
                let mut c = vec![Mueve(p(0.0, 0.0)), Linea(p(m - medio, 0.0))];
                for i in 0..4 {
                    let s = m - medio + 2.0 * r * i as f64;
                    c.extend([Cuad(p(s, r * 1.3), p(s + r, r * 1.3)), Cuad(p(s + 2.0 * r, r * 1.3), p(s + 2.0 * r, 0.0))]);
                }
                c.push(Linea(p(largo, 0.0)));
                c
            }
            Self::Capacitor => {
                let (g, h) = (cuerpo(0.05, 0.08), cuerpo(0.2, 0.3));
                let placas = [-g, g].into_iter().flat_map(|s| [Mueve(p(m + s, h)), Linea(p(m + s, -h))]);
                cables(g).into_iter().chain(placas).collect()
            }
            Self::Fuente => {
                let r = cuerpo(0.3, 0.4);
                let k = 1.0 / std::f64::consts::FRAC_PI_8.cos();
                let en = |i: f64, r: f64| p(m + r * (i * std::f64::consts::FRAC_PI_4).cos(), r * (i * std::f64::consts::FRAC_PI_4).sin());
                let circulo = std::iter::once(Mueve(en(0.0, r))).chain((0..8).map(|i| Cuad(en(i as f64 + 0.5, r * k), en(i as f64 + 1.0, r))));
                // Los signos se dibujan derechos, esté como esté la pieza.
                let (mas, menos, l) = (p(m + r * 0.5, 0.0), p(m - r * 0.5, 0.0), r * 0.2);
                let signos = [
                    Mueve((mas.0 - l, mas.1)), Linea((mas.0 + l, mas.1)), Mueve((mas.0, mas.1 - l)), Linea((mas.0, mas.1 + l)),
                    Mueve((menos.0 - l, menos.1)), Linea((menos.0 + l, menos.1)),
                ];
                cables(r).into_iter().chain(circulo).chain(signos).collect()
            }
            Self::Tierra => {
                let h = 0.26;
                let barras = [(0.0, 1.0), (0.09, 0.62), (0.18, 0.25)].into_iter().flat_map(|(s, k)| [Mueve(p(largo + s, h * k)), Linea(p(largo + s, -h * k))]);
                [Mueve(p(0.0, 0.0)), Linea(p(largo, 0.0))].into_iter().chain(barras).collect()
            }
            Self::Interruptor => {
                let medio = cuerpo(0.4, 0.7) / 2.0;
                let mut c = cables(medio).to_vec();
                c.extend([Mueve(p(m - medio, 0.0)), Linea(p(m + medio * 0.75, medio * 0.9))]);
                c
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use Clase::*;

    #[test]
    fn todas_unen_sus_extremos_y_caben() {
        for c in [Resorte, Amortiguador, Pared, Resistencia, Inductor, Capacitor, Fuente, Tierra, Interruptor] {
            for (de, a) in [((0.0, 0.0), (3.0, 0.0)), ((1.0, 2.0), (1.0, -0.5)), ((0.0, 0.0), (-0.3, 0.4))] {
                let t = c.camino(de, a);
                let puntos: Vec<Punto> = t.iter().flat_map(|t| match *t { Mueve(p) | Linea(p) => vec![p], Cuad(q, p) => vec![q, p] }).collect();
                assert!(matches!(t[0], Mueve(p) if p == de), "{c:?}");
                assert!(puntos.iter().any(|p| (p.0 - a.0).hypot(p.1 - a.1) < 1e-9), "{c:?} no llega");
                assert!(puntos.iter().all(|p| p.0.is_finite() && p.1.is_finite()));
                let lejos = puntos.iter().map(|p| ((p.0 - de.0) * (a.1 - de.1) - (p.1 - de.1) * (a.0 - de.0)).abs() / (a.0 - de.0).hypot(a.1 - de.1)).fold(0.0, f64::max);
                assert!(lejos < 0.5, "{c:?} se sale {lejos}");
            }
            assert!(c.camino((1.0, 1.0), (1.0, 1.0)).is_empty());
        }
        assert_eq!(Clase::por_nombre("resorte"), Some(Resorte));
        assert_eq!(Clase::por_nombre("polea"), None);
    }
}
