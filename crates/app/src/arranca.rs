//! Abre la ventana cuando un agente la necesita y no hay ninguna.

use std::process::{Command, Stdio};
use std::time::Duration;

use crate::{agentes, canal};

/// La abre y espera a que atienda.
pub fn abre() -> Result<(), String> {
    let mut c = Command::new(agentes::yo()?);
    c.arg("--suelta");
    #[cfg(target_os = "linux")]
    con_pantalla(&mut c)?;
    #[cfg(windows)]
    no_hereda();
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map_err(|e| format!("no se pudo abrir Pizarra: {e}"))?;
    for _ in 0..200 {
        if canal::hay() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err("Pizarra está cerrada y no se pudo abrir desde aquí: pide a la persona que la abra".into())
}

/// `--suelta`: abre la ventana y termina enseguida. Al cerrarse, un agente se
/// lleva a todos sus descendientes; sin este paso intermedio, también la ventana.
pub fn suelta() -> i32 {
    let lanza = |_extra: u32| {
        let mut c = Command::new(agentes::yo()?);
        c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut c, 0);
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0000_0200 | _extra); // CREATE_NEW_PROCESS_GROUP
        c.spawn().map_err(|e| e.to_string())
    };
    // Fuera también del grupo de trabajo del agente, si le deja (CREATE_BREAKAWAY_FROM_JOB).
    lanza(0x0100_0000).or_else(|_| lanza(0)).is_err() as i32
}

/// Algunos agentes no pasan a sus servidores dónde está la pantalla. El propio
/// agente sí lo sabe: es el proceso que nos abrió.
#[cfg(target_os = "linux")]
fn con_pantalla(c: &mut Command) -> Result<(), String> {
    let suyas = std::fs::read(format!("/proc/{}/environ", std::os::unix::process::parent_id())).unwrap_or_default();
    let mut hay = false;
    for v in ["DISPLAY", "XAUTHORITY", "XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS"] {
        let valor = std::env::var(v).ok().or_else(|| variable(&suyas, v));
        hay |= v == "DISPLAY" && valor.is_some();
        if let Some(valor) = valor {
            c.env(v, valor);
        }
    }
    if hay { Ok(()) } else { Err("Pizarra está cerrada, y desde esta sesión no se puede abrir: pide a la persona que la abra".into()) }
}

/// Una variable de las de `/proc/N/environ`, separadas por ceros.
#[cfg(target_os = "linux")]
fn variable(todas: &[u8], nombre: &str) -> Option<String> {
    todas.split(|b| *b == 0).filter_map(|v| std::str::from_utf8(v).ok()?.split_once('=')).find(|(n, v)| *n == nombre && !v.is_empty()).map(|(_, v)| v.into())
}

/// Windows pasa a los hijos la entrada y la salida del agente aunque no las
/// usen, y el agente esperaría a que se cerrase la ventana para terminar.
#[cfg(windows)]
fn no_hereda() {
    use std::os::windows::io::{AsRawHandle, RawHandle};
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetHandleInformation(h: RawHandle, cuales: u32, valor: u32) -> i32;
    }
    const HANDLE_FLAG_INHERIT: u32 = 1;
    for h in [std::io::stdin().as_raw_handle(), std::io::stdout().as_raw_handle(), std::io::stderr().as_raw_handle()] {
        // SAFETY: solo cambia una marca de tres identificadores que son de este proceso.
        unsafe { SetHandleInformation(h, HANDLE_FLAG_INHERIT, 0) };
    }
}

#[cfg(all(test, target_os = "linux"))]
mod pruebas {
    use super::variable;

    #[test]
    fn lee_las_variables_del_agente() {
        let v = b"HOME=/casa\0DISPLAY=:0\0XAUTHORITY=\0MI_DISPLAY=:9\0";
        assert_eq!(variable(v, "DISPLAY").as_deref(), Some(":0"));
        assert_eq!((variable(v, "XAUTHORITY"), variable(v, "WAYLAND_DISPLAY")), (None, None));
    }
}
