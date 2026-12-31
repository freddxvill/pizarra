//! Tiempos de cuadro por escena: lo que decide si GPUI vale en este equipo.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Escena {
    /// Desplazar curvas y fórmulas.
    Mover,
    /// Zoom continuo: todas las letras cambian de tamaño.
    Zoom,
    /// Lo mismo con 400 trazos de lápiz encima.
    TintaMover,
    TintaZoom,
}

const ESCENAS: [Escena; 4] = [Escena::Mover, Escena::Zoom, Escena::TintaMover, Escena::TintaZoom];
const SEGUNDOS: f64 = 5.0;
/// Lo primero de cada escena no cuenta: compila shaders y llena cachés.
const CALENTAMIENTO: f64 = 1.0;

#[derive(Default)]
struct Datos {
    intervalos: Vec<f32>,
    preparar: Vec<f32>,
    /// Segundos de procesador de todo el programa al empezar y acabar de contar.
    proceso: Option<(f64, f64)>,
}

pub struct Medidor {
    escena: usize,
    inicio: Instant,
    ultimo: Option<Instant>,
    datos: [Datos; ESCENAS.len()],
    /// Milisegundos de CPU del último cuadro; lo escribe el dibujo.
    cuenta: Rc<Cell<f32>>,
}

impl Medidor {
    pub fn new() -> Self {
        Self { escena: 0, inicio: Instant::now(), ultimo: None, datos: Default::default(), cuenta: Default::default() }
    }

    pub fn cuenta(&self) -> Rc<Cell<f32>> {
        self.cuenta.clone()
    }

    /// Registra un cuadro. Devuelve la escena y sus segundos, o `None` al acabar.
    pub fn cuadro(&mut self) -> Option<(Escena, f64)> {
        let ahora = Instant::now();
        let mut t = (ahora - self.inicio).as_secs_f64();
        let cpu = self.cuenta.get();
        if let Some(antes) = self.ultimo.replace(ahora)
            && t > CALENTAMIENTO
        {
            let d = &mut self.datos[self.escena];
            d.intervalos.push((ahora - antes).as_secs_f32() * 1000.0);
            d.preparar.push(cpu);
            let p = procesador();
            d.proceso.get_or_insert((p, p)).1 = p;
        }
        if t > SEGUNDOS {
            self.escena += 1;
            self.inicio = ahora;
            self.ultimo = None;
            t = 0.0;
        }
        ESCENAS.get(self.escena).map(|e| (*e, t))
    }

    pub fn informa(&self, capa: &[f32]) {
        for (e, d) in ESCENAS.iter().zip(&self.datos) {
            let total: f32 = d.intervalos.iter().sum();
            let (p0, p1) = d.proceso.unwrap_or_default();
            println!(
                "{:<10} {:>5.1} fps | cuadro ms: mediana {:>5.1}, p95 {:>5.1}, máx {:>6.1} | CPU ms: mediana {:>5.2}, p95 {:>5.2} | procesador {:>3.0} % | {} cuadros",
                format!("{e:?}"),
                d.intervalos.len() as f32 * 1000.0 / total.max(1.0),
                percentil(&d.intervalos, 0.5),
                percentil(&d.intervalos, 0.95),
                percentil(&d.intervalos, 1.0),
                percentil(&d.preparar, 0.5),
                percentil(&d.preparar, 0.95),
                (p1 - p0) * 100_000.0 / total.max(1.0) as f64,
                d.intervalos.len(),
            );
        }
        println!("capa rehecha {} veces en segundo plano, ms: mediana {:.1}, máx {:.1}", capa.len(), percentil(capa, 0.5), percentil(capa, 1.0));
    }
}

/// Segundos de procesador gastados por el programa (100 % = un núcleo entero).
fn procesador() -> f64 {
    let t = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    // utime y stime son los campos 14 y 15; el nombre, entre paréntesis, puede llevar espacios.
    let campos: Vec<f64> = t.rsplit(") ").next().unwrap_or("").split(' ').skip(11).take(2).filter_map(|c| c.parse().ok()).collect();
    campos.iter().sum::<f64>() / 100.0
}

fn percentil(v: &[f32], p: f32) -> f32 {
    let mut v = v.to_vec();
    v.sort_by(f32::total_cmp);
    if v.is_empty() { f32::NAN } else { v[((v.len() - 1) as f32 * p).round() as usize] }
}
