//! Campo de texto de una línea, con selección, portapapeles y acentos.

use std::ops::Range;

use nucleo::natural;

use gpui::{
    Bounds, ClipboardItem, Context, ElementInputHandler, EntityInputHandler, EventEmitter, FocusHandle, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, Pixels, Point, Render, ShapedLine, TextAlign, TextRun, UTF16Selection, UnderlineStyle, Window, canvas, div, fill, font, point,
    prelude::*, px, size,
};

use crate::tema::{rgb, rgba};

const LETRA: f32 = 15.0;
const ALTO: f32 = 22.0;

pub enum Evento {
    Cambia,
    Confirma,
    /// Confirma y quiere seguir escribiendo debajo.
    Sigue,
    Cancela,
}

pub struct Entrada {
    pub foco: FocusHandle,
    texto: String,
    /// En una ecuación o una función, Tab va de casilla en casilla.
    casillas: bool,
    /// Lo que había antes de cada cambio, para Ctrl+Z.
    atras: Vec<(String, Range<usize>)>,
    /// Selección en bytes; el cursor está al final, o al principio si `al_reves`.
    sel: Range<usize>,
    al_reves: bool,
    /// Texto que el método de entrada aún está componiendo.
    marcado: Option<Range<usize>>,
    linea: Option<ShapedLine>,
    limites: Bounds<Pixels>,
}

impl EventEmitter<Evento> for Entrada {}

impl Entrada {
    pub fn new(texto: String, casillas: bool, cx: &mut Context<Self>) -> Self {
        let n = texto.len();
        Self { foco: cx.focus_handle(), texto, casillas, atras: Vec::new(), sel: n..n, al_reves: false, marcado: None, linea: None, limites: Bounds::default() }
    }

    pub fn texto(&self) -> &str {
        &self.texto
    }

    fn cursor(&self) -> usize {
        if self.al_reves { self.sel.start } else { self.sel.end }
    }

    fn antes(&self, i: usize) -> usize {
        self.texto[..i].char_indices().next_back().map_or(0, |(i, _)| i)
    }

    fn despues(&self, i: usize) -> usize {
        self.texto[i..].chars().next().map_or(i, |c| i + c.len_utf8())
    }

    fn lleva_a(&mut self, i: usize, seleccionando: bool, cx: &mut Context<Self>) {
        if seleccionando {
            let ancla = if self.al_reves { self.sel.end } else { self.sel.start };
            self.al_reves = i < ancla;
            self.sel = i.min(ancla)..i.max(ancla);
        } else {
            self.sel = i..i;
            self.al_reves = false;
        }
        cx.notify();
    }

    fn pone(&mut self, r: Range<usize>, nuevo: &str, cx: &mut Context<Self>) {
        let mut t = self.texto.clone();
        t.replace_range(r.clone(), nuevo);
        let fin = r.start + nuevo.len();
        self.queda(t, fin..fin, cx);
    }

    /// Lo que hace un botón: `f` recibe el texto y lo elegido, y los devuelve cambiados.
    pub fn cambia(&mut self, f: impl FnOnce(&str, Range<usize>) -> (String, Range<usize>), cx: &mut Context<Self>) {
        let (t, sel) = f(&self.texto, self.sel.clone());
        self.queda(t, sel, cx);
    }

    /// Borra lo elegido o, si no hay nada, lo de antes (o después) del cursor.
    pub fn borra(&mut self, delante: bool, cx: &mut Context<Self>) {
        let r = match (self.sel.is_empty(), delante) {
            (false, _) => self.sel.clone(),
            (true, true) => self.sel.end..self.despues(self.sel.end),
            (true, false) => self.antes(self.sel.start)..self.sel.start,
        };
        if !r.is_empty() {
            self.pone(r, "", cx);
        }
    }

    /// A la siguiente casilla o, si no quedan, fuera del paréntesis.
    pub fn salta(&mut self, atras: bool, cx: &mut Context<Self>) {
        self.sel = natural::salta(&self.texto, &self.sel, atras);
        self.al_reves = false;
        cx.notify();
    }

    /// A la primera casilla sin rellenar, si hay alguna.
    pub fn a_la_casilla(&mut self, cx: &mut Context<Self>) {
        if let Some(i) = self.texto.find('□') {
            self.sel = i..i + '□'.len_utf8();
            self.al_reves = false;
            cx.notify();
        }
    }

    fn queda(&mut self, texto: String, sel: Range<usize>, cx: &mut Context<Self>) {
        let antes = std::mem::replace(&mut self.texto, texto);
        // Lo que se está componiendo aún no cuenta como un cambio.
        if self.marcado.is_none() && antes != self.texto {
            self.atras.push((antes, self.sel.clone()));
        }
        self.sel = sel;
        self.al_reves = false;
        self.marcado = None;
        cx.emit(Evento::Cambia);
        cx.notify();
    }

    fn tecla(&mut self, ev: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let m = &ev.keystroke.modifiers;
        let (ctrl, mayus) = (m.control || m.platform, m.shift);
        let vacia = self.sel.is_empty();
        match ev.keystroke.key.as_str() {
            "enter" => cx.emit(if mayus { Evento::Sigue } else { Evento::Confirma }),
            "escape" => cx.emit(Evento::Cancela),
            "backspace" => self.borra(false, cx),
            "delete" => self.borra(true, cx),
            "left" => {
                let i = if vacia || mayus { self.antes(self.cursor()) } else { self.sel.start };
                self.lleva_a(i, mayus, cx);
            }
            "right" => {
                let i = if vacia || mayus { self.despues(self.cursor()) } else { self.sel.end };
                self.lleva_a(i, mayus, cx);
            }
            "tab" if self.casillas => self.salta(mayus, cx),
            "z" if ctrl => {
                if let Some((t, sel)) = self.atras.pop() {
                    (self.texto, self.sel) = (t, sel);
                    (self.al_reves, self.marcado) = (false, None);
                    cx.emit(Evento::Cambia);
                    cx.notify();
                }
            }
            "home" => self.lleva_a(0, mayus, cx),
            "end" => self.lleva_a(self.texto.len(), mayus, cx),
            "a" if ctrl => {
                self.sel = 0..self.texto.len();
                self.al_reves = false;
                cx.notify();
            }
            "c" | "x" if ctrl => {
                if !vacia {
                    cx.write_to_clipboard(ClipboardItem::new_string(self.texto[self.sel.clone()].to_string()));
                    if ev.keystroke.key == "x" {
                        self.pone(self.sel.clone(), "", cx);
                    }
                }
            }
            "v" if ctrl => {
                if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
                    self.pone(self.sel.clone(), &t, cx);
                }
            }
            // Lo demás sigue su camino y llega como texto.
            _ => return,
        }
        cx.stop_propagation();
    }

    fn indice(&self, p: Point<Pixels>) -> usize {
        self.linea.as_ref().map_or(0, |l| l.closest_index_for_x(p.x - self.limites.origin.x)).min(self.texto.len())
    }

    fn de_utf16(&self, r: &Range<usize>) -> Range<usize> {
        let byte = |n: usize| {
            let mut u = 0;
            self.texto.char_indices().find(|(_, c)| { let ya = u >= n; u += c.len_utf16(); ya }).map_or(self.texto.len(), |(i, _)| i)
        };
        byte(r.start)..byte(r.end.max(r.start))
    }

    fn a_utf16(&self, r: &Range<usize>) -> Range<usize> {
        let u = |i: usize| self.texto[..i].encode_utf16().count();
        u(r.start)..u(r.end)
    }
}

impl EntityInputHandler for Entrada {
    fn text_for_range(&mut self, r: Range<usize>, real: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        let b = self.de_utf16(&r);
        real.replace(self.a_utf16(&b));
        Some(self.texto[b].to_string())
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: self.a_utf16(&self.sel), reversed: self.al_reves })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marcado.as_ref().map(|r| self.a_utf16(r))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.marcado = None;
        cx.notify();
    }

    fn replace_text_in_range(&mut self, r: Option<Range<usize>>, nuevo: &str, _: &mut Window, cx: &mut Context<Self>) {
        let r = r.map(|r| self.de_utf16(&r)).or(self.marcado.clone()).unwrap_or(self.sel.clone());
        // El «)» que ya puso un botón no se escribe dos veces.
        let cerrado = || self.texto.matches('(').count() <= self.texto.matches(')').count();
        if self.casillas && nuevo == ")" && r.is_empty() && self.texto[r.end..].starts_with(')') && cerrado() {
            return self.lleva_a(r.end + 1, false, cx);
        }
        self.pone(r, nuevo, cx);
    }

    fn replace_and_mark_text_in_range(&mut self, r: Option<Range<usize>>, nuevo: &str, sel: Option<Range<usize>>, _: &mut Window, cx: &mut Context<Self>) {
        let r = r.map(|r| self.de_utf16(&r)).or(self.marcado.clone()).unwrap_or(self.sel.clone());
        let inicio = r.start;
        self.pone(r, nuevo, cx);
        self.marcado = (!nuevo.is_empty()).then(|| inicio..inicio + nuevo.len());
        if let Some(s) = sel {
            let base = self.a_utf16(&(0..inicio)).end;
            self.sel = self.de_utf16(&(base + s.start..base + s.end));
        }
    }

    fn bounds_for_range(&mut self, r: Range<usize>, b: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let r = self.de_utf16(&r);
        let l = self.linea.as_ref()?;
        let (x0, x1) = (l.x_for_index(r.start), l.x_for_index(r.end));
        Some(Bounds { origin: point(b.origin.x + x0, b.origin.y), size: size(x1 - x0, b.size.height) })
    }

    fn character_index_for_point(&mut self, p: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        let i = self.indice(p);
        Some(self.a_utf16(&(0..i)).end)
    }
}

impl Render for Entrada {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let yo = cx.entity();
        let ancho = self.linea.as_ref().map_or(0.0, |l| f32::from(l.width)) + 24.0;
        div()
            .track_focus(&self.foco)
            .on_key_down(cx.listener(Self::tecla))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|e, ev: &MouseDownEvent, window, cx| {
                    window.focus(&e.foco, cx);
                    let i = e.indice(ev.position);
                    if ev.click_count > 1 {
                        e.sel = 0..e.texto.len();
                        e.al_reves = false;
                        cx.notify();
                    } else {
                        e.lleva_a(i, ev.modifiers.shift, cx);
                    }
                }),
            )
            .on_mouse_move(cx.listener(|e, ev: &MouseMoveEvent, _, cx| {
                if ev.pressed_button == Some(MouseButton::Left) {
                    let i = e.indice(ev.position);
                    e.lleva_a(i, true, cx);
                }
            }))
            .cursor_text()
            .w(px(ancho.clamp(300.0, 700.0)))
            .h(px(ALTO))
            .child(
                canvas(
                    |_, _, _| {},
                    move |b, _, window, cx| {
                        let e = yo.read(cx);
                        let (texto, sel, marcado, cursor, foco) = (e.texto.clone(), e.sel.clone(), e.marcado.clone(), e.cursor(), e.foco.clone());
                        window.handle_input(&foco, ElementInputHandler::new(b, yo.clone()), cx);
                        let run = |len, subraya: bool| TextRun {
                            len,
                            font: font(".SystemUIFont"),
                            color: rgb(0x1e1e1e).into(),
                            background_color: None,
                            underline: subraya.then(|| UnderlineStyle { thickness: px(1.0), color: None, wavy: false }),
                            strikethrough: None,
                        };
                        let runs: Vec<_> = match marcado {
                            Some(m) => [run(m.start, false), run(m.len(), true), run(texto.len() - m.end, false)].into_iter().filter(|r| r.len > 0).collect(),
                            None => vec![run(texto.len(), false)],
                        };
                        let l = window.text_system().shape_line(texto.into(), px(LETRA), &runs, None);
                        let x = |i| b.origin.x + l.x_for_index(i);
                        if !sel.is_empty() {
                            window.paint_quad(fill(Bounds { origin: point(x(sel.start), b.origin.y), size: size(x(sel.end) - x(sel.start), px(ALTO)) }, rgba(0x1971c240)));
                        }
                        let _ = l.paint(b.origin, px(ALTO), TextAlign::Left, None, window, cx);
                        if foco.is_focused(window) {
                            window.paint_quad(fill(Bounds { origin: point(x(cursor), b.origin.y + px(2.0)), size: size(px(1.5), px(ALTO - 4.0)) }, rgb(0x1971c2)));
                        }
                        yo.update(cx, |e, _| {
                            e.linea = Some(l);
                            e.limites = b;
                        });
                    },
                )
                .size_full(),
            )
    }
}
