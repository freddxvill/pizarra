//! Servidor MCP por la entrada y la salida estándar: es como hablan con la
//! pizarra Claude Code, OpenCode y otros agentes. Cada herramienta es una de
//! las órdenes del canal.

use std::io::{BufRead, Write};

use serde_json::{Map, Value, json};

use crate::{arranca, canal};

const VERSIONES: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

pub const GUIA: &str = include_str!("guia.md");

const INSTRUCCIONES: &str = "Pizarra digital que la persona está mirando: úsala para enseñar cualquier tema (cálculo, física, control, circuitos…) \
con textos, ecuaciones en LaTeX, gráficas y dibujos de sistemas. Lee «guia» antes de la primera clase: trae los objetos y ejemplos completos. \
Escribe por pasos, como en clase, y no calcules posiciones: la pizarra coloca sola y avisa si algo se tapa. Si Pizarra está cerrada, se abre sola.";

fn herramientas() -> Value {
    let punto = |d: &str| json!({"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2, "description": d});
    let textos = |d: &str| json!({"type": "array", "items": {"type": "string"}, "description": d});
    let ids = |d: &str| json!({"type": "array", "items": {"type": "integer"}, "description": d});
    let texto = |d: &str| json!({"type": "string", "description": d});
    let numero = |d: &str| json!({"type": "number", "description": d});
    let objeto = json!({
        "type": "object",
        "required": ["tipo"],
        "properties": {
            "tipo": {"type": "string", "enum": ["texto", "formula", "grafica", "dibujo", "recta", "rectangulo", "elipse", "trazo", "resorte", "amortiguador", "pared", "resistencia", "inductor", "capacitor", "fuente", "tierra", "interruptor"]},
            "texto": texto("En «texto»."),
            "latex": texto("En «formula»."),
            "tam": numero("Tamaño de letra: 0.29 normal, 0.4 título."),
            "color": texto("«#rrggbb»."),
            "en": punto("Esquina superior izquierda. No lo pongas salvo para señalar algo sobre lo ya escrito: sin él se coloca solo."),
            "objetos": {"type": "array", "items": {"type": "object"}, "description": "En «dibujo»: sus partes, con coordenadas propias."},
            "de": punto("Primer extremo de una recta o una pieza."),
            "a": punto("Segundo extremo; o una esquina de rectangulo y elipse."),
            "b": punto("La esquina opuesta de rectangulo y elipse."),
            "flecha": {"type": "boolean", "description": "En «recta»: punta en «a»."},
            "etiqueta": texto("LaTeX junto a una recta, figura o pieza."),
            "lado": {"type": "string", "enum": ["arriba", "abajo", "izquierda", "derecha", "centro"]},
            "funciones": textos("En «grafica»: «x^2», «y(t) = e^(-t)», «escalon(1/(s^2 + 0.5s + 1))»; también impulso(G) y rampa(G)."),
            "x": punto("Tramo del eje x, [desde, hasta]."),
            "y": punto("Tramo del eje y; sin él se ajusta a las curvas."),
            "ejes": textos("Rótulos de los dos ejes, [x, y]."),
            "nombres": textos("Lo que se lee de cada función."),
            "ancho": numero("De una grafica; 6 si no se dice."),
            "alto": numero("De una grafica."),
            "puntos": {"type": "array", "items": punto("Un punto."), "description": "En «trazo»."},
            "grosor": numero("De las líneas; 0.036 si no se dice."),
        },
    });
    let h = |nombre: &str, que: &str, propiedades: Value, obligatorias: &[&str], solo_lee: bool| {
        json!({
            "name": nombre,
            "description": que,
            "inputSchema": {"type": "object", "properties": propiedades, "required": obligatorias, "additionalProperties": false},
            "annotations": {"readOnlyHint": solo_lee, "openWorldHint": false},
        })
    };
    json!([
        h("guia", "Cómo dar una clase en la pizarra: objetos, medidas, piezas de mecánica y circuitos, gráficas de respuesta al escalón y ejemplos completos. Léela antes de escribir por primera vez.", json!({}), &[], true),
        h(
            "leer",
            "Lo que hay, resumido: una lista por pizarra, en orden de lectura, con «id qué es: qué dice». Con «ids», todos los campos y medidas de esos objetos.",
            json!({"ids": ids("Los que se quieren con detalle, con sus grupos."), "detalle": {"type": "boolean", "description": "Todos con detalle: es largo."}, "puntos": {"type": "boolean", "description": "Incluye los puntos de los trazos a mano."}}),
            &[],
            true,
        ),
        h(
            "escribe",
            "Escribe o dibuja un paso: los objetos se colocan solos, uno debajo de otro, detrás de lo último y sin tapar nada. Un «dibujo» reúne figuras y piezas que se mueven juntas. O se escriben todos o, si uno tiene un error, ninguno. Si algo queda mal, la respuesta lo dice en «avisos».",
            json!({
                "objetos": {"type": "array", "items": objeto, "minItems": 1},
                "tras": {"type": "integer", "description": "Para intercalar o ampliar: id de lo que va justo antes. Lo que venía después se corre."},
                "pizarra_nueva": {"type": "boolean", "description": "Empieza arriba, en una pizarra nueva a la derecha."},
            }),
            &["objetos"],
            false,
        ),
        h("cambia", "Cambia campos de un objeto: los mismos que al escribirlo, menos tipo, etiqueta y lado. Si crece, lo de debajo se corre.", json!({"id": {"type": "integer"}, "campos": {"type": "object", "description": "Por ejemplo {\"latex\": \"x^2\", \"color\": \"#e03131\"}."}}), &["id", "campos"], false),
        h("mueve", "Lleva objetos, con sus grupos, a otro sitio.", json!({"ids": ids("Los que se mueven, juntos."), "en": punto("Dónde queda su esquina superior izquierda.")}), &["ids", "en"], false),
        h("borra", "Borra objetos.", json!({"ids": ids("Los que se borran.")}), &["ids"], false),
        h("ordena", "Coloca los objetos en vertical, en horizontal o por pizarras: hacia abajo y, al llenarse, en la de al lado.", json!({"modo": {"type": "string", "enum": ["vertical", "horizontal", "pizarras"]}, "ids": ids("Sin ellos, toda la pizarra.")}), &["modo"], false),
        h("mira", "Lleva la vista a unos objetos o, sin ids, al principio.", json!({"ids": ids("Los que se quieren enseñar.")}), &[], false),
        h("captura", "Una imagen de lo que se ve ahora en la ventana, para revisar un dibujo de varias piezas.", json!({}), &[], true),
        h(
            "exporta",
            "Guarda la clase para compartirla, entera o solo «ids»: una imagen PNG o, con «editable», una copia para abrirla con Pizarra. Devuelve la ruta: dísela a la persona.",
            json!({"ids": ids("Sin ellos, toda la pizarra."), "oscuro": {"type": "boolean", "description": "Imagen con fondo oscuro."}, "editable": {"type": "boolean"}}),
            &[],
            false,
        ),
        h("deshace", "Deshace el último cambio.", json!({}), &[], false),
        h("nueva", "Guarda lo que hay y empieza una pizarra vacía con ese nombre.", json!({"nombre": texto("Por ejemplo «Circuito RLC».")}), &["nombre"], false),
        h("abre", "Guarda lo que hay y abre otra pizarra guardada.", json!({"nombre": texto("Su nombre, sin carpeta. Si no existe, el error dice cuáles hay.")}), &["nombre"], false),
    ])
}

/// A la ventana abierta; si no hay ninguna, abre una.
fn envia(peticion: &str) -> Result<Vec<String>, String> {
    match canal::envia(peticion) {
        Err(e) if e == canal::CERRADA => {
            arranca::abre()?;
            canal::envia(peticion)
        }
        r => r,
    }
}

/// Atiende hasta que el agente cierre la entrada.
pub fn sirve() {
    let mut sale = std::io::stdout().lock();
    for l in std::io::stdin().lock().lines() {
        let Ok(l) = l else { return };
        if l.trim().is_empty() {
            continue;
        }
        let r = match serde_json::from_str::<Value>(&l) {
            Ok(m) => responde(&m, envia),
            Err(e) => Some(error(Value::Null, -32700, format!("no es JSON: {e}"))),
        };
        if let Some(r) = r
            && writeln!(sale, "{r}").and_then(|_| sale.flush()).is_err()
        {
            return;
        }
    }
}

fn error(id: Value, codigo: i32, mensaje: String) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": codigo, "message": mensaje}})
}

fn responde(m: &Value, envia: impl Fn(&str) -> Result<Vec<String>, String>) -> Option<Value> {
    // Lo que no lleva id son avisos: no se contestan.
    let id = m.get("id").filter(|i| !i.is_null())?.clone();
    let p = &m["params"];
    let resultado = match m["method"].as_str().unwrap_or_default() {
        "initialize" => {
            let pide = p["protocolVersion"].as_str().unwrap_or_default();
            json!({
                "protocolVersion": VERSIONES.iter().find(|v| **v == pide).unwrap_or(&VERSIONES[0]),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "pizarra", "title": "Pizarra", "version": env!("CARGO_PKG_VERSION")},
                "instructions": INSTRUCCIONES,
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools": herramientas()}),
        "tools/call" => {
            let nombre = p["name"].as_str().unwrap_or_default();
            let todas = herramientas();
            let Some(h) = todas.as_array().and_then(|v| v.iter().find(|h| h["name"] == nombre)) else {
                return Some(error(id, -32602, format!("no hay ninguna herramienta «{nombre}»")));
            };
            let vacios = Map::new();
            match llama(nombre, h, p["arguments"].as_object().unwrap_or(&vacios), envia) {
                Ok(v) => json!({"content": [v]}),
                Err(e) => json!({"content": [{"type": "text", "text": e}], "isError": true}),
            }
        }
        // También contesta así a «server/discover»: el cliente entiende que
        // este servidor empieza con «initialize».
        otro => return Some(error(id, -32601, format!("no conozco el método «{otro}»"))),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": resultado}))
}

fn llama(nombre: &str, h: &Value, dados: &Map<String, Value>, envia: impl Fn(&str) -> Result<Vec<String>, String>) -> Result<Value, String> {
    if nombre == "guia" {
        return Ok(json!({"type": "text", "text": GUIA}));
    }
    let mut p = json!({"orden": nombre});
    for (k, v) in dados {
        if h["inputSchema"]["properties"].get(k).is_none() {
            return Err(format!("«{nombre}» no tiene «{k}»"));
        }
        p[k] = v.clone();
    }
    let r = envia(&p.to_string())?.pop().ok_or("la pizarra no contestó")?;
    let mut v: Value = serde_json::from_str(&r).map_err(|_| "la pizarra se cerró sin contestar".to_string())?;
    if v["ok"] != true {
        return Err(v["error"].as_str().unwrap_or("error desconocido").into());
    }
    if nombre == "captura" {
        return Ok(json!({"type": "image", "mimeType": "image/png", "data": v["png"].take()}));
    }
    Ok(json!({"type": "text", "text": r}))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn pide(metodo: &str, params: Value) -> Value {
        let contesta = |t: &str| {
            let p: Value = serde_json::from_str(t).unwrap();
            Ok(vec![match p["orden"].as_str().unwrap() {
                "captura" => json!({"ok": true, "png": "AAAA"}),
                "borra" => json!({"ok": false, "error": "no hay ningún objeto 9"}),
                _ => json!({"ok": true, "eco": p}),
            }
            .to_string()])
        };
        responde(&json!({"jsonrpc": "2.0", "id": 7, "method": metodo, "params": params}), contesta).unwrap()
    }

    #[test]
    fn saludo_y_versiones() {
        for (pide_v, da) in [("2025-06-18", "2025-06-18"), ("2099-01-01", VERSIONES[0])] {
            let r = pide("initialize", json!({"protocolVersion": pide_v}));
            assert_eq!((&r["id"], &r["result"]["protocolVersion"]), (&json!(7), &json!(da)));
        }
        assert_eq!(pide("server/discover", json!({}))["error"]["code"], -32601);
        assert!(responde(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}), |_| Err(String::new())).is_none());
    }

    #[test]
    fn herramientas_y_respuestas() {
        let lista = pide("tools/list", json!({}));
        for h in lista["result"]["tools"].as_array().unwrap() {
            assert!(h["description"].as_str().unwrap().len() < 2000 && h["inputSchema"]["type"] == "object");
        }
        let r = pide("tools/call", json!({"name": "mueve", "arguments": {"ids": [1], "en": [0, 1]}}));
        assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains(r#""en":[0,1]"#));
        let r = pide("tools/call", json!({"name": "borra", "arguments": {"ids": [9]}}));
        assert!(r["result"]["isError"] == true && r["result"]["content"][0]["text"] == "no hay ningún objeto 9");
        let r = pide("tools/call", json!({"name": "captura"}));
        assert_eq!(r["result"]["content"][0], json!({"type": "image", "mimeType": "image/png", "data": "AAAA"}));
        assert_eq!(pide("tools/call", json!({"name": "captura", "arguments": {"ruta": "/tmp/x"}}))["result"]["isError"], true);
        assert_eq!(pide("tools/call", json!({"name": "baila"}))["error"]["code"], -32602);
        assert!(pide("tools/call", json!({"name": "guia"}))["result"]["content"][0]["text"].as_str().unwrap().contains("escalon("));
    }

    /// Todo lo que se ofrece al agente lo entiende la ventana.
    #[test]
    fn cada_herramienta_es_una_orden() {
        use nucleo::peticion::Peticion;
        for (nombre, args) in [
            ("leer", json!({"ids": [1], "detalle": true, "puntos": true})),
            ("escribe", json!({"objetos": [], "tras": 1, "pizarra_nueva": false})),
            ("cambia", json!({"id": 1, "campos": {}})),
            ("mueve", json!({"ids": [1], "en": [0, 0]})),
            ("borra", json!({"ids": [1]})),
            ("ordena", json!({"modo": "vertical", "ids": [1]})),
            ("mira", json!({"ids": [1]})),
            ("captura", json!({})),
            ("exporta", json!({"ids": [1], "oscuro": true, "editable": false})),
            ("deshace", json!({})),
            ("nueva", json!({"nombre": "a"})),
            ("abre", json!({"nombre": "a"})),
        ] {
            let h = herramientas();
            let h = h.as_array().unwrap().iter().find(|h| h["name"] == nombre).unwrap();
            let tiene: Vec<&String> = h["inputSchema"]["properties"].as_object().unwrap().keys().collect();
            assert_eq!(tiene, args.as_object().unwrap().keys().collect::<Vec<_>>(), "{nombre}: la prueba cubre todos los campos");
            let mut p = args.clone();
            p["orden"] = nombre.into();
            serde_json::from_value::<Peticion>(p).unwrap();
        }
    }

    /// Los ejemplos de la guía tienen que valer tal cual.
    #[test]
    fn los_ejemplos_de_la_guia_valen() {
        let ejemplos: Vec<&str> = GUIA.split("```json\n").skip(1).map(|t| t.split("```").next().unwrap()).collect();
        assert_eq!(ejemplos.len(), 2);
        for t in ejemplos {
            let Ok(nucleo::peticion::Peticion::Escribe { objetos, .. }) = serde_json::from_str(t) else { panic!("{t}") };
            for o in objetos {
                nucleo::peticion::grupo(o).unwrap();
            }
        }
    }
}
