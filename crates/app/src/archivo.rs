//! Dónde se guarda la pizarra y qué pizarras hay.

use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const EXTENSION: &str = "pizarra";

/// `Documentos/Pizarra`, o lo que diga PIZARRA_CARPETA.
pub fn carpeta() -> PathBuf {
    std::env::var_os("PIZARRA_CARPETA").map(PathBuf::from).unwrap_or_else(|| dirs::document_dir().or_else(dirs::home_dir).unwrap_or_default().join("Pizarra"))
}

/// Lo que cada persona prefiere, aparte de sus pizarras. Con PIZARRA_CARPETA
/// (las pruebas) va en esa carpeta, para no tocar lo de nadie.
fn ajustes() -> Option<PathBuf> {
    if std::env::var_os("PIZARRA_CARPETA").is_some() {
        return Some(carpeta().join(".ajustes.json"));
    }
    Some(dirs::config_dir()?.join("pizarra/ajustes.json"))
}

fn leidos() -> serde_json::Map<String, serde_json::Value> {
    ajustes().and_then(|r| std::fs::read_to_string(r).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// ¿Está siempre a la vista el menú de herramientas? Al principio, sí.
pub fn menu_fijo() -> bool {
    leidos().get("menu_fijo").and_then(|v| v.as_bool()).unwrap_or(true)
}

/// ¿Se usa el modo oscuro? Al principio, no.
pub fn modo_oscuro() -> bool {
    leidos().get("modo_oscuro").and_then(|v| v.as_bool()).unwrap_or(false)
}

/// ¿Ya se ofreció conectar con los agentes? Solo se hace una vez.
pub fn agentes_ofrecidos() -> bool {
    leidos().get("agentes_ofrecidos").and_then(|v| v.as_bool()).unwrap_or(false)
}

/// Apunta un ajuste sin tocar los demás. Si no se puede no pasa nada: la próxima
/// vez saldrá como al principio.
pub fn recuerda(ajuste: &str, valor: bool) {
    let Some(r) = ajustes() else { return };
    let guarda = || {
        let mut todos = leidos();
        todos.insert(ajuste.into(), valor.into());
        std::fs::create_dir_all(r.parent().unwrap_or(Path::new(".")))?;
        std::fs::write(&r, serde_json::Value::from(todos).to_string())
    };
    if let Err(e) = guarda() {
        eprintln!("no se pudo guardar {}: {e}", r.display());
    }
}

/// El primer «Pizarra N» sin usar.
pub fn ruta_libre(carpeta: &Path) -> PathBuf {
    (1..).map(|n| carpeta.join(format!("Pizarra {n}.{EXTENSION}"))).find(|r| !r.exists()).expect("siempre queda un número")
}

/// Guarda algo para compartir, en `Compartido`, dentro de la carpeta de las
/// pizarras. No pisa nada: si el nombre está usado, le añade un número.
pub fn comparte(nombre: &str, extension: &str, datos: &[u8]) -> Result<PathBuf, String> {
    let en = carpeta().join("Compartido");
    let falla = |r: &Path, e: std::io::Error| format!("No se pudo guardar {}: {e}", r.display());
    std::fs::create_dir_all(&en).map_err(|e| falla(&en, e))?;
    let rutas = (1..).map(|n| en.join(if n == 1 { format!("{nombre}.{extension}") } else { format!("{nombre} ({n}).{extension}") }));
    for r in rutas {
        match std::fs::File::create_new(&r) {
            Ok(mut f) => {
                return f.write_all(datos).map(|_| r.clone()).map_err(|e| {
                    // Medio archivo no sirve y quitaría el nombre.
                    let _ = std::fs::remove_file(&r);
                    falla(&r, e)
                });
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(falla(&r, e)),
        }
    }
    unreachable!("siempre queda un número")
}

/// Una ruta como se le diría a una persona: sin la parte de su carpeta personal.
pub fn corta(ruta: &Path) -> String {
    dirs::home_dir().and_then(|c| ruta.strip_prefix(c).ok()).unwrap_or(ruta).display().to_string()
}

/// La pizarra con ese nombre, siempre dentro de la carpeta.
pub fn ruta_de(nombre: &str) -> Result<PathBuf, String> {
    let n = nombre.trim();
    if n.is_empty() || n.starts_with('.') || n.len() > 120 || n.contains(|c: char| c.is_control() || r#"/\:*?"<>|"#.contains(c)) {
        return Err(format!("«{nombre}» no vale como nombre"));
    }
    Ok(carpeta().join(format!("{n}.{EXTENSION}")))
}

pub fn nombre(ruta: &Path) -> String {
    ruta.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

/// Las pizarras de la carpeta, la más reciente primero.
pub fn lista(carpeta: &Path) -> Vec<PathBuf> {
    let mut l: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(carpeta)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|r| r.extension().is_some_and(|e| e == EXTENSION))
        .filter_map(|r| Some((fecha(&r)?, r)))
        .collect();
    l.sort_by(|a, b| b.cmp(a));
    l.into_iter().map(|(_, r)| r).collect()
}

pub fn fecha(ruta: &Path) -> Option<SystemTime> {
    std::fs::metadata(ruta).and_then(|m| m.modified()).ok()
}
