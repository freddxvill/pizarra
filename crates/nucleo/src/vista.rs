//! La cámara: pasa del plano matemático (y hacia arriba) a la pantalla
//! (y hacia abajo), y elige la separación de la rejilla.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vista {
    /// Punto del plano en el centro de la pantalla.
    pub centro: (f64, f64),
    /// Píxeles por unidad.
    pub escala: f64,
    /// Cuánto se estira la vertical respecto a la horizontal.
    pub aspecto: f64,
    pub ancho: f64,
    pub alto: f64,
}

const ESCALA_MIN: f64 = 1e-9;
const ESCALA_MAX: f64 = 1e13;

impl Vista {
    pub fn new(centro: (f64, f64), escala: f64, ancho: f64, alto: f64) -> Self {
        Self { centro, escala: escala.clamp(ESCALA_MIN, ESCALA_MAX), aspecto: 1.0, ancho, alto }
    }

    /// Píxeles por unidad en vertical.
    pub fn escala_y(&self) -> f64 {
        self.escala * self.aspecto
    }

    pub fn a_pantalla(&self, x: f64, y: f64) -> (f64, f64) {
        (
            (x - self.centro.0) * self.escala + self.ancho / 2.0,
            (self.centro.1 - y) * self.escala_y() + self.alto / 2.0,
        )
    }

    pub fn a_mundo(&self, px: f64, py: f64) -> (f64, f64) {
        (
            (px - self.ancho / 2.0) / self.escala + self.centro.0,
            self.centro.1 - (py - self.alto / 2.0) / self.escala_y(),
        )
    }

    pub fn rango_x(&self) -> (f64, f64) {
        (self.a_mundo(0.0, 0.0).0, self.a_mundo(self.ancho, 0.0).0)
    }

    pub fn rango_y(&self) -> (f64, f64) {
        (self.a_mundo(0.0, self.alto).1, self.a_mundo(0.0, 0.0).1)
    }

    /// Acerca o aleja dejando quieto el punto bajo el cursor.
    pub fn zoom_en(&mut self, px: f64, py: f64, factor: f64) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let antes = self.a_mundo(px, py);
        self.escala = (self.escala * factor).clamp(ESCALA_MIN, ESCALA_MAX);
        let despues = self.a_mundo(px, py);
        self.centro.0 += antes.0 - despues.0;
        self.centro.1 += antes.1 - despues.1;
    }

    /// Desplaza con el arrastre: el plano sigue al cursor.
    pub fn desplaza(&mut self, dx_px: f64, dy_px: f64) {
        self.centro.0 -= dx_px / self.escala;
        self.centro.1 += dy_px / self.escala_y();
    }

    /// Separación «redonda» (1, 2 o 5 × 10ⁿ) de al menos `min_px` píxeles.
    pub fn paso_rejilla(&self, min_px: f64) -> f64 {
        paso_redondo(min_px / self.escala)
    }

    pub fn paso_rejilla_y(&self, min_px: f64) -> f64 {
        paso_redondo(min_px / self.escala_y())
    }
}

/// El primer 1, 2 o 5 × 10ⁿ que no baja de `crudo`.
pub fn paso_redondo(crudo: f64) -> f64 {
    let base = 10f64.powf(crudo.log10().floor());
    let m = crudo / base;
    base * if m <= 1.0 { 1.0 } else if m <= 2.0 { 2.0 } else if m <= 5.0 { 5.0 } else { 10.0 }
}

/// Múltiplos de `paso` dentro de `[desde, hasta]`, como mucho mil.
pub fn marcas(desde: f64, hasta: f64, paso: f64) -> Vec<f64> {
    if !(paso > 0.0) || !desde.is_finite() || !hasta.is_finite() || hasta < desde {
        return Vec::new();
    }
    let primero = (desde / paso).ceil();
    let n = ((hasta / paso).floor() - primero + 1.0).clamp(0.0, 1000.0) as usize;
    (0..n).map(|i| (primero + i as f64) * paso).collect()
}

/// Etiqueta de una marca con los decimales que pide el paso, sin «-0».
pub fn etiqueta(valor: f64, paso: f64) -> String {
    if valor.abs() < paso * 1e-6 {
        return "0".into();
    }
    if valor.abs() >= 1e6 || paso < 1e-5 {
        return format!("{valor:.2e}").replace('-', "−");
    }
    let decimales = (-paso.log10().floor()).max(0.0) as usize;
    format!("{valor:.decimales$}").replace('-', "−")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn vista() -> Vista {
        Vista::new((1.0, -2.0), 50.0, 800.0, 600.0)
    }

    #[test]
    fn ida_y_vuelta() {
        let v = vista();
        let (px, py) = v.a_pantalla(3.5, 4.25);
        let (x, y) = v.a_mundo(px, py);
        assert!((x - 3.5).abs() < 1e-9 && (y - 4.25).abs() < 1e-9);
        assert_eq!(v.a_pantalla(1.0, -2.0), (400.0, 300.0));
        assert!(v.a_pantalla(0.0, 1.0).1 < v.a_pantalla(0.0, 0.0).1, "y crece hacia arriba");
    }

    #[test]
    fn el_zoom_no_mueve_el_punto_bajo_el_cursor() {
        let mut v = vista();
        let antes = v.a_mundo(120.0, 77.0);
        for f in [1.1, 3.0, 0.2, 1e-30, 1e30] {
            v.zoom_en(120.0, 77.0, f);
        }
        v.zoom_en(120.0, 77.0, 50.0 / v.escala);
        let despues = v.a_mundo(120.0, 77.0);
        assert!((antes.0 - despues.0).abs() < 1e-3 && (antes.1 - despues.1).abs() < 1e-3);
        v.zoom_en(0.0, 0.0, f64::NAN);
        v.zoom_en(0.0, 0.0, 0.0);
        assert!((v.escala - 50.0).abs() < 1e-9);
    }

    #[test]
    fn el_arrastre_sigue_al_cursor() {
        let mut v = vista();
        let p = v.a_mundo(100.0, 100.0);
        v.desplaza(30.0, -20.0);
        let q = v.a_mundo(130.0, 80.0);
        assert!((p.0 - q.0).abs() < 1e-9 && (p.1 - q.1).abs() < 1e-9);
    }

    #[test]
    fn rejilla_redonda() {
        for (escala, paso) in [(50.0, 2.0), (100.0, 1.0), (10.0, 10.0), (1000.0, 0.1)] {
            let v = Vista::new((0.0, 0.0), escala, 800.0, 600.0);
            assert!((v.paso_rejilla(80.0) - paso).abs() < 1e-9, "escala {escala}: {}", v.paso_rejilla(80.0));
        }
    }

    #[test]
    fn marcas_y_etiquetas() {
        assert_eq!(marcas(-1.0, 1.0, 0.5), vec![-1.0, -0.5, 0.0, 0.5, 1.0]);
        assert!(marcas(0.0, 1.0, 0.0).is_empty());
        assert!(marcas(f64::NAN, 1.0, 1.0).is_empty());
        assert_eq!(marcas(0.0, 1e12, 1.0).len(), 1000);
        assert_eq!(etiqueta(-0.0, 1.0), "0");
        assert_eq!(etiqueta(0.30000000000000004, 0.1), "0.3");
        assert_eq!(etiqueta(-2.0, 1.0), "−2");
    }
}
