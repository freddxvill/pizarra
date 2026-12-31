//! La orden `pizarra` en Windows. Un programa con ventana no puede escribir en
//! la consola que lo llama ni hacerla esperar; este sí: llama a `Pizarra.exe`,
//! que está en la carpeta de arriba, con lo mismo que reciba.

use std::process::{Command, exit};

fn main() {
    let app = std::env::current_exe().ok().and_then(|yo| Some(yo.parent()?.parent()?.join("Pizarra.exe"))).unwrap_or_default();
    match Command::new(&app).args(std::env::args_os().skip(1)).status() {
        Ok(s) => exit(s.code().unwrap_or(1)),
        Err(e) => {
            eprintln!("no se pudo abrir {}: {e}", app.display());
            exit(1)
        }
    }
}
