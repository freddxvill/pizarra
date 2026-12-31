//! La pizarra contada en pocas palabras: qué hay y en qué orden se lee, sin
//! medidas. Un agente solo necesita los detalles de lo que va a cambiar.

use std::sync::Arc;

use serde_json::{Number, Value};

use crate::documento::{Caja, Forma, Id, Objeto};
use crate::orden::{bloques, por_pizarras};

/// De un texto muy largo basta con el principio.
const LETRAS_MAX: usize = 300;

/// Cada pizarra, de izquierda a derecha: lo que ocupa y una línea por cosa.
pub fn resumen(objetos: &[(Arc<Objeto>, Caja)]) -> Vec<(Caja, Vec<String>)> {
    let de_id = |id: &Id| objetos.iter().position(|(o, _)| o.id == *id);
    let pizarra = |bloques: Vec<crate::orden::Bloque>| {
        let mut caja: Option<Caja> = None;
        let mut lineas: Vec<(Vec<Id>, bool, Vec<String>)> = Vec::new();
        for b in bloques {
            caja = Some(caja.map_or(b.caja, |c| c.une(b.caja)));
            let mut n: Vec<usize> = b.ids.iter().filter_map(de_id).collect();
            n.sort_unstable();
            let de: Vec<&Objeto> = n.iter().map(|i| &*objetos[*i].0).collect();
            let a_mano = de.iter().all(|o| matches!(o.forma, Forma::Trazo { .. }));
            let ids = de.iter().map(|o| o.id);
            match lineas.last_mut() {
                // Lo escrito a mano son muchas palabras sueltas: van en una línea.
                Some((antes, true, _)) if a_mano => antes.extend(ids),
                _ => lineas.push((ids.collect(), a_mano, de.iter().map(|o| cuenta(&o.forma)).collect())),
            }
        }
        let lineas = lineas.into_iter().map(|(ids, a_mano, que)| {
            let n = rangos(ids.clone());
            match &que[..] {
                _ if a_mano => format!("{n} a mano: {} trazos", ids.len()),
                [una] => format!("{n} {una}"),
                _ => format!("{n} dibujo: {}", que.iter().map(|q| q.split_once(": ").map_or(&**q, |q| q.1)).collect::<Vec<_>>().join(", ")),
            }
        });
        Some((caja?, lineas.collect()))
    };
    por_pizarras(bloques(objetos)).into_iter().filter_map(pizarra).collect()
}

fn cuenta(f: &Forma) -> String {
    let corta = |t: &str| match t.char_indices().nth(LETRAS_MAX) {
        Some((i, _)) => format!("{}…", &t[..i]),
        None => t.to_string(),
    };
    match f {
        Forma::Texto { texto, .. } => format!("texto: {}", corta(texto)),
        Forma::Formula { latex, .. } => format!("formula: {}", corta(latex)),
        Forma::Grafica(g) => {
            let tramo = g.x.map_or(String::new(), |x| format!(" (x de {} a {})", corto(x.0), corto(x.1)));
            format!("grafica: {}{tramo}", g.funciones.join("; "))
        }
        Forma::Pieza { clase, .. } => serde_json::to_value(clase).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default(),
        Forma::Recta { flecha: true, .. } => "flecha".into(),
        Forma::Recta { .. } => "recta".into(),
        Forma::Rectangulo { .. } => "rectangulo".into(),
        Forma::Elipse { .. } => "elipse".into(),
        Forma::Trazo { .. } => "trazo".into(),
    }
}

/// «2-14» o «2-4,9».
fn rangos(mut ids: Vec<Id>) -> String {
    ids.sort_unstable();
    let mut v: Vec<(Id, Id)> = Vec::new();
    for id in ids {
        match v.last_mut() {
            Some((_, b)) if *b + 1 == id => *b = id,
            _ => v.push((id, id)),
        }
    }
    v.iter().map(|(a, b)| if a == b { a.to_string() } else { format!("{a}-{b}") }).collect::<Vec<_>>().join(",")
}

/// Con cuatro cifras significativas sobra para colocar y para leer.
fn corto(n: f64) -> f64 {
    format!("{n:.3e}").parse().unwrap_or(n)
}

/// Los números con pocas cifras, para que un agente no lea catorce decimales.
pub fn acorta(v: &mut Value) {
    match v {
        Value::Number(n) if n.is_f64() => {
            let x = corto(n.as_f64().unwrap_or_default());
            *n = if x.fract() == 0.0 && x.abs() < 1e15 { (x as i64).into() } else { Number::from_f64(x).unwrap_or_else(|| n.clone()) };
        }
        Value::Array(a) => a.iter_mut().for_each(acorta),
        Value::Object(o) => o.values_mut().for_each(acorta),
        _ => {}
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::grafica::Grafica;
    use crate::orden::INICIO;
    use crate::pieza::Clase;
    use serde_json::json;

    fn pon(id: Id, grupo: Option<Id>, forma: Forma) -> (Arc<Objeto>, Caja) {
        let c = forma.caja(Some((4.0, 1.0))).unwrap();
        (Arc::new(Objeto { id, color: 0, grupo, forma }), c)
    }

    #[test]
    fn se_lee_como_una_clase() {
        let (x, y) = INICIO;
        let letra = |id, x, y, t: &str| pon(id, None, Forma::Texto { en: (x, y), tam: 0.3, texto: t.into() });
        let trazo = |id, x: f64| pon(id, None, Forma::Trazo { puntos: vec![(x, -2.0), (x + 0.2, -2.3)], grosor: 0.03 });
        let g = Grafica { x: Some((0.0, 0.001)), ..Grafica::new((x + 6.5, y), 6.0, vec!["x^2".into(), "1".into()]) };
        let v = [
            letra(1, x, y, "Título"),
            pon(2, Some(2), Forma::Pieza { clase: Clase::Resorte, de: (x, 1.0), a: (x + 2.0, 1.0), grosor: 0.03 }),
            pon(3, Some(2), Forma::Formula { en: (x + 1.0, 1.6), tam: 0.3, latex: "k".into() }),
            pon(4, Some(2), Forma::Recta { de: (x + 2.0, 1.0), a: (x + 3.0, 1.0), grosor: 0.03, flecha: true }),
            trazo(5, x),
            trazo(6, x + 3.0),
            trazo(8, x + 5.0),
            pon(7, None, Forma::Grafica(g)),
            letra(9, x, 0.0, &"ñ".repeat(400)),
        ];
        let r = resumen(&v);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].1[..2], ["1 texto: Título", "2-4 dibujo: resorte, k, flecha"]);
        assert!(r[0].1[2].starts_with("9 texto: ñ") && r[0].1[2].chars().count() < 320 && r[0].1[2].ends_with('…'));
        assert_eq!(r[0].1[3..], ["5-6,8 a mano: 3 trazos"]);
        assert_eq!(r[1].1, ["7 grafica: x^2; 1 (x de 0 a 0.001)"]);
        assert!(resumen(&[]).is_empty());
    }

    #[test]
    fn numeros_cortos() {
        let mut v = json!({"id": 123456, "en": [-4.280358942857143, 0.03571428571428571], "escala": 0.000123456789, "n": [3.0, -0.0, 12345.678, 1e300], "t": "1.23456789"});
        acorta(&mut v);
        assert_eq!(v, json!({"id": 123456, "en": [-4.28, 0.03571], "escala": 0.0001235, "n": [3, 0, 12350, 1e300], "t": "1.23456789"}));
    }
}
