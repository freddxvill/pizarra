//! Autoprueba: usa la ventana como lo haría una persona. Los clics y teclas
//! entran por el mismo camino que los reales, pero solo en esta ventana.

use std::time::Duration;

use gpui::{App, AsyncWindowContext, ClipboardEntry, Entity, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, ScrollDelta, ScrollEvent, Window, point, px};
use nucleo::documento::{Documento, Forma};
use nucleo::grafica::Grafica;
use nucleo::orden::{INICIO, PIZARRA};
use nucleo::pieza::Clase;
use resvg::tiny_skia::Pixmap;

use crate::agentes::Estado;
use crate::{archivo, botones, tema};
use crate::pizarra::{Herramienta, Pizarra};

type P = (f32, f32);

/// Calcula primero el resultado y luego lo anota.
macro_rules! comprueba {
    ($m:expr, $que:expr, $bien:expr $(,)?) => {{
        let bien = $bien;
        $m.comprueba($que, bien);
    }};
}

struct Mano {
    p: Entity<Pizarra>,
    cx: AsyncWindowContext,
    fallos: usize,
    hechas: usize,
}

impl Mano {
    async fn espera(&mut self, ms: u64) {
        self.cx.background_executor().timer(Duration::from_millis(ms)).await;
    }

    async fn envia(&mut self, e: PlatformInput) {
        let _ = self.cx.update(|window, cx| window.dispatch_event(e, cx));
        self.espera(25).await;
    }

    async fn mueve(&mut self, a: P, pulsado: bool) {
        let e = MouseMoveEvent { position: point(px(a.0), px(a.1)), pressed_button: pulsado.then_some(MouseButton::Left), modifiers: Modifiers::default() };
        self.envia(PlatformInput::MouseMove(e)).await;
    }

    async fn pulsa(&mut self, a: P, veces: usize) {
        self.mueve(a, false).await;
        let e = MouseDownEvent { button: MouseButton::Left, position: point(px(a.0), px(a.1)), modifiers: Modifiers::default(), click_count: veces, first_mouse: false };
        self.envia(PlatformInput::MouseDown(e)).await;
    }

    async fn suelta(&mut self, a: P, veces: usize) {
        let e = MouseUpEvent { button: MouseButton::Left, position: point(px(a.0), px(a.1)), modifiers: Modifiers::default(), click_count: veces };
        self.envia(PlatformInput::MouseUp(e)).await;
    }

    async fn clic(&mut self, a: P) {
        self.pulsa(a, 1).await;
        self.suelta(a, 1).await;
    }

    async fn arrastra(&mut self, puntos: &[P]) {
        self.pulsa(puntos[0], 1).await;
        for p in &puntos[1..] {
            self.mueve(*p, true).await;
        }
        self.suelta(puntos[puntos.len() - 1], 1).await;
    }

    /// Arrastra con el botón derecho.
    async fn arrastra_derecho(&mut self, de: P, a: P) {
        let punto = |p: P| point(px(p.0), px(p.1));
        let (button, modifiers) = (MouseButton::Right, Modifiers::default());
        self.mueve(de, false).await;
        self.envia(PlatformInput::MouseDown(MouseDownEvent { button, position: punto(de), modifiers, click_count: 1, first_mouse: false })).await;
        self.envia(PlatformInput::MouseMove(MouseMoveEvent { position: punto(a), pressed_button: Some(button), modifiers })).await;
        self.envia(PlatformInput::MouseUp(MouseUpEvent { button, position: punto(a), modifiers, click_count: 1 })).await;
    }

    /// La gráfica de la prueba: el séptimo objeto.
    fn grafica(&mut self) -> Grafica {
        match self.forma(6) {
            Some(Forma::Grafica(g)) => g,
            _ => Grafica::new((0.0, 0.0), 1.0, Vec::new()),
        }
    }

    async fn tecla(&mut self, t: &'static str) {
        let k = Keystroke::parse(t).expect(t);
        let _ = self.cx.update(|window, cx| window.dispatch_keystroke(k, cx));
        self.espera(25).await;
    }

    /// Letra a letra, como llegan del teclado (incluidos acentos y símbolos).
    async fn escribe(&mut self, t: &str) {
        for c in t.chars() {
            let k = Keystroke { modifiers: Modifiers::default(), key: c.to_lowercase().to_string(), key_char: Some(c.to_string()) };
            let _ = self.cx.update(|window, cx| window.dispatch_keystroke(k, cx));
            self.espera(8).await;
        }
        self.espera(40).await;
    }

    async fn rueda(&mut self, a: P, lineas: f32) {
        let e = ScrollEvent { position: point(px(a.0), px(a.1)), delta: ScrollDelta::Lines(point(0.0, lineas)), ..Default::default() };
        self.envia(PlatformInput::Scroll(e)).await;
    }

    fn mira<R>(&mut self, f: impl FnOnce(&Pizarra) -> R) -> R {
        self.cx.update(|_, cx: &mut App| f(self.p.read(cx))).expect("la ventana sigue abierta")
    }

    fn comprueba(&mut self, que: &str, bien: bool) {
        self.hechas += 1;
        self.fallos += !bien as usize;
        println!("{} {que}", if bien { "  bien " } else { " FALLO " });
    }

    /// Cuántos objetos hay y qué forma tiene el último.
    fn ultimo(&mut self) -> (usize, Option<Forma>) {
        self.mira(|p| (p.doc.objetos().len(), p.doc.objetos().last().map(|o| o.forma.clone())))
    }

    fn forma(&mut self, i: usize) -> Option<Forma> {
        self.mira(|p| p.doc.objetos().get(i).map(|o| o.forma.clone()))
    }

    async fn abre_compartir(&mut self) {
        let p = self.p.clone();
        let _ = self.cx.update(|window, cx| p.update(cx, |p, cx| p.alterna_compartir(window, cx)));
        self.espera(60).await;
    }

    /// Lo que dice la pizarra cuando termina de preparar lo que se comparte.
    async fn compartido(&mut self) -> String {
        for _ in 0..100 {
            self.espera(100).await;
            let t = self.mira(|p| p.aviso().unwrap_or("…").to_string());
            if !t.ends_with('…') {
                return t;
            }
        }
        String::new()
    }

    /// Avisa al guion de fuera para que haga una captura.
    async fn captura(&mut self, nombre: &str) {
        self.espera(250).await;
        println!("CAPTURA {nombre}");
        self.espera(900).await;
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Parte {
    Pizarra,
    Ecuaciones,
    Funciones,
}

pub fn corre(p: Entity<Pizarra>, parte: Parte, window: &mut Window, cx: &mut App) {
    window
        .spawn(cx, async move |cx| {
            let mut m = Mano { p, cx: cx.clone(), fallos: 0, hechas: 0 };
            m.espera(800).await;
            match parte {
                Parte::Pizarra => guion(&mut m).await,
                Parte::Ecuaciones => ecuaciones(&mut m).await,
                Parte::Funciones => funciones(&mut m).await,
            }
            println!("autoprueba: {} comprobaciones, {} fallos", m.hechas, m.fallos);
            std::process::exit((m.fallos > 0) as i32);
        })
        .detach();
}

async fn guion(m: &mut Mano) {
    // Lápiz: una onda.
    m.tecla("p").await;
    let h = m.mira(|p| p.herramienta);
    comprueba!(m, "la tecla P elige el lápiz", h == Herramienta::Lapiz);
    let onda: Vec<P> = (0..40).map(|i| (200.0 + 6.0 * i as f32, 120.0 + 30.0 * (i as f32 / 5.0).sin())).collect();
    m.arrastra(&onda).await;
    let (n, f) = m.ultimo();
    comprueba!(m, "arrastrar con el lápiz deja un trazo", n == 1 && matches!(&f, Some(Forma::Trazo { puntos, .. }) if puntos.len() > 8 && puntos.len() < 40));

    // Formas, con los botones de la barra.
    m.clic((60.0, 130.0)).await;
    let h = m.mira(|p| p.herramienta);
    comprueba!(m, "un clic en la barra elige herramienta y no dibuja", h != Herramienta::Lapiz && m.ultimo().0 == 1);
    for (tecla, de, a) in [("r", (500.0, 90.0), (620.0, 160.0)), ("o", (660.0, 90.0), (780.0, 160.0)), ("a", (500.0, 190.0), (620.0, 230.0)), ("l", (660.0, 230.0), (780.0, 190.0))] {
        m.tecla(tecla).await;
        m.arrastra(&[de, ((de.0 + a.0) / 2.0, (de.1 + a.1) / 2.0), a]).await;
    }
    let formas = m.mira(|p| p.doc.objetos().iter().skip(1).map(|o| o.forma.clone()).collect::<Vec<_>>());
    comprueba!(
        m,
        "rectángulo, elipse, flecha y línea",
        matches!(&formas[..], [Forma::Rectangulo { .. }, Forma::Elipse { .. }, Forma::Recta { flecha: true, .. }, Forma::Recta { flecha: false, .. }]),
    );
    m.tecla("r").await;
    m.clic((900.0, 300.0)).await;
    comprueba!(m, "un clic suelto no crea una forma vacía", m.ultimo().0 == 5);

    // Ecuación, con error a medias y vista previa.
    m.tecla("e").await;
    m.clic((200.0, 200.0)).await;
    m.escribe(r"\frac{d}{dx}\int_a^x f(t)\,dt").await;
    m.captura("ecuacion").await;
    m.tecla("enter").await;
    let (n, f) = m.ultimo();
    comprueba!(m, "la ecuación se crea tal como se escribió", n == 6 && matches!(&f, Some(Forma::Formula { latex, .. }) if latex == r"\frac{d}{dx}\int_a^x f(t)\,dt"));
    m.clic((300.0, 420.0)).await;
    m.escribe(r"\frac{1").await;
    m.tecla("enter").await;
    let abierto = m.mira(|p| p.editor.as_ref().is_some_and(|e| e.con_error()));
    comprueba!(m, "con LaTeX incompleto avisa y no crea nada", abierto && m.ultimo().0 == 6);
    m.clic((60.0, 57.0)).await;
    let sigue = m.mira(|p| p.editor.is_some() && p.herramienta == Herramienta::Ecuacion && p.aviso().is_some());
    comprueba!(m, "cambiar de herramienta no tira una ecuación a medias", sigue);
    m.tecla("escape").await;
    let abierto = m.mira(|p| p.editor.is_some() || p.aviso().is_some());
    comprueba!(m, "Esc cancela", !abierto && m.ultimo().0 == 6);

    // Gráfica: nace seleccionada, con su zoom, su tamaño y su sitio.
    m.tecla("f").await;
    m.clic((650.0, 250.0)).await;
    m.escribe("y = 2sin(x); x^2/4 - 3").await;
    m.captura("grafica").await;
    m.tecla("enter").await;
    let (n, g0) = (m.ultimo().0, m.grafica());
    let (mover, vista) = m.mira(|p| (p.herramienta == Herramienta::Mover, p.vista));
    comprueba!(m, "las funciones se crean en un cuadro mediano", n == 7 && mover && g0.funciones == ["y = 2sin(x)", "x^2/4 - 3"] && (g0.ancho - 6.0).abs() < 1e-9);
    for _ in 0..3 {
        m.rueda((860.0, 350.0), 1.0).await;
    }
    let (g, igual) = (m.grafica(), m.mira(|p| p.vista == vista));
    comprueba!(m, "la rueda sobre la gráfica acerca solo sus ejes", igual && g.escala > g0.escala * 1.3 && g.en == g0.en && g.ancho == g0.ancho);
    m.arrastra_derecho((860.0, 350.0), (900.0, 380.0)).await;
    let (g2, igual) = (m.grafica(), m.mira(|p| p.vista == vista));
    let corrido = ((g.centro.0 - g2.centro.0) * g.escala * 70.0 - 40.0).abs() < 0.5;
    comprueba!(m, "el botón derecho mueve los ejes por dentro", igual && corrido && g2.en == g0.en);
    m.captura("elegida").await;
    m.clic((721.0, 184.0)).await;
    let g = m.grafica();
    comprueba!(m, "la casa de la gráfica devuelve sus ejes", g == g0);
    m.arrastra(&[(1068.0, 489.0), (1030.0, 470.0), (998.0, 438.4)]).await;
    let g = m.grafica();
    let tramo = |g: &Grafica| g.vista(70.0).rango_x();
    comprueba!(m, "tirar de una esquina cambia el tamaño y no el tramo de x", (g.ancho * 70.0 - 350.0).abs() < 1.0 && g.en == g0.en && (tramo(&g).0 - tramo(&g0).0).abs() < 1e-9);
    m.tecla("p").await;
    m.arrastra(&[(700.0, 300.0), (730.0, 320.0), (760.0, 300.0)]).await;
    let trazo = m.forma(7);
    m.tecla("v").await;
    m.arrastra(&[(900.0, 400.0), (880.0, 410.0), (860.0, 420.0)]).await;
    let (g3, trazo2) = (m.grafica(), m.forma(7));
    let d = (g3.en.0 - g.en.0, g3.en.1 - g.en.1);
    let junto = trazo.zip(trazo2).is_some_and(|(mut a, b)| { a.mueve(d.0, d.1); a == b });
    comprueba!(m, "al mover la gráfica, lo anotado encima va con ella", junto && (d.0 * 70.0 + 40.0).abs() < 0.5 && (d.1 * 70.0 + 20.0).abs() < 0.5);
    for _ in 0..3 {
        m.tecla("ctrl-z").await;
    }
    let g = m.grafica();
    comprueba!(m, "cada gesto es un paso de deshacer", g == g0 && m.ultimo().0 == 7);
    m.tecla("escape").await;

    // Texto con acentos y edición dentro del campo.
    m.tecla("t").await;
    m.clic((200.0, 330.0)).await;
    m.escribe("Áreaa bajo la función — ñandú").await;
    m.tecla("home").await;
    for _ in 0..4 {
        m.tecla("right").await;
    }
    m.tecla("delete").await;
    m.tecla("end").await;
    m.tecla("shift-left").await;
    m.tecla("shift-left").await;
    m.escribe("ú!").await;
    m.tecla("enter").await;
    let (n, f) = m.ultimo();
    comprueba!(m, "texto con acentos, corregido con el teclado", n == 8 && matches!(&f, Some(Forma::Texto { texto, .. }) if texto == "Área bajo la función — ñanú!"));
    let teclas = m.mira(|p| p.herramienta);
    comprueba!(m, "escribir no dispara los atajos", teclas == Herramienta::Texto);

    // Seguir escribiendo hacia abajo.
    m.clic((200.0, 400.0)).await;
    m.escribe("uno").await;
    m.tecla("shift-enter").await;
    m.escribe("dos").await;
    m.tecla("enter").await;
    let bien = matches!((m.forma(8), m.forma(9)), (Some(Forma::Texto { en: a, texto: x, .. }), Some(Forma::Texto { en: b, texto: y, .. })) if x == "uno" && y == "dos" && a.0 == b.0 && b.1 < a.1);
    comprueba!(m, "Mayús+Enter sigue en la línea de abajo", bien);
    m.tecla("ctrl-z").await;
    m.tecla("ctrl-z").await;

    // Teclado de verdad: las pulsaciones las envía a esta ventana el guion de fuera.
    m.clic((200.0, 480.0)).await;
    println!("TECLAS dead_acute a ntilde dead_diaeresis u x dead_circumflex 2 y dead_circumflex space 3 backslash braceleft braceright");
    m.espera(2500).await;
    let (_, texto) = (m.tecla("enter").await, m.ultimo().1);
    println!("  llegó: {texto:?}");
    comprueba!(m, "acentos y símbolos con las teclas muertas del teclado", matches!(&texto, Some(Forma::Texto { texto, .. }) if texto == "áñüx²y^3\\{}"));
    m.tecla("ctrl-z").await;
    // ^ junto a un paréntesis, un signo o una letra se convierte en otra cosa.
    m.tecla("e").await;
    m.clic((200.0, 480.0)).await;
    println!("TECLAS x dead_circumflex parenleft n plus 1 parenright slash 2 minus e dead_circumflex minus t dead_circumflex s Tab");
    m.espera(2500).await;
    let (_, forma) = (m.tecla("enter").await, m.ultimo().1);
    println!("  llegó: {forma:?}");
    comprueba!(m, "exponentes con la tecla ^ muerta del teclado", matches!(&forma, Some(Forma::Formula { latex, .. }) if latex == r"\frac{x^{n+1}}{2}-e^{-t^{s}}"));
    m.tecla("ctrl-z").await;

    // Seleccionar y mover la ecuación.
    m.tecla("v").await;
    let antes = m.forma(5);
    m.arrastra(&[(215.0, 215.0), (260.0, 240.0), (315.0, 265.0)]).await;
    let (despues, escala) = (m.forma(5), m.mira(|p| p.vista.escala));
    let bien = match (&antes, &despues) {
        (Some(Forma::Formula { en: a, .. }), Some(Forma::Formula { en: b, .. })) => ((b.0 - a.0) * escala - 100.0).abs() < 0.5 && ((a.1 - b.1) * escala - 50.0).abs() < 0.5,
        _ => false,
    };
    comprueba!(m, "arrastrar mueve la ecuación con el cursor", bien);
    m.captura("todo").await;

    // Doble clic para editar.
    m.pulsa((315.0, 265.0), 1).await;
    m.suelta((315.0, 265.0), 1).await;
    m.pulsa((315.0, 265.0), 2).await;
    m.suelta((315.0, 265.0), 2).await;
    m.tecla("end").await;
    m.escribe("=f(x)").await;
    m.tecla("enter").await;
    let latex = m.forma(5);
    comprueba!(m, "doble clic edita la ecuación", matches!(&latex, Some(Forma::Formula { latex, .. }) if latex == r"\frac{d}{dx}\,\int_{a}^{x}f(t)\,dt=f(x)") && m.ultimo().0 == 8);

    // Deshacer y rehacer.
    m.tecla("ctrl-z").await;
    m.tecla("ctrl-z").await;
    let vuelta = m.forma(5);
    comprueba!(m, "Ctrl+Z deshace la edición y el movimiento", vuelta == antes);
    m.tecla("ctrl-shift-z").await;
    m.tecla("ctrl-y").await;
    let otra = m.forma(5);
    comprueba!(m, "Ctrl+Mayús+Z y Ctrl+Y rehacen", otra == latex);

    // Zoom sobre un punto y encuadre.
    let ancla = m.mira(|p| p.vista.a_mundo(400.0, 300.0));
    for _ in 0..4 {
        m.rueda((400.0, 300.0), 1.0).await;
    }
    let (e2, ancla2) = m.mira(|p| (p.vista.escala, p.vista.a_mundo(400.0, 300.0)));
    comprueba!(m, "la rueda acerca sin mover el punto bajo el cursor", e2 > escala * 1.2 && (ancla.0 - ancla2.0).abs() < 1e-6 && (ancla.1 - ancla2.1).abs() < 1e-6);
    m.espera(400).await;
    m.captura("zoom").await;

    // Alejar del todo y volver con la casa.
    for _ in 0..25 {
        m.rueda((400.0, 520.0), -1.0).await;
    }
    let lejos = m.mira(|p| p.zoom());
    m.captura("lejos").await;
    let (ancho, alto) = m.mira(|p| (p.vista.ancho as f32, p.vista.alto as f32));
    m.clic((ancho - 32.0, alto - 27.0)).await;
    let vuelta = m.mira(|p| p.vista == vista);
    comprueba!(m, "alejar tiene tope y la casa vuelve a la vista inicial", (lejos - 0.1).abs() < 1e-9 && vuelta);
    m.tecla("right").await;
    let lado = m.mira(|p| p.vista.centro);
    m.tecla("home").await;
    let vuelta = m.mira(|p| p.vista == vista);
    comprueba!(m, "las flechas pasan a la pizarra de al lado e Inicio vuelve", lado == (PIZARRA.0, 0.0) && vuelta);

    // Borrador: pasa rápido por encima del rectángulo y la elipse.
    m.tecla("b").await;
    m.arrastra(&[(480.0, 125.0), (800.0, 125.0), (1000.0, 350.0)]).await;
    let quedan = m.mira(|p| p.doc.objetos().iter().map(|o| o.id).collect::<Vec<_>>());
    comprueba!(m, "el borrador quita lo que cruza aunque vaya rápido, menos la gráfica", quedan == [1, 4, 5, 6, 7, 9]);
    m.tecla("ctrl-z").await;
    comprueba!(m, "borrar es un solo paso de deshacer", m.ultimo().0 == 8);

    // Ordenar por pizarras, desde el menú.
    m.tecla("v").await;
    let antes = m.mira(|p| p.doc.objetos().to_vec());
    let p = m.p.clone();
    let _ = m.cx.update(|_, cx| p.update(cx, |p, cx| p.alterna_orden(cx)));
    m.captura("menu").await;
    m.clic((ancho - 200.0, 146.0)).await;
    m.captura("pizarras").await;
    let g = m.grafica();
    let columna = (g.en.0 - INICIO.0) / PIZARRA.0;
    let cambiado = m.mira(|p| p.doc.objetos() != antes);
    comprueba!(m, "«Por pizarras» coloca cada cosa en su columna", cambiado && (columna - columna.round()).abs() < 1e-9 && g.en.1 <= INICIO.1 + 1e-9);
    m.tecla("ctrl-z").await;
    let vuelta = m.mira(|p| p.doc.objetos() == antes);
    comprueba!(m, "ordenar es un solo paso de deshacer", vuelta);

    // Seleccionar todo, color y suprimir.
    m.tecla("ctrl-a").await;
    m.tecla("delete").await;
    comprueba!(m, "Ctrl+A y Supr vacían la pizarra", m.ultimo().0 == 0);
    m.tecla("ctrl-z").await;

    // Guardado automático.
    m.espera(1500).await;
    let (ruta, pendiente) = m.mira(|p| (p.ruta().map(|r| r.to_path_buf()), p.sin_guardar()));
    let ruta = ruta.unwrap_or_default();
    let leido = std::fs::read_to_string(&ruta).map_err(|e| e.to_string()).and_then(|t| Documento::de_json(&t));
    let iguales = m.mira(|p| leido.as_ref().is_ok_and(|(d, _)| d.objetos() == p.doc.objetos()));
    comprueba!(m, "se guarda solo y el archivo contiene lo mismo", !pendiente && iguales);

    // Compartir: una imagen de todo, otra de una parte, al portapapeles y una copia.
    let carpeta = ruta.with_file_name("Compartido");
    let nombre = archivo::nombre(&ruta);
    let imagen = |n: &str| std::fs::read(carpeta.join(format!("{nombre}{n}.png"))).ok().and_then(|d| Pixmap::decode_png(&d).ok());
    let esquina = |p: &Pixmap| p.pixel(0, 0).map(|c| (c.red(), c.green(), c.blue()));
    let antes = m.mira(|p| (p.doc.estado(), p.vista));
    // El botón «Compartir», a la izquierda de «Pizarra 1».
    m.clic((ancho - 203.0, 29.0)).await;
    m.espera(60).await;
    m.clic((ancho - 200.0, 98.0)).await;
    let dice = m.compartido().await;
    let toda = imagen("");
    comprueba!(m, "«Guardar como PNG» deja la pizarra entera en Compartido", dice.starts_with("Guardada en ") && toda.as_ref().is_some_and(|p| p.width() > 1000 && esquina(p) == Some((0xf9, 0xf9, 0xf6))));
    m.captura("compartida").await;
    let p = m.p.clone();
    let _ = m.cx.update(|_, cx| p.update(cx, |p, cx| p.abre_carpeta(cx)));
    m.espera(400).await;
    // El guion pone un `xdg-open` que solo apunta lo que le piden.
    let abierta = std::fs::read_to_string(archivo::carpeta().join("abierto")).unwrap_or_default();
    comprueba!(m, "«Abrir carpeta» abre esa carpeta", abierta.trim_end() == carpeta.to_string_lossy());

    let g = m.mira(|p| p.cuadro_de(6));
    m.clic((g.0 as f32 + 40.0, g.1 as f32 + 60.0)).await;
    let elegidos = m.mira(|p| p.elegidos().len());
    m.abre_compartir().await;
    m.clic((ancho - 200.0, 213.0)).await;
    m.captura("compartir").await;
    m.clic((ancho - 200.0, 98.0)).await;
    m.compartido().await;
    let parte = imagen(" (2)");
    let menor = parte.as_ref().zip(toda.as_ref()).is_some_and(|(p, t)| p.width() < t.width());
    comprueba!(m, "con algo seleccionado sale solo eso, y con fondo oscuro si se pide", (1..8).contains(&elegidos) && menor && parte.as_ref().and_then(esquina) == Some((0x17, 0x18, 0x1a)) && !tema::oscuro());
    m.abre_compartir().await;
    m.clic((ancho - 200.0, 186.0)).await;
    m.clic((ancho - 200.0, 213.0)).await;
    m.clic((ancho - 200.0, 98.0)).await;
    m.compartido().await;
    comprueba!(m, "sin «Solo lo seleccionado» vuelve a salir toda", imagen(" (3)").zip(toda.as_ref()).is_some_and(|(p, t)| p.data() == t.data()));
    m.tecla("escape").await;

    let habia = m.cx.update(|_, cx| cx.read_from_clipboard()).ok().flatten();
    m.abre_compartir().await;
    m.clic((ancho - 200.0, 125.0)).await;
    let dice = m.compartido().await;
    let copiada = m.cx.update(|_, cx| cx.read_from_clipboard()).ok().flatten().and_then(|c| match c.entries().first() {
        Some(ClipboardEntry::Image(i)) => Pixmap::decode_png(&i.bytes).ok(),
        _ => None,
    });
    comprueba!(m, "«Copiar imagen» la deja en el portapapeles", dice.starts_with("Imagen copiada") && copiada.zip(toda.as_ref()).is_some_and(|(p, t)| p.data() == t.data()));
    m.captura("copiada").await;
    if let Some(c) = habia {
        let _ = m.cx.update(|_, cx| cx.write_to_clipboard(c));
    }

    m.abre_compartir().await;
    m.clic((ancho - 200.0, 152.0)).await;
    m.compartido().await;
    let copia = std::fs::read_to_string(carpeta.join(format!("{nombre}.pizarra"))).map_err(|e| e.to_string()).and_then(|t| Documento::de_json(&t));
    let igual = m.mira(|p| copia.as_ref().is_ok_and(|(d, _)| d.objetos() == p.doc.objetos()));
    let sigue = m.mira(|p| (p.doc.estado(), p.vista) == antes && p.ruta() == Some(&*ruta) && !p.sin_guardar());
    comprueba!(m, "la copia editable se lee igual y la pizarra abierta no cambia", igual && sigue);

    agentes(m, ancho).await;

    // Nueva, lista y abrir.
    m.tecla("ctrl-n").await;
    let vacia = m.mira(|p| p.doc.objetos().is_empty() && p.ruta().is_none());
    comprueba!(m, "Ctrl+N empieza una pizarra vacía", vacia);
    m.tecla("ctrl-o").await;
    m.captura("lista").await;
    let ancho = m.mira(|p| p.vista.ancho) as f32;
    m.clic((ancho - 200.0, 70.0)).await;
    let (n, r) = m.mira(|p| (p.doc.objetos().len(), p.ruta().map(|r| r.to_path_buf())));
    comprueba!(m, "abrir desde la lista recupera los ocho objetos", n == 8 && r.as_deref() == Some(&*ruta));

    // Alguien cambia el archivo por fuera: no se pisa.
    let ajeno = std::fs::read_to_string(&ruta).unwrap_or_default() + "\n";
    let _ = std::fs::write(&ruta, &ajeno);
    m.tecla("p").await;
    m.arrastra(&[(300.0, 480.0), (350.0, 500.0), (400.0, 480.0)]).await;
    m.espera(1500).await;
    let (otra, avisado) = m.mira(|p| (p.ruta().map(|r| r.to_path_buf()), p.aviso().is_some()));
    let intacto = std::fs::read_to_string(&ruta).is_ok_and(|t| t == ajeno);
    comprueba!(m, "si el archivo cambió por fuera, guarda aparte y avisa", intacto && avisado && otra.is_some_and(|o| o != ruta && o.exists()));

    // Un archivo dañado no toca lo que hay abierto.
    let malo = archivo::carpeta().join("dañado.pizarra");
    let _ = std::fs::write(&malo, "{\"formato\":\"pizarra\",\"version\":1,\"objetos\":[{]}");
    let p = m.p.clone();
    let _ = m.cx.update(|window, cx| p.update(cx, |p, cx| p.abre(&malo, window, cx)));
    let (n, avisado) = m.mira(|p| (p.doc.objetos().len(), p.aviso().is_some_and(|a| a.contains("No se pudo abrir"))));
    comprueba!(m, "un archivo dañado avisa y no borra lo abierto", n == 9 && avisado);
    dibujos(m).await;
}

/// Lo que dibuja un agente, en manos de una persona.
/// El guion pone un `claude` que apunta lo que le piden y un `codex` que falla.
async fn agentes(m: &mut Mano, ancho: f32) {
    use Estado::*;
    let ve = |m: &mut Mano| m.mira(|p| p.agentes().iter().map(|a| a.1.clone()).collect::<Vec<_>>());
    m.clic((ancho - 133.0, 29.0)).await;
    m.espera(60).await;
    let antes = ve(m);
    m.captura("agentes").await;
    m.clic((ancho - 160.0, 186.0)).await;
    for _ in 0..50 {
        m.espera(100).await;
        if !m.mira(|p| p.conectando()) {
            break;
        }
    }
    let despues = ve(m);
    let pedido = dirs::home_dir().and_then(|c| std::fs::read_to_string(c.join("claude.txt")).ok()).unwrap_or_default();
    let yo = std::env::current_exe().unwrap_or_default();
    comprueba!(m, "«Agentes» dice cuáles hay y cuáles faltan", antes == [SinConectar, SinConectar, NoEsta]);
    comprueba!(m, "«Conectar» lo pide como cada uno espera, y si uno falla dice por qué", despues == [Conectado, Fallo("sin permiso".into()), NoEsta]);
    comprueba!(m, "a Claude Code se le quita el anterior y se le da esta ruta", pedido == format!("mcp remove --scope user pizarra\nmcp add --scope user pizarra -- {} --mcp\n", yo.display()));
    m.captura("agentes-conectados").await;
    m.tecla("escape").await;
}

async fn dibujos(m: &mut Mano) {
    m.tecla("ctrl-n").await;
    let pieza = |clase, y: f64| (0x1e1e1e, Forma::Pieza { clase, de: (0.0, y), a: (2.0, y), grosor: 0.036 });
    let v = vec![vec![pieza(Clase::Resorte, 1.0), pieza(Clase::Amortiguador, 0.0)], vec![(0x1e1e1e, Forma::Texto { en: (-3.0, 3.0), tam: 0.3, texto: "uno\ndos".into() })]];
    let p = m.p.clone();
    let _ = m.cx.update(|_, cx| p.update(cx, |p, cx| {
        p.doc.agrega_grupos(v);
        p.cambio(cx);
    }));
    m.tecla("v").await;
    let en = |m: &mut Mano, x: f64, y: f64| m.mira(|p| p.vista.a_pantalla(x, y));
    let (a, b) = (en(m, 0.1, 1.0), en(m, 0.1, -0.5));
    let punto = |p: (f64, f64)| (p.0 as f32, p.1 as f32);
    m.arrastra(&[punto(a), punto(b)]).await;
    let y = |f: Option<Forma>| if let Some(Forma::Pieza { de, .. }) = f { de.1 } else { f64::NAN };
    let (y0, y1) = (y(m.forma(0)), y(m.forma(1)));
    let elegidos = m.mira(|p| p.elegidos().len());
    comprueba!(m, "un dibujo se selecciona y se mueve entero", elegidos == 2 && (y0 + 0.5).abs() < 0.02 && (y1 + 1.5).abs() < 0.02);
    m.tecla("ctrl-shift-g").await;
    m.tecla("escape").await;
    m.clic(punto(b)).await;
    let suelto = m.mira(|p| p.elegidos().len());
    m.tecla("ctrl-a").await;
    m.tecla("ctrl-g").await;
    m.tecla("escape").await;
    m.clic(punto(b)).await;
    let junto = m.mira(|p| p.elegidos().len());
    comprueba!(m, "Ctrl+Mayús+G suelta un grupo y Ctrl+G agrupa", suelto == 1 && junto == 3);
    m.tecla("escape").await;

    // Un texto de dos líneas se edita sin perder el salto.
    let t = en(m, -2.9, 2.85);
    m.pulsa(punto(t), 2).await;
    m.suelta(punto(t), 2).await;
    m.escribe(" y tres").await;
    m.tecla("enter").await;
    let f = m.forma(2);
    comprueba!(m, "un texto de varias líneas conserva sus saltos", matches!(&f, Some(Forma::Texto { texto, .. }) if texto == "uno\ndos y tres"));

    // Respuesta al escalón escrita a mano: los ejes se ajustan solos.
    m.tecla("f").await;
    let sitio = punto(en(m, -5.0, 1.5));
    m.clic(sitio).await;
    m.escribe("y(t) = escalon(1/(s^2 + 0.5s + 1))").await;
    m.tecla("enter").await;
    let g = m.ultimo().1;
    let bien = matches!(&g, Some(Forma::Grafica(g)) if g.x.is_some_and(|x| x.0 == 0.0 && x.1 >= 15.0) && g.y.is_some_and(|y| y.1 > 1.4 && y.1 < 1.5));
    comprueba!(m, "la respuesta al escalón se encuadra sola", bien);
    m.captura("dibujos").await;
    menu(m).await;
    modo(m).await;
}

/// Lo guardado en la última ecuación.
fn latex(m: &mut Mano) -> String {
    match m.ultimo().1 {
        Some(Forma::Formula { latex, .. }) => latex,
        f => format!("{f:?}"),
    }
}

fn escrito(m: &mut Mano) -> String {
    let e = m.mira(|p| p.editor.as_ref().map(|e| e.entrada.clone()));
    e.and_then(|e| m.cx.update(|_, cx: &mut App| e.read(cx).texto().to_string()).ok()).unwrap_or_default()
}

async fn boton(m: &mut Mano, grupo: usize, pone: &str) {
    let (x, y) = m.mira(|p| p.sitio_editor());
    let funcion = m.mira(|p| p.editor.as_ref().and_then(|e| e.botones())).unwrap_or(false);
    if let Some((dx, dy)) = botones::centro(funcion, grupo, pone) {
        m.clic((x + dx, y + dy)).await;
    }
}

async fn doble(m: &mut Mano, a: P) {
    m.tecla("v").await;
    for veces in 1..=2 {
        m.pulsa(a, veces).await;
        m.suelta(a, veces).await;
    }
}

/// Escribir ecuaciones sin LaTeX: a mano, con los botones y al reabrirlas.
async fn ecuaciones(m: &mut Mano) {
    m.tecla("e").await;
    m.clic((250.0, 120.0)).await;
    m.escribe("x = (-b +- raiz(b^2 - 4ac))/(2a)").await;
    m.captura("ecuacion-natural").await;
    m.tecla("enter").await;
    let l = latex(m);
    comprueba!(m, "se escribe como en una calculadora", l == r"x=\frac{-b\pm\sqrt{b^{2}-4ac}}{2a}");

    // Solo con botones, números y Tab.
    m.clic((250.0, 260.0)).await;
    boton(m, 0, "(□)/(□)").await;
    let vacia = escrito(m);
    m.escribe("1").await;
    m.tecla("tab").await;
    m.escribe("x").await;
    boton(m, 0, "□^(□)").await;
    m.captura("ecuacion-casillas").await;
    m.escribe("2").await;
    let lleno = escrito(m);
    m.tecla("enter").await;
    let l = latex(m);
    println!("  {vacia} -> {lleno} -> {l}");
    comprueba!(m, "los botones ponen casillas y Tab pasa a la siguiente", vacia == "(□)/(□)" && lleno == "(1)/(x^(2))" && l == r"\frac{1}{x^{2}}");

    m.clic((250.0, 400.0)).await;
    boton(m, 0, "integral(□, □, □, □)").await;
    for (i, t) in ["0", "pi", "sen(x)", "x"].into_iter().enumerate() {
        if i > 0 {
            m.tecla("tab").await;
        }
        m.escribe(t).await;
    }
    m.tecla("tab").await;
    m.escribe(" = 2").await;
    m.captura("ecuacion-integral").await;
    m.tecla("enter").await;
    let l = latex(m);
    comprueba!(m, "una integral definida, y Tab sale del paréntesis", l == r"\int_{0}^{\pi}\operatorname{sen}(x)\,dx=2");

    // Abajo del todo, los botones van encima y no tapan la ecuación.
    let alto = m.mira(|p| p.vista.alto);
    m.clic((560.0, alto as f32 - 70.0)).await;
    let (_, y) = m.mira(|p| p.sitio_editor());
    boton(m, 0, "matriz(□, □; □, □)").await;
    let puesta = escrito(m);
    m.tecla("ctrl-z").await;
    let quitada = escrito(m);
    println!("  {puesta} -> {quitada}");
    comprueba!(m, "cerca del borde, la caja va encima", y > 0.0 && y as f64 + botones::caja(false).1 < alto - 70.0);
    comprueba!(m, "Ctrl+Z quita lo que puso un botón", puesta == "matriz(□, □; □, □)" && quitada.is_empty());
    // Las otras pestañas.
    for (grupo, x, nombre) in [(1, 82.0, "griego"), (2, 145.0, "simbolos"), (3, 223.0, "funciones")] {
        let (ex, ey) = m.mira(|p| p.sitio_editor());
        m.clic((ex + x, ey + 16.0)).await;
        let g = m.mira(|p| p.editor.as_ref().map(|e| e.grupo));
        comprueba!(m, "se cambia de pestaña", g == Some(grupo));
        m.captura(&format!("botones-{nombre}")).await;
        let pone = ["", "Ω", "ℏ", "csc(□)"][grupo];
        boton(m, grupo, pone).await;
    }
    m.escribe("t").await;
    let t = escrito(m);
    m.tecla("enter").await;
    let l = latex(m);
    println!("  {t} -> {l}");
    comprueba!(m, "letras griegas, símbolos y funciones", l == r"\Omega\hbar\csc(t)");

    // Reabrir: se ve lo escrito y, sin cambios, no se toca lo guardado.
    let antes = m.mira(|p| (p.doc.estado(), p.doc.objetos().len()));
    doble(m, (265.0, 135.0)).await;
    let t = escrito(m);
    m.captura("ecuacion-reabierta").await;
    m.tecla("enter").await;
    let igual = m.mira(|p| (p.doc.estado(), p.doc.objetos().len())) == antes;
    println!("  {t}");
    comprueba!(m, "al reabrirla no aparece LaTeX", t == "x = (-b ± raiz(b^2 - 4ac))/(2a)");
    comprueba!(m, "abrir y cerrar sin tocar nada no la cambia", igual);

    // LaTeX sigue valiendo, y lo que no tiene traducción se abre como está.
    m.tecla("e").await;
    m.clic((700.0, 120.0)).await;
    m.escribe(r"\underbrace{a+b}_{2}").await;
    boton(m, 0, "□^(□)").await;
    m.escribe("3").await;
    m.tecla("enter").await;
    let l = latex(m);
    doble(m, (715.0, 130.0)).await;
    let t = escrito(m);
    m.tecla("end").await;
    m.escribe("+1").await;
    m.tecla("enter").await;
    let l2 = latex(m);
    println!("  {l} -> {t} -> {l2}");
    comprueba!(m, "quien sabe LaTeX lo puede seguir usando", l == r"\underbrace{a+b}_{2}^{3}" && t == l && l2 == format!("{l}+1"));
    m.captura("ecuaciones").await;
}

/// Varios botones seguidos de la primera pestaña.
async fn botones_de(m: &mut Mano, pone: &[&str]) {
    for b in pone {
        boton(m, 0, b).await;
    }
}

/// ¿Tapa la caja de escribir la gráfica que se está escribiendo?
fn tapa(m: &mut Mano) -> bool {
    let (x, y) = m.mira(|p| p.sitio_editor());
    let (w, h) = botones::caja(true);
    let (gx, gy, gw, gh) = m.mira(|p| p.cuadro_editado());
    let (x, y) = (x as f64, y as f64);
    x < gx + gw && gx < x + w && y < gy + gh && gy < y + h
}

/// Escribir funciones con el cuadro de calculadora.
async fn funciones(m: &mut Mano) {
    let funciones = |m: &mut Mano| match m.ultimo().1 {
        Some(Forma::Grafica(g)) => g.texto(),
        f => format!("{f:?}"),
    };
    // Solo con el ratón.
    m.tecla("f").await;
    m.clic((650.0, 250.0)).await;
    let libre = !tapa(m);
    m.captura("funcion-vacia").await;
    botones_de(m, &["2", "x", "·", "7", "⌫", "3", "+", "1"]).await;
    let t = escrito(m);
    botones_de(m, &[";", "sen(□)", "□^2", "→", "+", "(□)/(□)"]).await;
    let falta = escrito(m);
    m.captura("funcion-casillas").await;
    m.tecla("enter").await;
    let abierto = m.mira(|p| p.editor.is_some());
    // Enter lleva a la primera casilla: lo siguiente entra en ella.
    botones_de(m, &["1", "→", "x"]).await;
    m.captura("funcion-botones").await;
    let entera = escrito(m);
    m.tecla("enter").await;
    let f = funciones(m);
    println!("  {t} -> {falta} -> {entera} -> {f}");
    comprueba!(m, "la caja sale al lado de la gráfica y no la tapa", libre);
    comprueba!(m, "cifras, signos y borrar, como en una calculadora", t == "2x·3+1");
    comprueba!(m, "con una casilla vacía no termina: lleva a ella", falta == "2x·3+1; sen(x^2)+(□)/(□)" && abierto);
    comprueba!(m, "dos funciones escritas solo con botones", f == "2x·3+1; sen(x^2)+(1)/(x)" && entera == f && m.ultimo().0 == 1);

    // Reabrirla con el botón «Editar» y seguir.
    let (x, y) = m.mira(|p| p.cuadro_de(0));
    m.clic((x as f32 + 129.0, y as f32 - 25.0)).await;
    let t = escrito(m);
    let libre = !tapa(m);
    m.tecla("tab").await;
    botones_de(m, &["-", "e"]).await;
    m.tecla("enter").await;
    let f = funciones(m);
    println!("  {t} -> {f}");
    comprueba!(m, "«Editar» abre la función con los botones", t == "2x·3+1; sen(x^2)+(1)/(x)" && libre && f.ends_with("-e") && m.ultimo().0 == 1);
    m.tecla("ctrl-z").await;
    m.tecla("ctrl-z").await;

    // Mezclar teclado y botones: el «)» del botón no se duplica.
    m.tecla("f").await;
    m.clic((180.0, 90.0)).await;
    let libre = !tapa(m);
    m.escribe("y = ").await;
    boton(m, 0, "raiz(□)").await;
    for c in ["(", "x", "+", "1", ")", "^", "2", ")", "+", "0", ",", "5"] {
        m.escribe(c).await;
    }
    let t = escrito(m);
    m.captura("funcion-teclado").await;
    m.tecla("enter").await;
    let f = funciones(m);
    comprueba!(m, "se mezclan teclado y botones", t == "y = raiz((x+1)^2)+0,5" && f == t && libre);
    m.tecla("ctrl-z").await;

    // Las otras pestañas.
    m.tecla("f").await;
    m.clic((500.0, 480.0)).await;
    let libre = !tapa(m);
    comprueba!(m, "donde no cabe a los lados, la gráfica deja sitio debajo", libre);
    for (grupo, x, nombre, pone) in [(1, 150.0, "mas", "arctan(□)"), (2, 240.0, "sistemas", "escalon(□/(□s + 1))"), (3, 315.0, "ejemplos", "y(t) = escalon(1/(s^2 + 0.5s + 1)); 1")] {
        let (ex, ey) = m.mira(|p| p.sitio_editor());
        m.clic((ex + x, ey + 16.0)).await;
        let g = m.mira(|p| p.editor.as_ref().map(|e| e.grupo));
        comprueba!(m, "se cambia de pestaña", g == Some(grupo));
        boton(m, grupo, pone).await;
        if grupo == 2 {
            for t in ["2", "tab", "3"] {
                if t == "tab" { m.tecla(t).await } else { m.escribe(t).await }
            }
        }
        m.captura(&format!("funcion-{nombre}")).await;
        let t = escrito(m);
        println!("  {t}");
        let bien = match grupo {
            1 => t == "arctan(□)",
            2 => t == "escalon(2/(3s + 1))",
            _ => t == pone,
        };
        comprueba!(m, "cada botón pone lo suyo", bien);
        if grupo < 3 {
            m.tecla("ctrl-a").await;
            m.tecla("backspace").await;
        }
    }
    boton(m, 3, "x^2 - 4").await;
    let otro = escrito(m);
    m.tecla("backspace").await;
    m.escribe("5").await;
    boton(m, 3, "sen(x); cos(x)").await;
    let sigue = escrito(m);
    m.tecla("enter").await;
    let f = funciones(m);
    println!("  {otro} -> {sigue}");
    comprueba!(m, "un ejemplo sustituye a otro, pero no a lo escrito", otro == "x^2 - 4" && sigue == "x^2 - 5; sen(x); cos(x)" && f == sigue);
    m.captura("funciones").await;
}

/// El modo oscuro cambia lo que se ve y nada de lo que se guarda.
async fn modo(m: &mut Mano) {
    let antes = m.mira(|p| (p.doc.estado(), p.color));
    let claro = !tema::oscuro();
    let (ancho, alto) = m.mira(|p| (p.vista.ancho as f32, p.vista.alto as f32));
    m.clic((ancho - 164.0, alto - 28.0)).await;
    let (oscuro, apuntado) = (tema::oscuro(), archivo::modo_oscuro());
    comprueba!(m, "la luna pasa al modo oscuro, y lo recuerda", claro && oscuro && apuntado);
    comprueba!(m, "sin olvidar los otros ajustes ni tocar la pizarra", archivo::menu_fijo() && m.mira(|p| (p.doc.estado(), p.color)) == antes);
    m.captura("oscuro").await;
    m.tecla("p").await;
    m.arrastra(&[(300.0, 500.0), (340.0, 470.0), (380.0, 520.0), (420.0, 490.0)]).await;
    let color = m.mira(|p| p.doc.objetos().last().map(|o| o.color));
    comprueba!(m, "lo que se dibuja en oscuro se guarda con su color de siempre", color == Some(antes.1));
    m.tecla("ctrl-0").await;
    m.tecla("e").await;
    m.clic((300.0, 200.0)).await;
    m.escribe("x^2 + raiz(3x)").await;
    m.captura("oscuro-ecuacion").await;
    m.tecla("escape").await;
    m.tecla("f").await;
    m.clic((200.0, 90.0)).await;
    boton(m, 0, "sen(□)").await;
    m.escribe("x").await;
    boton(m, 0, ";").await;
    m.escribe("x/2").await;
    m.captura("oscuro-funcion").await;
    m.tecla("escape").await;
    m.tecla("d").await;
    let vuelve = !tema::oscuro() && !archivo::modo_oscuro();
    comprueba!(m, "la tecla D vuelve al claro", vuelve);
    m.captura("claro").await;
}

/// El menú de herramientas se oculta, se despliega y se fija.
async fn menu(m: &mut Mano) {
    let ve = |m: &mut Mano| m.mira(|p| (p.menu_fijo(), p.menu_a_la_vista()));
    m.tecla("escape").await;
    m.tecla("v").await;
    let antes = ve(m);
    m.clic((60.0, 340.0)).await;
    let (despues, apuntado) = (ve(m), archivo::menu_fijo());
    comprueba!(m, "«Ocultar» deja solo la herramienta en uso, y lo recuerda", antes == (true, true) && despues == (false, false) && !apuntado);
    m.captura("menu-oculto").await;
    m.clic((60.0, 170.0)).await;
    let h = m.mira(|p| p.herramienta);
    comprueba!(m, "donde estaba el menú ahora hay pizarra", h == Herramienta::Mover);
    m.clic((40.0, 26.0)).await;
    let abierto = ve(m);
    m.captura("menu-desplegado").await;
    m.clic((60.0, 57.0)).await;
    let (cerrado, h) = (ve(m), m.mira(|p| p.herramienta));
    comprueba!(m, "se despliega y se cierra al elegir", abierto == (false, true) && cerrado == (false, false) && h == Herramienta::Lapiz);
    let n = m.ultimo().0;
    m.clic((40.0, 26.0)).await;
    m.clic((900.0, 450.0)).await;
    let (cerrado, igual) = (ve(m), m.ultimo().0 == n);
    comprueba!(m, "el clic fuera lo cierra sin dibujar nada", cerrado == (false, false) && igual);
    m.tecla("m").await;
    let (fijo, apuntado) = (ve(m), archivo::menu_fijo());
    comprueba!(m, "la tecla M lo vuelve a dejar fijo", fijo == (true, true) && apuntado);
}
