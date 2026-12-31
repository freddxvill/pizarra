//! Da a conocer la pizarra a los agentes de este equipo: Claude Code, Codex y
//! OpenCode. Cada uno apunta el servidor MCP con su propia orden, que es quien
//! sabe escribir su configuración; aquí solo se lee para ver si ya está.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const ESPERA: Duration = Duration::from_secs(40);

#[derive(Clone, Debug, PartialEq)]
pub enum Estado {
    /// Ese agente no está en este equipo.
    NoEsta,
    SinConectar,
    Conectado,
    Fallo(String),
}

pub struct Agente {
    pub nombre: &'static str,
    orden: &'static str,
    /// Lo que va antes de «ruta --mcp».
    pone: &'static [&'static str],
    /// OpenCode no tiene orden para quitarlo.
    quita: &'static [&'static str],
    /// Claude Code no cambia lo que ya está: hay que quitarlo antes.
    repone: bool,
    /// La variable que cambia su carpeta, la carpeta de siempre y sus archivos.
    config: (&'static str, &'static str, &'static [&'static str]),
}

pub const AGENTES: [Agente; 3] = [
    Agente {
        nombre: "Claude Code",
        orden: "claude",
        pone: &["mcp", "add", "--scope", "user", "pizarra", "--"],
        quita: &["mcp", "remove", "--scope", "user", "pizarra"],
        repone: true,
        config: ("CLAUDE_CONFIG_DIR", "", &[".claude.json"]),
    },
    Agente {
        nombre: "Codex",
        orden: "codex",
        pone: &["mcp", "add", "pizarra", "--"],
        quita: &["mcp", "remove", "pizarra"],
        repone: false,
        config: ("CODEX_HOME", ".codex", &["config.toml"]),
    },
    Agente {
        nombre: "OpenCode",
        orden: "opencode",
        pone: &["mcp", "add", "--global", "pizarra", "--"],
        quita: &[],
        repone: false,
        config: ("", ".config/opencode", &["opencode.jsonc", "opencode.json"]),
    },
];

impl Agente {
    fn archivos(&self) -> Vec<PathBuf> {
        let (variable, carpeta, archivos) = self.config;
        let puesta = std::env::var_os(variable).filter(|v| !variable.is_empty() && !v.is_empty()).map(PathBuf::from);
        let en = puesta.or_else(|| Some(dirs::home_dir()?.join(carpeta)));
        en.map_or(vec![], |c| archivos.iter().map(|a| c.join(a)).collect())
    }

    /// ¿Nombra su configuración este mismo programa?
    fn conoce(&self, exe: &Path) -> bool {
        self.archivos().iter().filter_map(|r| std::fs::read_to_string(r).ok()).any(|t| nombra(&t, exe))
    }

    fn estado(&self, exe: &Path) -> Estado {
        match busca(self.orden) {
            None => Estado::NoEsta,
            Some(_) if self.conoce(exe) => Estado::Conectado,
            Some(_) => Estado::SinConectar,
        }
    }

    fn conecta(&self, exe: &Path) -> Estado {
        let Some(orden) = busca(self.orden) else { return Estado::NoEsta };
        if self.conoce(exe) {
            return Estado::Conectado;
        }
        if self.repone {
            // Falla si no estaba: es lo normal la primera vez.
            let _ = corre(Command::new(&orden).args(self.quita));
        }
        corre(Command::new(&orden).args(self.pone).arg(exe).arg("--mcp")).map_or_else(Estado::Fallo, |_| Estado::Conectado)
    }

    fn desconecta(&self) -> Estado {
        let Some(orden) = busca(self.orden) else { return Estado::NoEsta };
        if self.quita.is_empty() {
            let r = self.archivos().into_iter().filter(|r| r.exists()).map(|r| r.display().to_string()).collect::<Vec<_>>();
            return Estado::Fallo(format!("quita «pizarra» a mano en {}", r.join(" o ")));
        }
        corre(Command::new(&orden).args(self.quita)).map_or_else(Estado::Fallo, |_| Estado::SinConectar)
    }
}

/// La ruta va entre comillas; en JSON y a veces en TOML, con las barras de
/// Windows dobles.
fn nombra(config: &str, exe: &Path) -> bool {
    let r = exe.to_string_lossy();
    [format!("\"{r}\""), format!("'{r}'"), serde_json::Value::from(&*r).to_string()].iter().any(|r| config.contains(r))
}

type Estados = Vec<(&'static str, Estado)>;

/// A la vez: cada agente tarda lo suyo en arrancar.
fn a_todos(f: impl Fn(&Agente) -> Estado + Sync) -> Estados {
    let f = &f;
    std::thread::scope(|s| {
        let v = AGENTES.each_ref().map(|a| (a.nombre, s.spawn(move || f(a))));
        v.into_iter().map(|(n, h)| (n, h.join().unwrap_or_else(|_| Estado::Fallo("error inesperado".into())))).collect()
    })
}

/// Cómo está cada uno, sin arrancar ninguno.
pub fn estados() -> Estados {
    let exe = yo().unwrap_or_default();
    AGENTES.iter().map(|a| (a.nombre, a.estado(&exe))).collect()
}

pub fn conecta() -> Result<Estados, String> {
    let exe = yo()?;
    #[cfg(target_os = "macos")]
    pon_orden(&exe);
    Ok(a_todos(|a| a.conecta(&exe)))
}

/// Para la terminal y para los instaladores. Devuelve 1 si algo no salió bien.
pub fn por_consola(conectar: bool) -> i32 {
    let v = match if conectar { conecta() } else { Ok(a_todos(Agente::desconecta)) } {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    for (nombre, e) in &v {
        let dice = match e {
            Estado::NoEsta => "no está en este equipo",
            Estado::SinConectar => "desconectado",
            Estado::Conectado => "conectado",
            Estado::Fallo(e) => e,
        };
        println!("{nombre}: {dice}");
    }
    if conectar && v.iter().any(|(_, e)| *e == Estado::Conectado) {
        println!("Abre una sesión nueva del agente y pídele una clase en la pizarra.");
    }
    v.iter().any(|(_, e)| matches!(e, Estado::Fallo(_))) as i32
}

/// Dónde está este programa: lo que se apunta en los agentes.
pub fn yo() -> Result<PathBuf, String> {
    let r = std::env::current_exe().map_err(|e| format!("no sé dónde está Pizarra: {e}"))?;
    // macOS abre desde una carpeta que cambia lo que aún no se ha movido de sitio.
    if cfg!(target_os = "macos") && r.to_string_lossy().contains("/AppTranslocation/") {
        return Err("Lleva Pizarra a la carpeta Aplicaciones y ábrela desde ahí".into());
    }
    // Linux lo añade si el programa se actualizó con la ventana abierta.
    Ok(r.to_str().and_then(|t| t.strip_suffix(" (deleted)")).map_or(r.clone(), PathBuf::from))
}

/// Deja la orden `pizarra` en `~/.local/bin`: en macOS no hay instalador que lo haga.
#[cfg(target_os = "macos")]
fn pon_orden(exe: &Path) {
    let Some(en) = dirs::home_dir().map(|c| c.join(".local/bin")) else { return };
    let enlace = en.join("pizarra");
    // Solo se cambia un enlace: un programa de verdad con ese nombre es de otro.
    if enlace.is_symlink() {
        let _ = std::fs::remove_file(&enlace);
    }
    if let Err(e) = std::fs::create_dir_all(&en).and_then(|_| std::os::unix::fs::symlink(exe, &enlace)) {
        eprintln!("no se pudo crear {}: {e}", enlace.display());
    }
}

/// Las del PATH y las de siempre: lo que se abre desde un menú no recibe el
/// PATH de la terminal.
fn carpetas() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if let Some(c) = dirs::home_dir() {
        v.extend([".local/bin", ".opencode/bin", ".bun/bin", ".volta/bin", ".npm-global/bin", "AppData/Roaming/npm"].map(|r| c.join(r)));
        v.extend(std::fs::read_dir(c.join(".nvm/versions/node")).into_iter().flatten().flatten().map(|e| e.path().join("bin")));
    }
    v.extend(["/usr/local/bin", "/opt/homebrew/bin"].map(PathBuf::from));
    v.retain(|c| c.is_absolute());
    v
}

fn busca(orden: &str) -> Option<PathBuf> {
    let nombres: &[String] = &if cfg!(windows) { vec![format!("{orden}.exe"), format!("{orden}.cmd")] } else { vec![orden.to_string()] };
    carpetas().iter().flat_map(|c| nombres.iter().map(move |n| c.join(n))).find(|r| r.is_file())
}

/// Lo hace sin ventanas ni preguntas. Si falla, dice por qué en una línea.
fn corre(c: &mut Command) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    if let Ok(p) = std::env::join_paths(carpetas()) {
        // Los que se instalan con npm necesitan encontrar `node`.
        c.env("PATH", p);
    }
    if let Some(casa) = dirs::home_dir() {
        c.current_dir(casa);
    }
    let mut hijo = c.env("NO_COLOR", "1").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("no se pudo ejecutar: {e}"))?;
    let t0 = Instant::now();
    while hijo.try_wait().map_err(|e| e.to_string())?.is_none() {
        if t0.elapsed() > ESPERA {
            let _ = hijo.kill();
            return Err("no contestó a tiempo".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let r = hijo.wait_with_output().map_err(|e| e.to_string())?;
    if r.status.success() {
        return Ok(());
    }
    let dice = [r.stderr, r.stdout].map(|t| String::from_utf8_lossy(&t).into_owned());
    let linea = dice.iter().flat_map(|t| t.lines()).map(str::trim).find(|l| !l.is_empty()).unwrap_or("no dijo por qué");
    Err(linea.chars().take(160).collect())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reconoce_su_ruta_en_cada_formato() {
        let w = Path::new(r"C:\Programas\Pizarra ñ\Pizarra.exe");
        assert!(nombra(r#"{"command": "C:\\Programas\\Pizarra ñ\\Pizarra.exe"}"#, w), "JSON");
        assert!(nombra(r"command = 'C:\Programas\Pizarra ñ\Pizarra.exe'", w), "TOML");
        let l = Path::new("/opt/pizarra");
        assert!(nombra(r#"["/opt/pizarra", "--mcp"]"#, l));
        for otra in [r#""/opt/pizarra/bin""#, r#""/casa/opt/pizarra""#, r#"{"/opt/pizarra-vieja": 1}"#, ""] {
            assert!(!nombra(otra, l), "{otra}");
        }
    }

    #[test]
    fn dice_por_que_falla_una_orden() {
        let sh = |t: &str| if cfg!(windows) { corre(Command::new("cmd").args(["/C", t])) } else { corre(Command::new("/bin/sh").args(["-c", t])) };
        assert_eq!(sh("exit 0"), Ok(()));
        assert_eq!(sh("echo no puedo& exit 3"), Err("no puedo".into()));
        assert_eq!(sh("exit 3"), Err("no dijo por qué".into()));
        assert!(corre(&mut Command::new("no-existe-esta-orden")).unwrap_err().starts_with("no se pudo ejecutar"));
    }
}
