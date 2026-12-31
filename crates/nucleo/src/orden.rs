//! Ordenar la pizarra como en clase: hacia abajo, hacia un lado, o llenando
//! una pizarra de arriba abajo y siguiendo en la de al lado.

use std::collections::HashMap;
use std::sync::Arc;

use serde::Deserialize;

use crate::curva::Punto;
use crate::documento::{Caja, Forma, Id, Objeto};

/// Esquina superior izquierda de la primera pizarra.
pub const INICIO: Punto = (-5.4, 3.3);
/// Ancho y alto de cada pizarra; en la vista inicial se ven dos.
pub const PIZARRA: (f64, f64) = (6.5, 7.0);
/// A partir de este tamaño de letra, un texto es un título.
const TITULO: f64 = 0.34;
/// Hueco entre un bloque y el siguiente.
pub const HUECO: f64 = 0.35;
/// Trazos a menos de esto son del mismo dibujo o de la misma palabra.
const JUNTO: f64 = 0.25;

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Orden {
    Vertical,
    Horizontal,
    /// Hacia abajo y, al llenarse, a la pizarra de la derecha.
    Pizarras,
}

#[derive(Debug, Clone)]
pub(crate) struct Bloque {
    pub(crate) ids: Vec<Id>,
    grupos: Vec<Id>,
    pub(crate) caja: Caja,
    tinta: bool,
    /// Un texto que acaba en «:» anuncia lo que viene: no se queda solo al pie.
    anuncia: bool,
    /// Un texto en letra grande empieza un apartado.
    titulo: bool,
}

/// Cuánto hay que mover cada objeto para que lo primero quede en `inicio`. Los
/// grupos y lo que está unido por trazos (una palabra a mano, una flecha sobre
/// una gráfica) se mueven juntos. Todos los modos respetan el orden de lectura:
/// cambiar de uno a otro no mezcla los pasos de una clase.
pub fn ordena(objetos: &[(Arc<Objeto>, Caja)], orden: Orden, inicio: Punto) -> HashMap<Id, Punto> {
    let b = lectura(bloques(objetos));
    let arriba = inicio.1;
    let (mut x, mut y) = inicio;
    let mut ancho = 0f64;
    let mut m = HashMap::new();
    let juntos: Vec<f64> = (0..b.len()).map(|i| junto(&b[i..])).collect();
    for (b, junto) in b.iter().zip(juntos) {
        let (w, h) = (b.caja.x1 - b.caja.x0, b.caja.y1 - b.caja.y0);
        if orden == Orden::Pizarras && y < arriba && y - junto < arriba - PIZARRA.1 - 1e-9 {
            x += avance(ancho);
            (y, ancho) = (arriba, 0.0);
        }
        let d = (x - b.caja.x0, y - b.caja.y1);
        m.extend(b.ids.iter().map(|id| (*id, d)));
        ancho = ancho.max(w);
        if orden == Orden::Horizontal { x += w + HUECO } else { y -= h + HUECO }
    }
    m
}

/// Lo que ocupa el primero con lo que anuncia, si cabe en una pizarra.
fn junto(b: &[Bloque]) -> f64 {
    let alto = |b: &Bloque| b.caja.y1 - b.caja.y0;
    let n = b.iter().take_while(|b| b.anuncia).count().min(b.len() - 1);
    let todo = b[..=n].iter().map(alto).sum::<f64>() + HUECO * n as f64;
    if todo <= PIZARRA.1 { todo } else { alto(&b[0]) }
}

/// En qué pizarra está ese objeto, contando desde 1.
pub fn en_que_pizarra(objetos: &[(Arc<Objeto>, Caja)], id: Id) -> Option<usize> {
    por_pizarras(bloques(objetos)).iter().position(|p| p.iter().any(|b| b.ids.contains(&id))).map(|n| n + 1)
}

/// Dónde cae un paso nuevo y cuánto se corre lo que ya había.
#[derive(Debug, Default)]
pub struct Hueco {
    pub sitios: Vec<Punto>,
    pub corre: HashMap<Id, Punto>,
}

/// Por dónde se va escribiendo: baja y, al llenarse la pizarra, abre otra.
struct Cursor {
    x: f64,
    y: f64,
    ancho: f64,
    otra: bool,
}

impl Cursor {
    /// Sitio para algo de `w` × `h` que no se separa de lo que ocupa `junto`.
    fn pon(&mut self, junto: f64, (w, h): (f64, f64)) -> Punto {
        if self.y < INICIO.1 && self.y - junto < INICIO.1 - PIZARRA.1 - 1e-9 {
            (self.x, self.y, self.ancho, self.otra) = (self.x + avance(self.ancho), INICIO.1, 0.0, true);
        }
        let p = (self.x, self.y);
        self.y -= h;
        self.ancho = self.ancho.max(w);
        p
    }
}

/// Hace sitio justo después de `tras` para un paso nuevo, con el ancho y alto de
/// cada cosa. Lo que venía debajo se corre solo lo necesario; si no cabe, pasa al
/// principio de la pizarra siguiente o, si allí tampoco cabe o empieza otro
/// apartado, a una intercalada, y las de la derecha se apartan. `fondo` es hasta
/// dónde llega ahora `tras`, si acaba de crecer. Nada si `tras` no está.
pub fn intercala(objetos: &[(Arc<Objeto>, Caja)], tras: Id, fondo: f64, nuevos: &[(f64, f64)]) -> Option<Hueco> {
    let es = |b: &Bloque| b.ids.contains(&tras);
    let mut p = por_pizarras(bloques(objetos));
    let n = p.iter().position(|p| p.iter().any(es))?;
    let mut derecha = p.split_off(n + 1);
    let esta = p.pop()?;
    let suelo = esta.iter().find(|b| es(b))?.caja.y0;
    // Lo que está al lado de `tras` cuenta como anterior: se escribe por debajo.
    let (antes, despues): (Vec<_>, Vec<_>) = esta.into_iter().partition(|b| es(b) || b.caja.y1 > suelo + HUECO / 2.0);
    let izquierda = antes.iter().chain(&despues).map(|b| b.caja.x0).fold(f64::INFINITY, f64::min);
    let y = antes.iter().map(|b| b.caja.y0).fold(fondo, f64::min) - HUECO;
    let ancho = antes.iter().map(|b| b.caja.x1 - izquierda).fold(0.0, f64::max);
    let mut c = Cursor { x: izquierda, y, ancho, otra: false };
    let mut h = Hueco::default();
    let mut paso = entero(nuevos.iter().map(|n| n.1));
    for n in nuevos {
        h.sitios.push(c.pon(paso.take().unwrap_or(n.1), *n));
        c.y -= HUECO;
    }
    let f = filas(despues);
    for (i, b) in f.iter().enumerate() {
        if !c.otra && b.caja.y1 <= c.y + 1e-9 {
            // Desde aquí ya había sitio de sobra: lo demás se queda como está.
            break;
        }
        let (x, y) = c.pon(junto(&f[i..]), (b.caja.x1 - izquierda, b.caja.y1 - b.caja.y0));
        h.corre.extend(b.ids.iter().map(|id| (*id, (x - izquierda, y - b.caja.y1))));
        // Entre lo que ya estaba escrito se respeta el hueco que tenía.
        c.y -= f.get(i + 1).map_or(HUECO, |s| (b.caja.y0 - s.caja.y1).clamp(0.0, HUECO));
    }
    let caja = |p: &[Bloque]| p.iter().map(|b| b.caja).reduce(Caja::une);
    if c.otra
        && let Some(s) = derecha.first().and_then(|p| caja(p)).filter(|_| !derecha[0][0].titulo)
        && c.y - (s.y1 - s.y0) >= INICIO.1 - PIZARRA.1 - 1e-9
    {
        let d = (c.x - s.x0, (c.y - s.y1).min(0.0));
        h.corre.extend(derecha.remove(0).iter().flat_map(|b| &b.ids).map(|id| (*id, d)));
        c.ancho = c.ancho.max(s.x1 - s.x0);
    }
    let derecha = derecha.concat();
    if c.otra && let Some(s) = caja(&derecha) {
        let dx = c.x + avance(c.ancho) - s.x0;
        if dx > 1e-9 {
            h.corre.extend(derecha.iter().flat_map(|b| &b.ids).map(|id| (*id, (dx, 0.0))));
        }
    }
    Some(h)
}

/// Lo que ocupa un paso entero, si cabe en una pizarra: entonces no se parte.
pub(crate) fn entero(altos: impl Iterator<Item = f64>) -> Option<f64> {
    let (n, suma) = altos.fold((0usize, 0.0), |(n, s), h| (n + 1, s + h));
    Some(suma + HUECO * n.saturating_sub(1) as f64).filter(|p| *p <= PIZARRA.1)
}

/// Lo que está a la misma altura va en una fila, que se mueve de una pieza.
fn filas(mut b: Vec<Bloque>) -> Vec<Bloque> {
    b.sort_by(|a, b| b.caja.y1.total_cmp(&a.caja.y1));
    let mut v: Vec<Bloque> = Vec::new();
    for b in b {
        match v.last_mut() {
            Some(f) if b.caja.y1 > f.caja.y0 + HUECO / 2.0 => {
                f.ids.extend(b.ids);
                f.caja = f.caja.une(b.caja);
                f.anuncia |= b.anuncia;
            }
            _ => v.push(b),
        }
    }
    v
}

/// Como se leen: cada pizarra de arriba abajo y, a la misma altura, de
/// izquierda a derecha.
fn lectura(b: Vec<Bloque>) -> Vec<Bloque> {
    por_pizarras(b).concat()
}

/// Las pizarras, de izquierda a derecha, con lo suyo en orden de lectura.
pub(crate) fn por_pizarras(mut b: Vec<Bloque>) -> Vec<Vec<Bloque>> {
    let derecha = |a: &Bloque, b: &Bloque| a.caja.x0.total_cmp(&b.caja.x0);
    let mut v = Vec::new();
    b.sort_by(derecha);
    // Entre una pizarra y la siguiente hay al menos su ancho; medio menos deja
    // sitio a lo que alguien haya corrido un poco a la izquierda.
    for mut pizarra in tramos(b, |b| b.caja.x0, PIZARRA.0 - 0.5) {
        pizarra.sort_by(|a, b| b.caja.y1.total_cmp(&a.caja.y1));
        let mut leida = Vec::new();
        for mut linea in tramos(pizarra, |b| -b.caja.y1, HUECO / 2.0) {
            linea.sort_by(derecha);
            leida.extend(linea);
        }
        v.push(leida);
    }
    v
}

/// Parte una lista ya ordenada: cada tramo llega hasta `largo` de su primero.
fn tramos(b: Vec<Bloque>, en: impl Fn(&Bloque) -> f64, largo: f64) -> Vec<Vec<Bloque>> {
    let mut v: Vec<Vec<Bloque>> = Vec::new();
    for x in b {
        match v.last_mut() {
            Some(t) if en(&x) - en(&t[0]) < largo => t.push(x),
            _ => v.push(vec![x]),
        }
    }
    v
}

/// De una pizarra a la siguiente: su ancho, o más si lo escrito se sale.
fn avance(ancho: f64) -> f64 {
    PIZARRA.0.max(ancho + HUECO)
}

/// Dónde seguir escribiendo algo de `ancho` × `alto`: debajo de lo último de la
/// última pizarra o, si no cabe, arriba de la siguiente.
pub fn sigue(cajas: &[Caja], alto: f64) -> Punto {
    let columna = |c: &Caja| ((c.x0 - INICIO.0 + 1e-6) / PIZARRA.0).floor().max(0.0);
    let Some(n) = cajas.iter().map(columna).reduce(f64::max) else { return INICIO };
    let en_ella = || cajas.iter().filter(|c| columna(c) == n);
    let y = en_ella().map(|c| c.y0).fold(f64::INFINITY, f64::min) - HUECO;
    // Alineado con lo que ya hay en ella.
    let x = en_ella().map(|c| c.x0).fold(f64::INFINITY, f64::min);
    if y - alto >= INICIO.1 - PIZARRA.1 - 1e-9 {
        return (x, y.min(INICIO.1));
    }
    let ancho = en_ella().map(|c| c.x1 - x).fold(0.0, f64::max);
    (x + avance(ancho), INICIO.1)
}

/// Dos bloques van juntos solo si hay tinta de por medio: dos ecuaciones o dos
/// gráficas encimadas son justo lo que hay que separar.
fn unidos(a: &Bloque, b: &Bloque) -> bool {
    match (a.tinta, b.tinta) {
        _ if a.grupos.iter().any(|g| b.grupos.contains(g)) => true,
        (false, false) => false,
        (true, true) => a.caja.crece(JUNTO).corta(&b.caja),
        _ => a.caja.corta(&b.caja),
    }
}

pub(crate) fn bloques(objetos: &[(Arc<Objeto>, Caja)]) -> Vec<Bloque> {
    let mut b: Vec<Bloque> = Vec::new();
    for (o, caja) in objetos {
        let mut nuevo = Bloque { ids: vec![o.id], grupos: o.grupo.into_iter().collect(), caja: *caja, tinta: o.forma.es_tinta(), anuncia: matches!(&o.forma, Forma::Texto { texto, .. } if texto.trim_end().ends_with(':')), titulo: matches!(o.forma, Forma::Texto { tam, .. } if tam > TITULO) };
        // Al crecer puede alcanzar a otros: se repite hasta que no une más.
        while let Some(i) = b.iter().position(|x| unidos(x, &nuevo)) {
            let x = b.swap_remove(i);
            nuevo.ids.extend(x.ids);
            nuevo.grupos.extend(x.grupos);
            nuevo.caja = nuevo.caja.une(x.caja);
            nuevo.tinta |= x.tinta;
            nuevo.anuncia |= x.anuncia;
            nuevo.titulo |= x.titulo;
        }
        b.push(nuevo);
    }
    b
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::grafica::Grafica;

    fn recta(id: Id, x: f64, y: f64, w: f64, h: f64) -> (Arc<Objeto>, Caja) {
        let o = Objeto { id, color: 0, grupo: None, forma: Forma::Recta { de: (x, y), a: (x + w, y - h), grosor: 0.03, flecha: false } };
        (Arc::new(o), Caja { x0: x, y0: y - h, x1: x + w, y1: y })
    }

    fn cuadro(id: Id, x: f64, y: f64, w: f64) -> (Arc<Objeto>, Caja) {
        let g = Grafica::new((x, y), w, vec![]);
        let c = g.caja();
        (Arc::new(Objeto { id, color: 0, grupo: None, forma: Forma::Grafica(g) }), c)
    }

    fn aplica(v: &[(Arc<Objeto>, Caja)], o: Orden, inicio: Punto) -> Vec<(Arc<Objeto>, Caja)> {
        let m = ordena(v, o, inicio);
        assert_eq!(m.len(), v.len());
        v.iter()
            .map(|(o, c)| {
                let d = m[&o.id];
                (o.clone(), Caja { x0: c.x0 + d.0, y0: c.y0 + d.1, x1: c.x1 + d.0, y1: c.y1 + d.1 })
            })
            .collect()
    }

    fn cerca(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn vertical_y_horizontal() {
        // Encimadas y desalineadas.
        let v = [cuadro(1, 0.0, 0.0, 3.0), cuadro(2, 1.0, 1.0, 3.0), cuadro(3, -2.0, -5.0, 3.0)];
        let r = aplica(&v, Orden::Vertical, (-2.0, 1.0));
        assert!(r.iter().all(|(_, c)| cerca(c.x0, -2.0)));
        assert!(cerca(r[1].1.y1, 1.0) && cerca(r[0].1.y1, r[1].1.y0 - HUECO) && cerca(r[2].1.y1, r[0].1.y0 - HUECO));
        let r = aplica(&v, Orden::Horizontal, (-2.0, 1.0));
        assert!(r.iter().all(|(_, c)| cerca(c.y1, 1.0)));
        assert!(cerca(r[1].1.x0, -2.0) && cerca(r[0].1.x0, r[1].1.x1 + HUECO) && cerca(r[2].1.x0, r[0].1.x1 + HUECO), "en el orden en que se leen");
    }

    fn letrero(id: Id, texto: &str, x: f64, y: f64, w: f64, h: f64) -> (Arc<Objeto>, Caja) {
        let o = Objeto { id, color: 0, grupo: None, forma: Forma::Texto { en: (x, y), tam: 0.3, texto: texto.into() } };
        (Arc::new(o), Caja { x0: x, y0: y - h, x1: x + w, y1: y })
    }

    #[test]
    fn cambiar_de_modo_no_mezcla_una_clase() {
        // Cuatro pizarras, con una más ancha y algo corrido a mano.
        let altos: [&[f64]; 4] = [&[0.5, 3.0, 0.9, 1.2], &[0.4, 1.3, 0.8, 1.6], &[0.8, 4.0], &[1.0, 1.4]];
        let (mut v, mut x) = (Vec::new(), INICIO.0);
        for (n, columna) in altos.iter().enumerate() {
            let mut y = INICIO.1;
            for h in *columna {
                let id = v.len() as Id + 1;
                let corrido = if id == 6 { -0.3 } else { 0.02 * id as f64 };
                v.push(letrero(id, "a", x + corrido, y, if n == 1 { 7.5 } else { 2.0 + h }, *h));
                y -= h + HUECO;
            }
            x += if n == 1 { 8.0 } else { PIZARRA.0 };
        }
        let modos = [Orden::Vertical, Orden::Horizontal, Orden::Pizarras];
        for i in 0..27 {
            let pasos = [modos[i % 3], modos[i / 3 % 3], modos[i / 9]];
            let r = pasos.iter().fold(v.clone(), |v, m| aplica(&v, *m, INICIO));
            // En vertical, el orden de lectura es la altura.
            let r = aplica(&r, Orden::Vertical, INICIO);
            assert!(r.windows(2).all(|p| p[1].1.y1 < p[0].1.y0), "{pasos:?}");
        }
        // Lo que pasó de verdad: de ida y vuelta queda como estaba.
        let una = aplica(&v, Orden::Pizarras, INICIO);
        let tres = aplica(&aplica(&una, Orden::Vertical, INICIO), Orden::Pizarras, INICIO);
        assert!(una.iter().zip(&tres).all(|(a, b)| cerca(a.1.x0, b.1.x0) && cerca(a.1.y1, b.1.y1)));
    }

    #[test]
    fn un_anuncio_no_se_queda_solo_al_pie() {
        let v = |t: &str| [letrero(1, "a", 0.0, 3.0, 5.0, 5.0), letrero(2, t, 0.0, -3.0, 5.0, 0.5), letrero(3, "b", 0.0, -4.0, 5.0, 2.0)];
        let r = aplica(&v("Queda la ecuación:"), Orden::Pizarras, INICIO);
        assert!(cerca(r[1].1.y1, INICIO.1) && cerca(r[1].1.x0, INICIO.0 + PIZARRA.0) && cerca(r[2].1.y1, r[1].1.y0 - HUECO));
        let r = aplica(&v("Queda la ecuación."), Orden::Pizarras, INICIO);
        assert!(cerca(r[1].1.x0, INICIO.0) && cerca(r[2].1.y1, INICIO.1));
        // El último no anuncia nada, y lo que no cabe entero va como siempre.
        let r = aplica(&[letrero(1, "a:", 0.0, 0.0, 1.0, 1.0), letrero(2, "b:", 0.0, -2.0, 1.0, 6.8)], Orden::Pizarras, INICIO);
        assert!(cerca(r[0].1.y1, INICIO.1) && cerca(r[1].1.y1, INICIO.1));
    }

    #[test]
    fn por_pizarras_baja_y_sigue_al_lado() {
        // Cada una mide 3 de alto: caben dos por pizarra.
        let v: Vec<_> = (0..5).map(|i| cuadro(i + 1, 0.3 * i as f64, 3.0 - i as f64, 4.5)).collect();
        let r = aplica(&v, Orden::Pizarras, INICIO);
        let donde: Vec<_> = r.iter().map(|(_, c)| (((c.x0 - INICIO.0) / PIZARRA.0).round(), c.y1)).collect();
        assert_eq!(donde.iter().map(|d| d.0).collect::<Vec<_>>(), [0.0, 0.0, 1.0, 1.0, 2.0]);
        assert!(cerca(donde[0].1, INICIO.1) && cerca(donde[1].1, INICIO.1 - 3.0 - HUECO) && cerca(donde[2].1, INICIO.1));
        // Ordenar lo ordenado no mueve nada.
        assert!(ordena(&r, Orden::Pizarras, INICIO).values().all(|d| d.0.abs() < 1e-9 && d.1.abs() < 1e-9));
    }

    #[test]
    fn lo_ancho_empuja_la_siguiente_sin_dejar_huecos() {
        let v = [cuadro(1, 0.0, 3.0, 9.0), cuadro(2, 0.0, 0.0, 6.0), cuadro(3, 0.0, -4.0, 6.0)];
        let r = aplica(&v, Orden::Pizarras, INICIO);
        assert!(cerca(r[1].1.x0, r[0].1.x1 + HUECO) && cerca(r[1].1.y1, INICIO.1) && cerca(r[2].1.x0, r[1].1.x0 + PIZARRA.0));
        assert!(ordena(&r, Orden::Pizarras, INICIO).values().all(|d| d.0.abs() < 1e-9 && d.1.abs() < 1e-9));
    }

    #[test]
    fn lo_unido_por_tinta_se_mueve_junto() {
        // Una palabra de tres trazos, una gráfica con una marca encima, y otra gráfica.
        let v = [recta(1, 0.0, 0.0, 0.3, 0.5), recta(2, 0.4, 0.0, 0.3, 0.5), recta(3, 0.8, 0.0, 0.3, 0.5), cuadro(4, 5.0, 2.0, 3.0), recta(5, 6.0, 1.5, 1.0, 1.0), cuadro(6, 5.5, 1.0, 3.0)];
        let m = ordena(&v[..5], Orden::Vertical, INICIO);
        assert!(m[&1] == m[&2] && m[&2] == m[&3] && m[&4] == m[&5] && m[&1] != m[&4]);
        // Sin tinta de por medio, dos gráficas encimadas se separan.
        let m = ordena(&[v[3].clone(), v[5].clone()], Orden::Vertical, INICIO);
        assert!(m[&4] != m[&6]);
        assert!(ordena(&[], Orden::Pizarras, INICIO).is_empty());
    }

    #[test]
    fn intercalar_un_paso() {
        let alto = |v: &[(Arc<Objeto>, Caja)], id: Id, h: &Hueco| {
            let (_, c) = v.iter().find(|(o, _)| o.id == id).unwrap();
            let d = h.corre.get(&id).copied().unwrap_or_default();
            (c.x0 + d.0, c.y1 + d.1)
        };
        // Tres seguidos y una segunda pizarra.
        let v = [letrero(1, "a", INICIO.0, 3.3, 5.0, 1.0), letrero(2, "b", INICIO.0, 1.95, 5.0, 1.0), letrero(3, "c", INICIO.0, 0.6, 5.0, 1.0), letrero(4, "d", 1.1, 3.3, 5.0, 1.0)];
        // Cabe: lo de debajo baja lo justo y la otra pizarra no se toca.
        let h = intercala(&v, 1, f64::INFINITY, &[(4.0, 0.5), (4.0, 0.5)]).unwrap();
        assert!(cerca(h.sitios[0].1, 1.95) && cerca(h.sitios[1].1, 1.95 - 0.5 - HUECO) && h.sitios.iter().all(|s| cerca(s.0, INICIO.0)));
        assert!(cerca(alto(&v, 2, &h).1, 1.95 - 1.0 - 2.0 * HUECO) && cerca(alto(&v, 3, &h).1, alto(&v, 2, &h).1 - 1.0 - HUECO));
        assert!(!h.corre.contains_key(&1) && !h.corre.contains_key(&4));
        // No cabe todo: «c» pasa a la pizarra siguiente, encima de «d».
        let h = intercala(&v, 1, f64::INFINITY, &[(4.0, 3.0)]).unwrap();
        assert_eq!(h.sitios[0], (INICIO.0, 3.3 - 1.0 - HUECO));
        assert!(cerca(alto(&v, 3, &h).0, INICIO.0 + PIZARRA.0) && cerca(alto(&v, 3, &h).1, INICIO.1) && cerca(alto(&v, 2, &h).0, INICIO.0));
        assert!(cerca(alto(&v, 4, &h).0, 1.1) && cerca(alto(&v, 4, &h).1, 3.3 - 1.0 - HUECO));
        // Si «d» es el título de otro apartado, o está llena, se aparta entera.
        let mut titulo = letrero(4, "d", 1.1, 3.3, 5.0, 1.0);
        titulo.0 = Arc::new(Objeto { forma: Forma::Texto { en: (1.1, 3.3), tam: 0.4, texto: "d".into() }, ..Objeto::clone(&titulo.0) });
        for d in [titulo, letrero(4, "d", 1.1, 3.3, 5.0, 6.0)] {
            let v = [v[0].clone(), v[1].clone(), v[2].clone(), d];
            let h = intercala(&v, 1, f64::INFINITY, &[(4.0, 3.0)]).unwrap();
            assert!(cerca(alto(&v, 3, &h).0, INICIO.0 + PIZARRA.0) && cerca(alto(&v, 3, &h).1, INICIO.1));
            assert!(cerca(alto(&v, 4, &h).0, 1.1 + PIZARRA.0) && cerca(alto(&v, 4, &h).1, 3.3));
        }
        // Tras lo último de una pizarra con otra al lado, y al final de todo.
        assert!(intercala(&v, 3, f64::INFINITY, &[(4.0, 1.0)]).unwrap().corre.is_empty());
        assert!(cerca(intercala(&v, 4, f64::INFINITY, &[(4.0, 6.0)]).unwrap().sitios[0].0, 1.1 + PIZARRA.0));
        // Si ya había sitio, no se mueve nada; y lo que crece empuja.
        let hueco = [v[0].clone(), v[2].clone()];
        assert!(intercala(&hueco, 1, f64::INFINITY, &[(4.0, 0.5)]).unwrap().corre.is_empty());
        let h = intercala(&v, 1, 2.0, &[]).unwrap();
        assert!(h.sitios.is_empty() && cerca(alto(&v, 2, &h).1, 2.0 - HUECO) && cerca(alto(&v, 3, &h).1, 0.3));
        assert!(intercala(&v, 9, 0.0, &[]).is_none());
    }

    /// Con clases al azar: el orden de lectura se conserva, lo nuevo queda justo
    /// detrás de lo que se pidió y nada se tapa.
    #[test]
    fn intercalar_no_mezcla_ni_tapa() {
        let mut s = 7u64;
        let mut azar = |a: f64, b: f64| {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            a + (s >> 33) as f64 / (1u64 << 31) as f64 * (b - a)
        };
        for vez in 0..400 {
            let n = azar(1.0, 16.0) as Id;
            let mut v = Vec::new();
            for id in 1..=n {
                let (w, h) = (azar(1.0, 6.4), azar(0.3, 2.5));
                let cajas: Vec<Caja> = v.iter().map(|(_, c): &(Arc<Objeto>, Caja)| *c).collect();
                let (x, y) = sigue(&cajas, h);
                // A veces queda algo de sitio de más.
                let y = if y - h - 0.5 > INICIO.1 - PIZARRA.1 { y - azar(0.0, 0.5) } else { y };
                v.push(letrero(id, if azar(0.0, 1.0) < 0.2 { "a:" } else { "a" }, x, y, w, h));
            }
            let tras = azar(1.0, n as f64 + 0.999) as Id;
            let nuevos: Vec<_> = (0..azar(1.0, 5.0) as usize).map(|_| (azar(1.0, 6.4), azar(0.3, 2.5))).collect();
            let h = intercala(&v, tras, f64::INFINITY, &nuevos).unwrap();
            for (o, c) in &mut v {
                let d = h.corre.get(&o.id).copied().unwrap_or_default();
                *c = Caja { x0: c.x0 + d.0, y0: c.y0 + d.1, x1: c.x1 + d.0, y1: c.y1 + d.1 };
            }
            let mut espera: Vec<Id> = (1..=n).collect();
            for (i, ((w, a), (x, y))) in nuevos.iter().zip(&h.sitios).enumerate() {
                v.push(letrero(100 + i as Id, "n", *x, *y, *w, *a));
                espera.insert(tras as usize + i, 100 + i as Id);
            }
            let leido: Vec<Id> = lectura(bloques(&v)).into_iter().flat_map(|b| b.ids).collect();
            assert_eq!(leido, espera, "vez {vez}, tras {tras}");
            for (i, (a, ca)) in v.iter().enumerate() {
                assert!(ca.y0 >= INICIO.1 - PIZARRA.1 - 1e-6, "vez {vez}: {} se sale", a.id);
                assert!(v[..i].iter().all(|(_, cb)| !ca.crece(-1e-6).corta(cb)), "vez {vez}: {} tapa algo", a.id);
            }
        }
    }

    #[test]
    fn seguir_escribiendo() {
        assert_eq!(sigue(&[], 1.0), INICIO);
        let a = Caja { x0: INICIO.0, y0: 0.0, x1: 0.0, y1: INICIO.1 };
        assert!(cerca(sigue(&[a], 1.0).1, -HUECO) && cerca(sigue(&[a], 1.0).0, INICIO.0));
        assert_eq!(sigue(&[a], 5.0), (INICIO.0 + PIZARRA.0, INICIO.1), "no cabe: a la de al lado");
        let ancho = Caja { x1: INICIO.0 + 8.0, ..a };
        let p = sigue(&[ancho], 5.0);
        assert!(cerca(p.0, ancho.x1 + HUECO) && p.1 == INICIO.1, "{p:?}");
        let b = Caja { x0: 2.0, y0: 2.0, x1: 5.0, y1: INICIO.1 };
        assert_eq!(sigue(&[ancho, b], 1.0).0, 2.0, "alineado con lo de esa pizarra");
    }
}
