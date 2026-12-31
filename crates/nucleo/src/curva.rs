//! Curvas y = f(x) como tramos de puntos en pantalla.
//!
//! El muestreo es adaptativo: pocos puntos donde la curva es casi recta y más
//! donde se dobla. En asíntotas, saltos y bordes del dominio corta el trazo en
//! vez de unir puntos que no están unidos.

use crate::vista::Vista;

pub type Punto = (f64, f64);

/// Píxeles entre muestras iniciales.
const PASO_PX: f64 = 4.0;
/// Subdivisiones por intervalo inicial.
const NIVELES: u32 = 6;
/// Error máximo de la cuerda respecto a la curva, en píxeles.
const TOLERANCIA_PX: f64 = 0.25;
/// Salto vertical entre dos muestras vecinas que merece comprobarse.
const SALTO_PX: f64 = 12.0;

#[derive(Clone, Copy)]
struct Muestra {
    x: f64,
    y: f64,
}

struct Trazador<'a, F> {
    f: F,
    vista: &'a Vista,
    tramos: Vec<Vec<Punto>>,
    actual: Vec<Punto>,
}

/// Puntos en pantalla de `f` en la parte visible, en tramos continuos.
pub fn traza(f: impl Fn(f64) -> f64, vista: &Vista) -> Vec<Vec<Punto>> {
    let (x0, x1) = vista.rango_x();
    if !(x1 > x0) || !(vista.ancho > 0.0) {
        return Vec::new();
    }
    let n = (vista.ancho / PASO_PX).ceil().max(1.0) as usize;
    let mut t = Trazador { f, vista, tramos: Vec::new(), actual: Vec::new() };
    let mut previa = t.muestra(x0);
    t.agrega(previa);
    for i in 1..=n {
        let m = t.muestra(x0 + (x1 - x0) * i as f64 / n as f64);
        t.une(previa, m, NIVELES);
        previa = m;
    }
    t.corta();
    t.tramos
}

impl<F: Fn(f64) -> f64> Trazador<'_, F> {
    fn muestra(&self, x: f64) -> Muestra {
        Muestra { x, y: (self.f)(x) }
    }

    /// Posición en pantalla, con la altura acotada a algo más que lo visible:
    /// así un polo no produce coordenadas enormes.
    fn pantalla(&self, m: Muestra) -> Punto {
        let (px, py) = self.vista.a_pantalla(m.x, m.y);
        (px, py.clamp(-self.vista.alto, 2.0 * self.vista.alto))
    }

    fn agrega(&mut self, m: Muestra) {
        if m.y.is_finite() {
            let p = self.pantalla(m);
            self.actual.push(p);
        }
    }

    fn corta(&mut self) {
        let t = std::mem::take(&mut self.actual);
        if t.len() > 1 {
            self.tramos.push(t);
        }
    }

    /// Une `a` (ya agregada) con `b`, subdividiendo si hace falta.
    fn une(&mut self, a: Muestra, b: Muestra, nivel: u32) {
        match (a.y.is_finite(), b.y.is_finite()) {
            (false, false) => {
                // Los dos fuera: puede haber algo de curva entre medias.
                if nivel > 0 {
                    let m = self.muestra((a.x + b.x) / 2.0);
                    if m.y.is_finite() {
                        self.une(a, m, nivel - 1);
                        self.une(m, b, nivel - 1);
                    }
                }
                return;
            }
            (true, false) => {
                let borde = self.borde(a, b);
                self.une_finitas(a, borde, nivel);
                self.corta();
                return;
            }
            (false, true) => {
                self.corta();
                let borde = self.borde(b, a);
                self.agrega(borde);
                self.une_finitas(borde, b, nivel);
                return;
            }
            (true, true) => {}
        }
        self.une_finitas(a, b, nivel);
    }

    fn une_finitas(&mut self, a: Muestra, b: Muestra, nivel: u32) {
        if !(b.x > a.x) {
            return;
        }
        let (pa, pb) = (self.pantalla(a), self.pantalla(b));
        if nivel > 0 {
            let m = self.muestra((a.x + b.x) / 2.0);
            if !m.y.is_finite() {
                self.une(a, m, nivel - 1);
                self.une(m, b, nivel - 1);
                return;
            }
            let pm = self.pantalla(m);
            let recta = (pa.1 + pb.1) / 2.0;
            if (pm.1 - recta).abs() > TOLERANCIA_PX || (pa.1 - pb.1).abs() > SALTO_PX {
                self.une_finitas(a, m, nivel - 1);
                self.une_finitas(m, b, nivel - 1);
                return;
            }
        } else if (pa.1 - pb.1).abs() > SALTO_PX && self.es_salto(a, b) {
            self.corta();
        }
        self.agrega(b);
    }

    /// ¿Hay una discontinuidad entre `a` y `b`? Al partir el intervalo, el
    /// desnivel de una curva empinada se reparte; el de un salto se queda
    /// entero en una de las mitades (y el de un polo crece).
    fn es_salto(&self, mut a: Muestra, mut b: Muestra) -> bool {
        let inicial = (a.y - b.y).abs();
        for _ in 0..24 {
            let m = self.muestra((a.x + b.x) / 2.0);
            if !m.y.is_finite() {
                return true;
            }
            if m.x <= a.x || m.x >= b.x {
                break;
            }
            if (m.y - a.y).abs() > (b.y - m.y).abs() { b = m } else { a = m }
        }
        (a.y - b.y).abs() > inicial * 0.5
    }

    /// El último punto con valor entre `dentro` (finito) y `fuera`.
    fn borde(&self, mut dentro: Muestra, mut fuera: Muestra) -> Muestra {
        for _ in 0..40 {
            let m = self.muestra((dentro.x + fuera.x) / 2.0);
            if m.y.is_finite() { dentro = m } else { fuera = m }
        }
        dentro
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn vista() -> Vista {
        Vista::new((0.0, 0.0), 60.0, 1200.0, 700.0)
    }

    fn total(t: &[Vec<Punto>]) -> usize {
        t.iter().map(Vec::len).sum()
    }

    #[test]
    fn continua_es_un_solo_tramo_y_llega_a_los_bordes() {
        let t = traza(f64::sin, &vista());
        assert_eq!(t.len(), 1);
        assert!(t[0][0].0.abs() < 1e-6 && (t[0].last().unwrap().0 - 1200.0).abs() < 1e-6);
        assert!(t[0].windows(2).all(|p| p[1].0 > p[0].0), "x siempre avanza");
    }

    #[test]
    fn la_cuerda_no_se_aparta_de_la_curva() {
        let v = vista();
        for f in [|x: f64| (3.0 * x).sin() * 2.0, |x: f64| x * x / 4.0, |x: f64| (-x * x).exp() * 4.0] {
            for p in traza(f, &v)[0].windows(2) {
                let m = (p[0].0 + p[1].0) / 2.0;
                let real = v.a_pantalla(0.0, f(v.a_mundo(m, 0.0).0)).1.clamp(-700.0, 1400.0);
                assert!((real - (p[0].1 + p[1].1) / 2.0).abs() < 1.0);
            }
        }
    }

    #[test]
    fn asintotas_y_saltos_cortan() {
        // tan tiene 6 polos en [-10, 10] → 7 tramos.
        assert_eq!(traza(f64::tan, &vista()).len(), 7);
        assert_eq!(traza(|x| 1.0 / x, &vista()).len(), 2);
        assert_eq!(traza(|x| 1.0 / (x - 0.123), &vista()).len(), 2);
        assert_eq!(traza(f64::signum, &vista()).len(), 2);
        // floor en [-10, 10]: escalones de -10 a 9 (el punto x = 10 queda suelto).
        assert_eq!(traza(f64::floor, &vista()).len(), 20);
    }

    #[test]
    fn empinada_pero_continua_no_se_corta() {
        for k in [100.0, 1e4, 1e6] {
            assert_eq!(traza(|x| k * (x - 0.01), &vista()).len(), 1, "pendiente {k}");
        }
        assert_eq!(traza(|x| (500.0 * x).atan(), &vista()).len(), 1);
        assert_eq!(traza(|x| x.powi(9), &vista()).len(), 1);
    }

    #[test]
    fn el_dominio_empieza_en_su_sitio() {
        let v = vista();
        let t = traza(f64::sqrt, &v);
        assert_eq!(t.len(), 1);
        let origen = v.a_pantalla(0.0, 0.0);
        assert!((t[0][0].0 - origen.0).abs() < 0.01 && (t[0][0].1 - origen.1).abs() < 0.5);
        // Medio círculo: empieza y acaba en el eje.
        let c = traza(|x| (4.0 - x * x).sqrt(), &v);
        assert_eq!(c.len(), 1);
        assert!((c[0][0].0 - v.a_pantalla(-2.0, 0.0).0).abs() < 0.01);
        assert!((c[0].last().unwrap().0 - v.a_pantalla(2.0, 0.0).0).abs() < 0.01);
    }

    #[test]
    fn hueco_evitable_no_rompe_la_curva_de_forma_visible() {
        let t = traza(|x| x.sin() / x, &vista());
        assert!(t.len() <= 2);
        if t.len() == 2 {
            assert!(t[1][0].0 - t[0].last().unwrap().0 < 0.01, "hueco menor que un píxel");
        }
    }

    #[test]
    fn coordenadas_y_cantidad_acotadas() {
        let v = vista();
        let casos: [fn(f64) -> f64; 5] = [f64::tan, |x| 1.0 / x, |x| x.exp().exp(), |x| (1.0 / x).sin(), |x| (1000.0 * x).sin()];
        for f in casos {
            let t = traza(f, &v);
            assert!(t.iter().flatten().all(|p| p.0.is_finite() && p.1 >= -700.0 && p.1 <= 1400.0));
            assert!(total(&t) <= 300 * 64 + 300, "{} puntos", total(&t));
        }
        assert!(total(&traza(|x| x, &v)) < 400, "una recta no se subdivide");
    }

    #[test]
    fn nada_que_dibujar() {
        assert!(traza(|_| f64::NAN, &vista()).is_empty());
        assert!(traza(|x| x, &Vista::new((0.0, 0.0), 60.0, 0.0, 0.0)).is_empty());
    }
}
