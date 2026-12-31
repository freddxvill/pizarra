//! Lo que un agente tendría que ver en una captura y puede saber sin ella: qué
//! se tapa y qué se sale de la pizarra.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use crate::documento::{Caja, Forma, Id, Objeto};
use crate::orden::{INICIO, PIZARRA};

/// Lo que dos cajas se pueden pisar sin que se note: las de los textos llevan
/// aire arriba y abajo.
const TOLERA: f64 = 0.06;
/// Con unos pocos basta para saber que hay que recolocar.
const AVISOS_MAX: usize = 6;

/// Los avisos que no estaban `antes`: de lo que la persona ya tenía encimado no
/// hay nada que corregir.
pub fn pocos(antes: &[String], mut v: Vec<String>) -> Vec<String> {
    v.retain(|a| !antes.contains(a));
    if v.len() > AVISOS_MAX {
        let sobran = v.len() - AVISOS_MAX;
        v.truncate(AVISOS_MAX);
        v.push(format!("y {sobran} más"));
    }
    v
}

/// Qué no se lee bien en `ids`, entre ellos y con lo demás.
pub fn avisos(objetos: &[(Arc<Objeto>, Caja)], ids: &HashSet<Id>) -> Vec<String> {
    let mut v = Vec::new();
    let mut bloques: BTreeMap<Id, (Caja, bool)> = BTreeMap::new();
    for (o, c) in objetos.iter().filter(|(o, _)| ids.contains(&o.id)) {
        let b = bloques.entry(o.grupo.unwrap_or(o.id)).or_insert((*c, false));
        // Una línea suelta puede ser tan larga como se quiera.
        *b = (b.0.une(*c), b.1 || o.grupo.is_some() || !o.forma.es_tinta());
    }
    let pie = INICIO.1 - PIZARRA.1;
    for (id, (c, _)) in bloques.iter().filter(|(_, b)| b.1) {
        if c.x1 - c.x0 > PIZARRA.0 + 0.01 {
            v.push(format!("{id} mide {:.1} de ancho y la pizarra {}: pártelo o redúcelo", c.x1 - c.x0, PIZARRA.0));
        }
        if c.y1 > pie && c.y0 < pie - TOLERA {
            v.push(format!("{id} se sale {:.1} por abajo de la pizarra", pie - c.y0));
        }
    }
    for (a, ca) in objetos.iter().filter(|(o, _)| ids.contains(&o.id)) {
        for (b, cb) in objetos {
            // Cada pareja, una vez.
            let vista = a.id == b.id || b.id < a.id && ids.contains(&b.id);
            if !vista && ca.corta(cb) && se_estorban(a, ca, b, cb) {
                v.push(format!("{} y {} se tapan", a.id.min(b.id), a.id.max(b.id)));
            }
        }
    }
    v
}

fn se_estorban(a: &Objeto, ca: &Caja, b: &Objeto, cb: &Caja) -> bool {
    match (a.forma.es_tinta(), b.forma.es_tinta()) {
        // Las figuras se cruzan a propósito.
        (true, true) => false,
        (true, false) => tachado(&a.forma, &b.forma, cb),
        (false, true) => tachado(&b.forma, &a.forma, ca),
        (false, false) => {
            let grafica = |o: &Objeto| matches!(o.forma, Forma::Grafica(_));
            // Una nota puesta dentro de una gráfica está ahí por algo.
            let nota = grafica(a) && ca.encierra(cb) || grafica(b) && cb.encierra(ca);
            let pisa = |a0: f64, a1: f64, b0: f64, b1: f64| a1.min(b1) - a0.max(b0) > TOLERA;
            !nota && pisa(ca.x0, ca.x1, cb.x0, cb.x1) && pisa(ca.y0, ca.y1, cb.y0, cb.y1)
        }
    }
}

/// ¿Pasa una línea por encima de unas letras? Sobre una gráfica se dibuja.
fn tachado(tinta: &Forma, letras: &Forma, c: &Caja) -> bool {
    let borde = TOLERA.min((c.x1 - c.x0) / 4.0).min((c.y1 - c.y0) / 4.0);
    !matches!(letras, Forma::Grafica(_)) && tinta.cruza(&c.crece(-borde))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::grafica::Grafica;

    fn pon(id: Id, forma: Forma) -> (Arc<Objeto>, Caja) {
        // Letras de 4 × 1 tamaños.
        let c = forma.caja(Some((4.0, 1.0))).unwrap();
        (Arc::new(Objeto { id, color: 0, grupo: None, forma }), c)
    }

    fn texto(id: Id, x: f64, y: f64) -> (Arc<Objeto>, Caja) {
        pon(id, Forma::Texto { en: (x, y), tam: 0.5, texto: "a".into() })
    }

    fn recta(id: Id, de: (f64, f64), a: (f64, f64)) -> (Arc<Objeto>, Caja) {
        pon(id, Forma::Recta { de, a, grosor: 0.03, flecha: false })
    }

    fn de(v: &[(Arc<Objeto>, Caja)], nuevos: &[Id]) -> Vec<String> {
        avisos(v, &nuevos.iter().copied().collect())
    }

    #[test]
    fn dice_que_se_tapa_y_que_se_sale() {
        let v = [texto(1, 0.0, 0.0), texto(2, 1.0, -0.3), texto(3, 0.0, -0.75)];
        assert_eq!(de(&v, &[2]), ["1 y 2 se tapan"], "el 3 solo lo roza");
        assert!(de(&v, &[3]).is_empty() && de(&v, &[]).is_empty(), "lo que ya estaba no se repasa");
        let v = [texto(1, 0.0, -3.5), pon(2, Forma::Formula { en: (0.0, 3.0), tam: 2.0, latex: "x".into() })];
        let r = de(&v, &[1, 2]);
        assert!(r.len() == 2 && r[0].contains("0.3 por abajo") && r[1].contains("mide 8.0"), "{r:?}");
        let muchos: Vec<_> = (1..=9).map(|i| texto(i, 0.0, 0.0)).collect();
        let r = de(&muchos, &[1, 2, 3, 4, 5, 6, 7, 8, 9]);
        assert_eq!(r.len(), 36);
        let p = pocos(&[], r.clone());
        assert!(p.len() == AVISOS_MAX + 1 && p[AVISOS_MAX] == "y 30 más", "{p:?}");
        assert_eq!(pocos(&r[1..], r.clone()), ["1 y 2 se tapan"], "lo que ya estaba así no cuenta");
    }

    #[test]
    fn lo_puesto_a_proposito_no_molesta() {
        let g = pon(1, Forma::Grafica(Grafica::new((0.0, 0.0), 5.0, vec![])));
        let marco = pon(2, Forma::Rectangulo { a: (0.9, -0.9), b: (3.1, -1.6), grosor: 0.03 });
        // Una nota recuadrada dentro de la gráfica, y una flecha que llega hasta ella.
        let v = [g.clone(), marco, texto(3, 1.0, -1.0), recta(4, (5.0, -3.0), (3.05, -1.3))];
        assert!(de(&v, &[1, 2, 3, 4]).is_empty());
        assert_eq!(de(&[g.clone(), texto(5, 4.0, -1.0)], &[5]), ["1 y 5 se tapan"], "a medias, no");
        assert_eq!(de(&[g, pon(6, Forma::Grafica(Grafica::new((1.0, 2.0), 6.0, vec![])))], &[6]).len(), 1);
        // Una línea que tacha las letras sí; si solo pasa cerca, no.
        assert_eq!(de(&[texto(7, 0.0, 0.0), recta(8, (-1.0, -0.2), (3.0, -0.3))], &[8]), ["7 y 8 se tapan"]);
        assert!(de(&[texto(7, 0.0, 0.0), recta(8, (-1.0, -0.51), (3.0, -0.51))], &[8]).is_empty());
        assert!(de(&[recta(8, (0.0, 0.0), (30.0, 0.0))], &[8]).is_empty(), "una línea larga vale");
    }
}
