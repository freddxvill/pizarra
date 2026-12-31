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

use gpui::{Bounds, TitlebarOptions, WindowBounds, WindowOptions, point, prelude::*, px, size};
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
        let opciones = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds { origin: point(px(40.0), px(20.0)), size: size(px(1200.0), px(690.0)) })),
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
