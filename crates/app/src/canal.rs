//! El canal del agente: un socket local que solo puede abrir el mismo usuario.
//! `pizarra --orden '{"orden":"leer"}'` manda una petición a la ventana abierta.

use std::collections::HashSet;
use std::sync::Arc;

use gpui::{Context, Window};
use nucleo::aviso::{avisos, pocos};
use nucleo::documento::{Caja, Forma, Id, Objeto};
use nucleo::formula::coloca;
use nucleo::peticion::{self, Donde, Peticion, cambiado, grupo};
use nucleo::{orden, resumen};
use serde_json::{Value, json};

use crate::exporta::{Encargo, Que};
use crate::pizarra::Pizarra;
use crate::{archivo, pinta};

type Respuesta = Result<Value, String>;

pub const CERRADA: &str = "no hay ninguna Pizarra abierta";

fn en_texto(r: Respuesta) -> String {
    match r {
        Ok(mut v) => {
            v["ok"] = true.into();
            v
        }
        Err(e) => json!({"ok": false, "error": e}),
    }
    .to_string()
}

mod enchufe {
    use std::io::{BufRead, BufReader, Write};
    #[cfg(unix)]
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;
    use std::sync::mpsc;

    use base64::Engine;
    use futures::StreamExt;
    use futures::channel::mpsc::{UnboundedSender, unbounded};
    use gpui::{AppContext, Context, Window};
    use nucleo::peticion::Peticion;
    use serde_json::json;
    // Windows tiene los mismos sockets, pero la biblioteca de Rust aún no los ofrece.
    #[cfg(windows)]
    use uds_windows::{UnixListener, UnixStream};

    use super::{CERRADA, Encargo, Pizarra, Que, Respuesta, en_texto};

    type Llegada = (Peticion, mpsc::Sender<String>);

    /// En una carpeta que el sistema cierra a los demás usuarios: la de sesión en
    /// Linux; en Windows y macOS, la de datos de las aplicaciones.
    fn ruta() -> Option<PathBuf> {
        if let Some(r) = std::env::var_os("PIZARRA_CANAL") {
            return Some(r.into());
        }
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::fs::MetadataExt;
            let sesion = dirs::runtime_dir().or_else(|| Some(format!("/run/user/{}", std::fs::metadata(dirs::home_dir()?).ok()?.uid()).into()))?;
            Some(sesion.join("pizarra.sock"))
        }
        #[cfg(not(target_os = "linux"))]
        Some(dirs::data_local_dir()?.join("Pizarra").join("canal.sock"))
    }

    fn llama() -> Option<UnixStream> {
        UnixStream::connect(ruta()?).ok()
    }

    /// ¿Hay una Pizarra abierta que atienda?
    pub fn hay() -> bool {
        llama().is_some()
    }

    pub fn escucha(window: &mut Window, cx: &mut Context<Pizarra>) -> Result<(), String> {
        let ruta = ruta().ok_or("no hay carpeta de sesión")?;
        if hay() {
            return Err("ya hay otra Pizarra abierta y el agente habla con esa".into());
        }
        if let Some(c) = ruta.parent() {
            std::fs::create_dir_all(c).map_err(|e| format!("{}: {e}", c.display()))?;
        }
        // Nadie contesta: es el resto de una sesión anterior.
        let _ = std::fs::remove_file(&ruta);
        let oye = UnixListener::bind(&ruta).map_err(|e| format!("{}: {e}", ruta.display()))?;
        let (tx, mut rx) = unbounded::<Llegada>();
        std::thread::spawn(move || {
            for s in oye.incoming().flatten() {
                let tx = tx.clone();
                std::thread::spawn(move || conversa(s, tx));
            }
        });
        cx.spawn_in(window, async move |yo, cx| {
            while let Some((p, contesta)) = rx.next().await {
                let r = if let Peticion::Exporta { ids, oscuro, editable } = p {
                    let Ok(e) = yo.update_in(cx, |p, window, _| p.exporta(ids, oscuro, editable, window)) else { return };
                    cx.background_spawn(async move { guarda(&e?) }).await
                } else if let Peticion::Captura { ruta } = p {
                    let Ok(e) = yo.update_in(cx, |p, window, _| p.lo_que_se_ve(window)) else { return };
                    cx.background_spawn(async move { toma(&e, ruta) }).await
                } else {
                    let Ok(r) = yo.update_in(cx, |pizarra, window, cx| pizarra.atiende(p, window, cx)) else { return };
                    r
                };
                let _ = contesta.send(en_texto(r));
            }
        })
        .detach();
        Ok(())
    }

    fn guarda(e: &Encargo) -> Respuesta {
        let (ruta, reducida) = e.guarda()?;
        let mut r = json!({"ruta": ruta});
        if reducida {
            r["avisos"] = json!(["es tan grande que sale reducida: con «ids», una parte se lee mejor"]);
        }
        Ok(r)
    }

    fn toma(que: &Que, ruta: Option<PathBuf>) -> Respuesta {
        // Un nombre equivocado no debe pisar otra clase de archivo.
        if ruta.as_ref().is_some_and(|r| r.extension().is_none_or(|e| e != "png")) {
            return Err("la ruta de la captura termina en .png".into());
        }
        let png = que.png()?.datos;
        Ok(match ruta {
            Some(r) => {
                std::fs::write(&r, png).map_err(|e| format!("{}: {e}", r.display()))?;
                json!({"ruta": r})
            }
            None => json!({"png": base64::engine::general_purpose::STANDARD.encode(png)}),
        })
    }

    fn conversa(s: UnixStream, tx: UnboundedSender<Llegada>) -> Option<()> {
        let mut sale = s.try_clone().ok()?;
        for l in BufReader::new(s).lines() {
            let l = l.ok()?;
            let r = match serde_json::from_str(&l) {
                Ok(p) => {
                    let (contesta, espera) = mpsc::channel();
                    tx.unbounded_send((p, contesta)).ok()?;
                    espera.recv().ok()?
                }
                Err(e) => en_texto(Err(format!("no entiendo la petición: {e}"))),
            };
            writeln!(sale, "{r}").ok()?;
        }
        Some(())
    }

    /// Manda cada línea de `peticiones` y devuelve las respuestas.
    pub fn envia(peticiones: &str) -> Result<Vec<String>, String> {
        let s = llama().ok_or(CERRADA)?;
        let mut lee = BufReader::new(s.try_clone().map_err(|e| e.to_string())?);
        let mut sale = s;
        let mut v = Vec::new();
        for l in peticiones.lines().filter(|l| !l.trim().is_empty()) {
            let mut r = String::new();
            writeln!(sale, "{l}").and_then(|_| lee.read_line(&mut r)).map_err(|e| e.to_string())?;
            v.push(r.trim_end().to_string());
        }
        Ok(v)
    }
}

pub use enchufe::{envia, escucha, hay};

impl Pizarra {
    fn atiende(&mut self, p: Peticion, window: &mut Window, cx: &mut Context<Self>) -> Respuesta {
        self.prepara(window);
        let r = match p {
            Peticion::Leer { ids, detalle, puntos } => {
                self.hay(&ids)?;
                let v = &self.vista;
                let ve = Caja::de_puntos([v.a_mundo(0.0, 0.0), v.a_mundo(v.ancho, v.alto)]);
                let mut r = json!({"pizarra": self.ruta().map(archivo::nombre)});
                if !self.elegidos().is_empty() {
                    r["seleccion"] = self.elegidos().into();
                }
                if ids.is_empty() && !detalle && !puntos {
                    let p = resumen::resumen(&self.con_cajas());
                    let se_ve = |c: &Caja| ve.is_some_and(|v| c.x1.min(v.x1) - c.x0.max(v.x0) > (c.x1 - c.x0) / 2.0 && c.corta(&v));
                    r["se_ven"] = p.iter().enumerate().filter(|(_, (c, _))| se_ve(c)).map(|(i, _)| i + 1).collect::<Vec<_>>().into();
                    r["pizarras"] = p.into_iter().map(|(_, l)| l).collect::<Vec<_>>().into();
                    return Ok(r);
                }
                let pedidos = self.doc.con_grupo(&ids.iter().copied().collect());
                let detalla = |o: &Arc<Objeto>| {
                    let mut v = serde_json::to_value(&**o).map_err(|e| e.to_string())?;
                    if let Forma::Trazo { puntos: p, .. } = &o.forma
                        && !puntos
                    {
                        v["puntos"] = p.len().into();
                    }
                    v["caja"] = self.caja(o.id).map_or(Value::Null, caja);
                    resumen::acorta(&mut v);
                    Ok(v)
                };
                let objetos = self.doc.objetos().iter().filter(|o| ids.is_empty() || pedidos.contains(&o.id)).map(detalla).collect::<Result<Vec<Value>, String>>()?;
                r["se_ve"] = ve.map_or(Value::Null, caja);
                r["objetos"] = objetos.into();
                return Ok(r);
            }
            Peticion::Escribe { objetos, tras, pizarra_nueva } => {
                let donde = match (tras, pizarra_nueva) {
                    (Some(_), true) => return Err("«tras» y «pizarra_nueva» no van juntos".into()),
                    (Some(id), _) => Donde::Tras(id),
                    (_, true) => Donde::PizarraNueva,
                    _ => Donde::Sigue,
                };
                let nuevos = objetos.into_iter().enumerate().map(|(i, v)| grupo(v).map_err(|e| format!("objeto {}: {e}", i + 1))).collect::<Result<_, _>>()?;
                let habia = self.con_cajas();
                let c = peticion::coloca(nuevos, donde, &habia, |f| mide(f, window))?;
                let ids = self.doc.intercala(&c.corre, c.grupos);
                self.prepara(window);
                // No se le mueve la vista a quien está escribiendo o dibujando.
                if let Some(c) = c.ultima.filter(|_| !self.ocupada()) {
                    self.muestra(c);
                }
                let mut r = json!({"ids": ids});
                if let Some(n) = ids.last().and_then(|id| orden::en_que_pizarra(&self.con_cajas(), *id)) {
                    r["pizarra"] = n.into();
                }
                self.avisa_de(r, ids.into_iter().chain(c.corre.into_keys()).collect(), &habia)
            }
            Peticion::Cambia { id, campos } => {
                let dice = |c: &str| campos.contains_key(c);
                let (se_queda, encaja) = (!dice("en"), dice("latex") && !dice("tam"));
                let o = self.doc.objeto(id).ok_or(format!("no hay ningún objeto {id}"))?;
                let mut n = cambiado(o, campos)?;
                if encaja {
                    peticion::encaja(&mut n.forma, |f| mide(f, window));
                }
                // Si ahora llega más abajo, lo que sigue le hace sitio.
                let fondo = |f: &Forma| f.caja(mide(f, window)).map(|c| c.y0);
                let habia = self.con_cajas();
                let crece = match (fondo(&o.forma), fondo(&n.forma)) {
                    (Some(antes), Some(ahora)) if se_queda && ahora < antes - 1e-6 => orden::intercala(&habia, id, ahora, &[]),
                    _ => None,
                };
                let corre = crece.map(|h| h.corre).unwrap_or_default();
                let ids: HashSet<Id> = corre.keys().copied().chain([id]).collect();
                self.doc.cambia(&ids, |o| match corre.get(&o.id) {
                    Some(d) if o.id != id => o.forma.mueve(d.0, d.1),
                    _ => *o = n.clone(),
                });
                self.prepara(window);
                self.avisa_de(json!({"caja": self.caja(id).map(caja)}), ids, &habia)
            }
            Peticion::Borra { ids } => {
                self.hay(&ids)?;
                json!({"borrados": self.doc.borra(&ids.into_iter().collect())})
            }
            Peticion::Mueve { ids, en } => {
                self.hay(&ids)?;
                if !(en.0.is_finite() && en.1.is_finite()) {
                    return Err("«en» tiene medidas no válidas".into());
                }
                let ids = self.con_contenido(&ids.into_iter().collect());
                let c = ids.iter().filter_map(|i| self.caja(*i)).reduce(Caja::une).ok_or("no hay nada que mover")?;
                let habia = self.con_cajas();
                self.doc.cambia(&ids, |o| o.forma.mueve(en.0 - c.x0, en.1 - c.y1));
                let c = ids.iter().filter_map(|i| self.caja(*i)).reduce(Caja::une);
                self.avisa_de(json!({"caja": c.map(caja)}), ids, &habia)
            }
            Peticion::Ordena { modo, ids } => {
                self.hay(&ids)?;
                self.coloca_en_orden(modo, &ids.into_iter().collect());
                json!({})
            }
            Peticion::Mira { ids } => {
                self.hay(&ids)?;
                let c = ids.iter().filter_map(|i| self.caja(*i)).flat_map(|c| [(c.x0, c.y0), (c.x1, c.y1)]);
                match Caja::de_puntos(c) {
                    Some(c) => self.muestra(c),
                    None => self.inicio(cx),
                }
                json!({})
            }
            Peticion::Deshace {} => json!({"deshecho": self.doc.deshace()}),
            Peticion::Nueva { nombre } => {
                let ruta = self.para_cambiar(&nombre)?;
                // La que está abierta puede no haberse guardado aún.
                if ruta.exists() || self.ruta() == Some(&*ruta) {
                    return Err(format!("ya hay una pizarra «{nombre}»; ábrela con «abre» o elige otro nombre"));
                }
                std::fs::create_dir_all(archivo::carpeta()).map_err(|e| e.to_string())?;
                self.nueva_en(ruta.clone(), window, cx)?;
                return Ok(json!({"archivo": ruta}));
            }
            Peticion::Abre { nombre } => {
                let ruta = self.para_cambiar(&nombre)?;
                if !ruta.exists() {
                    let hay: Vec<_> = archivo::lista(&archivo::carpeta()).iter().map(|r| archivo::nombre(r)).collect();
                    return Err(format!("no hay ninguna pizarra «{nombre}»; hay: {}", hay.join(", ")));
                }
                self.abre(&ruta, window, cx);
                if self.ruta() != Some(&*ruta) {
                    return Err(self.aviso().unwrap_or("no se pudo abrir").into());
                }
                return Ok(json!({"archivo": ruta, "objetos": self.doc.objetos().len()}));
            }
            Peticion::Captura { .. } | Peticion::Exporta { .. } => return Err("esto no pasa por aquí".into()),
        };
        self.cambio(cx);
        Ok(r)
    }

    fn hay(&self, ids: &[Id]) -> Result<(), String> {
        ids.iter().find(|i| self.doc.objeto(**i).is_none()).map_or(Ok(()), |i| Err(format!("no hay ningún objeto {i}")))
    }

    fn exporta(&mut self, ids: Vec<Id>, oscuro: bool, editable: bool, window: &Window) -> Result<Encargo, String> {
        self.hay(&ids)?;
        self.prepara(window);
        let ids = self.con_contenido(&ids.into_iter().collect());
        if editable { self.copia(&ids) } else { self.imagen(&ids, oscuro, window) }
    }

    /// La respuesta, con lo que se lea peor en `ids` que cuando `habia`. Sin
    /// avisos, el agente no tiene que comprobar nada.
    fn avisa_de(&self, mut r: Value, ids: HashSet<Id>, habia: &[(Arc<Objeto>, Caja)]) -> Value {
        let v = pocos(&avisos(habia, &ids), avisos(&self.con_cajas(), &ids));
        if !v.is_empty() {
            r["avisos"] = v.into();
        }
        r
    }

    fn con_cajas(&self) -> Vec<(Arc<Objeto>, Caja)> {
        self.doc.objetos().iter().filter_map(|o| Some((o.clone(), o.forma.caja(self.medida(o))?))).collect()
    }

    /// Dónde está esa pizarra, si ahora se puede dejar la que hay abierta.
    fn para_cambiar(&self, nombre: &str) -> Result<std::path::PathBuf, String> {
        if self.ocupada() {
            return Err("alguien está escribiendo o dibujando en la pizarra; espera a que termine".into());
        }
        archivo::ruta_de(nombre)
    }
}

/// `[izquierda, abajo, derecha, arriba]`, con dos decimales.
fn caja(c: Caja) -> Value {
    [c.x0, c.y0, c.x1, c.y1].map(|n| (n * 100.0).round() / 100.0).to_vec().into()
}

/// Ancho y alto de textos y fórmulas, en tamaños de letra.
fn mide(f: &Forma, window: &Window) -> Option<(f64, f64)> {
    match f {
        Forma::Texto { texto, tam, .. } => Some(pinta::parte_texto(texto, *tam, window).1),
        Forma::Formula { latex, .. } => coloca(latex).ok().map(|l| (l.width, l.total_height())),
        _ => None,
    }
}
