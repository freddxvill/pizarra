//! La pizarra en pantalla: herramientas, ratón, teclado, edición y dibujo.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use gpui::{
    App, Bounds, Context, Entity, FocusHandle, Hsla, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Render,
    ScrollEvent, SharedString, Subscription, Task, Window, canvas, div, fill, outline, prelude::*, px, quad, size,
};
use nucleo::calculadora;
use nucleo::curva::Punto;
use nucleo::documento::{self, Caja, Documento, Encuadre, Forma, Id, Objeto, simplifica};
use nucleo::formula::{DisplayList, coloca};
use nucleo::grafica::{Grafica, compila_funciones};
use nucleo::natural;
use nucleo::orden::{self, Orden};
use nucleo::texto;
use nucleo::vista::Vista;

use crate::botones::Hace;
use crate::capa::{Capa, Falta};
use crate::entrada::{self, Entrada};
use crate::exporta::{self, Encargo};
use crate::medidor::{Escena, Medidor};
use crate::pinta::{Lienzo, Ventana};
use crate::tema::{self, rgb, rgba};
use crate::{agentes, archivo, barra, botones, capa, pinta, portapapeles};

/// Blanco suave: descansa la vista y las gráficas, en blanco puro, resaltan.
const FONDO: u32 = 0xf9f9f6;
const REALCE: u32 = 0x1971c2;
/// Píxeles por unidad en la vista inicial (100 %).
const ESCALA: f64 = 70.0;
/// Cuánto se puede alejar y acercar la pizarra.
const ZOOM: (f64, f64) = (0.1, 10.0);
/// Alcance de las asas de las esquinas y tamaño mínimo de una gráfica, en píxeles.
const ASA_PX: f64 = 12.0;
const GRAFICA_MIN_PX: (f64, f64) = (120.0, 80.0);
/// Grosor de lápiz y tamaños de letra al crear, en píxeles.
const GROSOR_PX: f64 = 2.5;
const TEXTO_PX: f64 = 20.0;
const FORMULA_PX: f64 = 26.0;
/// Distancia a la que un clic cuenta como encima de un objeto.
const ALCANCE_PX: f64 = 7.0;
/// Lo que se deja libre alrededor de una imagen para compartir, en unidades.
const MARGEN_IMAGEN: f64 = 0.4;
/// Trazos que se dibujan uno a uno mientras la capa se pone al día.
const SUELTOS_MAX: usize = 150;
const A_MEDIAS: &str = "Corrige lo que estás escribiendo, o pulsa Esc para descartarlo";
const NADA: &str = "Aún no hay nada que compartir";
/// Lado mayor de lo que se enseña a un agente: más grande, él la reduce al leerla.
const LADO_CAPTURA: f64 = 1600.0;
const AUTOGUARDADO: Duration = Duration::from_millis(1000);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Herramienta {
    Mover,
    Lapiz,
    Recta,
    Flecha,
    Rectangulo,
    Elipse,
    Texto,
    Ecuacion,
    Funcion,
    Borrador,
}

/// Las formas de dar la pizarra a otra persona.
#[derive(Clone, Copy, PartialEq)]
pub enum Comparte {
    Guarda,
    Portapapeles,
    Copia,
}

/// Lo que se está haciendo con el botón pulsado.
enum Gesto {
    Nada,
    Desplaza(Point<Pixels>),
    Traza(Vec<Punto>),
    Forma { de: Punto, a: Punto },
    Arrastra { de: Punto, a: Punto, ids: HashSet<Id> },
    /// Tira de una esquina de la gráfica; la opuesta, `fija`, no se mueve.
    Estira { fija: Punto, hacia: Punto, desfase: Punto },
    /// Mueve los ejes por dentro del cuadro.
    DesplazaDentro { antes: Point<Pixels> },
    Borra { ultimo: Punto, ids: HashSet<Id> },
}

#[derive(Clone, Copy, PartialEq)]
enum Tipo {
    Texto,
    Ecuacion,
    Funcion,
}

pub struct Editor {
    pub entrada: Entity<Entrada>,
    tipo: Tipo,
    en: Punto,
    tam: f64,
    /// El objeto que se está cambiando, si no es nuevo.
    sobre: Option<Id>,
    /// El cuadro donde se dibujan las funciones que se escriben.
    grafica: Option<Grafica>,
    /// La ecuación que había, como se abrió para editarla y en LaTeX.
    original: Option<(String, String)>,
    /// Se abrió en LaTeX porque no tiene otra forma de escribirse.
    en_latex: bool,
    /// Qué botones se ven, y qué hace el que está bajo el ratón.
    pub grupo: usize,
    pista: Option<SharedString>,
    /// Lo último que se entendió: no parpadea mientras se escribe.
    previa: Previa,
    error: Option<String>,
    _eventos: Subscription,
}

enum Previa {
    Vacia,
    /// Ya partido en líneas.
    Texto(String),
    Formula(Rc<DisplayList>),
    /// La gráfica tal como quedará.
    Funciones(Grafica, Rc<pinta::Curvas>),
}

impl Previa {
    /// En tamaños de letra.
    fn alto(&self) -> f64 {
        match self {
            Self::Texto(t) => texto::alto(t),
            Self::Formula(l) => l.total_height(),
            _ => texto::LINEA,
        }
    }
}

/// En la caja de escribir, que es de una línea, los saltos se ven así.
const SALTO: &str = "↵";
const FALTA: &str = "Rellena la casilla □ · Tab pasa a la siguiente";

impl Editor {
    /// Los botones que lleva: los de ecuaciones o, con `true`, los de funciones.
    pub fn botones(&self) -> Option<bool> {
        match self.tipo {
            Tipo::Texto => None,
            Tipo::Ecuacion => Some(false),
            Tipo::Funcion => Some(true),
        }
    }

    pub fn es_latex(&self, t: &str) -> bool {
        self.en_latex || natural::es_latex(t)
    }

    /// Lo que se guarda de lo escrito en `t`.
    fn latex(&self, t: &str) -> Result<String, String> {
        match &self.original {
            Some((escrito, latex)) if escrito.trim() == t => Ok(latex.clone()),
            _ if self.es_latex(t) => Ok(natural::con_casillas(t)),
            _ => natural::a_latex(t),
        }
    }

    pub fn con_error(&self) -> bool {
        self.error.is_some()
    }

    pub fn ayuda(&self, cx: &App) -> (SharedString, bool) {
        if let Some(p) = &self.pista {
            return (p.clone(), false);
        }
        if let Some(e) = &self.error {
            // Una casilla por rellenar no es un fallo.
            return (e.clone().into(), e.as_str() != FALTA);
        }
        let t = match self.tipo {
            Tipo::Texto => "Enter para terminar · Mayús+Enter para seguir debajo",
            Tipo::Ecuacion if self.es_latex(self.entrada.read(cx).texto()) => "LaTeX: \\frac{a}{b}, \\int_0^1 x^2 dx · Enter para terminar",
            Tipo::Ecuacion => "(x+1)/2 · x^2 · x_1 · raiz(x) · alfa · Tab: siguiente casilla · Enter para terminar",
            Tipo::Funcion => "2sen(x) · x^2/4 · Tab: siguiente casilla · Enter para terminar",
        };
        (t.into(), false)
    }
}

/// Lo ya calculado de un objeto; vale mientras el objeto sea el mismo.
struct Preparado {
    de: Arc<Objeto>,
    que: Que,
}

#[derive(Clone)]
enum Que {
    Formula(Rc<DisplayList>),
    /// Ya partido en líneas, y lo que ocupa.
    Texto(String, (f64, f64)),
    Funciones(Rc<pinta::Curvas>),
    Error(String),
}

impl Que {
    fn medida(&self) -> Option<(f64, f64)> {
        match self {
            Self::Formula(l) => Some((l.width, l.total_height())),
            Self::Texto(_, medida) => Some(*medida),
            Self::Funciones(_) => None,
            Self::Error(t) => Some((t.chars().count() as f64 * 0.6, 1.3)),
        }
    }
}

pub struct Pizarra {
    foco: FocusHandle,
    pub doc: Documento,
    pub vista: Vista,
    pub herramienta: Herramienta,
    pub color: u32,
    gesto: Gesto,
    seleccion: HashSet<Id>,
    pub editor: Option<Editor>,
    preparados: HashMap<Id, Preparado>,
    pub capa: Capa,
    reloj_capa: bool,
    ruta: Option<PathBuf>,
    /// Fecha del archivo la última vez que se leyó o escribió.
    sello: Option<SystemTime>,
    guardado: u64,
    autoguardado: Option<Task<()>>,
    lista: Option<Vec<PathBuf>>,
    menu_orden: bool,
    menu_compartir: bool,
    menu_agentes: bool,
    /// Cómo está cada agente, la última vez que se miró.
    agentes: Vec<(&'static str, agentes::Estado)>,
    conectando: bool,
    /// Lo que se comparte: solo lo seleccionado, si lo hay, y con qué fondo.
    solo_elegidos: bool,
    imagen_oscura: bool,
    /// El menú de herramientas siempre a la vista; si no, solo mientras `menu_abierto`.
    menu_fijo: bool,
    menu_abierto: bool,
    aviso: Option<barra::Aviso>,
    /// Ya se impidió cerrar una vez desde el último cambio o clic.
    cierre_avisado: bool,
    medidor: Option<Medidor>,
}

impl Pizarra {
    pub fn new(ruta: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let foco = cx.focus_handle();
        window.focus(&foco, cx);
        let yo = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| yo.update(cx, |p, cx| p.puede_cerrar(window, cx)).unwrap_or(true));
        tema::pon(archivo::modo_oscuro());
        let mut p = Self {
            foco,
            doc: Documento::default(),
            vista: Vista::new((0.0, 0.0), ESCALA, 1200.0, 690.0),
            herramienta: Herramienta::Mover,
            color: barra::COLORES[0],
            gesto: Gesto::Nada,
            seleccion: HashSet::new(),
            editor: None,
            preparados: HashMap::new(),
            capa: Capa::default(),
            reloj_capa: false,
            ruta: None,
            sello: None,
            guardado: 0,
            autoguardado: None,
            lista: None,
            menu_orden: false,
            menu_compartir: false,
            menu_agentes: false,
            agentes: Vec::new(),
            conectando: false,
            solo_elegidos: true,
            imagen_oscura: false,
            menu_fijo: archivo::menu_fijo(),
            menu_abierto: false,
            aviso: None,
            cierre_avisado: false,
            medidor: None,
        };
        if let Some(r) = ruta {
            // Un nombre que aún no existe es una pizarra nueva en ese lugar.
            if r.exists() { p.abre(&r, window, cx) } else { p.ruta = Some(r) }
        }
        p
    }

    /// Con algo a medias o sin poder guardar avisa; al insistir, cierra.
    fn puede_cerrar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let insiste = std::mem::replace(&mut self.cierre_avisado, true);
        if !self.cierra_editor(window, cx) {
            return insiste;
        }
        self.guarda(true, cx);
        if self.sin_guardar() && !insiste {
            let motivo = self.aviso().unwrap_or("No se pudo guardar").to_string();
            self.avisa(format!("{motivo} · Cierra otra vez para salir sin guardar"), true, cx);
        }
        insiste || !self.sin_guardar()
    }

    // ---- archivo ----

    pub fn ruta(&self) -> Option<&Path> {
        self.ruta.as_deref()
    }

    pub fn sin_guardar(&self) -> bool {
        self.doc.estado() != self.guardado
    }

    pub fn cambio(&mut self, cx: &mut Context<Self>) {
        self.cierre_avisado = false;
        let doc = &self.doc;
        self.seleccion.retain(|id| doc.objeto(*id).is_some());
        if self.medidor.is_none() {
            // Al reemplazar la tarea se cancela la anterior: guarda cuando hay calma.
            self.autoguardado = Some(cx.spawn(async move |yo, cx| {
                cx.background_executor().timer(AUTOGUARDADO).await;
                yo.update(cx, |p, cx| p.guarda(false, cx)).ok();
            }));
        }
        cx.notify();
    }

    /// `siempre` escribe también si solo cambió lo que se estaba mirando.
    pub fn guarda(&mut self, siempre: bool, cx: &mut Context<Self>) {
        if !self.sin_guardar() && !(siempre && self.ruta.as_ref().is_some_and(|r| r.exists())) {
            return;
        }
        let carpeta = archivo::carpeta();
        let mut ruta = match &self.ruta {
            Some(r) => r.clone(),
            None => {
                if let Err(e) = std::fs::create_dir_all(&carpeta) {
                    self.avisa(format!("No se pudo crear {}: {e}", carpeta.display()), true, cx);
                    return;
                }
                archivo::ruta_libre(&carpeta)
            }
        };
        // Otro programa lo cambió: no se pisa, se guarda aparte.
        if self.ruta.is_some() && archivo::fecha(&ruta).is_some_and(|f| Some(f) != self.sello) {
            if !self.sin_guardar() {
                return;
            }
            let libre = archivo::ruta_libre(ruta.parent().unwrap_or(&carpeta));
            self.avisa(format!("«{}» cambió fuera de Pizarra; tu versión se guarda en «{}»", archivo::nombre(&ruta), archivo::nombre(&libre)), true, cx);
            ruta = libre;
        }
        let texto = self.doc.a_json(self.encuadre());
        match documento::guarda(&ruta, &texto) {
            Ok(()) => {
                self.guardado = self.doc.estado();
                self.sello = archivo::fecha(&ruta);
                self.ruta = Some(ruta);
            }
            Err(e) => self.avisa(format!("No se pudo guardar «{}»: {e}", archivo::nombre(&ruta)), true, cx),
        }
        cx.notify();
    }

    pub fn abre(&mut self, ruta: &Path, window: &mut Window, cx: &mut Context<Self>) {
        self.cierra_menus();
        if !self.cierra_editor(window, cx) {
            return;
        }
        self.guarda(true, cx);
        if self.sin_guardar() {
            return;
        }
        let leido = std::fs::read_to_string(ruta).map_err(|e| e.to_string()).and_then(|t| Documento::de_json(&t));
        match leido {
            Ok((doc, encuadre)) => {
                self.reinicia(doc, Some(ruta.to_path_buf()));
                if let Some(e) = encuadre {
                    self.vista = Vista::new(e.centro, e.escala.clamp(ESCALA * ZOOM.0, ESCALA * ZOOM.1), self.vista.ancho, self.vista.alto);
                }
            }
            Err(e) => self.avisa(format!("No se pudo abrir «{}»: {e}", archivo::nombre(ruta)), true, cx),
        }
        cx.notify();
    }

    pub fn nueva(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.cierra_menus();
        if !self.cierra_editor(window, cx) {
            return;
        }
        self.guarda(true, cx);
        if !self.sin_guardar() {
            self.reinicia(Documento::default(), None);
            self.vista = Vista::new((0.0, 0.0), ESCALA, self.vista.ancho, self.vista.alto);
        }
        cx.notify();
    }

    /// Como `nueva`, con nombre desde el principio.
    pub fn nueva_en(&mut self, ruta: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        self.nueva(window, cx);
        if self.sin_guardar() || self.ruta.is_some() {
            return Err(self.aviso().unwrap_or("no se pudo guardar la pizarra abierta").into());
        }
        self.ruta = Some(ruta);
        Ok(())
    }

    fn reinicia(&mut self, doc: Documento, ruta: Option<PathBuf>) {
        self.guardado = doc.estado();
        self.doc = doc;
        self.sello = ruta.as_deref().and_then(archivo::fecha);
        self.ruta = ruta;
        self.autoguardado = None;
        self.seleccion.clear();
        self.preparados.clear();
        self.gesto = Gesto::Nada;
        self.aviso = None;
    }

    pub fn menu_fijo(&self) -> bool {
        self.menu_fijo
    }

    pub fn menu_a_la_vista(&self) -> bool {
        self.menu_fijo || self.menu_abierto
    }

    /// Oculta el menú de herramientas o lo deja siempre a la vista, y lo
    /// recuerda para la próxima vez.
    pub fn fija_menu(&mut self, cx: &mut Context<Self>) {
        self.menu_fijo = !self.menu_fijo;
        self.menu_abierto = false;
        archivo::recuerda("menu_fijo", self.menu_fijo);
        cx.notify();
    }

    /// De claro a oscuro o al revés, y lo recuerda. La pizarra no cambia: solo
    /// cómo se ve.
    pub fn cambia_modo(&mut self, cx: &mut Context<Self>) {
        tema::pon(!tema::oscuro());
        archivo::recuerda("modo_oscuro", tema::oscuro());
        cx.notify();
    }

    /// Lo abre hasta que se elija algo.
    pub fn despliega_menu(&mut self, cx: &mut Context<Self>) {
        self.cierra_menus();
        self.menu_abierto = true;
        cx.notify();
    }

    /// Dice si había alguno abierto.
    fn cierra_menus(&mut self) -> bool {
        self.lista.take().is_some() | [&mut self.menu_orden, &mut self.menu_compartir, &mut self.menu_agentes, &mut self.menu_abierto].into_iter().fold(false, |habia, m| std::mem::take(m) | habia)
    }

    pub fn alterna_orden(&mut self, cx: &mut Context<Self>) {
        let abre = !self.menu_orden;
        self.cierra_menus();
        self.menu_orden = abre;
        cx.notify();
    }

    pub fn alterna_compartir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let abre = !self.menu_compartir;
        self.cierra_menus();
        // Lo que se esté escribiendo también se comparte.
        self.menu_compartir = abre && self.cierra_editor(window, cx);
        self.solo_elegidos = true;
        cx.notify();
    }

    pub fn alterna_agentes(&mut self, cx: &mut Context<Self>) {
        let abre = !self.menu_agentes;
        self.cierra_menus();
        if abre {
            self.agentes = agentes::estados();
        }
        self.menu_agentes = abre;
        cx.notify();
    }

    /// La primera vez, si hay algún agente que aún no conoce la pizarra, lo enseña.
    pub fn ofrece_agentes(&mut self, cx: &mut Context<Self>) {
        if !archivo::agentes_ofrecidos() && agentes::estados().iter().any(|(_, e)| *e == agentes::Estado::SinConectar) {
            archivo::recuerda("agentes_ofrecidos", true);
            self.alterna_agentes(cx);
        }
    }

    pub fn agentes(&self) -> &[(&'static str, agentes::Estado)] {
        &self.agentes
    }

    pub fn conectando(&self) -> bool {
        self.conectando
    }

    pub fn conecta_agentes(&mut self, cx: &mut Context<Self>) {
        self.conectando = true;
        cx.notify();
        cx.spawn(async move |yo, cx| {
            let hecho = cx.background_spawn(async { agentes::conecta() }).await;
            yo.update(cx, |p, cx| {
                p.conectando = false;
                match hecho {
                    Ok(v) => p.agentes = v,
                    Err(e) => return p.avisa(e, true, cx),
                }
                let con: Vec<_> = p.agentes.iter().filter(|(_, e)| *e == agentes::Estado::Conectado).map(|a| a.0).collect();
                if !con.is_empty() {
                    p.avisa(format!("Conectado con {} · Abre una sesión nueva para que vea la pizarra", con.join(", ")), false, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn solo_elegidos(&self) -> bool {
        self.solo_elegidos && !self.seleccion.is_empty()
    }

    pub fn alterna_solo_elegidos(&mut self, cx: &mut Context<Self>) {
        self.solo_elegidos = !self.solo_elegidos;
        cx.notify();
    }

    pub fn imagen_oscura(&self) -> bool {
        self.imagen_oscura
    }

    pub fn alterna_imagen_oscura(&mut self, cx: &mut Context<Self>) {
        self.imagen_oscura = !self.imagen_oscura;
        cx.notify();
    }

    pub fn comparte(&mut self, como: Comparte, window: &mut Window, cx: &mut Context<Self>) {
        self.cierra_menus();
        self.prepara(window);
        let ids = if self.solo_elegidos() { self.con_contenido(&self.seleccion) } else { HashSet::new() };
        let encargo = if como == Comparte::Copia { self.copia(&ids) } else { self.imagen(&ids, self.imagen_oscura, window) };
        let encargo = match encargo {
            Ok(e) => e,
            Err(e) => return self.avisa(e, true, cx),
        };
        self.avisa(if como == Comparte::Copia { "Guardando la copia…" } else { "Preparando la imagen…" }, false, cx);
        cx.spawn(async move |yo, cx| {
            let hecho = cx
                .background_spawn(async move {
                    if como == Comparte::Portapapeles {
                        return encargo.que.png().map(|p| (None, Some(p.datos), p.reducida));
                    }
                    encargo.guarda().map(|(ruta, reducida)| (Some(ruta), None, reducida))
                })
                .await;
            yo.update(cx, |p, cx| {
                let (ruta, datos, reducida) = match hecho {
                    Ok(h) => h,
                    Err(e) => return p.avisa(e, true, cx),
                };
                let mut t = match &ruta {
                    Some(r) => format!("Guardada en {}", archivo::corta(r)),
                    None => format!("Imagen copiada: pégala con {}+V", barra::CTRL),
                };
                if reducida {
                    t += " · Es muy grande y sale reducida";
                }
                if let Some(Err(e)) = datos.map(|d| portapapeles::pon(d, cx)) {
                    return p.avisa(e, true, cx);
                }
                p.avisa(t, false, cx);
                if let Some(a) = &mut p.aviso {
                    a.carpeta = ruta.and_then(|r| Some(r.parent()?.to_path_buf()));
                }
            })
            .ok();
        })
        .detach();
    }

    pub fn abre_carpeta(&mut self, cx: &mut Context<Self>) {
        if let Some(c) = self.aviso.take().and_then(|a| a.carpeta) {
            cx.open_with_system(&c);
        }
        cx.notify();
    }

    /// Con qué nombre se comparte.
    fn titulo(&self) -> String {
        self.ruta().map_or("Pizarra".into(), archivo::nombre)
    }

    /// Una copia de `ids` o, sin ellos, de toda la pizarra.
    pub fn copia(&self, ids: &HashSet<Id>) -> Result<Encargo, String> {
        if self.doc.objetos().is_empty() {
            return Err(NADA.into());
        }
        let doc = if ids.is_empty() { self.doc.clone() } else { self.doc.solo(ids) };
        Ok(Encargo { nombre: self.titulo(), que: exporta::Que::Copia(doc.a_json(self.encuadre())) })
    }

    /// Una imagen de `ids` o, sin ellos, de toda la pizarra: también lo que no
    /// se ve ahora, y sin nada de la ventana. Todo tiene que estar preparado.
    pub fn imagen(&self, ids: &HashSet<Id>, oscuro: bool, window: &Window) -> Result<Encargo, String> {
        let objetos: Vec<_> = self.doc.objetos().iter().filter(|o| ids.is_empty() || ids.contains(&o.id)).collect();
        let c = objetos.iter().filter_map(|o| o.forma.caja(self.medida(o))).reduce(Caja::une).ok_or(NADA)?.crece(MARGEN_IMAGEN);
        let (ancho, alto) = ((c.x1 - c.x0) * ESCALA, (c.y1 - c.y0) * ESCALA);
        let v = Vista::new(((c.x0 + c.x1) / 2.0, (c.y0 + c.y1) / 2.0), ESCALA, ancho, alto);
        Ok(Encargo { nombre: self.titulo(), que: self.dibuja(objetos, v, oscuro, exporta::NITIDEZ, window) })
    }

    /// Lo que se ve ahora de la pizarra, sin los menús: para que un agente
    /// revise su dibujo, aunque la ventana esté tapada o minimizada.
    pub fn lo_que_se_ve(&mut self, window: &Window) -> exporta::Que {
        self.prepara(window);
        let v = self.vista;
        let ve = Caja::de_puntos([v.a_mundo(0.0, 0.0), v.a_mundo(v.ancho, v.alto)]).expect("dos puntos");
        let objetos = self.doc.objetos().iter().filter(|o| o.forma.caja(self.medida(o)).is_some_and(|c| c.corta(&ve))).collect();
        let nitidez = (LADO_CAPTURA / v.ancho.max(v.alto)).min(window.scale_factor() as f64);
        self.dibuja(objetos, v, tema::oscuro(), nitidez, window)
    }

    fn dibuja(&self, objetos: Vec<&Arc<Objeto>>, v: Vista, oscuro: bool, nitidez: f64, window: &Window) -> exporta::Que {
        let (ancho, alto) = (v.ancho, v.alto);
        let mide = |t: &str| pinta::ancho_texto(t, window);
        let svg = tema::con(oscuro, || {
            let mut q = Cuadro::new(v);
            for o in objetos {
                let color = tono(o.color, false);
                if !q.agrega(o, self.preparados.get(&o.id).map(|p| p.que.clone()), color) {
                    q.lineas.push((o.forma.camino(), pinta::ancho_visible(o.forma.grosor().unwrap_or(0.0), &v), color));
                }
            }
            let mut z = exporta::Imagen::new(ancho, alto, rgb(FONDO).into(), pinta::familia(window), &mide);
            q.pinta_graficas(Point::default(), &mut z);
            q.pinta_lo_demas(Point::default(), &mut z);
            z.termina()
        });
        exporta::Que::Imagen { svg, ancho, alto, nitidez }
    }

    fn encuadre(&self) -> Encuadre {
        Encuadre { centro: self.vista.centro, escala: self.vista.escala }
    }

    pub fn alterna_lista(&mut self, cx: &mut Context<Self>) {
        let abre = self.lista.is_none();
        self.cierra_menus();
        if abre {
            self.guarda(false, cx);
            self.lista = Some(archivo::lista(&archivo::carpeta()));
        }
        cx.notify();
    }

    fn avisa(&mut self, t: impl Into<SharedString>, malo: bool, cx: &mut Context<Self>) {
        self.aviso = Some(barra::Aviso { texto: t.into(), malo, carpeta: None });
        cx.notify();
    }

    pub fn aviso(&self) -> Option<&str> {
        self.aviso.as_ref().map(|a| a.texto.as_ref())
    }

    // ---- vista y orden ----

    /// Zoom de la pizarra respecto a la vista inicial.
    pub fn zoom(&self) -> f64 {
        self.vista.escala / ESCALA
    }

    /// Vuelve a la vista inicial.
    pub fn inicio(&mut self, cx: &mut Context<Self>) {
        self.vista = Vista::new((0.0, 0.0), ESCALA, self.vista.ancho, self.vista.alto);
        cx.notify();
    }

    fn acerca(&mut self, x: f64, y: f64, factor: f64) {
        let nueva = (self.vista.escala * factor).clamp(ESCALA * ZOOM.0, ESCALA * ZOOM.1);
        self.vista.zoom_en(x, y, nueva / self.vista.escala);
    }

    pub fn acerca_centro(&mut self, factor: f64, cx: &mut Context<Self>) {
        self.acerca(self.vista.ancho / 2.0, self.vista.alto / 2.0, factor);
        cx.notify();
    }

    /// Coloca lo seleccionado o, si no hay varios objetos, toda la pizarra.
    pub fn ordena(&mut self, orden: Orden, cx: &mut Context<Self>) {
        self.menu_orden = false;
        let ids = if self.seleccion.len() < 2 { HashSet::new() } else { self.seleccion.clone() };
        let antes = self.doc.estado();
        self.coloca_en_orden(orden, &ids);
        if self.doc.estado() != antes {
            self.cambio(cx);
        }
        cx.notify();
    }

    /// Ordena `ids` donde están o, si no hay ninguno, todo desde el inicio.
    pub fn coloca_en_orden(&mut self, orden: Orden, ids: &HashSet<Id>) {
        let todo = ids.is_empty();
        let ids = self.con_contenido(ids);
        let v: Vec<_> = self.doc.objetos().iter().filter(|o| todo || ids.contains(&o.id)).filter_map(|o| Some((o.clone(), o.forma.caja(self.medida(o))?))).collect();
        let esquina = Caja::de_puntos(v.iter().flat_map(|(_, c)| [(c.x0, c.y0), (c.x1, c.y1)])).map(|c| (c.x0, c.y1));
        let mut m = orden::ordena(&v, orden, esquina.filter(|_| !todo).unwrap_or(orden::INICIO));
        m.retain(|_, d| d.0.hypot(d.1) > 1e-9);
        self.doc.cambia(&m.keys().copied().collect(), |o| o.forma.mueve(m[&o.id].0, m[&o.id].1));
        if todo {
            self.vista = Vista::new((0.0, 0.0), ESCALA, self.vista.ancho, self.vista.alto);
        }
    }

    pub fn caja(&self, id: Id) -> Option<Caja> {
        self.doc.objeto(id).and_then(|o| o.forma.caja(self.medida(o)))
    }

    /// Los objetos de `ids`, sus grupos y lo que hay dentro de sus gráficas.
    pub fn con_contenido(&self, ids: &HashSet<Id>) -> HashSet<Id> {
        self.doc.con_contenido(ids, |o| self.medida(o))
    }

    pub fn elegidos(&self) -> Vec<Id> {
        self.seleccion.iter().copied().collect()
    }

    /// ¿Hay alguien dibujando o escribiendo ahora mismo?
    pub fn ocupada(&self) -> bool {
        self.editor.is_some() || !matches!(self.gesto, Gesto::Nada)
    }

    /// Lleva la vista a `c` si no se ve entera. Prefiere dejarla en la pizarra
    /// de la derecha, con la anterior todavía a la vista.
    pub fn muestra(&mut self, c: Caja) {
        let se_ve = |v: &Vista| Caja::de_puntos([v.a_mundo(8.0, 8.0), v.a_mundo(v.ancho - 8.0, v.alto - 8.0)]).is_some_and(|q| q.encierra(&c));
        if se_ve(&self.vista) {
            return;
        }
        let n = ((c.x0 - orden::INICIO.0 + 1e-6) / orden::PIZARRA.0).floor();
        let lado = |k: f64| Vista::new((k * orden::PIZARRA.0, 0.0), ESCALA, self.vista.ancho, self.vista.alto);
        let cabe = ((self.vista.ancho - 40.0) / (c.x1 - c.x0)).min((self.vista.alto - 40.0) / (c.y1 - c.y0)).clamp(ESCALA * ZOOM.0, ESCALA);
        let centrada = Vista::new(((c.x0 + c.x1) / 2.0, (c.y0 + c.y1) / 2.0), cabe, self.vista.ancho, self.vista.alto);
        // Si no encaja en ese reparto, lo justo para que quepa pegada a la derecha.
        let pegada = Vista::new((c.x1 + 0.3 - self.vista.ancho / 2.0 / ESCALA, 0.0), ESCALA, self.vista.ancho, self.vista.alto);
        self.vista = [lado((n - 1.0).max(0.0)), pegada, lado(n)].into_iter().find(se_ve).unwrap_or(centrada);
    }

    // ---- gráfica seleccionada ----

    fn grafica_elegida(&self) -> Option<(&Arc<Objeto>, &Grafica)> {
        let id = self.seleccion.iter().next().filter(|_| self.seleccion.len() == 1 && self.editor.is_none())?;
        let o = self.doc.objeto(*id)?;
        if let Forma::Grafica(g) = &o.forma { Some((o, g)) } else { None }
    }

    pub fn ajusta_grafica(&mut self, f: impl Fn(&mut Grafica), cx: &mut Context<Self>) {
        let Some(id) = self.grafica_elegida().map(|(o, _)| o.id) else { return };
        let antes = self.doc.estado();
        self.doc.ajusta(id, |o| {
            if let Forma::Grafica(g) = &mut o.forma {
                f(g);
            }
        });
        if self.doc.estado() != antes {
            self.cambio(cx);
        }
    }

    pub fn acerca_grafica(&mut self, factor: f64, cx: &mut Context<Self>) {
        self.ajusta_grafica(|g| zoom_dentro(g, (g.ancho / 2.0, g.alto / 2.0), factor), cx);
    }

    pub fn edita_grafica(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(o) = self.grafica_elegida().map(|(o, _)| o.clone()) {
            self.edita_objeto(&o, window, cx);
        }
    }

    /// La gráfica seleccionada, si `p` está dentro, y dónde: en unidades de la
    /// pizarra desde su esquina superior izquierda.
    fn dentro_de_elegida(&self, p: Punto) -> Option<Punto> {
        let g = self.grafica_elegida()?.1;
        g.caja().contiene(p).then(|| (p.0 - g.en.0, g.en.1 - p.1))
    }

    /// La esquina bajo `p`, como el gesto que tira de ella.
    fn asa(&self, p: Punto) -> Option<Gesto> {
        let c = self.grafica_elegida()?.1.caja();
        let esquinas = [(c.x0, c.y0, c.x1, c.y1), (c.x1, c.y0, c.x0, c.y1), (c.x0, c.y1, c.x1, c.y0), (c.x1, c.y1, c.x0, c.y0)];
        let (x, y, fx, fy) = esquinas.into_iter().find(|e| (e.0 - p.0).abs().max((e.1 - p.1).abs()) <= self.px(ASA_PX))?;
        Some(Gesto::Estira { fija: (fx, fy), hacia: ((x - fx).signum(), (y - fy).signum()), desfase: (x - p.0, y - p.1) })
    }

    // ---- edición ----

    pub fn deshace(&mut self, cx: &mut Context<Self>) {
        if self.doc.deshace() {
            self.cambio(cx);
        }
    }

    pub fn rehace(&mut self, cx: &mut Context<Self>) {
        if self.doc.rehace() {
            self.cambio(cx);
        }
    }

    pub fn elige_herramienta(&mut self, h: Herramienta, window: &mut Window, cx: &mut Context<Self>) {
        if !self.cierra_editor(window, cx) {
            return;
        }
        self.herramienta = h;
        self.menu_abierto = false;
        self.gesto = Gesto::Nada;
        if h != Herramienta::Mover {
            self.seleccion.clear();
        }
        cx.notify();
    }

    /// Con algo seleccionado, además lo pinta de ese color.
    pub fn elige_color(&mut self, c: u32, cx: &mut Context<Self>) {
        self.color = c;
        self.menu_abierto = false;
        let antes = self.doc.estado();
        self.doc.cambia(&self.seleccion, |o| o.color = c);
        if self.doc.estado() != antes {
            self.cambio(cx);
        }
        cx.notify();
    }

    fn edita_objeto(&mut self, o: &Objeto, window: &mut Window, cx: &mut Context<Self>) {
        let mut en_latex = false;
        let (tipo, en, tam, texto, grafica) = match &o.forma {
            Forma::Texto { en, tam, texto } => (Tipo::Texto, *en, *tam, texto.replace('\n', SALTO), None),
            Forma::Formula { en, tam, latex } => {
                let facil = natural::de_latex(latex);
                en_latex = facil.is_none();
                (Tipo::Ecuacion, *en, *tam, facil.unwrap_or_else(|| latex.replace('\n', " ")), None)
            }
            Forma::Grafica(g) => (Tipo::Funcion, g.en, 0.0, g.texto(), Some(g.clone())),
            _ => return,
        };
        self.seleccion.clear();
        self.edita(tipo, en, tam, grafica, Some(o.id), texto.clone(), window, cx);
        if let (Some(e), Forma::Formula { latex, .. }) = (&mut self.editor, &o.forma) {
            e.en_latex = en_latex;
            e.original = Some((texto, latex.clone()));
            self.renueva_previa(window, cx);
        }
    }

    /// Una gráfica nueva con la esquina en `p`, corrida lo justo para que quepa
    /// en la ventana sin que la tape la caja de escribir.
    fn nueva_grafica(&mut self, p: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (w, h) = (pinta::GRAFICA_PX, pinta::GRAFICA_PX * 2.0 / 3.0);
        let x = (f32::from(p.x) as f64).min(self.vista.ancho - w - 10.0).max(10.0);
        // Abajo están los botones del zoom, que no deben tapar la esquina. Y si los
        // de escribir no caben a un lado, hay que dejarles sitio debajo.
        let (cw, ch) = botones::caja(true);
        let al_lado = x + w + cw + 20.0 <= self.vista.ancho || x - cw - 18.0 >= 0.0;
        let debajo = if al_lado { 75.0 } else { ch + 18.0 };
        let y = (f32::from(p.y) as f64).min(self.vista.alto - h - debajo).max(10.0);
        let en = self.vista.a_mundo(x, y);
        self.edita(Tipo::Funcion, en, 0.0, Some(Grafica::new(en, self.px(w), Vec::new())), None, String::new(), window, cx);
    }

    #[allow(clippy::too_many_arguments)]
    fn edita(&mut self, tipo: Tipo, en: Punto, tam: f64, grafica: Option<Grafica>, sobre: Option<Id>, texto: String, window: &mut Window, cx: &mut Context<Self>) {
        let entrada = cx.new(|cx| Entrada::new(texto, tipo != Tipo::Texto, cx));
        window.focus(&entrada.read(cx).foco.clone(), cx);
        let eventos = cx.subscribe_in(&entrada, window, |p, _, ev, window, cx| match ev {
            entrada::Evento::Cambia => {
                if let Some(e) = &mut p.editor {
                    e.pista = None;
                }
                p.renueva_previa(window, cx);
                cx.notify();
            }
            entrada::Evento::Confirma => {
                if !p.confirma(window, cx)
                    && let Some(e) = &p.editor
                {
                    e.entrada.clone().update(cx, |e, cx| e.a_la_casilla(cx));
                }
            }
            entrada::Evento::Sigue => p.sigue_debajo(window, cx),
            entrada::Evento::Cancela => p.quita_editor(window, cx),
        });
        self.editor = Some(Editor { entrada, tipo, en, tam, sobre, grafica, original: None, en_latex: false, grupo: 0, pista: None, previa: Previa::Vacia, error: None, _eventos: eventos });
        self.renueva_previa(window, cx);
        cx.notify();
    }

    /// Un botón de la caja de escribir. Después se sigue escribiendo.
    pub fn pulsa_boton(&mut self, pone: &str, hace: Hace, window: &mut Window, cx: &mut Context<Self>) {
        let Some(e) = &self.editor else { return };
        let entrada = e.entrada.clone();
        let latex = e.es_latex(entrada.read(cx).texto());
        window.focus(&entrada.read(cx).foco.clone(), cx);
        let funcion = e.tipo == Tipo::Funcion;
        entrada.update(cx, |n, cx| match hace {
            Hace::Borra => n.borra(false, cx),
            Hace::Sigue => n.salta(false, cx),
            Hace::Otra => n.cambia(|t, _| calculadora::otra(t), cx),
            Hace::Ejemplo => n.cambia(|t, _| calculadora::ejemplo(t, pone, botones::ejemplos()), cx),
            Hace::Pone if funcion => n.cambia(|t, sel| calculadora::pone(t, sel, pone), cx),
            Hace::Pone => n.cambia(|t, sel| natural::inserta(t, sel, pone, latex), cx),
        });
    }

    pub fn elige_grupo(&mut self, n: usize, cx: &mut Context<Self>) {
        if let Some(e) = &mut self.editor {
            (e.grupo, e.pista) = (n, None);
        }
        cx.notify();
    }

    pub fn pon_pista(&mut self, pista: &SharedString, dentro: bool, cx: &mut Context<Self>) {
        if let Some(e) = &mut self.editor {
            if dentro {
                e.pista = Some(pista.clone());
            } else if e.pista.as_ref() == Some(pista) {
                e.pista = None;
            }
        }
        cx.notify();
    }

    fn renueva_previa(&mut self, window: &Window, cx: &App) {
        let Some(e) = &mut self.editor else { return };
        let t = e.entrada.read(cx).texto().trim();
        // Vaciado, ya no queda LaTeX que respetar.
        e.en_latex &= !t.is_empty();
        let nueva = match e.tipo {
            _ if t.is_empty() => Ok(Previa::Vacia),
            Tipo::Texto => Ok(Previa::Texto(pinta::parte_texto(&t.replace(SALTO, "\n"), e.tam, window).0)),
            Tipo::Ecuacion => e.latex(t).and_then(|t| coloca(&t)).map(|l| Previa::Formula(l.into())),
            Tipo::Funcion if t.contains('□') => Err(FALTA.into()),
            Tipo::Funcion => compila_funciones(t).map_err(|e| e.to_string()).map(|v| {
                let (textos, f): (Vec<String>, Vec<_>) = v.into_iter().unzip();
                let g = e.grafica.as_ref().map_or_else(|| Grafica::new(e.en, 6.0, textos.clone()), |g| g.con_funciones(textos.clone(), &f));
                let rotulos = pinta::rotulos(&g);
                Previa::Funciones(g, pinta::Curvas { f, rotulos }.into())
            }),
        };
        match nueva {
            Ok(p) => (e.previa, e.error) = (p, None),
            Err(m) => e.error = Some(m),
        }
    }

    /// Termina de editar. Con un error dentro no hace nada y devuelve `false`.
    fn confirma(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.renueva_previa(window, cx);
        let Some(e) = &self.editor else { return true };
        if e.error.is_some() {
            return false;
        }
        let mut t = e.entrada.read(cx).texto().trim().to_string();
        if e.tipo == Tipo::Texto {
            t = t.replace(SALTO, "\n");
        } else if e.tipo == Tipo::Ecuacion && !t.is_empty() {
            let Ok(l) = e.latex(&t) else { return false };
            t = l;
        }
        let (en, tam) = (e.en, e.tam);
        let grafica = if let Previa::Funciones(g, c) = &e.previa { Some((g.clone(), c.clone())) } else { None };
        let mut creada = None;
        let antes = self.doc.estado();
        match (e.sobre, t.is_empty()) {
            (None, true) => {}
            // Dejarlo vacío es borrarlo.
            (Some(id), true) => {
                self.doc.borra(&HashSet::from([id]));
            }
            (Some(id), false) => self.doc.cambia(&HashSet::from([id]), |o| match &mut o.forma {
                Forma::Texto { texto: s, .. } | Forma::Formula { latex: s, .. } => *s = t.clone(),
                // Sobre la gráfica como esté ahora: pudo moverla el agente.
                Forma::Grafica(g) => {
                    if let Some((n, c)) = &grafica {
                        *g = g.con_funciones(n.funciones.clone(), &c.f);
                    }
                }
                _ => {}
            }),
            (None, false) => {
                let forma = match (e.tipo, grafica) {
                    (Tipo::Funcion, Some((g, _))) => Forma::Grafica(g),
                    (Tipo::Ecuacion, _) => Forma::Formula { en, tam, latex: t },
                    _ => Forma::Texto { en, tam, texto: t },
                };
                let es_grafica = matches!(forma, Forma::Grafica(_));
                creada = Some(self.doc.agrega(self.color, forma)).filter(|_| es_grafica);
            }
        }
        self.quita_editor(window, cx);
        if self.doc.estado() != antes {
            self.cambio(cx);
        }
        if let Some(id) = creada {
            // Lo siguiente suele ser moverla, estirarla o acercarla.
            self.herramienta = Herramienta::Mover;
            self.seleccion = HashSet::from([id]);
        }
        true
    }

    /// Termina y abre otra línea debajo; si la pizarra se acaba, en la de al lado.
    fn sigue_debajo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(e) = &self.editor else { return };
        let (tipo, en, tam) = (e.tipo, e.en, e.tam);
        let alto = if matches!(e.previa, Previa::Texto(_) | Previa::Formula(_)) { e.previa.alto() } else { 0.0 };
        if !self.confirma(window, cx) || alto == 0.0 {
            return;
        }
        let fondo = orden::INICIO.1 - orden::PIZARRA.1;
        let mut nuevo = (en.0, en.1 - (alto + 0.5) * tam);
        if en.1 > fondo && nuevo.1 - texto::LINEA * tam < fondo {
            nuevo = (en.0 + orden::PIZARRA.0, orden::INICIO.1);
        }
        if self.vista.a_pantalla(nuevo.0, nuevo.1).0 > self.vista.ancho - 200.0 {
            self.vista.centro.0 += orden::PIZARRA.0;
        }
        self.edita(tipo, nuevo, tam, None, None, String::new(), window, cx);
    }

    fn quita_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editor = None;
        if self.aviso() == Some(A_MEDIAS) {
            self.aviso = None;
        }
        window.focus(&self.foco, cx);
        cx.notify();
    }

    /// Al ir a otra cosa: termina la edición. Con un error dentro la deja
    /// abierta, avisa y devuelve `false`, para no perder lo escrito.
    fn cierra_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let bien = self.confirma(window, cx);
        if !bien {
            self.avisa(A_MEDIAS, true, cx);
        }
        bien
    }

    pub fn borra_seleccion(&mut self, cx: &mut Context<Self>) {
        if self.doc.borra(&self.seleccion) > 0 {
            self.cambio(cx);
        }
    }

    // ---- ratón y teclado ----

    fn mundo(&self, p: Point<Pixels>) -> Punto {
        self.vista.a_mundo(f32::from(p.x) as f64, f32::from(p.y) as f64)
    }

    fn px(&self, n: f64) -> f64 {
        n / self.vista.escala
    }

    pub fn medida(&self, o: &Objeto) -> Option<(f64, f64)> {
        self.preparados.get(&o.id).and_then(|p| p.que.medida())
    }

    /// El objeto de más arriba bajo `p`, en el orden en que se dibujan:
    /// letras sobre tinta y tinta sobre gráficas.
    fn bajo(&self, p: Punto) -> Option<&Arc<Objeto>> {
        let r = self.px(ALCANCE_PX);
        let altura = |o: &Objeto| match o.forma {
            Forma::Grafica(_) => 0,
            Forma::Texto { .. } | Forma::Formula { .. } => 2,
            _ => 1,
        };
        // Entre iguales, `max_by_key` se queda con el último: el más nuevo.
        self.doc.objetos().iter().filter(|o| o.forma.toca(p, r, self.medida(o))).max_by_key(|o| altura(o))
    }

    fn baja(&mut self, ev: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // El foco lo decide esta función; si no, el contenedor se lo quita al campo de texto.
        window.prevent_default();
        self.aviso = None;
        self.cierre_avisado = false;
        cx.notify();
        // Con un menú abierto, el clic fuera solo lo cierra.
        if self.cierra_menus() {
            return;
        }
        if self.editor.is_some() {
            // El clic fuera solo termina la edición; con un error, sigue abierta.
            self.confirma(window, cx);
            return;
        }
        window.focus(&self.foco, cx);
        self.doc.fin_de_ajuste();
        let p = self.mundo(ev.position);
        match self.herramienta {
            Herramienta::Mover => {
                if let Some(g) = self.asa(p) {
                    self.gesto = g;
                    return;
                }
                let tocado = self.bajo(p).cloned();
                match tocado {
                    Some(o) if ev.click_count == 2 => self.edita_objeto(&o, window, cx),
                    Some(o) => {
                        let grupo = self.doc.con_grupo(&HashSet::from([o.id]));
                        if !ev.modifiers.shift {
                            if !self.seleccion.contains(&o.id) {
                                self.seleccion = grupo;
                            }
                        } else if self.seleccion.contains(&o.id) {
                            self.seleccion.retain(|id| !grupo.contains(id));
                        } else {
                            self.seleccion.extend(grupo);
                        }
                        let ids = self.con_contenido(&self.seleccion);
                        self.gesto = Gesto::Arrastra { de: p, a: p, ids };
                    }
                    None => {
                        if !ev.modifiers.shift {
                            self.seleccion.clear();
                        }
                        self.gesto = Gesto::Desplaza(ev.position);
                    }
                }
            }
            Herramienta::Lapiz => self.gesto = Gesto::Traza(vec![p]),
            Herramienta::Recta | Herramienta::Flecha | Herramienta::Rectangulo | Herramienta::Elipse => self.gesto = Gesto::Forma { de: p, a: p },
            Herramienta::Texto => self.edita(Tipo::Texto, p, self.px(TEXTO_PX), None, None, String::new(), window, cx),
            Herramienta::Ecuacion => self.edita(Tipo::Ecuacion, p, self.px(FORMULA_PX), None, None, String::new(), window, cx),
            Herramienta::Funcion => self.nueva_grafica(ev.position, window, cx),
            Herramienta::Borrador => {
                self.gesto = Gesto::Borra { ultimo: p, ids: HashSet::new() };
                self.repasa(p);
            }
        }
    }

    /// Pasa el borrador desde el último punto hasta `p`, sin saltarse nada. Las
    /// gráficas no se borran así: el borrador limpia lo escrito encima.
    fn repasa(&mut self, p: Punto) {
        let paso = self.px(ALCANCE_PX / 2.0);
        let Gesto::Borra { ultimo, ids } = &self.gesto else { return };
        let (u, mut ids) = (*ultimo, ids.clone());
        let n = (((p.0 - u.0).hypot(p.1 - u.1) / paso).ceil() as usize).clamp(1, 400);
        let r = self.px(ALCANCE_PX);
        for i in 0..=n {
            let t = i as f64 / n as f64;
            let q = (u.0 + (p.0 - u.0) * t, u.1 + (p.1 - u.1) * t);
            let mas: Vec<_> = self.doc.objetos().iter().filter(|o| !ids.contains(&o.id) && !matches!(o.forma, Forma::Grafica(_)) && o.forma.toca(q, r, self.medida(o))).map(|o| o.id).collect();
            ids.extend(mas);
        }
        self.gesto = Gesto::Borra { ultimo: p, ids };
    }

    fn mueve(&mut self, ev: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.gesto, Gesto::Nada) {
            return;
        }
        if ev.pressed_button.is_none() {
            // Se soltó donde no llegó el aviso.
            self.termina(cx);
            return;
        }
        let p = self.mundo(ev.position);
        let salto = self.px(1.5);
        let minimo = (self.px(GRAFICA_MIN_PX.0), self.px(GRAFICA_MIN_PX.1));
        let escala = self.vista.escala;
        match &mut self.gesto {
            Gesto::Desplaza(antes) => {
                let d = ev.position - *antes;
                *antes = ev.position;
                self.vista.desplaza(f32::from(d.x) as f64, f32::from(d.y) as f64);
            }
            Gesto::Traza(puntos) => {
                if puntos.last().is_none_or(|u| (u.0 - p.0).hypot(u.1 - p.1) >= salto) {
                    puntos.push(p);
                }
            }
            Gesto::Forma { de, a } => *a = if ev.modifiers.shift { regular(*de, p, self.herramienta) } else { p },
            Gesto::Arrastra { a, .. } => *a = p,
            Gesto::Borra { .. } => self.repasa(p),
            Gesto::Estira { fija, hacia, desfase } => {
                let tira = |fija: f64, hacia: f64, p: f64, minimo: f64| fija + hacia * ((p - fija) * hacia).max(minimo);
                let a = (tira(fija.0, hacia.0, p.0 + desfase.0, minimo.0), tira(fija.1, hacia.1, p.1 + desfase.1, minimo.1));
                let caja = Caja::de_puntos([*fija, a]).expect("dos puntos");
                self.ajusta_grafica(|g| g.pon_caja(caja), cx);
            }
            Gesto::DesplazaDentro { antes } => {
                let d = ev.position - *antes;
                *antes = ev.position;
                let mueve = |g: &mut Grafica| {
                    let mut v = g.vista(escala);
                    v.desplaza(f32::from(d.x) as f64, f32::from(d.y) as f64);
                    g.pon_vista(&v, escala);
                };
                self.ajusta_grafica(mueve, cx);
            }
            Gesto::Nada => {}
        }
        cx.notify();
    }

    fn sube(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.termina(cx);
    }

    fn termina(&mut self, cx: &mut Context<Self>) {
        let grosor = self.px(GROSOR_PX);
        let antes = self.doc.estado();
        match std::mem::replace(&mut self.gesto, Gesto::Nada) {
            Gesto::Traza(puntos) => {
                self.doc.agrega(self.color, Forma::Trazo { puntos: simplifica(&puntos, self.px(0.35)), grosor });
            }
            // Menos de tres píxeles es un clic sin querer.
            Gesto::Forma { de, a } if (a.0 - de.0).hypot(a.1 - de.1) > self.px(3.0) => {
                self.doc.agrega(self.color, forma_de(self.herramienta, de, a, grosor));
            }
            Gesto::Arrastra { de, a, ids } if (a.0 - de.0).hypot(a.1 - de.1) > self.px(2.0) => {
                self.doc.cambia(&ids, |o| o.forma.mueve(a.0 - de.0, a.1 - de.1));
            }
            Gesto::Borra { ids, .. } => {
                self.doc.borra(&ids);
            }
            _ => {}
        }
        if self.doc.estado() != antes {
            self.cambio(cx);
        }
        cx.notify();
    }

    fn rueda(&mut self, ev: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let d = f32::from(ev.delta.pixel_delta(px(40.0)).y) as f64;
        let factor = (d * 0.004).exp();
        // Sobre la gráfica seleccionada acerca sus ejes; en lo demás, la pizarra.
        match self.dentro_de_elegida(self.mundo(ev.position)) {
            Some(donde) => self.ajusta_grafica(|g| zoom_dentro(g, donde, factor), cx),
            None => self.acerca(f32::from(ev.position.x) as f64, f32::from(ev.position.y) as f64, factor),
        }
        cx.notify();
    }

    fn tecla(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.editor.is_some() {
            return;
        }
        let m = &ev.keystroke.modifiers;
        let k = ev.keystroke.key.as_str();
        if m.control || m.platform {
            match k {
                "z" if m.shift => self.rehace(cx),
                "z" => self.deshace(cx),
                "y" => self.rehace(cx),
                "s" => {
                    self.guarda(true, cx);
                    if let Some(r) = self.ruta.as_deref().filter(|_| !self.sin_guardar() && self.aviso.is_none()) {
                        self.avisa(format!("Guardado en {}", r.display()), false, cx);
                    }
                }
                "o" => self.alterna_lista(cx),
                "n" => self.nueva(window, cx),
                "a" => {
                    self.elige_herramienta(Herramienta::Mover, window, cx);
                    self.seleccion = self.doc.objetos().iter().map(|o| o.id).collect();
                }
                "0" => self.inicio(cx),
                // En macOS lo cierra el programa; en los demás, el escritorio.
                "q" | "w" if cfg!(target_os = "macos") => {
                    if self.puede_cerrar(window, cx) {
                        cx.quit();
                    }
                }
                "g" => {
                    let antes = self.doc.estado();
                    self.doc.agrupa(&self.seleccion, !m.shift);
                    if self.doc.estado() != antes {
                        self.cambio(cx);
                    }
                }
                _ => return,
            }
        } else if !m.alt {
            match k {
                "escape" => {
                    self.gesto = Gesto::Nada;
                    self.cierra_menus();
                    self.aviso = None;
                    self.seleccion.clear();
                }
                "home" => self.inicio(cx),
                "m" => self.fija_menu(cx),
                "d" => self.cambia_modo(cx),
                // De una pizarra a la de al lado, o media hacia arriba o abajo.
                "left" => self.vista.centro.0 -= orden::PIZARRA.0,
                "right" => self.vista.centro.0 += orden::PIZARRA.0,
                "up" => self.vista.centro.1 += orden::PIZARRA.1 / 2.0,
                "down" => self.vista.centro.1 -= orden::PIZARRA.1 / 2.0,
                "delete" | "backspace" => self.borra_seleccion(cx),
                _ => match barra::herramienta_de_tecla(k) {
                    Some(h) => self.elige_herramienta(h, window, cx),
                    None => return,
                },
            }
        } else {
            return;
        }
        cx.stop_propagation();
        cx.notify();
    }

    // ---- medición ----

    /// Llena la pizarra con lo que se va a medir: 400 trazos y varias fórmulas.
    pub fn prepara_medicion(&mut self) {
        for (f, en) in [(&["3sin(x)/x", "x^2/4 - 2"][..], (-5.4, 3.3)), (&["tan(x)/2"], (1.1, 3.3)), (&["2sin(3x)", "x"], (-2.0, -0.9)), (&["6escalon(1/(s^2 + 0.5s + 1)) - 4", "3impulso(1/(s^2 + 0.2s + 9))"], (4.3, -0.9))] {
            self.doc.agrega(REALCE, Forma::Grafica(Grafica::new(en, 6.0, f.iter().map(|t| t.to_string()).collect())));
        }
        for (latex, en) in [
            (r"f'(x) = \lim_{h \to 0} \frac{f(x+h) - f(x)}{h}", (-5.0, 3.4)),
            (r"\int_{-\infty}^{\infty} e^{-x^2}\,dx = \sqrt{\pi}", (2.0, 3.4)),
            (r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}", (-5.0, -1.4)),
            (r"\begin{pmatrix} \cos\theta & -\sin\theta \\ \sin\theta & \cos\theta \end{pmatrix}", (3.4, -1.2)),
        ] {
            self.doc.agrega(0x1e1e1e, Forma::Formula { en, tam: 0.4, latex: latex.into() });
        }
        self.medidor = Some(Medidor::new());
    }

    fn avanza_medicion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(m) = &mut self.medidor else { return };
        let Some((escena, t)) = m.cuadro() else {
            println!("ventana: {:.0}×{:.0} px, factor {}", self.vista.ancho, self.vista.alto, window.scale_factor());
            m.informa(&self.capa.tiempos);
            cx.quit();
            return;
        };
        self.vista = Vista::new((0.0, 0.0), ESCALA, self.vista.ancho, self.vista.alto);
        if matches!(escena, Escena::TintaMover | Escena::TintaZoom) && self.doc.objetos().len() < 100 {
            for i in 0..400 {
                let (cx, cy) = ((i % 25) as f64 * 0.7 - 8.4, (i / 25) as f64 * 0.6 - 4.8);
                let puntos = (0..40).map(|k| (k as f64 / 6.0 + i as f64, k as f64 * 0.01)).map(|(t, d)| (cx + 0.25 * t.cos() + d, cy + 0.2 * (1.7 * t).sin())).collect();
                self.doc.agrega(0x5f3dc4, Forma::Trazo { puntos, grosor: 0.03 });
            }
        }
        match escena {
            Escena::Mover | Escena::TintaMover => self.vista.desplaza(500.0 * (t * 1.5).sin(), 80.0 * (t * 3.0).cos()),
            Escena::Zoom | Escena::TintaZoom => self.vista.zoom_en(self.vista.ancho * 0.3, self.vista.alto * 0.4, 2f64.powf(1.5 * (t * 2.0).sin())),
        }
        window.request_animation_frame();
    }

    // ---- dibujo ----

    pub fn prepara(&mut self, window: &Window) {
        if self.preparados.len() > 2 * self.doc.objetos().len() + 32 {
            let doc = &self.doc;
            self.preparados.retain(|id, _| doc.objeto(*id).is_some());
        }
        for o in self.doc.objetos() {
            if o.forma.es_tinta() || self.preparados.get(&o.id).is_some_and(|p| Arc::ptr_eq(&p.de, o)) {
                continue;
            }
            let que = match &o.forma {
                Forma::Formula { latex, .. } => coloca(latex).map_or_else(|_| Que::Error(latex.clone()), |l| Que::Formula(l.into())),
                Forma::Texto { texto, tam, .. } => {
                    let (partido, medida) = pinta::parte_texto(texto, *tam, window);
                    Que::Texto(partido, medida)
                }
                Forma::Grafica(g) => match g.funciones.iter().map(|f| nucleo::grafica::compila_funcion(f)).collect::<Result<Vec<_>, _>>() {
                    Ok(f) => Que::Funciones(pinta::Curvas { f, rotulos: pinta::rotulos(g) }.into()),
                    Err(e) => Que::Error(e.to_string()),
                },
                _ => continue,
            };
            self.preparados.insert(o.id, Preparado { de: o.clone(), que });
        }
    }

    fn atiende_capa(&mut self, tinta: Vec<Arc<Objeto>>, factor: f32, cx: &mut Context<Self>) {
        match self.capa.revisa(tinta, &self.vista, factor, tema::oscuro()) {
            Falta::Nada => {}
            Falta::Rehacer(encargo) => {
                let tarea = cx.background_spawn(async move {
                    let t = Instant::now();
                    let imagen = capa::dibuja(&encargo);
                    (encargo, imagen, t.elapsed())
                });
                cx.spawn(async move |yo, cx| {
                    let (encargo, imagen, tardo) = tarea.await;
                    yo.update(cx, |p, cx| {
                        p.capa.recibe(encargo, imagen, tardo);
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
            }
            Falta::Esperar(d) if !self.reloj_capa => {
                self.reloj_capa = true;
                cx.spawn(async move |yo, cx| {
                    cx.background_executor().timer(d).await;
                    yo.update(cx, |p, cx| {
                        p.reloj_capa = false;
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
            }
            Falta::Esperar(_) => {}
        }
    }
}

/// Zoom de los ejes alrededor de `donde`, medido desde la esquina del cuadro.
fn zoom_dentro(g: &mut Grafica, donde: Punto, factor: f64) {
    let mut v = g.vista(ESCALA);
    v.zoom_en(donde.0 * ESCALA, donde.1 * ESCALA, factor);
    g.pon_vista(&v, ESCALA);
}

fn forma_de(h: Herramienta, de: Punto, a: Punto, grosor: f64) -> Forma {
    match h {
        Herramienta::Rectangulo => Forma::Rectangulo { a: de, b: a, grosor },
        Herramienta::Elipse => Forma::Elipse { a: de, b: a, grosor },
        _ => Forma::Recta { de, a, grosor, flecha: h == Herramienta::Flecha },
    }
}

/// Con Mayús: cuadrado, círculo o recta en múltiplos de 15°.
fn regular(de: Punto, a: Punto, h: Herramienta) -> Punto {
    let (dx, dy) = (a.0 - de.0, a.1 - de.1);
    if matches!(h, Herramienta::Rectangulo | Herramienta::Elipse) {
        let l = dx.abs().max(dy.abs());
        return (de.0 + l.copysign(dx), de.1 + l.copysign(dy));
    }
    let paso = std::f64::consts::PI / 12.0;
    let (s, c) = ((dy.atan2(dx) / paso).round() * paso).sin_cos();
    let l = dx.hypot(dy);
    (de.0 + l * c, de.1 + l * s)
}

fn tono(c: u32, apagado: bool) -> Hsla {
    let mut h: Hsla = tema::tinta(c).into();
    if apagado {
        h.a = 0.25;
    }
    h
}

/// Lo que va en un cuadro, ya calculado.
struct Cuadro {
    vista: Vista,
    graficas: Vec<pinta::DibujoGrafica>,
    capa: Option<capa::Puesta>,
    lineas: Vec<(Vec<nucleo::documento::Tramo>, f32, Hsla)>,
    letras: Vec<(Letra, Punto, f32, Hsla)>,
    /// Lo seleccionado, con su grupo.
    cajas: Vec<(Option<Id>, Caja)>,
    /// La gráfica de la que se puede tirar por las esquinas.
    asas: Option<Caja>,
    cuenta: Option<(Instant, Rc<Cell<f32>>)>,
}

enum Letra {
    Texto(String),
    Formula(Rc<DisplayList>),
}

impl Cuadro {
    fn new(vista: Vista) -> Self {
        Self { vista, graficas: vec![], capa: None, lineas: vec![], letras: vec![], cajas: vec![], asas: None, cuenta: None }
    }

    /// Añade una gráfica, un texto o una fórmula; si es otra cosa devuelve `false`.
    fn agrega(&mut self, o: &Objeto, que: Option<Que>, color: Hsla) -> bool {
        let em = |tam: &f64| (tam * self.vista.escala) as f32;
        match (&o.forma, que) {
            (Forma::Grafica(g), Some(Que::Funciones(f))) => self.graficas.push(pinta::DibujoGrafica { g: g.clone(), curvas: f, color: o.color, error: None }),
            (Forma::Grafica(g), Some(Que::Error(e))) => self.graficas.push(pinta::DibujoGrafica { g: g.clone(), curvas: Rc::default(), color: o.color, error: Some(e) }),
            (Forma::Texto { en, tam, .. }, Some(Que::Texto(t, _))) => self.letras.push((Letra::Texto(t), *en, em(tam), color)),
            (Forma::Formula { en, tam, .. }, Some(Que::Formula(l))) => self.letras.push((Letra::Formula(l), *en, em(tam), color)),
            // LaTeX que no se entiende (de un archivo): se ve tal cual, en rojo.
            (Forma::Formula { en, tam, .. }, Some(Que::Error(t))) => self.letras.push((Letra::Texto(t), *en, em(tam), tono(0xe03131, false))),
            _ => return false,
        }
        true
    }
}

impl Pizarra {
    fn cuadro(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Cuadro {
        let v = self.vista;
        let editado = self.editor.as_ref().and_then(|e| e.sobre);
        let desvio = match self.gesto {
            Gesto::Arrastra { de, a, .. } if a != de => Some((a.0 - de.0, a.1 - de.1)),
            _ => None,
        };
        let arrastrados = match &self.gesto {
            Gesto::Arrastra { ids, .. } if desvio.is_some() => ids.clone(),
            _ => HashSet::new(),
        };
        let borrados = match &self.gesto {
            Gesto::Borra { ids, .. } => ids.clone(),
            _ => HashSet::new(),
        };
        // La tinta que se arrastra o se borra sale de la capa y se dibuja suelta.
        let suelta = |id: Id| borrados.contains(&id) || arrastrados.contains(&id);
        let tinta = self.doc.objetos().iter().filter(|o| o.forma.es_tinta() && !suelta(o.id)).cloned().collect();
        let mut q = Cuadro::new(v);
        let visible = Caja::de_puntos([v.a_mundo(0.0, 0.0), v.a_mundo(v.ancho, v.alto)]).expect("dos puntos");
        for o in self.doc.objetos().iter().filter(|o| Some(o.id) != editado) {
            let elegido = self.seleccion.contains(&o.id);
            let color = tono(o.color, borrados.contains(&o.id));
            let mut movido = o.clone();
            if let Some((dx, dy)) = desvio.filter(|_| arrastrados.contains(&o.id)) {
                Arc::make_mut(&mut movido).forma.mueve(dx, dy);
            }
            let caja = movido.forma.caja(self.medida(o));
            if caja.is_some_and(|c| !c.corta(&visible)) {
                continue;
            }
            if elegido {
                if self.grafica_elegida().is_some() {
                    q.asas = caja;
                } else if let Some(c) = caja {
                    // Un grupo se ve como una sola cosa.
                    match q.cajas.iter_mut().find(|(g, _)| g.is_some() && *g == o.grupo) {
                        Some((_, todo)) => *todo = todo.une(c),
                        None => q.cajas.push((o.grupo, c)),
                    }
                }
            }
            let que = self.preparados.get(&o.id).map(|p| p.que.clone());
            let f = &movido.forma;
            if !q.agrega(&movido, que, color)
                && let Some(g) = f.grosor().filter(|_| (suelta(o.id) || !self.capa.contiene(o)) && q.lineas.len() < SUELTOS_MAX)
            {
                q.lineas.push((f.camino(), pinta::ancho_visible(g, &v), color));
            }
        }
        let grosor = self.px(GROSOR_PX);
        let nueva = match &self.gesto {
            Gesto::Traza(puntos) => Some(Forma::Trazo { puntos: puntos.clone(), grosor }),
            Gesto::Forma { de, a } => Some(forma_de(self.herramienta, *de, *a, grosor)),
            _ => None,
        };
        if let Some(f) = nueva {
            q.lineas.push((f.camino(), pinta::ancho_visible(grosor, &v), tono(self.color, false)));
        }
        if let Some(e) = &self.editor {
            let color = e.sobre.and_then(|id| self.doc.objeto(id)).map_or(self.color, |o| o.color);
            if let Some(g) = &e.grafica {
                let vacia = || (Grafica { funciones: Vec::new(), nombres: Vec::new(), ..g.clone() }, Rc::default());
                let (g, curvas) = if let Previa::Funciones(g, c) = &e.previa { (g.clone(), c.clone()) } else { vacia() };
                q.graficas.push(pinta::DibujoGrafica { g, curvas, color, error: None });
            }
            let (em, color) = ((e.tam * v.escala) as f32, tono(color, false));
            match &e.previa {
                Previa::Texto(t) => q.letras.push((Letra::Texto(t.clone()), e.en, em, color)),
                Previa::Formula(l) => q.letras.push((Letra::Formula(l.clone()), e.en, em, color)),
                Previa::Vacia | Previa::Funciones(..) => {}
            }
        }
        self.atiende_capa(tinta, window.scale_factor(), cx);
        self.capa.suelta_viejas(window);
        q.capa = self.capa.puesta(&v);
        q
    }

    /// Dónde va la caja de escribir: debajo de la vista previa y dentro de la ventana.
    /// El cuadro de la gráfica número `i`, en la pantalla. Para la autoprueba.
    pub fn cuadro_de(&self, i: usize) -> (f64, f64) {
        match self.doc.objetos().get(i).map(|o| &o.forma) {
            Some(Forma::Grafica(g)) => self.vista.a_pantalla(g.en.0, g.en.1),
            _ => (0.0, 0.0),
        }
    }

    /// Dónde está y lo que mide la gráfica que se escribe. Para la autoprueba.
    pub fn cuadro_editado(&self) -> (f64, f64, f64, f64) {
        let g = self.editor.as_ref().and_then(|e| e.grafica.as_ref());
        g.map_or((0.0, 0.0, 0.0, 0.0), |g| {
            let (x, y) = self.vista.a_pantalla(g.en.0, g.en.1);
            (x, y, g.ancho * self.vista.escala, g.alto * self.vista.escala)
        })
    }

    pub fn sitio_editor(&self) -> (f32, f32) {
        let Some(e) = &self.editor else { return (0.0, 0.0) };
        let (x, y) = self.vista.a_pantalla(e.en.0, e.en.1);
        let alto = self.vista.escala
            * match &e.grafica {
                Some(g) => g.alto,
                None => e.previa.alto() * e.tam,
            };
        let (ancho, caja) = e.botones().map_or((320.0, 54.0), botones::caja);
        let mut abajo = y + alto + 10.0;
        let mut x = x;
        // Los botones ocupan: si debajo no caben, van encima o a un lado y no
        // tapan lo que se escribe.
        if e.botones().is_some() && abajo + caja + 8.0 > self.vista.alto {
            let derecha = x + e.grafica.as_ref().map_or(0.0, |g| g.ancho * self.vista.escala) + 10.0;
            if y - caja - 10.0 >= 8.0 {
                abajo = y - caja - 10.0;
            } else if e.grafica.is_some() && derecha + ancho + 10.0 <= self.vista.ancho {
                (x, abajo) = (derecha, y);
            } else if e.grafica.is_some() && x - ancho - 10.0 >= 8.0 {
                (x, abajo) = (x - ancho - 10.0, y);
            }
        }
        (x.clamp(8.0, (self.vista.ancho - ancho - 10.0).max(8.0)) as f32, abajo.clamp(8.0, (self.vista.alto - caja - 8.0).max(8.0)) as f32)
    }
}

impl Cuadro {
    fn pinta_graficas(&self, o: Point<Pixels>, z: &mut dyn Lienzo) {
        self.graficas.iter().for_each(|g| pinta::grafica(g, &self.vista, o, z));
    }

    /// Las líneas y, encima, las letras.
    fn pinta_lo_demas(&self, o: Point<Pixels>, z: &mut dyn Lienzo) {
        let v = &self.vista;
        for (camino, ancho, color) in &self.lineas {
            pinta::camino(camino, v, o, *ancho, *color, z);
        }
        for (l, en, em, color) in &self.letras {
            // Demasiado pequeño para leerse o tan grande que no cabe.
            if !(1.5..1500.0).contains(em) {
                continue;
            }
            let (x, y) = v.a_pantalla(en.0, en.1);
            match l {
                Letra::Texto(t) => pinta::texto(t, *em, pinta::pt(o, x, y), *color, z),
                Letra::Formula(l) => pinta::formula(l, pinta::pt(o, x, y), *em, *color, z),
            }
        }
    }

    fn pinta(&self, b: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let (o, v) = (b.origin, &self.vista);
        self.pinta_graficas(o, &mut Ventana { window, cx });
        if let Some(c) = &self.capa {
            capa::pinta(c, o, window);
        }
        self.pinta_lo_demas(o, &mut Ventana { window, cx });
        for (_, c) in &self.cajas {
            let ((x0, y0), (x1, y1)) = (v.a_pantalla(c.x0, c.y1), v.a_pantalla(c.x1, c.y0));
            let marco = Bounds { origin: pinta::pt(o, x0 - 5.0, y0 - 5.0), size: size(px((x1 - x0 + 10.0) as f32), px((y1 - y0 + 10.0) as f32)) };
            window.paint_quad(fill(marco, rgba(0x1971c20d)));
            window.paint_quad(outline(marco, rgba(0x1971c2aa), Default::default()));
        }
        if let Some(c) = &self.asas {
            let ((x0, y0), (x1, y1)) = (v.a_pantalla(c.x0, c.y1), v.a_pantalla(c.x1, c.y0));
            let marco = Bounds { origin: pinta::pt(o, x0, y0), size: size(px((x1 - x0) as f32), px((y1 - y0) as f32)) };
            window.paint_quad(outline(marco, rgb(REALCE), Default::default()));
            for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
                let asa = Bounds { origin: pinta::pt(o, x - 5.0, y - 5.0), size: size(px(10.0), px(10.0)) };
                window.paint_quad(quad(asa, px(2.0), rgb(0xffffff), px(1.5), rgb(REALCE), Default::default()));
            }
        }
        if let Some((t0, c)) = &self.cuenta {
            c.set(t0.elapsed().as_secs_f32() * 1000.0);
        }
    }
}

impl Render for Pizarra {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t0 = Instant::now();
        let tam = window.viewport_size();
        (self.vista.ancho, self.vista.alto) = (f32::from(tam.width) as f64, f32::from(tam.height) as f64);
        self.avanza_medicion(window, cx);
        self.prepara(window);
        let mut cuadro = self.cuadro(window, cx);
        cuadro.cuenta = self.medidor.as_ref().map(|m| (t0, m.cuenta()));
        let (ex, ey) = self.sitio_editor();
        // Encima de la gráfica, y dentro de la ventana; no estorban al arrastrar.
        let botones = self.grafica_elegida().filter(|_| matches!(self.gesto, Gesto::Nada)).map(|(_, g)| {
            let (x, y) = self.vista.a_pantalla(g.en.0, g.en.1);
            (x.clamp(8.0, (self.vista.ancho - 260.0).max(8.0)) as f32, (y - 42.0).clamp(8.0, (self.vista.alto - 90.0).max(8.0)) as f32)
        });
        let desplaza = |p: &mut Self, ev: &MouseDownEvent, _: &mut Window, _: &mut Context<Self>| {
            if matches!(p.gesto, Gesto::Nada) {
                p.doc.fin_de_ajuste();
                p.gesto = match p.dentro_de_elegida(p.mundo(ev.position)) {
                    Some(_) => Gesto::DesplazaDentro { antes: ev.position },
                    None => Gesto::Desplaza(ev.position),
                };
            }
        };
        let lienzo = div()
            .size_full()
            .child(canvas(|_, _, _| {}, move |b, _, window, cx| cuadro.pinta(b, window, cx)).size_full())
            .when(self.herramienta != Herramienta::Mover, |d| d.cursor_crosshair())
            .on_scroll(cx.listener(Self::rueda))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::baja))
            .on_mouse_down(MouseButton::Middle, cx.listener(desplaza))
            .on_mouse_down(MouseButton::Right, cx.listener(desplaza))
            .on_mouse_move(cx.listener(Self::mueve))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::sube))
            .on_mouse_up(MouseButton::Middle, cx.listener(Self::sube))
            .on_mouse_up(MouseButton::Right, cx.listener(Self::sube))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::sube));
        div()
            .size_full()
            .relative()
            .bg(rgb(FONDO))
            .font_family(pinta::LETRA)
            .track_focus(&self.foco)
            .on_key_down(cx.listener(Self::tecla))
            .child(lienzo)
            .children(botones.map(|(x, y)| barra::grafica(x, y, cx)))
            .child(if self.menu_a_la_vista() { barra::herramientas(self, cx).into_any_element() } else { barra::herramienta_actual(self, cx).into_any_element() })
            .child(barra::vista(self, cx))
            .child(barra::archivo(self, cx))
            .children(self.menu_orden.then(|| barra::orden(self.seleccion.len() > 1, cx)))
            .children(self.menu_compartir.then(|| barra::compartir(self, cx)))
            .children(self.menu_agentes.then(|| barra::agentes(self, cx)))
            .children(self.lista.clone().map(|l| barra::lista(&l, cx)))
            .children(barra::editor(self, ex, ey, cx))
            .children(self.aviso.clone().map(|a| barra::aviso(a, cx)))
    }
}
