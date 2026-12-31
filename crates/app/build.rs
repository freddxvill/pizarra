//! El enlazador busca `libxkbcommon.so`, nombre que solo traen los paquetes
//! `-dev`. Si faltan pero la librería en sí está (cualquier escritorio la
//! tiene), se crean esos nombres dentro de `target/`, sin tocar el sistema.
//! En Windows, pone el icono al programa.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(target_os = "linux")]
    enlaces();
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=../../paquetes/icono.ico");
        embed_resource::compile("../../paquetes/pizarra.rc", embed_resource::NONE).manifest_required().expect("poner el icono");
    }
}

#[cfg(target_os = "linux")]
fn enlaces() {
    use std::path::{Path, PathBuf};
    let salida = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let carpetas = ["/usr/lib/x86_64-linux-gnu", "/usr/lib/aarch64-linux-gnu", "/usr/lib64", "/usr/lib"];
    let mut creado = false;
    for (nombre, version) in [("libxkbcommon", "0"), ("libxkbcommon-x11", "0"), ("libxcb", "1")] {
        if carpetas.iter().any(|c| Path::new(c).join(format!("{nombre}.so")).exists()) {
            continue;
        }
        let real = carpetas.iter().map(|c| Path::new(c).join(format!("{nombre}.so.{version}"))).find(|p| p.exists());
        if let Some(real) = real {
            let enlace = salida.join(format!("{nombre}.so"));
            let _ = std::fs::remove_file(&enlace);
            std::os::unix::fs::symlink(&real, &enlace).expect("crear enlace");
            creado = true;
        }
    }
    if creado {
        println!("cargo:rustc-link-search=native={}", salida.display());
    }
}
