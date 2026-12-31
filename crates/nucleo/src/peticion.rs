//! Lo que un agente puede pedir a la pizarra, en JSON: una petición por línea.

use std::collections::HashMap;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::curva::Punto;
use crate::documento::{Caja, Forma, Id, Objeto};
use crate::formula::coloca as coloca_latex;
use crate::grafica::{compila_funcion, es_latex};
use crate::orden::{self, Orden};
use crate::pieza::Clase;

#[derive(Debug, Deserialize)]
#[serde(tag = "orden", rename_all = "snake_case", deny_unknown_fields)]
pub enum Peticion {
    /// Lo que hay, resumido; con `ids` o `detalle`, con todos sus campos y
    /// medidas. Los trazos a mano van sin sus puntos salvo con `puntos`.
    Leer {
        #[serde(default)]
        ids: Vec<Id>,
        #[serde(default)]
        detalle: bool,
        #[serde(default)]
        puntos: bool,
    },
    /// Objetos nuevos. Los que no traen `en` van a continuación de lo escrito,
    /// justo después de `tras` o al principio de una pizarra nueva.
    Escribe {
        objetos: Vec<Value>,
        #[serde(default)]
        tras: Option<Id>,
        #[serde(default)]
        pizarra_nueva: bool,
    },
    Cambia { id: Id, campos: Map<String, Value> },
    Borra { ids: Vec<Id> },
    /// Lleva `ids`, con sus grupos, a donde diga `en`: su esquina superior izquierda.
    Mueve { ids: Vec<Id>, en: Punto },
    /// Sin `ids`, toda la pizarra.
    Ordena {
        modo: Orden,
        #[serde(default)]
        ids: Vec<Id>,
    },
    /// Lleva la vista a esos objetos; sin `ids`, al inicio.
    Mira {
        #[serde(default)]
        ids: Vec<Id>,
    },
    Deshace {},
    /// Guarda lo que hay y empieza una pizarra vacía con ese nombre.
    Nueva { nombre: String },
    /// Guarda lo que hay y abre otra.
    Abre { nombre: String },
    /// Lo que se ve en la ventana, en PNG: en `ruta` o, si no, en base64.
    Captura {
        #[serde(default)]
        ruta: Option<std::path::PathBuf>,
    },
    /// Guarda para compartir la pizarra entera, o solo `ids`: una imagen PNG o,
    /// con `editable`, una copia que se abre con Pizarra. Contesta dónde.
    Exporta {
        #[serde(default)]
        ids: Vec<Id>,
        #[serde(default)]
        oscuro: bool,
        #[serde(default)]
        editable: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lado {
    Arriba,
    Abajo,
    Izquierda,
    Derecha,
    Centro,
}

/// Tamaño de una fórmula si no se dice, y hasta dónde puede encoger para caber.
const FORMULA: f64 = 26.0 / 70.0;
const FORMULA_MIN: f64 = 18.0 / 70.0;
/// Lo que se deja libre a la derecha de cada pizarra.
const HOLGURA: f64 = 0.4;

#[derive(Debug, PartialEq)]
struct Nuevo {
    color: u32,
    forma: Forma,
    /// LaTeX que acompaña a una pieza, una línea o una figura.
    etiqueta: Option<(String, Lado)>,
}

/// Lo que se coloca de una vez: un objeto suelto o un dibujo entero.
#[derive(Debug)]
pub struct Grupo {
    objetos: Vec<Nuevo>,
    sitio: Sitio,
}

/// Dónde empieza lo que no dice su sitio.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Donde {
    /// Debajo de lo último.
    Sigue,
    PizarraNueva,
    /// Justo después de ese objeto; lo que venía detrás se corre.
    Tras(Id),
}

/// Lo que hay que añadir y cuánto se mueve lo que ya estaba.
#[derive(Debug, Default)]
pub struct Colocado {
    pub grupos: Vec<Vec<(u32, Forma)>>,
    pub corre: HashMap<Id, Punto>,
    /// Lo que ocupa el último grupo.
    pub ultima: Option<Caja>,
}

#[derive(Debug, PartialEq)]
enum Sitio {
    /// Donde dicen sus coordenadas.
    Fijo,
    /// Con la esquina superior izquierda ahí.
    En(Punto),
    /// Debajo de lo último escrito.
    Sigue,
}

/// Un objeto o un dibujo descrito por el agente, con lo que falte por defecto.
pub fn grupo(v: Value) -> Result<Grupo, String> {
    let Value::Object(mut dado) = v else { return Err("cada objeto va entre llaves { }".into()) };
    if dado.get("tipo").and_then(Value::as_str) != Some("dibujo") {
        let sin_sitio = !dado.contains_key("en");
        let n = nuevo(dado)?;
        let suelto = matches!(n.forma, Forma::Texto { .. } | Forma::Formula { .. } | Forma::Grafica(_));
        return Ok(Grupo { objetos: vec![n], sitio: if suelto && sin_sitio { Sitio::Sigue } else { Sitio::Fijo } });
    }
    dado.remove("tipo");
    let en = dado.remove("en").map(serde_json::from_value).transpose().map_err(|e| format!("«en»: {e}"))?;
    let Some(Value::Array(partes)) = dado.remove("objetos") else { return Err("un dibujo lleva «objetos»: [ … ]".into()) };
    if let Some(k) = dado.keys().next() {
        return Err(format!("un dibujo no tiene «{k}»; tiene: objetos, en"));
    }
    let parte = |(i, v): (usize, Value)| {
        let dentro = |e: String| format!("parte {} del dibujo: {e}", i + 1);
        let Value::Object(o) = v else { return Err(dentro("va entre llaves { }".into())) };
        let sin_sitio = !o.contains_key("en");
        let n = nuevo(o).map_err(dentro)?;
        match n.forma {
            Forma::Texto { .. } | Forma::Formula { .. } | Forma::Grafica(_) if sin_sitio => Err(dentro("dentro de un dibujo necesita «en»".into())),
            _ => Ok(n),
        }
    };
    let objetos = partes.into_iter().enumerate().map(parte).collect::<Result<Vec<_>, _>>()?;
    if objetos.is_empty() {
        return Err("el dibujo está vacío".into());
    }
    Ok(Grupo { objetos, sitio: en.map_or(Sitio::Sigue, Sitio::En) })
}

fn nuevo(mut dado: Map<String, Value>) -> Result<Nuevo, String> {
    let mut tipo = dado.get("tipo").and_then(Value::as_str).unwrap_or_default().to_string();
    // «resorte» es más cómodo que «pieza» de clase «resorte».
    if Clase::por_nombre(&tipo).is_some() {
        dado.insert("clase".into(), std::mem::replace(&mut tipo, "pieza".into()).into());
        dado.insert("tipo".into(), "pieza".into());
    }
    let etiqueta = dado.remove("etiqueta");
    let lado: Option<Lado> = dado.remove("lado").map(serde_json::from_value).transpose().map_err(|e| format!("«lado»: {e}"))?;
    let ancho = dado.get("ancho").and_then(Value::as_f64).unwrap_or(6.0);
    let mut o = json!({"id": 0, "color": "#1e1e1e"});
    let defecto = match tipo.as_str() {
        "texto" => json!({"en": [0, 0], "tam": 20.0 / 70.0}),
        "formula" => json!({"en": [0, 0], "tam": FORMULA}),
        "grafica" => json!({"en": [0, 0], "ancho": ancho, "alto": ancho * 2.0 / 3.0, "escala": ancho / 12.0}),
        "trazo" | "recta" | "rectangulo" | "elipse" | "pieza" => json!({"grosor": 2.5 / 70.0}),
        _ => return Err(format!("no conozco el tipo «{tipo}»; hay texto, formula, grafica, dibujo, recta, rectangulo, elipse, trazo, resorte, amortiguador, pared, resistencia, inductor, capacitor, fuente, tierra e interruptor")),
    };
    let nombres: Vec<String> = dado.keys().cloned().collect();
    for m in [defecto, Value::Object(dado)] {
        o.as_object_mut().expect("es un objeto").extend(m.as_object().cloned().unwrap_or_default());
    }
    let o = lee(o, &nombres)?;
    let etiqueta = match etiqueta {
        None if lado.is_some() => return Err("«lado» va con «etiqueta»".into()),
        None => None,
        Some(_) if !o.forma.es_tinta() => return Err(format!("«{tipo}» no lleva etiqueta")),
        Some(Value::String(t)) => {
            coloca_latex(&t).map_err(|e| format!("etiqueta «{t}»: {e}"))?;
            Some((t, lado.unwrap_or_else(|| lado_natural(&o.forma))))
        }
        Some(_) => return Err("«etiqueta» es LaTeX entre comillas".into()),
    };
    Ok(Nuevo { color: o.color, forma: o.forma, etiqueta })
}

fn lado_natural(f: &Forma) -> Lado {
    match f {
        Forma::Recta { de, a, .. } | Forma::Pieza { de, a, .. } if (a.1 - de.1).abs() > (a.0 - de.0).abs() => Lado::Derecha,
        Forma::Rectangulo { .. } | Forma::Elipse { .. } => Lado::Centro,
        _ => Lado::Arriba,
    }
}

/// El objeto con esos campos cambiados.
pub fn cambiado(o: &Objeto, campos: Map<String, Value>) -> Result<Objeto, String> {
    if let Some(c) = ["id", "tipo"].iter().find(|c| campos.contains_key(**c)) {
        return Err(format!("«{c}» no se puede cambiar"));
    }
    let mut v = serde_json::to_value(o).map_err(|e| e.to_string())?;
    let nombres: Vec<String> = campos.keys().cloned().collect();
    v.as_object_mut().expect("es un objeto").extend(campos);
    lee(v, &nombres)
}

fn lee(v: Value, nombres: &[String]) -> Result<Objeto, String> {
    let mut o: Objeto = serde_json::from_value(v).map_err(|e| e.to_string())?;
    match &mut o.forma {
        Forma::Formula { latex, .. } => drop(coloca_latex(latex)?),
        Forma::Grafica(g) => {
            let curvas = g.funciones.iter().map(|f| compila_funcion(f).map_err(|e| format!("«{f}»: {e}"))).collect::<Result<Vec<_>, _>>()?;
            let dice = |c: &str| nombres.iter().any(|n| n == c);
            if dice("funciones") && !dice("nombres") {
                g.nombres.clear();
            }
            if g.nombres.len() > g.funciones.len() {
                return Err(format!("hay {} nombres para {} funciones", g.nombres.len(), g.funciones.len()));
            }
            for t in g.rotulos().filter(|t| es_latex(t)) {
                coloca_latex(t).map_err(|e| format!("«{t}»: {e}"))?;
            }
            // Con otros tramos u otras funciones se vuelve a encuadrar.
            if dice("x") || dice("y") || dice("funciones") {
                g.encuadra(&curvas, dice("y"));
            }
        }
        _ => {}
    }
    o.forma.valida()?;
    // Un nombre mal escrito se ignoraría en silencio: mejor decirlo.
    let tiene = serde_json::to_value(&o).map_err(|e| e.to_string())?;
    let tiene = tiene.as_object().expect("es un objeto");
    for n in nombres {
        if !tiene.contains_key(n) && n != "grupo" {
            return Err(format!("no tiene «{n}»; tiene: {}", tiene.keys().cloned().collect::<Vec<_>>().join(", ")));
        }
    }
    Ok(o)
}

/// Una fórmula más ancha que la pizarra encoge un poco; si no basta, se parte
/// en líneas por sus `\qquad`. Lo que no es una fórmula queda igual.
pub fn encaja(f: &mut Forma, mide: impl Fn(&Forma) -> Option<(f64, f64)>) {
    let ancho = |f: &Forma| mide(f).map_or(0.0, |m| m.0);
    let cabe = orden::PIZARRA.0 - HOLGURA;
    let w = ancho(f);
    let Forma::Formula { en, tam, latex } = f else { return };
    if w * *tam <= cabe {
        return;
    }
    let minimo = FORMULA_MIN.min(*tam);
    let mut w = w;
    if w * minimo > cabe
        && let Some(l) = en_lineas(latex).filter(|l| coloca_latex(l).is_ok())
    {
        w = ancho(&Forma::Formula { en: *en, tam: *tam, latex: l.clone() });
        *latex = l;
    }
    *tam = (cabe / w.max(1e-6)).clamp(minimo, *tam);
}

/// Una línea por cada trozo entre los `\qquad` (o `\quad`) que no están dentro
/// de otra cosa. Nada si no hay por dónde partir.
fn en_lineas(latex: &str) -> Option<String> {
    let parte = |sep: &str| {
        let (mut hondo, mut desde, mut i) = (0i32, 0, 0);
        let mut v = Vec::new();
        while let Some(c) = latex[i..].chars().next() {
            let orden = if c == '\\' { latex[i + 1..].chars().take_while(char::is_ascii_alphabetic).count() } else { 0 };
            let largo = if c == '\\' { 1 + orden.max(latex[i + 1..].chars().next().map_or(0, char::len_utf8)) } else { c.len_utf8() };
            let esto = &latex[i..i + largo];
            match esto {
                "{" | "\\begin" | "\\left" => hondo += 1,
                "}" | "\\end" | "\\right" => hondo -= 1,
                _ if esto == sep && hondo == 0 => {
                    v.push(latex[desde..i].trim());
                    desde = i + largo;
                }
                _ => {}
            }
            i += largo;
        }
        v.push(latex[desde..].trim());
        v.retain(|t| !t.is_empty());
        v
    };
    let v = Some(parte("\\qquad")).filter(|v| v.len() > 1).unwrap_or_else(|| parte("\\quad"));
    (v.len() > 1).then(|| format!("\\begin{{aligned}} &{} \\end{{aligned}}", v.join(" \\\\[0.4em] &")))
}

/// Da sitio a cada grupo y a sus etiquetas. Lo que va a continuación en una
/// misma petición es un paso de la clase: no se parte entre dos pizarras si
/// cabe en una. `objetos` es lo que ya hay, con lo que ocupa, y `mide` da el
/// ancho y alto de textos y fórmulas en tamaños de letra.
pub fn coloca(grupos: Vec<Grupo>, donde: Donde, objetos: &[(Arc<Objeto>, Caja)], mide: impl Fn(&Forma) -> Option<(f64, f64)>) -> Result<Colocado, String> {
    if donde != Donde::Sigue && !grupos.iter().any(|g| g.sitio == Sitio::Sigue) {
        return Err("«tras» y «pizarra_nueva» colocan lo que no lleva «en»: quita «en»".into());
    }
    let mut medidos = Vec::new();
    for g in grupos {
        let mut formas = Vec::new();
        for mut n in g.objetos {
            if g.sitio == Sitio::Sigue {
                encaja(&mut n.forma, &mide);
            }
            let caja = n.forma.caja(mide(&n.forma)).ok_or("no se pudo medir")?;
            formas.push((n.color, n.forma));
            if let Some((latex, lado)) = n.etiqueta {
                formas.push((n.color, etiqueta(latex, lado, caja, &mide)?));
            }
        }
        let caja = formas.iter().filter_map(|(_, f)| f.caja(mide(f))).reduce(Caja::une).ok_or("no se pudo medir")?;
        medidos.push((formas, caja, g.sitio));
    }
    let siguen: Vec<(f64, f64)> = medidos.iter().filter(|(_, _, s)| *s == Sitio::Sigue).map(|(_, c, _)| (c.x1 - c.x0, c.y1 - c.y0)).collect();
    let mut paso = match donde {
        // Lo que no cabe en ninguna pizarra abre siempre una nueva.
        Donde::PizarraNueva => Some(f64::INFINITY),
        _ => orden::entero(siguen.iter().map(|s| s.1)),
    };
    let hueco = match donde {
        Donde::Tras(id) => orden::intercala(objetos, id, f64::INFINITY, &siguen).ok_or(format!("no hay ningún objeto {id}"))?,
        _ => Default::default(),
    };
    let mut sitios = hueco.sitios.into_iter();
    let mut cajas: Vec<Caja> = objetos.iter().map(|(_, c)| *c).collect();
    let mut sale = Colocado { corre: hueco.corre, ..Default::default() };
    for (mut formas, mut caja, sitio) in medidos {
        let destino = match sitio {
            Sitio::Fijo => None,
            Sitio::En(p) => Some(p),
            // El primero busca sitio para todo el paso; los demás van detrás.
            Sitio::Sigue => Some(sitios.next().unwrap_or_else(|| orden::sigue(&cajas, paso.take().unwrap_or(caja.y1 - caja.y0)))),
        };
        if let Some((x, y)) = destino {
            let (dx, dy) = (x - caja.x0, y - caja.y1);
            formas.iter_mut().for_each(|(_, f)| f.mueve(dx, dy));
            caja = Caja { x0: caja.x0 + dx, y0: caja.y0 + dy, x1: caja.x1 + dx, y1: caja.y1 + dy };
        }
        cajas.push(caja);
        sale.ultima = Some(caja);
        sale.grupos.push(formas);
    }
    Ok(sale)
}

/// Pone la etiqueta junto a su objeto o, en una figura, dentro y sin salirse.
fn etiqueta(latex: String, lado: Lado, c: Caja, mide: &impl Fn(&Forma) -> Option<(f64, f64)>) -> Result<Forma, String> {
    let mut f = Forma::Formula { en: (0.0, 0.0), tam: 22.0 / 70.0, latex };
    let (w, h) = mide(&f).ok_or("no se pudo medir")?;
    let Forma::Formula { en, tam, .. } = &mut f else { unreachable!() };
    if lado == Lado::Centro {
        *tam = tam.min((c.x1 - c.x0) * 0.84 / w.max(1e-6)).min((c.y1 - c.y0) * 0.8 / h.max(1e-6));
    }
    const AIRE: f64 = 0.1;
    let (w, h, mx, my) = (w * *tam, h * *tam, (c.x0 + c.x1) / 2.0, (c.y0 + c.y1) / 2.0);
    *en = match lado {
        Lado::Arriba => (mx - w / 2.0, c.y1 + AIRE + h),
        Lado::Abajo => (mx - w / 2.0, c.y0 - AIRE),
        Lado::Izquierda => (c.x0 - AIRE - w, my + h / 2.0),
        Lado::Derecha => (c.x1 + AIRE, my + h / 2.0),
        Lado::Centro => (mx - w / 2.0, my + h / 2.0),
    };
    Ok(f)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::orden::{HUECO, INICIO};

    fn pide(t: &str) -> Result<Peticion, String> {
        serde_json::from_str(t).map_err(|e| e.to_string())
    }

    /// Textos y fórmulas de 4 × 1 tamaños de letra.
    fn mide(f: &Forma) -> Option<(f64, f64)> {
        matches!(f, Forma::Texto { .. } | Forma::Formula { .. }).then_some((4.0, 1.0))
    }

    fn escribe(v: Value) -> Result<Vec<(u32, Forma)>, String> {
        let g = v.as_array().unwrap().iter().cloned().map(grupo).collect::<Result<_, _>>()?;
        coloca(g, Donde::Sigue, &[], mide).map(|r| r.grupos.concat())
    }

    /// Un texto que ocupa esa caja.
    fn lleno(id: Id, c: Caja) -> (Arc<Objeto>, Caja) {
        (Arc::new(Objeto { id, color: 0, grupo: None, forma: Forma::Texto { en: (c.x0, c.y1), tam: 0.3, texto: "a".into() } }), c)
    }

    #[test]
    fn peticiones() {
        assert!(matches!(pide(r#"{"orden":"leer"}"#), Ok(Peticion::Leer { ids, detalle: false, puntos: false }) if ids.is_empty()));
        assert!(matches!(pide(r#"{"orden":"escribe","objetos":[],"tras":3}"#), Ok(Peticion::Escribe { tras: Some(3), pizarra_nueva: false, .. })));
        assert!(matches!(pide(r#"{"orden":"deshace"}"#), Ok(Peticion::Deshace {})));
        assert!(matches!(pide(r#"{"orden":"ordena","modo":"pizarras"}"#), Ok(Peticion::Ordena { modo: Orden::Pizarras, ids }) if ids.is_empty()));
        assert!(matches!(pide(r#"{"orden":"borra","ids":[1,2]}"#), Ok(Peticion::Borra { ids }) if ids == [1, 2]));
        for mala in ["", "{}", r#"{"orden":"baila"}"#, r#"{"orden":"borra"}"#, r#"{"orden":"mira","id":3}"#] {
            assert!(pide(mala).is_err(), "{mala}");
        }
    }

    #[test]
    fn sin_sitio_van_uno_debajo_de_otro() {
        let v = escribe(json!([{"tipo": "formula", "latex": "x^2"}, {"tipo": "texto", "texto": "hola", "color": "#e03131"}, {"tipo": "texto", "texto": "aquí", "en": [1, 2]}])).unwrap();
        let en = |i: usize| match &v[i].1 { Forma::Formula { en, .. } | Forma::Texto { en, .. } => *en, _ => panic!() };
        assert_eq!((v[0].0, v[1].0, en(0), en(2)), (0x1e1e1e, 0xe03131, INICIO, (1.0, 2.0)));
        assert!((en(1).1 - (INICIO.1 - 26.0 / 70.0 - HUECO)).abs() < 1e-9 && en(1).0 == INICIO.0);
        let v = escribe(json!([{"tipo": "grafica", "funciones": ["y = x"], "ancho": 3}])).unwrap();
        assert!(matches!(&v[0].1, Forma::Grafica(g) if (g.ancho, g.alto, g.escala) == (3.0, 2.0, 0.25)));
    }

    #[test]
    fn un_dibujo_se_coloca_entero_con_sus_etiquetas() {
        let partes = json!([
            {"tipo": "resorte", "de": [10, 10], "a": [12, 10], "etiqueta": "k"},
            {"tipo": "amortiguador", "de": [10, 9], "a": [12, 9], "etiqueta": "b", "lado": "abajo"},
            {"tipo": "rectangulo", "a": [12, 10.5], "b": [13, 8.5], "etiqueta": "m"},
        ]);
        let v = escribe(json!([{"tipo": "dibujo", "objetos": partes}])).unwrap();
        assert_eq!(v.len(), 6);
        let c: Vec<Caja> = v.iter().map(|(_, f)| f.caja(mide(f)).unwrap()).collect();
        let todo = c.iter().copied().reduce(Caja::une).unwrap();
        assert!((todo.x0 - INICIO.0).abs() < 1e-9 && (todo.y1 - INICIO.1).abs() < 1e-9);
        assert!(c[1].y0 > c[0].y1 && c[3].y1 < c[2].y0, "arriba y abajo");
        assert!(c[4].encierra(&c[5]), "la de la masa, dentro: {:?} {:?}", c[4], c[5]);
        let Forma::Pieza { de, a, .. } = v[0].1 else { panic!() };
        assert!((a.0 - de.0 - 2.0).abs() < 1e-9 && a.1 == de.1, "no se deforma");
        let v = escribe(json!([{"tipo": "dibujo", "en": [0, 0], "objetos": [{"tipo": "recta", "de": [5, 5], "a": [5, 7], "etiqueta": "h"}]}])).unwrap();
        let c = v[1].1.caja(mide(&v[1].1)).unwrap();
        assert!(c.x0 > v[0].1.caja(None).unwrap().x1, "vertical: a la derecha");
        // Fuera de un dibujo, las líneas quedan donde dicen.
        assert!(matches!(escribe(json!([{"tipo": "tierra", "de": [1, 1], "a": [1, 0]}])).unwrap()[0].1, Forma::Pieza { de: (1.0, 1.0), .. }));
    }

    #[test]
    fn un_paso_no_se_parte_y_lo_ancho_encoge() {
        let texto = |t: f64| json!({"tipo": "texto", "texto": "a", "tam": t});
        let g = |v: Vec<Value>| v.into_iter().map(grupo).collect::<Result<Vec<_>, _>>().unwrap();
        let arriba = |f: &Forma| f.caja(mide(f)).unwrap().y1;
        // Queda sitio para el primero, pero no para los dos.
        let llena = [lleno(1, Caja { x0: INICIO.0, x1: 0.0, y1: INICIO.1, y0: INICIO.1 - 5.0 })];
        let v = coloca(g(vec![texto(1.0), texto(1.0)]), Donde::Sigue, &llena, mide).unwrap().grupos;
        assert!(v.iter().all(|f| f[0].1.caja(mide(&f[0].1)).unwrap().x0 > INICIO.0 + 6.0), "los dos a la siguiente");
        assert_eq!(arriba(&v[0][0].1), INICIO.1);
        // Si no cabe ni en una entera, se reparte.
        let v = coloca(g(vec![texto(1.0), texto(3.5), texto(3.5)]), Donde::Sigue, &llena, mide).unwrap().grupos;
        assert!(v[0][0].1.caja(mide(&v[0][0].1)).unwrap().x0 == INICIO.0);
        let ancha = |f: &Forma| matches!(f, Forma::Formula { .. }).then_some((20.0, 1.0));
        let tam = |v: Value| match coloca(g(vec![v]), Donde::Sigue, &[], ancha).unwrap().grupos[0][0].1 { Forma::Formula { tam, .. } => tam, _ => 0.0 };
        assert!((tam(json!({"tipo": "formula", "latex": "x"})) * 20.0 - 6.1).abs() < 1e-9);
        assert!((tam(json!({"tipo": "formula", "latex": "x", "tam": 0.5})) * 20.0 - 6.1).abs() < 1e-9);
        assert_eq!(tam(json!({"tipo": "formula", "latex": "x", "tam": 0.2})), 0.2, "lo que cabe no se toca");
        assert_eq!(tam(json!({"tipo": "formula", "latex": "x", "tam": 0.5, "en": [0, 0]})), 0.5, "con sitio propio, tampoco");
    }

    #[test]
    fn lo_muy_ancho_se_parte_en_lineas() {
        assert_eq!(en_lineas("a = 1 \\qquad b\\quad c").unwrap(), "\\begin{aligned} &a = 1 \\\\[0.4em] &b\\quad c \\end{aligned}");
        assert_eq!(en_lineas("a\\quad b \\quad").unwrap(), "\\begin{aligned} &a \\\\[0.4em] &b \\end{aligned}");
        for t in ["x + 1", "\\boxed{a \\qquad b}", "\\left( a \\quad b \\right)", "\\begin{aligned} a \\qquad b \\end{aligned}", "\\qquad a", "ñ\\", ""] {
            assert_eq!(en_lineas(t), None, "{t}");
        }
        // Con la medida de verdad: dos trozos que juntos no caben.
        let real = |f: &Forma| if let Forma::Formula { latex, .. } = f { coloca_latex(latex).ok().map(|l| (l.width, l.total_height())) } else { None };
        let trozo = "\\omega_d = \\omega_n\\sqrt{1 - \\zeta^2} \\approx 31\\,225";
        let mut f = Forma::Formula { en: (0.0, 0.0), tam: 0.3, latex: format!("{trozo} \\qquad {trozo} \\qquad {trozo}") };
        encaja(&mut f, real);
        let c = f.caja(real(&f)).unwrap();
        assert!(matches!(&f, Forma::Formula { latex, tam, .. } if latex.starts_with("\\begin{aligned}") && *tam == 0.3), "{f:?}");
        let sola = coloca_latex(trozo).unwrap().total_height() * 0.3;
        assert!(c.x1 - c.x0 < 6.1 && c.y1 - c.y0 > 3.0 * sola + 2.0 * 0.12, "con aire entre líneas: {c:?} {sola}");
    }

    #[test]
    fn tras_otro_o_en_una_pizarra_nueva() {
        let g = |v: Value| v.as_array().unwrap().iter().cloned().map(grupo).collect::<Result<Vec<_>, _>>().unwrap();
        let dos = || g(json!([{"tipo": "texto", "texto": "a", "tam": 0.5}, {"tipo": "texto", "texto": "b", "tam": 0.5}]));
        let hay = [lleno(1, Caja { x0: INICIO.0, x1: 0.0, y1: INICIO.1, y0: INICIO.1 - 1.0 }), lleno(2, Caja { x0: INICIO.0, x1: 0.0, y1: INICIO.1 - 1.35, y0: INICIO.1 - 2.0 })];
        let en = |c: &Colocado, i: usize| c.grupos[i][0].1.caja(mide(&c.grupos[i][0].1)).map(|c| (c.x0, c.y1)).unwrap();
        let c = coloca(dos(), Donde::Tras(1), &hay, mide).unwrap();
        assert!((en(&c, 0).1 - hay[1].1.y1).abs() < 1e-9 && (c.corre[&2].1 + 1.0 + 2.0 * HUECO).abs() < 1e-9, "{c:?}");
        let c = coloca(dos(), Donde::PizarraNueva, &hay, mide).unwrap();
        assert!(c.corre.is_empty() && en(&c, 0) == (INICIO.0 + 6.5, INICIO.1) && en(&c, 1) == (INICIO.0 + 6.5, INICIO.1 - 0.5 - HUECO));
        assert_eq!(en(&coloca(dos(), Donde::PizarraNueva, &[], mide).unwrap(), 0), INICIO, "si está vacía, ya es nueva");
        assert!(coloca(dos(), Donde::Tras(7), &hay, mide).unwrap_err().contains("objeto 7"));
        assert!(coloca(g(json!([{"tipo": "texto", "texto": "a", "en": [0, 0]}])), Donde::Tras(1), &hay, mide).unwrap_err().contains("quita «en»"));
    }

    #[test]
    fn graficas_con_rango_y_respuesta() {
        let v = escribe(json!([{"tipo": "grafica", "funciones": ["y(t) = escalon(1/(s^2 + 0.5s + 1))", "1"], "x": [0, 20], "ejes": ["t (s)", "y(t)"]}])).unwrap();
        let Forma::Grafica(g) = &v[0].1 else { panic!() };
        let vista = g.vista(70.0);
        let ((x0, x1), (y0, y1)) = (vista.rango_x(), vista.rango_y());
        assert!(x0 < 0.0 && x0 > -2.0 && x1 > 20.0 && x1 < 22.0, "{x0} {x1}");
        assert!(y0 < 0.0 && y0 > -0.4 && y1 > 1.45 && y1 < 2.0, "{y0} {y1}");
    }

    #[test]
    fn los_errores_dicen_que_pasa() {
        for (v, dice) in [
            (json!({"tipo": "formula", "latex": "\\frac{1"}), ""),
            (json!({"tipo": "grafica", "funciones": ["2 + z"]}), "2 + z"),
            (json!({"tipo": "grafica", "funciones": ["x"], "x": [3, 1]}), "medidas"),
            (json!({"tipo": "texto", "texto": "a", "tamano": 3}), "tamano"),
            (json!({"tipo": "circulo"}), "elipse"),
            (json!({"tipo": "grafica", "funciones": ["x"], "nombres": ["a", "b"]}), "2 nombres"),
            (json!({"tipo": "grafica", "funciones": ["x"], "ejes": ["t", "v_{C"]}), "v_{C"),
            (json!({"tipo": "texto"}), "texto"),
            (json!({"tipo": "grafica", "funciones": [], "ancho": 0}), "medidas"),
            (json!({"tipo": "texto", "texto": "a", "etiqueta": "b"}), "no lleva etiqueta"),
            (json!({"tipo": "resorte", "de": [0, 0], "a": [1, 0], "etiqueta": "\\frac{"}), "etiqueta"),
            (json!({"tipo": "resorte", "de": [0, 0], "a": [0, 0]}), "medidas"),
            (json!({"tipo": "dibujo", "objetos": []}), "vacío"),
            (json!({"tipo": "dibujo", "objetos": [{"tipo": "texto", "texto": "a"}]}), "parte 1"),
            (json!({"tipo": "dibujo", "objetos": [], "color": 1}), "color"),
            (json!(3), "llaves"),
        ] {
            let e = grupo(v.clone()).unwrap_err();
            assert!(e.contains(dice), "{v}: {e}");
        }
    }

    #[test]
    fn cambios() {
        let o = Objeto { id: 5, color: 0, grupo: None, forma: Forma::Formula { en: (0.0, 0.0), tam: 0.3, latex: "a".into() } };
        let con = |v: Value| cambiado(&o, v.as_object().unwrap().clone());
        let n = con(json!({"latex": "b", "en": [1, 1]})).unwrap();
        assert_eq!(n, Objeto { id: 5, color: 0, grupo: None, forma: Forma::Formula { en: (1.0, 1.0), tam: 0.3, latex: "b".into() } });
        assert!(con(json!({"id": 6})).is_err() && con(json!({"tipo": "texto"})).is_err() && con(json!({"texto": "b"})).is_err() && con(json!({"tam": -1})).is_err());
        assert_eq!(con(json!({"grupo": 5})).unwrap().grupo, Some(5));
        let g = |v: Value| match &grupo(v).unwrap().objetos[0].forma { Forma::Grafica(g) => g.clone(), _ => panic!() };
        // Lo que se ajusta a mano no se pierde al cambiar la función.
        let a = g(json!({"tipo": "grafica", "funciones": ["x^2"], "centro": [0, 2], "escala": 0.8, "nombres": ["f"]}));
        assert_eq!((a.centro, a.escala, a.aspecto), ((0.0, 2.0), 0.8, 1.0));
        let o = Objeto { id: 1, color: 0, grupo: None, forma: Forma::Grafica(a) };
        let n = cambiado(&o, json!({"funciones": ["x"]}).as_object().unwrap().clone()).unwrap();
        assert!(matches!(&n.forma, Forma::Grafica(g) if g.centro == (0.0, 2.0) && g.escala == 0.8 && g.nombres.is_empty()));
    }
}
