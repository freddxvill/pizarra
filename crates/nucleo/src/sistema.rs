//! Respuesta en el tiempo de un sistema lineal dado por su función de
//! transferencia. No usa fracciones parciales: así los polos repetidos (el
//! amortiguamiento crítico) no son un caso especial.

/// Coeficientes de menor a mayor grado.
pub type Poli = Vec<f64>;

pub const GRADO_MAX: usize = 12;
/// Pasos precalculados, de 2⁻¹⁰ a 2²⁰ en tiempo normalizado.
const MENOR: i32 = -10;
const MAYOR: i32 = 20;

/// Un cociente de polinomios en s.
#[derive(Debug, Clone, PartialEq)]
pub struct Fraccion {
    pub num: Poli,
    pub den: Poli,
}

pub fn suma(a: &[f64], b: &[f64]) -> Poli {
    (0..a.len().max(b.len())).map(|i| a.get(i).unwrap_or(&0.0) + b.get(i).unwrap_or(&0.0)).collect()
}

pub fn por(a: &[f64], b: &[f64]) -> Poli {
    let mut c = vec![0.0; (a.len() + b.len()).saturating_sub(1)];
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() {
            c[i + j] += x * y;
        }
    }
    c
}

/// Sin los ceros de los grados altos.
fn recorta(mut p: Poli) -> Poli {
    let mayor = p.iter().fold(0.0f64, |m, c| m.max(c.abs()));
    while p.last().is_some_and(|c| c.abs() <= mayor * 1e-14) {
        p.pop();
    }
    p
}

type Matriz = Vec<f64>;

/// La salida ante un impulso, un escalón o una rampa, lista para evaluarse.
#[derive(Debug, Clone, PartialEq)]
pub struct Respuesta {
    n: usize,
    /// Tiempo normalizado por segundo: deja los coeficientes cerca de 1.
    ritmo: f64,
    salida: Vec<f64>,
    a: Matriz,
    /// e^(A·2^k) para cada k.
    potencias: Vec<Matriz>,
}

impl Respuesta {
    /// `integra`: 0 para el impulso, 1 para el escalón y 2 para la rampa.
    pub fn new(g: &Fraccion, integra: usize) -> Result<Self, String> {
        let (num, den) = (recorta(g.num.clone()), recorta(g.den.clone()));
        if den.is_empty() {
            return Err("el denominador es cero".into());
        }
        if num.len() > den.len() {
            return Err("el numerador no puede tener más grado que el denominador".into());
        }
        // Entrada 1/s^k: la salida es la respuesta al impulso de G/s^k.
        let den: Poli = std::iter::repeat_n(0.0, integra).chain(den).collect();
        let n = den.len() - 1;
        if num.len() > n {
            return Err("la respuesta al impulso tiene un impulso en t = 0: el numerador debe tener menos grado que el denominador".into());
        }
        if n > GRADO_MAX {
            return Err(format!("el sistema es de orden mayor que {GRADO_MAX}"));
        }
        let guia = den[n];
        let ritmo = (0..n).map(|i| (den[i] / guia).abs().powf(1.0 / (n - i) as f64)).fold(0.0, f64::max);
        let ritmo = if ritmo > 0.0 { ritmo } else { 1.0 };
        // s = ritmo·p en numerador y denominador; h(t) = ritmo·f(ritmo·t).
        let salida = (0..n).map(|i| num.get(i).unwrap_or(&0.0) / guia * ritmo.powi(i as i32 - n as i32 + 1)).collect();
        let mut a = vec![0.0; n * n];
        for i in 0..n {
            if i + 1 < n {
                a[i * n + i + 1] = 1.0;
            }
            a[(n - 1) * n + i] = -den[i] / guia * ritmo.powi(i as i32 - n as i32);
        }
        let mut potencias = vec![exponencial(&a, n, 2f64.powi(MENOR))];
        for _ in MENOR..MAYOR {
            let p = potencias.last().expect("hay una");
            potencias.push(multiplica(p, p, n));
        }
        Ok(Self { n, ritmo, salida, a, potencias })
    }

    /// Tiempo característico más corto, en segundos.
    pub fn tiempo(&self) -> f64 {
        1.0 / self.ritmo
    }

    pub fn en(&self, t: f64) -> f64 {
        if !(t >= 0.0) {
            return if t.is_nan() { t } else { 0.0 };
        }
        let menor = 2f64.powi(MENOR);
        let t = (t * self.ritmo).min(2f64.powi(MAYOR + 1) - menor);
        let pasos = (t / menor).floor();
        let n = self.n;
        let mut v = [0.0; GRADO_MAX];
        v[n - 1] = 1.0;
        // Lo que no llega a un paso, con la serie; lo demás, bit a bit.
        let resto = t - pasos * menor;
        let mut termino = v;
        for k in 1..=5 {
            termino = aplica(&self.a, &termino, n).map(|x| x * resto / k as f64);
            v.iter_mut().zip(&termino).for_each(|(a, b)| *a += b);
        }
        let bits = pasos as u64;
        for (_, p) in self.potencias.iter().enumerate().filter(|(k, _)| bits >> k & 1 == 1) {
            v = aplica(p, &v, n);
        }
        let y: f64 = v.iter().zip(&self.salida).map(|(a, b)| a * b).sum();
        // Un sistema inestable acaba por no caber en un número.
        if y.is_nan() { f64::INFINITY } else { y }
    }
}

/// Sin pedir memoria: se llama muchas veces por punto de la curva.
fn aplica(m: &[f64], v: &[f64; GRADO_MAX], n: usize) -> [f64; GRADO_MAX] {
    let mut s = [0.0; GRADO_MAX];
    for (y, fila) in s.iter_mut().zip(m.chunks_exact(n)) {
        *y = fila.iter().zip(v).map(|(a, b)| a * b).sum();
    }
    s
}

fn multiplica(a: &[f64], b: &[f64], n: usize) -> Matriz {
    let mut c = vec![0.0; n * n];
    for i in 0..n {
        for k in 0..n {
            for j in 0..n {
                c[i * n + j] += a[i * n + k] * b[k * n + j];
            }
        }
    }
    c
}

/// e^(A·h) por su serie: con h pequeño converge en pocos términos.
fn exponencial(a: &[f64], n: usize, h: f64) -> Matriz {
    let mut e: Matriz = (0..n * n).map(|i| if i % (n + 1) == 0 { 1.0 } else { 0.0 }).collect();
    let mut termino = e.clone();
    for k in 1..=12 {
        termino = multiplica(&termino, a, n).into_iter().map(|x| x * h / k as f64).collect();
        e.iter_mut().zip(&termino).for_each(|(a, b)| *a += b);
    }
    e
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn r(num: &[f64], den: &[f64], integra: usize) -> Respuesta {
        Respuesta::new(&Fraccion { num: num.into(), den: den.into() }, integra).unwrap()
    }

    #[track_caller]
    fn igual(r: &Respuesta, f: impl Fn(f64) -> f64, hasta: f64) {
        for i in 0..=300 {
            let t = hasta * i as f64 / 300.0;
            let (a, b) = (r.en(t), f(t));
            assert!((a - b).abs() < 1e-8 * (1.0 + b.abs()), "t = {t}: {a} ≠ {b}");
        }
    }

    #[test]
    fn primer_orden() {
        igual(&r(&[3.0], &[1.0, 2.0], 1), |t| 3.0 * (1.0 - (-t / 2.0).exp()), 20.0);
        igual(&r(&[3.0], &[1.0, 2.0], 0), |t| 1.5 * (-t / 2.0).exp(), 20.0);
        igual(&r(&[1.0], &[1.0, 1.0], 2), |t| t - 1.0 + (-t).exp(), 50.0);
        // Con paso directo: s/(s+1) da e^(−t).
        igual(&r(&[0.0, 1.0], &[1.0, 1.0], 1), |t| (-t).exp(), 20.0);
        // Solo ganancia.
        igual(&r(&[2.0], &[1.0], 1), |_| 2.0, 20.0);
    }

    #[test]
    fn segundo_orden_en_los_tres_casos() {
        // Subamortiguado: ωn = 2, ζ = 0,25.
        let (wn, z) = (2.0f64, 0.25f64);
        let wd = wn * (1.0 - z * z).sqrt();
        let exacta = |t: f64| 1.0 - (-z * wn * t).exp() * ((wd * t).cos() + z / (1.0 - z * z).sqrt() * (wd * t).sin());
        igual(&r(&[4.0], &[4.0, 1.0, 1.0], 1), exacta, 30.0);
        // Crítico: polo doble en −1.
        igual(&r(&[1.0], &[1.0, 2.0, 1.0], 1), |t| 1.0 - (1.0 + t) * (-t).exp(), 30.0);
        // Sobreamortiguado: polos en −1 y −4.
        igual(&r(&[4.0], &[4.0, 5.0, 1.0], 1), |t| 1.0 - (4.0 * (-t).exp() - (-4.0 * t).exp()) / 3.0, 30.0);
        // Sin amortiguar no pierde amplitud ni tras muchas vueltas.
        igual(&r(&[1.0], &[1.0, 0.0, 1.0], 1), |t| 1.0 - t.cos(), 1000.0);
    }

    #[test]
    fn valores_de_un_circuito_real() {
        // R = 100 Ω, L = 1 mH, C = 1 µF: 1/(LC s² + RC s + 1), en microsegundos.
        let (l, c, res) = (1e-3f64, 1e-6f64, 100.0f64);
        let g = r(&[1.0], &[1.0, res * c, l * c], 1);
        let (a, w0) = (res / (2.0 * l), 1.0 / (l * c).sqrt());
        let b = (a * a - w0 * w0).sqrt();
        let (p1, p2) = (-a + b, -a - b);
        igual(&g, |t| 1.0 + (p2 * (p1 * t).exp() - p1 * (p2 * t).exp()) / (p1 - p2), 1e-3);
        assert!(g.tiempo() < 1e-4);
    }

    #[test]
    fn lo_que_no_se_puede() {
        let f = |n: &[f64], d: &[f64], k| Respuesta::new(&Fraccion { num: n.into(), den: d.into() }, k);
        assert!(f(&[1.0], &[0.0], 1).is_err() && f(&[0.0, 0.0, 1.0], &[1.0, 1.0], 1).is_err() && f(&[0.0, 1.0], &[1.0, 1.0], 0).is_err());
        assert!(f(&[1.0], &[1.0; 20], 1).is_err());
        let g = r(&[1.0], &[1.0, 1.0], 1);
        assert_eq!((g.en(-1.0), g.en(0.0)), (0.0, 0.0));
        assert!(g.en(f64::NAN).is_nan() && (g.en(f64::INFINITY) - 1.0).abs() < 1e-9);
        let inestable = r(&[1.0], &[-1.0, 1.0], 1);
        igual(&inestable, |t| t.exp() - 1.0, 10.0);
        assert!(!inestable.en(1e9).is_finite());
    }
}
