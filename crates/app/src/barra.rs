//! Barra de herramientas, colores y panel de archivos.

use std::path::PathBuf;

use gpui::{AnyElement, Context, canvas, ElementId, FontWeight, MouseButton, SharedString, Window, div, prelude::*, px};

use nucleo::orden::Orden;

use crate::pizarra::{Comparte, Herramienta, Pizarra};
use crate::agentes::Estado;
use crate::tema::{self, rgb, rgba, tinta};
use crate::{archivo, botones, pinta};

/// Cómo se llama en el teclado la tecla de los atajos.
pub const CTRL: &str = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };

pub const COLORES: [u32; 6] = [0x1e1e1e, 0x1971c2, 0xe03131, 0x2f9e44, 0xe8590c, 0x5f3dc4];

const HERRAMIENTAS: [(Herramienta, &str, &str); 10] = [
    (Herramienta::Mover, "Mover", "V"),
    (Herramienta::Lapiz, "Lápiz", "P"),
    (Herramienta::Recta, "Línea", "L"),
    (Herramienta::Flecha, "Flecha", "A"),
    (Herramienta::Rectangulo, "Rectángulo", "R"),
    (Herramienta::Elipse, "Elipse", "O"),
    (Herramienta::Texto, "Texto", "T"),
    (Herramienta::Ecuacion, "Ecuación", "E"),
    (Herramienta::Funcion, "Función", "F"),
    (Herramienta::Borrador, "Borrador", "B"),
];

pub fn herramienta_de_tecla(t: &str) -> Option<Herramienta> {
    HERRAMIENTAS.iter().find(|h| h.2.eq_ignore_ascii_case(t)).map(|h| h.0)
}

fn panel() -> gpui::Div {
    // `occlude`: lo que pasa sobre el panel no llega a la pizarra.
    div().absolute().occlude().flex().bg(rgb(0xffffff)).border_1().border_color(rgb(0xdee2e6)).rounded(px(8.0)).shadow_sm().p(px(5.0)).text_size(px(13.0)).text_color(rgb(0x343a40))
}

type Accion = fn(&mut Pizarra, &mut Window, &mut Context<Pizarra>);

fn boton(id: impl Into<ElementId>, dentro: impl IntoElement, activo: bool, cx: &mut Context<Pizarra>, f: Accion) -> AnyElement {
    let b = div().id(id).px(px(8.0)).py(px(3.0)).rounded(px(5.0)).child(dentro);
    if !activo {
        return b.text_color(rgb(0xadb5bd)).into_any_element();
    }
    b.cursor_pointer().hover(|s| s.bg(rgb(0xf1f3f5))).on_click(cx.listener(move |p, _, window, cx| f(p, window, cx))).into_any_element()
}

/// Una punta de flecha pequeña, dibujada para no depender de ninguna fuente.
fn punta(abajo: bool) -> impl IntoElement {
    canvas(|_, _, _| {}, move |b, _, window, cx| pinta::punta(b.origin, abajo, rgb(0x868e96).into(), &mut pinta::Ventana { window, cx })).w(px(10.0)).h(px(10.0))
}

/// El menú oculto: la herramienta y el color en uso; al pulsarlo se despliega.
pub fn herramienta_actual(p: &Pizarra, cx: &mut Context<Pizarra>) -> impl IntoElement {
    let nombre = HERRAMIENTAS.iter().find(|h| h.0 == p.herramienta).map_or("", |h| h.1);
    let dentro = div()
        .flex()
        .items_center()
        .gap(px(7.0))
        .child(div().size(px(10.0)).rounded_full().bg(tinta(p.color)))
        .child(nombre)
        .child(punta(true));
    panel().left(px(10.0)).top(px(10.0)).p(px(2.0)).child(boton("menu", dentro, true, cx, |p, _, cx| p.despliega_menu(cx)))
}

pub fn herramientas(p: &Pizarra, cx: &mut Context<Pizarra>) -> impl IntoElement {
    let actual = p.herramienta;
    let fijo = p.menu_fijo();
    panel().left(px(10.0)).top(px(10.0)).w(px(128.0)).flex_col().gap(px(1.0)).children(HERRAMIENTAS.map(|(h, nombre, tecla)| {
        let marcada = h == actual;
        div()
            .id(nombre)
            .flex()
            .justify_between()
            .px(px(8.0))
            .py(px(3.0))
            .rounded(px(5.0))
            .cursor_pointer()
            .when(marcada, |d| d.bg(rgb(0xd0ebff)).text_color(rgb(0x1864ab)).font_weight(FontWeight::MEDIUM))
            .when(!marcada, |d| d.hover(|s| s.bg(rgb(0xf1f3f5))))
            .child(nombre)
            .child(div().text_color(rgb(0xadb5bd)).child(tecla))
            .on_click(cx.listener(move |p, _, window, cx| p.elige_herramienta(h, window, cx)))
    }))
    .child(
        div().flex().justify_between().px(px(4.0)).pt(px(6.0)).pb(px(2.0)).children(COLORES.map(|c| {
            div()
                .id(("color", c as usize))
                .size(px(16.0))
                .rounded_full()
                .bg(tinta(c))
                .cursor_pointer()
                .border_2()
                .border_color(if c == p.color { rgb(0x74c0fc) } else { rgb(0xffffff) })
                .on_click(cx.listener(move |p, _, _, cx| p.elige_color(c, cx)))
        })),
    )
    .child(div().h(px(1.0)).mx(px(4.0)).my(px(3.0)).bg(rgb(0xe9ecef)))
    .child(
        div()
            .id("menu-fijo")
            .flex()
            .items_center()
            .justify_between()
            .px(px(8.0))
            .py(px(3.0))
            .rounded(px(5.0))
            .cursor_pointer()
            .text_color(rgb(0x868e96))
            .hover(|s| s.bg(rgb(0xf1f3f5)))
            .child(div().flex().items_center().gap(px(6.0)).child(if fijo { "Ocultar" } else { "Dejar fijo" }).children(fijo.then(|| punta(false))))
            .child(div().text_color(rgb(0xadb5bd)).child("M"))
            .on_click(cx.listener(|p, _, _, cx| p.fija_menu(cx))),
    )
}

pub fn archivo(p: &Pizarra, cx: &mut Context<Pizarra>) -> impl IntoElement {
    let mut nombre = p.ruta().map_or("Sin título".into(), archivo::nombre);
    if p.sin_guardar() {
        nombre.push_str(" •");
    }
    panel()
        .right(px(10.0))
        .top(px(10.0))
        .items_center()
        .gap(px(2.0))
        .child(boton("deshacer", "Deshacer", p.doc.puede_deshacer(), cx, |p, _, cx| p.deshace(cx)))
        .child(boton("rehacer", "Rehacer", p.doc.puede_rehacer(), cx, |p, _, cx| p.rehace(cx)))
        .child(div().w(px(1.0)).h(px(16.0)).bg(rgb(0xdee2e6)))
        .child(boton("ordenar", "Ordenar", !p.doc.objetos().is_empty(), cx, |p, _, cx| p.alterna_orden(cx)))
        .child(div().w(px(1.0)).h(px(16.0)).bg(rgb(0xdee2e6)))
        .child(boton("nueva", "Nueva", true, cx, |p, window, cx| p.nueva(window, cx)))
        .child(boton("abrir", "Abrir", true, cx, |p, _, cx| p.alterna_lista(cx)))
        .child(boton("compartir", "Compartir", !p.doc.objetos().is_empty(), cx, |p, window, cx| p.alterna_compartir(window, cx)))
        .child(boton("agentes", "Agentes", true, cx, |p, _, cx| p.alterna_agentes(cx)))
        .child(div().px(px(8.0)).max_w(px(220.0)).truncate().text_color(rgb(0x868e96)).child(nombre))
}

pub fn lista(rutas: &[std::path::PathBuf], cx: &mut Context<Pizarra>) -> impl IntoElement + use<> {
    let vacia = rutas.is_empty();
    panel()
        .id("lista")
        .right(px(10.0))
        .top(px(52.0))
        .w(px(280.0))
        .max_h(px(360.0))
        .overflow_y_scroll()
        .flex_col()
        .when(vacia, |d| d.child(div().p(px(8.0)).text_color(rgb(0x868e96)).child("Aún no hay pizarras guardadas")))
        .children(rutas.iter().enumerate().map(|(i, r)| {
            let r = r.clone();
            div()
                .id(("archivo", i))
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(5.0))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0xf1f3f5)))
                .child(archivo::nombre(&r))
                .on_click(cx.listener(move |p, _, window, cx| p.abre(&r, window, cx)))
        }))
}

#[derive(Clone)]
pub struct Aviso {
    pub texto: SharedString,
    pub malo: bool,
    /// Dónde está lo que se acaba de guardar.
    pub carpeta: Option<PathBuf>,
}

pub fn aviso(a: Aviso, cx: &mut Context<Pizarra>) -> impl IntoElement + use<> {
    let (fondo, letra) = if a.malo { (rgba(0xffe3e3f5), rgb(0xc92a2a)) } else { (rgba(0xf1f3f5f5), rgb(0x495057)) };
    let abre = a.carpeta.map(|_| div().occlude().text_color(rgb(0x1864ab)).child(boton("abrir-carpeta", "Abrir carpeta", true, cx, |p, _, cx| p.abre_carpeta(cx))));
    let caja = div().flex().items_center().gap(px(6.0)).px(px(12.0)).py(px(if abre.is_some() { 3.0 } else { 6.0 })).rounded(px(6.0)).bg(fondo).text_color(letra).text_size(px(13.0));
    div().absolute().bottom(px(14.0)).left_0().right_0().flex().justify_center().child(caja.child(a.texto).children(abre))
}

/// Caja donde se escribe, junto a la vista previa; con botones si es una ecuación.
pub fn editor(p: &Pizarra, x: f32, y: f32, cx: &mut Context<Pizarra>) -> Option<impl IntoElement + use<>> {
    let e = p.editor.as_ref()?;
    let (ayuda, malo) = e.ayuda(cx);
    let botonera = e.botones().map_or(Vec::new(), |funcion| botones::botonera(funcion, e.grupo, cx));
    Some(
        panel()
            .left(px(x))
            .top(px(y))
            .flex_col()
            .gap(px(3.0))
            .border_color(rgb(0x74c0fc))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(botonera)
            .child(e.entrada.clone())
            .child(div().max_w(px(700.0)).text_size(px(11.5)).text_color(if malo { rgb(0xc92a2a) } else { rgb(0x868e96) }).child(ayuda)),
    )
}

/// Qué se hace con la pizarra para dársela a otra persona.
pub fn compartir(p: &Pizarra, cx: &mut Context<Pizarra>) -> impl IntoElement + use<> {
    let pega = if cfg!(target_os = "macos") { "y pegar con Cmd+V" } else { "y pegar con Ctrl+V" };
    let opciones: [(&str, &str, Accion); 3] = [
        ("Guardar como PNG", "una imagen", |p, window, cx| p.comparte(Comparte::Guarda, window, cx)),
        ("Copiar imagen", pega, |p, window, cx| p.comparte(Comparte::Portapapeles, window, cx)),
        ("Copia editable", "se abre con Pizarra", |p, window, cx| p.comparte(Comparte::Copia, window, cx)),
    ];
    let que = if p.solo_elegidos() { "Compartir lo seleccionado" } else { "Compartir toda la pizarra" };
    let filas = opciones.map(|(nombre, detalle, f)| {
        let fila = div().flex().justify_between().child(nombre).child(div().text_color(rgb(0x868e96)).child(detalle));
        boton(nombre, fila, true, cx, f)
    });
    let elegidos = (!p.elegidos().is_empty()).then(|| casilla("Solo lo seleccionado", p.solo_elegidos(), cx, |p, _, cx| p.alterna_solo_elegidos(cx)));
    panel()
        .right(px(10.0))
        .top(px(52.0))
        .w(px(300.0))
        .flex_col()
        .child(div().px(px(8.0)).py(px(3.0)).text_color(rgb(0x868e96)).child(que))
        .children(filas)
        .child(div().h(px(1.0)).mx(px(4.0)).my(px(3.0)).bg(rgb(0xe9ecef)))
        .children(elegidos)
        .child(casilla("Imagen con fondo oscuro", p.imagen_oscura(), cx, |p, _, cx| p.alterna_imagen_oscura(cx)))
}

/// Qué agentes de este equipo pueden usar la pizarra, y el botón para que la conozcan.
pub fn agentes(p: &Pizarra, cx: &mut Context<Pizarra>) -> impl IntoElement + use<> {
    let nota = |t: SharedString| div().px(px(8.0)).py(px(3.0)).text_size(px(11.5)).text_color(rgb(0x868e96)).child(t);
    let filas = p.agentes().iter().map(|(nombre, e)| {
        let (dice, color) = match e {
            Estado::NoEsta => ("no está en este equipo", rgb(0xadb5bd)),
            Estado::SinConectar => ("sin conectar", rgb(0x868e96)),
            Estado::Conectado => ("conectado", tinta(0x2f9e44)),
            Estado::Fallo(_) => ("no se pudo", rgb(0xc92a2a)),
        };
        let fila = div().flex().justify_between().px(px(8.0)).py(px(3.0)).child(*nombre).child(div().text_color(color).child(dice));
        let porque = if let Estado::Fallo(e) = e { Some(nota(e.clone().into())) } else { None };
        div().child(fila).children(porque)
    });
    let filas: Vec<_> = filas.collect();
    let falta = p.agentes().iter().any(|(_, e)| matches!(e, Estado::SinConectar | Estado::Fallo(_)));
    let ayuda = match (p.agentes().iter().all(|(_, e)| *e == Estado::NoEsta), falta) {
        (true, _) => "Instala uno de ellos y vuelve aquí para que conozca la pizarra.",
        (_, true) => "Al conectarlos podrán escribir y dibujar aquí, en este equipo.",
        _ => "Pídeles, por ejemplo: «explícame la derivada en la pizarra». Si está cerrada, la abren ellos.",
    };
    let conecta = falta.then(|| {
        let b = |t: &'static str| div().flex().justify_center().text_color(rgb(0x1864ab)).child(t);
        if p.conectando() { boton("conecta", b("Conectando…"), false, cx, |_, _, _| {}) } else { boton("conecta", b("Conectar"), true, cx, |p, _, cx| p.conecta_agentes(cx)) }
    });
    panel()
        .right(px(10.0))
        .top(px(52.0))
        .w(px(300.0))
        .flex_col()
        .child(div().px(px(8.0)).py(px(3.0)).text_color(rgb(0x868e96)).child("Agentes que pueden dar clase aquí"))
        .children(filas)
        .child(div().h(px(1.0)).mx(px(4.0)).my(px(3.0)).bg(rgb(0xe9ecef)))
        .children(conecta)
        .child(nota(ayuda.into()))
}

fn casilla(nombre: &'static str, puesta: bool, cx: &mut Context<Pizarra>, f: Accion) -> AnyElement {
    let marca = div().size(px(14.0)).p(px(2.0)).rounded(px(3.0)).border_1().border_color(rgb(0xadb5bd)).when(puesta, |d| d.child(div().size_full().rounded(px(1.0)).bg(rgb(0x1971c2))));
    boton(nombre, div().flex().items_center().gap(px(7.0)).child(marca).child(nombre), true, cx, f)
}

/// Cómo colocar lo seleccionado o, si no hay varios, toda la pizarra.
pub fn orden(varios: bool, cx: &mut Context<Pizarra>) -> impl IntoElement + use<> {
    let que = if varios { "Ordenar lo seleccionado" } else { "Ordenar toda la pizarra" };
    let opciones: [(&str, &str, Accion); 3] = [
        ("En vertical", "uno debajo de otro", |p, _, cx| p.ordena(Orden::Vertical, cx)),
        ("En horizontal", "uno al lado de otro", |p, _, cx| p.ordena(Orden::Horizontal, cx)),
        ("Por pizarras", "hacia abajo y sigue al lado", |p, _, cx| p.ordena(Orden::Pizarras, cx)),
    ];
    panel().right(px(10.0)).top(px(52.0)).w(px(300.0)).flex_col().child(div().px(px(8.0)).py(px(3.0)).text_color(rgb(0x868e96)).child(que)).children(opciones.map(|(nombre, detalle, f)| {
        let fila = div().flex().justify_between().child(nombre).child(div().text_color(rgb(0x868e96)).child(detalle));
        boton(nombre, fila, true, cx, f)
    }))
}

fn casa() -> impl IntoElement {
    canvas(|_, _, _| {}, |b, _, window, _| pinta::casa(b.origin, rgb(0x343a40).into(), window)).size(px(16.0)).my(px(1.5))
}

/// Una luna para pasar al modo oscuro y un sol para volver.
fn astro() -> impl IntoElement {
    let dibuja = if tema::oscuro() { pinta::sol } else { pinta::luna };
    canvas(|_, _, _| {}, move |b, _, window, _| dibuja(b.origin, rgb(0x343a40).into(), window)).size(px(16.0)).my(px(1.5))
}

/// Modo claro u oscuro, zoom de la pizarra y vuelta a la vista inicial.
pub fn vista(p: &Pizarra, cx: &mut Context<Pizarra>) -> impl IntoElement {
    panel()
        .right(px(10.0))
        .bottom(px(10.0))
        .items_center()
        .child(boton("modo", astro(), true, cx, |p, _, cx| p.cambia_modo(cx)))
        .child(div().w(px(1.0)).h(px(16.0)).mx(px(2.0)).bg(rgb(0xdee2e6)))
        .child(boton("alejar", "−", true, cx, |p, _, cx| p.acerca_centro(0.8, cx)))
        .child(div().w(px(44.0)).flex().justify_center().text_color(rgb(0x868e96)).child(format!("{:.0} %", p.zoom() * 100.0)))
        .child(boton("acercar", "+", true, cx, |p, _, cx| p.acerca_centro(1.25, cx)))
        .child(boton("inicio", casa(), true, cx, |p, _, cx| p.inicio(cx)))
}

/// Botones de la gráfica seleccionada.
pub fn grafica(x: f32, y: f32, cx: &mut Context<Pizarra>) -> impl IntoElement + use<> {
    panel()
        .left(px(x))
        .top(px(y))
        .items_center()
        .p(px(2.0))
        .child(boton("g-alejar", "−", true, cx, |p, _, cx| p.acerca_grafica(0.8, cx)))
        .child(boton("g-acercar", "+", true, cx, |p, _, cx| p.acerca_grafica(1.25, cx)))
        .child(boton("g-inicio", casa(), true, cx, |p, _, cx| p.ajusta_grafica(|g| g.inicio(), cx)))
        .child(boton("g-editar", "Editar", true, cx, |p, window, cx| p.edita_grafica(window, cx)))
        .child(boton("g-quitar", "Quitar", true, cx, |p, _, cx| p.borra_seleccion(cx)))
}
