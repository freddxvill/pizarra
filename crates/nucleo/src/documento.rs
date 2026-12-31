//! Lo que hay en la pizarra: objetos, historial y archivo.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::curva::Punto;
use crate::grafica::Grafica;
use crate::pieza::Clase;

pub type Id = u64;

/// Versión del formato de archivo. Sube solo si una app vieja lo leería mal.
const FORMATO: u32 = 3;
const PASOS_MAX: usize = 500;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Objeto {
    pub id: Id,
    #[serde(with = "color_hex")]
    pub color: u32,
    /// Los del mismo grupo se seleccionan, se mueven y se ordenan juntos. Es
    /// el id de uno de ellos.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grupo: Option<Id>,
    #[serde(flatten)]
    pub forma: Forma,
}

/// Las coordenadas y medidas van en unidades del plano: todo crece con el zoom.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Forma {
    Trazo { puntos: Vec<Punto>, grosor: f64 },
    Recta { de: Punto, a: Punto, grosor: f64, #[serde(default)] flecha: bool },
    Rectangulo { a: Punto, b: Punto, grosor: f64 },
    Elipse { a: Punto, b: Punto, grosor: f64 },
    /// `en` es la esquina superior izquierda y `tam` el tamaño de letra.
    Texto { en: Punto, tam: f64, texto: String },
    Formula { en: Punto, tam: f64, latex: String },
    Grafica(Grafica),
    /// Un resorte, una resistencia… de un punto a otro.
    Pieza { clase: Clase, de: Punto, a: Punto, grosor: f64 },
}

/// Un paso de dibujo. Es la única descripción de las líneas: la usan la
/// ventana, la capa de tinta y la detección de clics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tramo {
    Mueve(Punto),
    Linea(Punto),
    /// Control y destino.
    Cuad(Punto, Punto),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Caja {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Caja {
    pub fn de_puntos(p: impl IntoIterator<Item = Punto>) -> Option<Self> {
        p.into_iter().fold(None, |c: Option<Self>, (x, y)| {
            Some(c.map_or(Self { x0: x, y0: y, x1: x, y1: y }, |c| Self { x0: c.x0.min(x), y0: c.y0.min(y), x1: c.x1.max(x), y1: c.y1.max(y) }))
        })
    }

    pub fn crece(self, d: f64) -> Self {
        Self { x0: self.x0 - d, y0: self.y0 - d, x1: self.x1 + d, y1: self.y1 + d }
    }

    pub fn contiene(&self, p: Punto) -> bool {
        (self.x0..=self.x1).contains(&p.0) && (self.y0..=self.y1).contains(&p.1)
    }

    pub fn une(self, o: Self) -> Self {
        Self { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }

    pub fn encierra(&self, o: &Self) -> bool {
        self.contiene((o.x0, o.y0)) && self.contiene((o.x1, o.y1))
    }

    pub fn corta(&self, o: &Self) -> bool {
        self.x0 <= o.x1 && o.x0 <= self.x1 && self.y0 <= o.y1 && o.y0 <= self.y1
    }
}

impl Forma {
    /// Líneas que van en la capa de tinta.
    pub fn es_tinta(&self) -> bool {
        self.grosor().is_some()
    }

    pub fn grosor(&self) -> Option<f64> {
        match self {
            Self::Trazo { grosor, .. } | Self::Recta { grosor, .. } | Self::Rectangulo { grosor, .. } | Self::Elipse { grosor, .. } | Self::Pieza { grosor, .. } => Some(*grosor),
            _ => None,
        }
    }

    pub fn camino(&self) -> Vec<Tramo> {
        use Tramo::*;
        match self {
            Self::Trazo { puntos, grosor } => suaviza(puntos, grosor * 4.0),
            Self::Recta { de, a, grosor, flecha } => {
                let mut c = vec![Mueve(*de), Linea(*a)];
                let (dx, dy) = (a.0 - de.0, a.1 - de.1);
                let largo = dx.hypot(dy);
                if *flecha && largo > 0.0 {
                    let punta = (grosor * 7.0).min(largo * 0.5);
                    let (ux, uy) = (dx / largo * punta, dy / largo * punta);
                    let ala = |s: f64| (a.0 - ux - s * uy * 0.5, a.1 - uy + s * ux * 0.5);
                    c.extend([Mueve(ala(1.0)), Linea(*a), Linea(ala(-1.0))]);
                }
                c
            }
            Self::Rectangulo { a, b, .. } => vec![Mueve(*a), Linea((b.0, a.1)), Linea(*b), Linea((a.0, b.1)), Linea(*a), Linea((b.0, a.1))],
            Self::Elipse { a, b, .. } => {
                let (cx, cy, rx, ry) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0, (b.0 - a.0).abs() / 2.0, (b.1 - a.1).abs() / 2.0);
                const N: usize = 16;
                let paso = std::f64::consts::TAU / N as f64;
                let k = 1.0 / (paso / 2.0).cos();
                let en = |t: f64, r: f64| (cx + rx * r * t.cos(), cy + ry * r * t.sin());
                std::iter::once(Mueve(en(0.0, 1.0))).chain((0..N).map(|i| Cuad(en((i as f64 + 0.5) * paso, k), en((i + 1) as f64 * paso, 1.0)))).collect()
            }
            Self::Pieza { clase, de, a, .. } => clase.camino(*de, *a),
            _ => Vec::new(),
        }
    }

    /// Lo que ocupa. `medida` es el ancho y alto de los textos y fórmulas, en
    /// tamaños de letra: sin ella no se sabe.
    pub fn caja(&self, medida: Option<(f64, f64)>) -> Option<Caja> {
        match self {
            Self::Texto { en, tam, .. } | Self::Formula { en, tam, .. } => {
                let (w, h) = medida?;
                Some(Caja { x0: en.0, y0: en.1 - h * tam, x1: en.0 + w * tam, y1: en.1 })
            }
            Self::Grafica(g) => Some(g.caja()),
            _ => Caja::de_puntos(aplana(&self.camino())).map(|c| c.crece(self.grosor().unwrap_or(0.0) / 2.0)),
        }
    }

    /// ¿Está `p` a menos de `radio` del dibujo?
    pub fn toca(&self, p: Punto, radio: f64, medida: Option<(f64, f64)>) -> bool {
        match self {
            Self::Texto { .. } | Self::Formula { .. } | Self::Grafica(_) => self.caja(medida).is_some_and(|c| c.crece(radio).contiene(p)),
            _ => {
                let r = radio + self.grosor().unwrap_or(0.0) / 2.0;
                if !self.caja(None).is_some_and(|c| c.crece(radio).contiene(p)) {
                    return false;
                }
                let camino = self.camino();
                tramos_rectos(&camino).iter().any(|(a, b)| distancia(p, *a, *b) <= r)
            }
        }
    }

    /// ¿Pasa alguna línea del dibujo por dentro de `c`?
    pub fn cruza(&self, c: &Caja) -> bool {
        tramos_rectos(&self.camino()).iter().any(|(a, b)| {
            // El trozo de la línea, de 0 a 1, que queda dentro en los dos ejes.
            let (mut t0, mut t1) = (0f64, 1f64);
            [(a.0, b.0 - a.0, c.x0, c.x1), (a.1, b.1 - a.1, c.y0, c.y1)].into_iter().all(|(p, d, lo, hi)| {
                if d == 0.0 {
                    return lo < p && p < hi;
                }
                let (u, v) = ((lo - p) / d, (hi - p) / d);
                (t0, t1) = (t0.max(u.min(v)), t1.min(u.max(v)));
                t0 < t1
            })
        })
    }

    pub fn mueve(&mut self, dx: f64, dy: f64) {
        let m = |p: &mut Punto| *p = (p.0 + dx, p.1 + dy);
        match self {
            Self::Trazo { puntos, .. } => puntos.iter_mut().for_each(m),
            Self::Recta { de, a, .. } | Self::Pieza { de, a, .. } => [de, a].into_iter().for_each(m),
            Self::Rectangulo { a, b, .. } | Self::Elipse { a, b, .. } => [a, b].into_iter().for_each(m),
            Self::Texto { en, .. } | Self::Formula { en, .. } => m(en),
            Self::Grafica(g) => m(&mut g.en),
        }
    }

    pub(crate) fn valida(&self) -> Result<(), String> {
        let finito = |p: &Punto| p.0.is_finite() && p.1.is_finite();
        let bien = match self {
            Self::Trazo { puntos, grosor } => !puntos.is_empty() && puntos.iter().all(finito) && *grosor > 0.0 && grosor.is_finite(),
            Self::Recta { de: a, a: b, grosor, .. } | Self::Rectangulo { a, b, grosor } | Self::Elipse { a, b, grosor } => finito(a) && finito(b) && *grosor > 0.0 && grosor.is_finite(),
            Self::Pieza { de, a, grosor, .. } => finito(de) && finito(a) && de != a && *grosor > 0.0 && grosor.is_finite(),
            Self::Texto { en, tam, .. } | Self::Formula { en, tam, .. } => finito(en) && *tam > 0.0 && tam.is_finite(),
            Self::Grafica(g) => g.valida(),
        };
        if bien { Ok(()) } else { Err("tiene medidas que no son válidas".into()) }
    }
}

/// Redondea cada vértice en un entorno de `radio` como mucho: donde los puntos
/// están juntos queda una curva suave y las esquinas marcadas siguen siéndolo.
fn suaviza(p: &[Punto], radio: f64) -> Vec<Tramo> {
    let Some(&primero) = p.first() else { return Vec::new() };
    let mut c = vec![Tramo::Mueve(primero)];
    if p.len() == 1 {
        // Un toque: una línea sin largo, que con puntas redondas es un punto.
        c.push(Tramo::Linea((primero.0 + 1e-9, primero.1)));
        return c;
    }
    // A `radio` del vértice, o a medio camino si el vecino está más cerca.
    let hacia = |v: Punto, q: Punto| {
        let largo = (q.0 - v.0).hypot(q.1 - v.1);
        let t = if largo > 0.0 { (radio / largo).min(0.5) } else { 0.0 };
        ((v.0 + (q.0 - v.0) * t, v.1 + (q.1 - v.1) * t), t < 0.5)
    };
    for w in p.windows(3) {
        let (entra, hay_recta) = hacia(w[1], w[0]);
        if hay_recta || c.len() == 1 {
            c.push(Tramo::Linea(entra));
        }
        c.push(Tramo::Cuad(w[1], hacia(w[1], w[2]).0));
    }
    c.push(Tramo::Linea(p[p.len() - 1]));
    c
}

/// Quita los puntos que apenas cambian el dibujo (Ramer–Douglas–Peucker).
pub fn simplifica(p: &[Punto], tolerancia: f64) -> Vec<Punto> {
    if p.len() < 3 {
        return p.to_vec();
    }
    let mut queda = vec![false; p.len()];
    (queda[0], queda[p.len() - 1]) = (true, true);
    let mut pendientes = vec![(0, p.len() - 1)];
    while let Some((i, j)) = pendientes.pop() {
        let lejos = (i + 1..j).map(|k| (k, distancia(p[k], p[i], p[j]))).max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((k, _)) = lejos.filter(|(_, d)| *d > tolerancia) {
            queda[k] = true;
            pendientes.extend([(i, k), (k, j)]);
        }
    }
    p.iter().zip(queda).filter_map(|(p, q)| q.then_some(*p)).collect()
}

fn distancia(p: Punto, a: Punto, b: Punto) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// El camino como segmentos rectos, con cada curva partida en ocho.
fn tramos_rectos(c: &[Tramo]) -> Vec<(Punto, Punto)> {
    let mut s = Vec::new();
    let mut en = (0.0, 0.0);
    for t in c {
        match *t {
            Tramo::Mueve(p) => en = p,
            Tramo::Linea(p) => {
                s.push((en, p));
                en = p;
            }
            Tramo::Cuad(q, p) => {
                let a = en;
                for i in 1..=8 {
                    let t = i as f64 / 8.0;
                    let u = 1.0 - t;
                    let b = (u * u * a.0 + 2.0 * u * t * q.0 + t * t * p.0, u * u * a.1 + 2.0 * u * t * q.1 + t * t * p.1);
                    s.push((en, b));
                    en = b;
                }
            }
        }
    }
    s
}

fn aplana(c: &[Tramo]) -> Vec<Punto> {
    tramos_rectos(c).into_iter().flat_map(|(a, b)| [a, b]).collect()
}

#[derive(Debug, Clone)]
enum Cambio {
    Pone(usize, Arc<Objeto>),
    Quita(usize, Arc<Objeto>),
    Cambia(usize, Arc<Objeto>, Arc<Objeto>),
}

#[derive(Debug, Clone)]
struct Paso {
    numero: u64,
    cambios: Vec<Cambio>,
    /// Sigue abierto a más ajustes de este objeto (ver `ajusta`).
    ajuste: Option<Id>,
}

/// Los objetos, de atrás hacia delante, y cómo se llegó a ellos.
#[derive(Debug, Clone, Default)]
pub struct Documento {
    objetos: Vec<Arc<Objeto>>,
    siguiente: Id,
    hechos: Vec<Paso>,
    deshechos: Vec<Paso>,
    pasos: u64,
    /// Estado del que se parte cuando ya no quedan pasos que deshacer.
    base: u64,
}

impl Documento {
    pub fn objetos(&self) -> &[Arc<Objeto>] {
        &self.objetos
    }

    pub fn objeto(&self, id: Id) -> Option<&Arc<Objeto>> {
        self.objetos.iter().find(|o| o.id == id)
    }

    /// Identifica el contenido: vuelve a ser el mismo al deshacer.
    pub fn estado(&self) -> u64 {
        self.hechos.last().map_or(self.base, |p| p.numero)
    }

    pub fn puede_deshacer(&self) -> bool {
        !self.hechos.is_empty()
    }

    pub fn puede_rehacer(&self) -> bool {
        !self.deshechos.is_empty()
    }

    pub fn agrega(&mut self, color: u32, forma: Forma) -> Id {
        self.agrega_varios(vec![(color, forma)])[0]
    }

    /// Añade varios objetos, cada uno con su color, en un solo paso.
    pub fn agrega_varios(&mut self, v: Vec<(u32, Forma)>) -> Vec<Id> {
        self.agrega_grupos(v.into_iter().map(|o| vec![o]).collect())
    }

    /// Como `agrega_varios`; los que vienen juntos forman un grupo.
    pub fn agrega_grupos(&mut self, v: Vec<Vec<(u32, Forma)>>) -> Vec<Id> {
        self.intercala(&HashMap::new(), v)
    }

    /// Corre lo que haga falta y añade los grupos nuevos, todo en un solo paso.
    pub fn intercala(&mut self, corre: &HashMap<Id, Punto>, v: Vec<Vec<(u32, Forma)>>) -> Vec<Id> {
        let (n, primero) = (self.objetos.len(), self.siguiente + 1);
        let movidos = self.objetos.iter().enumerate().filter_map(|(i, o)| {
            let d = corre.get(&o.id)?;
            let mut m = Objeto::clone(o);
            m.forma.mueve(d.0, d.1);
            Some(Cambio::Cambia(i, o.clone(), Arc::new(m)))
        });
        let mut cambios: Vec<Cambio> = movidos.collect();
        let corridos = cambios.len();
        for g in v {
            let grupo = (g.len() > 1).then_some(self.siguiente + 1);
            for (color, forma) in g {
                self.siguiente += 1;
                cambios.push(Cambio::Pone(n + cambios.len() - corridos, Arc::new(Objeto { id: self.siguiente, color, grupo, forma })));
            }
        }
        self.haz(cambios);
        (primero..=self.siguiente).collect()
    }

    /// Los objetos de `ids` y los de sus grupos.
    pub fn con_grupo(&self, ids: &HashSet<Id>) -> HashSet<Id> {
        let grupos: HashSet<Id> = self.objetos.iter().filter(|o| ids.contains(&o.id)).filter_map(|o| o.grupo).collect();
        self.objetos.iter().filter(|o| ids.contains(&o.id) || o.grupo.is_some_and(|g| grupos.contains(&g))).map(|o| o.id).collect()
    }

    /// Une `ids`, con los grupos que ya hubiera, en uno solo; o los suelta.
    pub fn agrupa(&mut self, ids: &HashSet<Id>, junta: bool) {
        let ids = self.con_grupo(ids);
        let grupo = ids.iter().min().copied().filter(|_| junta && ids.len() > 1);
        self.cambia(&ids, |o| o.grupo = grupo);
    }

    /// Borra en un solo paso. Devuelve cuántos había.
    pub fn borra(&mut self, ids: &HashSet<Id>) -> usize {
        // De atrás hacia delante, para que las posiciones sigan valiendo.
        let c: Vec<_> = self.objetos.iter().enumerate().rev().filter(|(_, o)| ids.contains(&o.id)).map(|(i, o)| Cambio::Quita(i, o.clone())).collect();
        let n = c.len();
        self.haz(c);
        n
    }

    /// Cambia varios objetos en un solo paso; los que quedan igual no cuentan.
    pub fn cambia(&mut self, ids: &HashSet<Id>, mut f: impl FnMut(&mut Objeto)) {
        let c = self.objetos.iter().enumerate().filter(|(_, o)| ids.contains(&o.id)).filter_map(|(i, o)| {
            let mut n = Objeto::clone(o);
            f(&mut n);
            n.id = o.id;
            (n != **o).then(|| Cambio::Cambia(i, o.clone(), Arc::new(n)))
        });
        let c = c.collect();
        self.haz(c);
    }

    /// Como `cambia`, pero los ajustes seguidos de un mismo objeto (girar la
    /// rueda, estirar una esquina) cuentan como un solo paso.
    pub fn ajusta(&mut self, id: Id, f: impl FnMut(&mut Objeto)) {
        let sigue = self.hechos.last().is_some_and(|p| p.ajuste == Some(id));
        let antes = self.estado();
        self.cambia(&HashSet::from([id]), f);
        if self.estado() == antes {
            return;
        }
        let Some(mut nuevo) = self.hechos.pop() else { return };
        nuevo.ajuste = Some(id);
        if sigue && let Some(previo) = self.hechos.pop() {
            for (n, p) in nuevo.cambios.iter_mut().zip(previo.cambios) {
                if let (Cambio::Cambia(_, desde, _), Cambio::Cambia(_, origen, _)) = (n, p) {
                    *desde = origen;
                }
            }
        }
        self.hechos.push(nuevo);
    }

    /// El próximo ajuste será un paso nuevo.
    pub fn fin_de_ajuste(&mut self) {
        if let Some(p) = self.hechos.last_mut() {
            p.ajuste = None;
        }
    }

    /// Otra pizarra solo con esos objetos.
    pub fn solo(&self, ids: &HashSet<Id>) -> Self {
        Self { objetos: self.objetos.iter().filter(|o| ids.contains(&o.id)).cloned().collect(), siguiente: self.siguiente, ..Self::default() }
    }

    /// Los objetos de `ids`, sus grupos y lo que hay dentro de sus gráficas: las notas y
    /// marcas hechas sobre una gráfica van con ella.
    pub fn con_contenido(&self, ids: &HashSet<Id>, medida: impl Fn(&Objeto) -> Option<(f64, f64)>) -> HashSet<Id> {
        let ids = self.con_grupo(ids);
        let cuadros: Vec<Caja> = self.objetos.iter().filter(|o| ids.contains(&o.id)).filter_map(|o| if let Forma::Grafica(g) = &o.forma { Some(g.caja()) } else { None }).collect();
        let dentro = |o: &Objeto| o.forma.caja(medida(o)).is_some_and(|c| cuadros.iter().any(|g| g.encierra(&c)));
        self.objetos.iter().filter(|o| ids.contains(&o.id) || dentro(o)).map(|o| o.id).collect()
    }

    fn haz(&mut self, cambios: Vec<Cambio>) {
        if cambios.is_empty() {
            return;
        }
        cambios.iter().for_each(|c| self.aplica(c));
        self.deshechos.clear();
        self.pasos += 1;
        self.hechos.push(Paso { numero: self.pasos, cambios, ajuste: None });
        if self.hechos.len() > PASOS_MAX {
            self.base = self.hechos.remove(0).numero;
        }
    }

    pub fn deshace(&mut self) -> bool {
        let Some(p) = self.hechos.pop() else { return false };
        for c in p.cambios.iter().rev() {
            self.aplica(&match c.clone() {
                Cambio::Pone(i, o) => Cambio::Quita(i, o),
                Cambio::Quita(i, o) => Cambio::Pone(i, o),
                Cambio::Cambia(i, a, d) => Cambio::Cambia(i, d, a),
            });
        }
        self.deshechos.push(p);
        true
    }

    pub fn rehace(&mut self) -> bool {
        let Some(p) = self.deshechos.pop() else { return false };
        p.cambios.iter().for_each(|c| self.aplica(c));
        self.hechos.push(p);
        true
    }

    fn aplica(&mut self, c: &Cambio) {
        match c {
            Cambio::Pone(i, o) => self.objetos.insert(*i, o.clone()),
            Cambio::Quita(i, _) => {
                self.objetos.remove(*i);
            }
            Cambio::Cambia(i, _, d) => self.objetos[*i] = d.clone(),
        }
    }

    pub fn a_json(&self, vista: Encuadre) -> String {
        #[derive(Serialize)]
        struct Archivo<'a> {
            formato: &'static str,
            version: u32,
            vista: Encuadre,
            objetos: Vec<&'a Objeto>,
        }
        let a = Archivo { formato: "pizarra", version: FORMATO, vista, objetos: self.objetos.iter().map(|o| &**o).collect() };
        serde_json::to_string_pretty(&a).expect("los objetos siempre se pueden escribir")
    }

    pub fn de_json(texto: &str) -> Result<(Self, Option<Encuadre>), String> {
        #[derive(Deserialize)]
        struct Cabecera {
            formato: String,
            version: u32,
        }
        #[derive(Deserialize)]
        struct Archivo {
            vista: Option<Encuadre>,
            objetos: Vec<Objeto>,
        }
        let c: Cabecera = serde_json::from_str(texto).map_err(|e| format!("no es un archivo de Pizarra: {e}"))?;
        if c.formato != "pizarra" {
            return Err("no es un archivo de Pizarra".into());
        }
        if c.version > FORMATO {
            return Err("se guardó con una versión más nueva de Pizarra".into());
        }
        let danado = |e: serde_json::Error| format!("el archivo está dañado: {e}");
        let a: Archivo = if c.version == 1 {
            serde_json::from_value(desde_v1(serde_json::from_str(texto).map_err(danado)?)).map_err(danado)?
        } else {
            serde_json::from_str(texto).map_err(danado)?
        };
        let mut vistos = HashSet::new();
        for o in &a.objetos {
            o.forma.valida().map_err(|e| format!("el objeto {} {e}", o.id))?;
            if !vistos.insert(o.id) {
                return Err(format!("el objeto {} está repetido", o.id));
            }
        }
        let siguiente = vistos.into_iter().max().unwrap_or(0);
        let vista = a.vista.filter(|v| v.centro.0.is_finite() && v.centro.1.is_finite() && v.escala.is_finite() && v.escala > 0.0);
        Ok((Self { objetos: a.objetos.into_iter().map(Arc::new).collect(), siguiente, ..Self::default() }, vista))
    }
}

/// En la versión 1 las funciones se dibujaban sobre toda la pizarra. Pasan a
/// una sola gráfica a la misma escala y en el mismo sitio, para que lo dibujado
/// encima siga cuadrando.
fn desde_v1(mut v: serde_json::Value) -> serde_json::Value {
    let Some(objetos) = v.get_mut("objetos").and_then(|o| o.as_array_mut()) else { return v };
    let (viejas, mut resto): (Vec<_>, Vec<_>) = std::mem::take(objetos).into_iter().partition(|o| o["tipo"] == "funcion");
    if let Some(primera) = viejas.first() {
        let funciones: Vec<_> = viejas.iter().map(|o| o["expresion"].clone()).collect();
        let g = serde_json::json!({
            "id": primera["id"], "color": primera["color"], "tipo": "grafica",
            "en": [-6.5, 3.5], "ancho": 13.0, "alto": 7.0, "funciones": funciones, "centro": [0.0, 0.0], "escala": 1.0,
        });
        resto.insert(0, g);
    }
    *objetos = resto;
    v
}

/// Qué parte de la pizarra se estaba mirando.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Encuadre {
    pub centro: Punto,
    pub escala: f64,
}

/// Escribe el archivo entero o deja el anterior intacto.
pub fn guarda(ruta: &Path, texto: &str) -> std::io::Result<()> {
    let mut nombre = ruta.file_name().unwrap_or_default().to_os_string();
    nombre.push(".tmp");
    let temporal = ruta.with_file_name(nombre);
    let escrito = (|| {
        let mut f = std::fs::File::create(&temporal)?;
        f.write_all(texto.as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&temporal, ruta)
    })();
    if escrito.is_err() {
        let _ = std::fs::remove_file(&temporal);
    }
    escrito
}

mod color_hex {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(c: &u32, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!("#{c:06x}"))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
        let t = String::deserialize(d)?;
        t.strip_prefix('#')
            .filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|h| u32::from_str_radix(h, 16).ok())
            .ok_or_else(|| D::Error::custom(format!("«{t}» no es un color como #1971c2")))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const V: Encuadre = Encuadre { centro: (0.5, -1.0), escala: 70.0 };

    fn ids(v: &[Id]) -> HashSet<Id> {
        v.iter().copied().collect()
    }

    fn recta(x: f64) -> Forma {
        Forma::Recta { de: (x, 0.0), a: (x, 1.0), grosor: 0.02, flecha: false }
    }

    fn todas() -> Vec<Forma> {
        vec![
            Forma::Trazo { puntos: vec![(0.0, 0.0), (1.0, 0.5), (2.0, 0.0)], grosor: 0.03 },
            Forma::Recta { de: (0.0, 0.0), a: (3.0, 4.0), grosor: 0.03, flecha: true },
            Forma::Rectangulo { a: (0.0, 0.0), b: (2.0, -1.0), grosor: 0.03 },
            Forma::Elipse { a: (-1.0, -1.0), b: (1.0, 1.0), grosor: 0.03 },
            Forma::Texto { en: (1.0, 1.0), tam: 0.3, texto: "Año «1» \n \"ñ\"".into() },
            Forma::Formula { en: (1.0, 1.0), tam: 0.3, latex: r"\frac{a}{b}".into() },
            Forma::Grafica(Grafica::new((1.0, 2.0), 6.0, vec!["y = x^2".into(), "2x".into()])),
            Forma::Pieza { clase: Clase::Resorte, de: (0.0, 0.0), a: (2.0, 0.0), grosor: 0.03 },
        ]
    }

    #[test]
    fn los_grupos_van_juntos() {
        let mut d = Documento::default();
        let r = |x| (0, recta(x));
        assert_eq!(d.agrega_grupos(vec![vec![r(0.0), r(1.0), r(2.0)], vec![r(9.0)], vec![r(5.0), r(6.0)]]), [1, 2, 3, 4, 5, 6]);
        let ids = |v: &[Id]| v.iter().copied().collect::<HashSet<_>>();
        let grupos = |d: &Documento| d.objetos().iter().map(|o| o.grupo).collect::<Vec<_>>();
        assert_eq!(grupos(&d), [Some(1), Some(1), Some(1), None, Some(5), Some(5)]);
        assert_eq!((d.con_grupo(&ids(&[2, 4])), d.con_grupo(&ids(&[6]))), (ids(&[1, 2, 3, 4]), ids(&[5, 6])));
        d.agrupa(&ids(&[4, 6]), true);
        assert_eq!(d.con_contenido(&ids(&[5]), |_| None), ids(&[4, 5, 6]));
        let (leido, _) = Documento::de_json(&d.a_json(Encuadre { centro: (0.0, 0.0), escala: 70.0 })).unwrap();
        assert_eq!(leido.objetos(), d.objetos());
        d.agrupa(&ids(&[4]), false);
        assert_eq!(grupos(&d)[3..], [None, None, None]);
        d.agrupa(&ids(&[4]), true);
        assert_eq!(grupos(&d)[3], None, "uno solo no es un grupo");
        assert!(d.deshace() && d.deshace() && d.deshace() && !d.deshace());
    }

    #[test]
    fn deshacer_y_rehacer_recuperan_cada_estado() {
        let mut d = Documento::default();
        let mut estados = vec![(d.objetos.clone(), d.estado())];
        let mut anota = |d: &Documento| estados.push((d.objetos.clone(), d.estado()));
        for f in todas() {
            d.agrega(0x112233, f);
            anota(&d);
        }
        d.borra(&ids(&[2, 3, 7]));
        anota(&d);
        d.cambia(&ids(&[1, 4]), |o| o.forma.mueve(1.0, 2.0));
        anota(&d);
        d.borra(&ids(&[1, 4, 5, 6, 8]));
        anota(&d);
        assert!(d.objetos().is_empty());
        for (o, e) in estados.iter().rev().skip(1) {
            assert!(d.deshace());
            assert_eq!((&d.objetos, d.estado()), (o, *e));
        }
        assert!(!d.deshace());
        for (o, e) in estados.iter().skip(1) {
            assert!(d.rehace());
            assert_eq!((&d.objetos, d.estado()), (o, *e));
        }
        assert!(!d.rehace());
    }

    #[test]
    fn un_cambio_nuevo_descarta_lo_deshecho_y_los_vacios_no_cuentan() {
        let mut d = Documento::default();
        d.agrega(0, recta(0.0));
        d.agrega(0, recta(1.0));
        d.deshace();
        let e = d.estado();
        assert_eq!(d.borra(&ids(&[99])), 0);
        d.cambia(&ids(&[1]), |_| {});
        assert!(d.puede_rehacer() && d.estado() == e);
        let id = d.agrega(0, recta(2.0));
        assert!(!d.puede_rehacer());
        assert_eq!(id, 3, "un id borrado no se reutiliza");
        assert_ne!(d.estado(), 2, "otro contenido, otro estado");
    }

    #[test]
    fn el_historial_tiene_tope_y_el_estado_sigue_siendo_unico() {
        let mut d = Documento::default();
        for i in 0..PASOS_MAX + 20 {
            d.agrega(0, recta(i as f64));
        }
        while d.deshace() {}
        assert_eq!(d.objetos().len(), 20);
        assert_eq!(d.estado(), 20);
    }

    #[test]
    fn el_archivo_se_lee_igual_que_se_escribe() {
        let mut d = Documento::default();
        todas().into_iter().for_each(|f| {
            d.agrega(0x1971c2, f);
        });
        let t = d.a_json(V);
        let (l, v) = Documento::de_json(&t).unwrap();
        assert_eq!(l.objetos, d.objetos);
        assert_eq!(v, Some(V));
        assert_eq!(l.a_json(V), t);
        assert!(t.contains("\"#1971c2\"") && t.contains("\"tipo\": \"grafica\""), "{t}");
        assert!(!l.puede_deshacer());
        let mut l = l;
        assert_eq!(l.agrega(0, recta(0.0)), 9);
    }

    #[test]
    fn archivos_malos_dan_error() {
        let con = |o: &str| format!(r#"{{"formato":"pizarra","version":1,"objetos":[{o}]}}"#);
        assert!(Documento::de_json(&con("")).is_ok());
        for t in [
            "".into(),
            "{}".into(),
            r#"{"formato":"otro","version":1,"objetos":[]}"#.into(),
            r#"{"formato":"pizarra","version":4,"objetos":[]}"#.into(),
            con(r#"{"id":1,"color":"rojo","tipo":"funcion","expresion":"x"}"#),
            con(r##"{"id":1,"color":"#+12345","tipo":"funcion","expresion":"x"}"##),
            con(r##"{"id":1,"color":"#000000","tipo":"trazo","puntos":[],"grosor":1}"##),
            con(r##"{"id":1,"color":"#000000","tipo":"texto","en":[0,0],"tam":-1,"texto":""}"##),
            con(r##"{"id":1,"color":"#000000","tipo":"funcion","expresion":3}"##),
            con(r##"{"id":1,"color":"#000000","tipo":"grafica","en":[0,0],"ancho":0,"alto":1,"funciones":[],"escala":1}"##),
            con(r##"{"id":1,"color":"#000000","tipo":"elipse","a":[0,0],"b":[1,1],"grosor":1},{"id":1,"color":"#000000","tipo":"elipse","a":[0,0],"b":[1,1],"grosor":1}"##),
        ] {
            assert!(Documento::de_json(&t).is_err(), "{t}");
        }
    }

    #[test]
    fn clics() {
        let r = 0.05;
        let formas = todas();
        let [trazo, recta, rect, elipse, texto, _, grafica, pieza] = &formas[..] else { panic!() };
        assert!(trazo.toca((1.0, 0.46), r, None) && trazo.toca((0.5, 0.25), r, None) && !trazo.toca((1.0, 0.0), r, None));
        assert!(recta.toca((1.5, 2.0), r, None) && !recta.toca((1.5, 2.5), r, None));
        assert!(rect.toca((1.0, 0.0), r, None) && !rect.toca((1.0, -0.5), r, None), "solo el borde");
        let d = std::f64::consts::FRAC_1_SQRT_2;
        assert!(elipse.toca((d, d), r, None) && !elipse.toca((0.0, 0.0), r, None));
        assert!(texto.toca((1.2, 0.9), r, Some((2.0, 1.0))) && !texto.toca((2.0, 0.9), r, Some((2.0, 1.0))));
        assert!(!texto.toca((1.2, 0.9), r, None), "sin medida no se sabe");
        assert!(grafica.toca((3.0, 0.0), r, None) && !grafica.toca((0.0, 0.0), r, None), "el cuadro entero");
        assert!(pieza.toca((0.05, 0.0), r, None) && !pieza.toca((0.05, 0.3), r, None));
        assert!(Forma::Trazo { puntos: vec![(1.0, 1.0)], grosor: 0.1 }.toca((1.0, 1.04), 0.0, None), "un punto suelto");
    }

    #[test]
    fn el_trazo_suave_respeta_esquinas_y_curvas() {
        let cerca = |p: &[Punto], grosor: f64, q: Punto| {
            let t = tramos_rectos(&suaviza(p, grosor * 4.0));
            t.iter().map(|(a, b)| distancia(q, *a, *b)).fold(f64::INFINITY, f64::min)
        };
        // Una «M» de lados largos: las puntas se quedan casi en su sitio.
        let m = [(0.0, 0.0), (0.2, 3.0), (1.0, 1.0), (1.8, 3.0), (2.0, 0.0)];
        for q in m {
            assert!(cerca(&m, 0.03, q) <= 0.07, "{q:?}: {}", cerca(&m, 0.03, q));
        }
        // Un círculo de puntos juntos no encoge ni un tercio del grosor.
        let c: Vec<Punto> = (0..=40).map(|i| (i as f64 * 0.157).sin_cos()).collect();
        for q in &c {
            assert!(cerca(&c, 0.03, *q) < 0.01);
        }
        // Continuo: cada tramo empieza donde acaba el anterior.
        let t = tramos_rectos(&suaviza(&m, 0.12));
        assert!(t.windows(2).all(|w| w[0].1 == w[1].0));
        assert_eq!((t[0].0, t[t.len() - 1].1), (m[0], m[4]));
        // Puntos repetidos: sin NaN.
        assert!(tramos_rectos(&suaviza(&[(1.0, 1.0); 5], 0.1)).iter().all(|(a, b)| a.0.is_finite() && b.1.is_finite()));
    }

    #[test]
    fn los_decimales_vuelven_identicos() {
        // Generador xorshift: valores variados y siempre los mismos.
        let mut s = 1u64;
        let mut al_azar = || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s as f64 / u64::MAX as f64 - 0.5) * 20.0
        };
        let mut d = Documento::default();
        for _ in 0..200 {
            let puntos = (0..50).map(|_| (al_azar(), al_azar())).collect();
            d.agrega(0, Forma::Trazo { puntos, grosor: al_azar().abs() + 0.01 });
        }
        let (leido, _) = Documento::de_json(&d.a_json(Encuadre { centro: (0.0, 0.0), escala: 1.0 })).unwrap();
        assert!(leido.objetos() == d.objetos());
    }

    #[test]
    fn exponentes_del_teclado() {
        // Con la tecla muerta ^, «x^2» llega como «x²».
        let e = crate::grafica::compila_funcion("y = 2x² + x³ - x¹⁰/2").unwrap();
        let x: f64 = 1.3;
        assert!((e.evalua(&[x]) - (2.0 * x * x + x.powi(3) - x.powi(10) / 2.0)).abs() < 1e-9);
        let (a, b) = (crate::formula::coloca("x²+y³").unwrap(), crate::formula::coloca("x^2+y^3").unwrap());
        assert!((a.width - b.width).abs() < 1e-6, "{} {}", a.width, b.width);
    }

    #[test]
    fn cajas() {
        let c = todas()[3].caja(None).unwrap();
        assert!((c.x0 + 1.015).abs() < 1e-3 && (c.y1 - 1.015).abs() < 1e-3, "{c:?}");
        assert!(todas()[6].caja(None).is_some() && todas()[5].caja(None).is_none());
        let t = todas()[4].caja(Some((2.0, 1.0))).unwrap();
        assert!((t.y0 - 0.7).abs() < 1e-9 && (t.x1 - 1.6).abs() < 1e-9);
    }

    #[test]
    fn simplificar_conserva_la_forma() {
        let p: Vec<Punto> = (0..=200).map(|i| (i as f64 / 20.0, (i as f64 / 20.0).sin())).collect();
        let s = simplifica(&p, 0.005);
        assert!(s.len() < p.len() / 3, "{}", s.len());
        assert_eq!((s[0], s[s.len() - 1]), (p[0], p[200]));
        for q in &p {
            assert!(s.windows(2).any(|w| distancia(*q, w[0], w[1]) <= 0.005 + 1e-12));
        }
        assert_eq!(simplifica(&[(1.0, 1.0); 50], 0.1).len(), 2);
    }

    #[test]
    fn los_ajustes_seguidos_son_un_paso() {
        let mut d = Documento::default();
        let id = d.agrega(0, todas()[6].clone());
        let otro = d.agrega(0, recta(0.0));
        let inicial = d.objetos.clone();
        for _ in 0..5 {
            d.ajusta(id, |o| o.forma.mueve(1.0, 0.0));
        }
        let e = d.estado();
        d.ajusta(id, |_| {});
        assert_eq!(d.estado(), e, "sin cambio no hay paso");
        let movido = d.objetos.clone();
        d.fin_de_ajuste();
        d.ajusta(id, |o| o.forma.mueve(0.0, 1.0));
        d.ajusta(otro, |o| o.forma.mueve(0.0, 1.0));
        assert!(d.deshace() && d.deshace());
        assert_eq!((&d.objetos, d.estado()), (&movido, e));
        assert!(d.deshace());
        assert_eq!(d.objetos, inicial);
        assert!(d.rehace());
        assert_eq!((&d.objetos, d.estado()), (&movido, e));
    }

    #[test]
    fn varios_en_un_paso() {
        let mut d = Documento::default();
        d.agrega(0, recta(0.0));
        assert_eq!(d.agrega_varios(todas().into_iter().map(|f| (1, f)).collect()), [2, 3, 4, 5, 6, 7, 8, 9]);
        assert!(d.agrega_varios(vec![]).is_empty() && d.objetos().len() == 9);
        assert!(d.deshace() && d.objetos().len() == 1 && d.rehace() && d.objetos().len() == 9);
    }

    #[test]
    fn intercalar_se_deshace_de_una_vez() {
        let mut d = Documento::default();
        let texto = |y: f64| Forma::Texto { en: (0.0, y), tam: 0.3, texto: "a".into() };
        d.agrega_varios(vec![(0, texto(0.0)), (0, texto(-1.0))]);
        let antes = d.objetos().to_vec();
        let ids = d.intercala(&HashMap::from([(2, (0.0, -1.0))]), vec![vec![(1, texto(-1.0))], vec![(2, texto(-1.5)), (2, texto(-1.7))]]);
        assert_eq!(ids, [3, 4, 5]);
        let y = |d: &Documento, id: Id| match d.objeto(id).unwrap().forma { Forma::Texto { en, .. } => en.1, _ => 0.0 };
        assert_eq!((y(&d, 1), y(&d, 2), y(&d, 3)), (0.0, -2.0, -1.0));
        assert_eq!((d.objeto(4).unwrap().grupo, d.objeto(3).unwrap().grupo), (Some(4), None));
        let despues = d.objetos().to_vec();
        assert!(d.deshace() && d.objetos() == antes);
        assert!(d.rehace() && d.objetos() == despues);
    }

    #[test]
    fn una_linea_cruza_una_caja() {
        let c = Caja { x0: 0.0, y0: 0.0, x1: 2.0, y1: 1.0 };
        let r = |de: Punto, a: Punto| Forma::Recta { de, a, grosor: 0.03, flecha: false }.cruza(&c);
        assert!(r((-1.0, 0.5), (3.0, 0.5)) && r((0.5, 0.2), (0.6, 0.4)) && r((-0.5, -0.5), (1.0, 0.6)) && r((1.0, -2.0), (1.0, 2.0)));
        assert!(!r((-1.0, 1.5), (3.0, 1.5)) && !r((-1.0, 0.5), (-0.1, 0.5)) && !r((-1.0, 0.8), (0.5, 2.0)));
        assert!(!Forma::Rectangulo { a: (-0.1, -0.1), b: (2.1, 1.1), grosor: 0.03 }.cruza(&c), "un marco no la cruza");
    }

    #[test]
    fn lo_de_dentro_va_con_la_grafica() {
        let mut d = Documento::default();
        let g = d.agrega(0, todas()[6].clone());
        let dentro = d.agrega(0, recta(3.0));
        let fuera = d.agrega(0, recta(0.5));
        assert_eq!(d.con_contenido(&ids(&[g]), |_| None), ids(&[g, dentro]));
        assert_eq!(d.con_contenido(&ids(&[fuera]), |_| None), ids(&[fuera]));
    }

    #[test]
    fn las_funciones_de_la_version_1_pasan_a_una_grafica() {
        let t = r##"{"formato":"pizarra","version":1,"vista":{"centro":[0,0],"escala":70},"objetos":[
            {"id":3,"color":"#1971c2","tipo":"funcion","expresion":"y = x^2"},
            {"id":4,"color":"#000000","tipo":"recta","de":[1,1],"a":[2,4],"grosor":0.03},
            {"id":7,"color":"#e03131","tipo":"funcion","expresion":"2x"}]}"##;
        let (d, _) = Documento::de_json(t).unwrap();
        let [g, r] = d.objetos() else { panic!() };
        let Forma::Grafica(f) = &g.forma else { panic!() };
        assert_eq!((g.id, g.color, r.id, &f.funciones[..]), (3, 0x1971c2, 4, &["y = x^2".to_string(), "2x".into()][..]));
        // El punto (2, 4) de la curva sigue en el (2, 4) de la pizarra.
        let v = f.vista(70.0);
        let (px, py) = v.a_pantalla(2.0, 4.0);
        assert!((f.en.0 + px / 70.0 - 2.0).abs() < 1e-9 && (f.en.1 - py / 70.0 - 4.0).abs() < 1e-9);
    }

    #[test]
    fn guardar_reemplaza_sin_dejar_restos() {
        let dir = std::env::temp_dir().join(format!("pizarra-prueba-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("Año 1.pizarra");
        guarda(&ruta, "uno").unwrap();
        guarda(&ruta, "dos").unwrap();
        assert_eq!(std::fs::read_to_string(&ruta).unwrap(), "dos");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        assert!(guarda(&dir.join("no/existe.pizarra"), "x").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
