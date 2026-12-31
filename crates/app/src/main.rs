//! Pizarra: bloc de notas para aprender, con ecuaciones y gráficas.
//!
//! `pizarra [archivo]`      abre la ventana.
//! `pizarra --orden JSON`   manda una petición a la ventana abierta y escribe la
//!                          respuesta; con `-` las lee de la entrada, una por línea.
//! `pizarra --mcp`          servidor MCP para agentes, por la entrada y la salida.
//! `pizarra --guia`         cómo dar una clase: lo que lee un agente.
//! `pizarra --conecta`      registra la pizarra en Claude Code, Codex y OpenCode;
//!                          `--desconecta` la quita.
//! `pizarra --medir`        anima varias escenas, imprime los tiempos y sale.
//! `pizarra --autoprueba`   maneja la ventana con clics y teclas simulados,
//!                          comprueba el resultado y sale; se lanza con
//!                          `herramientas/autoprueba.sh`. Las ecuaciones van aparte,
//!                          con `--autoprueba-ecuaciones`, para pasarlas a la vez.

// En Windows no abre además una consola. Para usarla desde una está `crates/consola`.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod agentes;
mod archivo;
mod arranca;
mod barra;
mod botones;
mod canal;
mod capa;
mod entrada;
mod exporta;
mod mcp;
mod medidor;
mod pinta;
mod pizarra;
mod portapapeles;
mod prueba;
mod tema;

use gpui::{Bounds, Pixels, TitlebarOptions, WindowBounds, WindowOptions, point, prelude::*, px, size};
use pizarra::Pizarra;

#[derive(Clone, Copy, PartialEq)]
enum Modo {
    Normal,
    Medir,
    Autoprueba(prueba::Parte),
}

fn main() {
    // Con OpenGL, wgpu 31 repite en cada cuadro un GL_INVALID_ENUM de
    // glDrawBuffers que no afecta a la imagen. RUST_LOG vuelve a mostrarlo.
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("error,wgpu_hal::gles=off")).init();
    let (mut modo, mut ruta) = (Modo::Normal, None);
    let mut args = std::env::args_os().skip(1);
    while let Some(a) = args.next() {
        match a.to_str() {
            Some("--orden") => std::process::exit(manda(args.next())),
            Some("--mcp") => return mcp::sirve(),
            Some("--guia") => return print!("{}", mcp::GUIA),
            Some("--conecta") => std::process::exit(agentes::por_consola(true)),
            Some("--desconecta") => std::process::exit(agentes::por_consola(false)),
            Some("--suelta") => std::process::exit(arranca::suelta()),
            Some("--medir") => modo = Modo::Medir,
            Some("--autoprueba") => modo = Modo::Autoprueba(prueba::Parte::Pizarra),
            Some("--autoprueba-ecuaciones") => modo = Modo::Autoprueba(prueba::Parte::Ecuaciones),
            Some("--autoprueba-funciones") => modo = Modo::Autoprueba(prueba::Parte::Funciones),
            Some(o) if o.starts_with("--") => {
                eprintln!("no conozco la opción {o}");
                std::process::exit(2);
            }
            _ => ruta = Some(std::path::PathBuf::from(a)),
        }
    }
    // Las pruebas ponen otro título para no confundirse con una ventana en uso.
    let titulo = std::env::var("PIZARRA_TITULO").unwrap_or_else(|_| "Pizarra".into());
    gpui_platform::application().run(move |cx| {
        pinta::carga_fuentes(cx);
        // En Linux, el gestor de ventanas ya ajusta la que no cabe.
        let pantalla = if cfg!(target_os = "linux") { None } else { cx.primary_display().map(|p| p.visible_bounds()) };
        let opciones = WindowOptions {
            window_bounds: Some(al_abrir(pantalla)),
            titlebar: Some(TitlebarOptions { title: Some(titulo.into()), ..Default::default() }),
            ..Default::default()
        };
        let ventana = cx.open_window(opciones, move |window, cx| {
            let p = cx.new(|cx| Pizarra::new(ruta, window, cx));
            match modo {
                Modo::Normal => p.update(cx, |p, cx| {
                    if let Err(e) = canal::escucha(window, cx) {
                        eprintln!("sin canal para el agente: {e}");
                    }
                    p.ofrece_agentes(cx);
                }),
                Modo::Medir => p.update(cx, |p, _| p.prepara_medicion()),
                Modo::Autoprueba(parte) => prueba::corre(p.clone(), parte, window, cx),
            }
            p
        });
        cx.spawn(async move |_| {
            if let Err(e) = ventana.await {
                eprintln!("no se pudo abrir la ventana: {e:#}");
                std::process::exit(1);
            }
        })
        .detach();
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
    });
}

/// La ventana con su tamaño normal o, si no cabe en lo que deja libre la barra
/// de tareas, maximizada: si no, los menús de la derecha quedarían fuera.
fn al_abrir(pantalla: Option<Bounds<Pixels>>) -> WindowBounds {
    const TITULO: Pixels = px(32.0);
    let mut b = Bounds { origin: point(px(40.0), px(20.0)), size: size(px(1200.0), px(690.0)) };
    let Some(p) = pantalla else { return WindowBounds::Windowed(b) };
    b.origin += p.origin;
    if b.right() <= p.right() && b.bottom() + TITULO <= p.bottom() {
        return WindowBounds::Windowed(b);
    }
    // El tamaño al que vuelve si se deja de maximizar.
    b.size = b.size.min(&size(p.size.width - px(80.0), p.size.height - px(40.0) - TITULO));
    WindowBounds::Maximized(b)
}

/// Hace de mensajero del agente. Devuelve 1 si algo no salió bien.
fn manda(texto: Option<std::ffi::OsString>) -> i32 {
    let texto = texto.unwrap_or_else(|| "-".into()).to_string_lossy().into_owned();
    let texto = if texto == "-" { std::io::read_to_string(std::io::stdin()).unwrap_or_default() } else { texto };
    match canal::envia(&texto) {
        Ok(r) => {
            r.iter().for_each(|l| println!("{l}"));
            r.iter().any(|l| !l.contains("\"ok\":true")) as i32
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_ventana_cabe_en_la_pantalla() {
        // Lo que dejan libre: 1080p, 1080p al 150 %, 768p al 125 % y la de GitHub.
        for (x, y, an, al, entera) in [(0.0, 0.0, 1920.0, 1040.0, true), (0.0, 25.0, 1440.0, 830.0, true), (0.0, 0.0, 1280.0, 680.0, false), (0.0, 0.0, 1093.0, 574.0, false), (60.0, 0.0, 964.0, 768.0, false)] {
            let p = Bounds { origin: point(px(x), px(y)), size: size(px(an), px(al)) };
            let v = al_abrir(Some(p));
            assert_eq!(matches!(v, WindowBounds::Windowed(_)), entera, "{an} × {al}");
            let b = v.get_bounds();
            assert!(b.left() >= p.left() && b.top() >= p.top() && b.right() <= p.right() && b.bottom() <= p.bottom(), "{an} × {al}: {b:?}");
        }
    }
}
