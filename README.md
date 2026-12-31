<p align="center">
  <img src="paquetes/icono.png" width="104" alt="Icono de Pizarra: una curva y su tangente">
</p>

<h1 align="center">Pizarra</h1>

<p align="center">
  <b>Una pizarra digital para aprender, hecha para personas y agentes de IA.</b><br>
  Ecuaciones, gráficas, dibujos de física y circuitos, y clases que un agente escribe<br>
  delante de ti, paso a paso. Nativa y ligera, con Rust + GPUI.<br>
  <b>~6.8 MB</b>
</p>

<p align="center">
  <a href="https://github.com/freddxvill/pizarra/actions/workflows/compila.yml"><img src="https://github.com/freddxvill/pizarra/actions/workflows/compila.yml/badge.svg?branch=main" alt="Estado de la compilación"></a>
  <img src="https://img.shields.io/badge/sistemas-Linux%20%7C%20Windows%20%7C%20macOS-1971c2" alt="Linux, Windows y macOS">
  <img src="https://img.shields.io/badge/hecha%20con-Rust%20%2B%20GPUI-e8590c?logo=rust" alt="Hecha con Rust y GPUI">
  <img src="https://img.shields.io/badge/agentes-MCP-5f3dc4" alt="Agentes por MCP">
  <a href="https://github.com/freddxvill/pizarra/releases/latest"><img src="https://img.shields.io/github/v/release/freddxvill/pizarra?label=versi%C3%B3n&color=2f9e44" alt="Última versión"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licencia-MIT-495057" alt="Licencia MIT"></a>
</p>

<p align="center">
  <a href="#instalar"><b>Instalar</b></a> ·
  <a href="#con-agentes-de-ia">Con agentes de IA</a> ·
  <a href="#ecuaciones-y-funciones-sin-latex">Sin LaTeX</a> ·
  <a href="#atajos">Atajos</a> ·
  <a href="CONTRIBUTING.md">Colaborar</a>
</p>

<p align="center">
  <img src="docs/portada.webp" width="100%" alt="Pizarra con una clase sobre el circuito RLC: el dibujo del circuito, la ley de Kirchhoff, la ecuación diferencial y la función de transferencia.">
</p>

<div align="center">

| Sistema | Descargar Pizarra 1.0.0 | Peso |
|---|---|--:|
| **Windows** 10 o posterior | [`pizarra-1.0.0-windows-x64-setup.exe`](https://github.com/freddxvill/pizarra/releases/download/v1.0.0/pizarra-1.0.0-windows-x64-setup.exe) | 6.87 MB |
| **macOS** 13 o posterior, Apple Silicon | [`pizarra-1.0.0-macos-arm64.dmg`](https://github.com/freddxvill/pizarra/releases/download/v1.0.0/pizarra-1.0.0-macos-arm64.dmg) | 6.47 MB |
| **macOS** 13 o posterior, Intel | [`pizarra-1.0.0-macos-x86_64.dmg`](https://github.com/freddxvill/pizarra/releases/download/v1.0.0/pizarra-1.0.0-macos-x86_64.dmg) | 6.95 MB |
| **Linux** x86-64, X11 o XWayland | [`pizarra-1.0.0-linux-x86_64.tar.gz`](https://github.com/freddxvill/pizarra/releases/download/v1.0.0/pizarra-1.0.0-linux-x86_64.tar.gz) | 13.1 MB |

[Cómo se instala](#instalar) · [Novedades](CHANGELOG.md) · [Todas las versiones](https://github.com/freddxvill/pizarra/releases)

</div>

## Por qué Pizarra

**Para que maestros y estudiantes tengan su copiloto en la pizarra.** Un agente de IA que dibuja, escribe
y explica en el mismo sitio donde se da o se estudia la clase.

**🧑‍🏫 Para maestros.** Dibujar a mano un circuito, un sistema mecánico o una gráfica lleva tiempo, y es
difícil que salga preciso. Pídeselo al agente: «dibuja un RLC en serie y su respuesta al escalón». Lo hace
en la pizarra mientras tú sigues explicando. La clase la llevas tú; él es tu copiloto.

**🎓 Para estudiantes.** Muchas explicaciones se quedan incompletas: falta un paso, un dibujo o el porqué.
Pregúntale «¿de dónde sale esta ecuación?» y amplía la explicación junto a lo que ya tienes, con los
pasos, el dibujo o la gráfica que faltaban.

**🤝 Los dos en la misma pizarra.** Puedes interrumpir al agente, corregir lo que hizo o seguir a mano. Las
ecuaciones se escriben como en una calculadora, sin saber LaTeX, y cada clase se guarda sola en tu equipo,
en `Documentos/Pizarra`.

## Con agentes de IA

<p align="center">
  <img src="docs/agente.webp" width="100%" alt="Clase escrita por un agente: un sistema de masa, resorte y amortiguador, su ecuación diferencial y su función de transferencia.">
</p>

Al instalar Pizarra, **Claude Code**, **Codex** y **OpenCode** quedan conectados si están en el equipo.
Abre una sesión nueva del agente y pídele una clase; si Pizarra está cerrada, la abre él. El botón
**Agentes** dice cuáles hay y conecta los que falten.

El agente no calcula posiciones: la pizarra coloca cada paso, hace sitio si se intercala algo y le avisa
si algo se tapa. Sabe dibujar piezas de mecánica y de circuitos (resortes, amortiguadores, resistencias,
bobinas…) y la respuesta de un sistema a partir de su función de transferencia.

<details>
<summary><b>Conectar a mano, u otros agentes</b></summary>

<br>

`pizarra --conecta` registra la pizarra en los tres, y `pizarra --desconecta` la quita. Cada agente se
apunta el servidor con su propia orden; Pizarra no escribe en su configuración. Lo mismo, a mano:

```sh
claude mcp add --scope user pizarra -- /ruta/a/pizarra --mcp
codex mcp add pizarra -- /ruta/a/pizarra --mcp
opencode mcp add --global pizarra -- /ruta/a/pizarra --mcp
```

Para cualquier otro agente con [MCP](https://modelcontextprotocol.io), el servidor es `pizarra --mcp`,
por la entrada y la salida estándar. También funciona desde otro equipo, por SSH:

```sh
claude mcp add --scope user pizarra -- ssh mi-equipo /ruta/a/pizarra --mcp
```

Herramientas: `guia`, `leer`, `escribe`, `cambia`, `mueve`, `borra`, `ordena`, `mira`, `captura`,
`exporta`, `deshace`, `nueva` y `abre`. Lo que lee el agente para saber dar una clase está en
[guia.md](crates/app/src/guia.md).

Sin MCP, `pizarra --orden JSON` manda una petición a la ventana abierta y escribe la respuesta; con `-`
las lee de la entrada, una por línea. Así se escriben las dos clases de ejemplo:

```sh
pizarra --orden '{"orden":"leer"}'
pizarra --orden - < herramientas/clases/rlc.jsonl
```

La ventana y el agente hablan por un socket local que solo puede abrir el mismo usuario.

</details>

## Ecuaciones y funciones sin LaTeX

<p align="center">
  <img src="docs/escribir.webp" width="100%" alt="A la izquierda, la fórmula cuadrática escrita como en una calculadora; a la derecha, la respuesta al escalón de un sistema de segundo orden.">
</p>

Escribe `(x+1)/(x-2)` y sale una fracción. Los botones ponen la plantilla con casillas (□) y **Tab** pasa
a la siguiente. Para las gráficas hay una calculadora con cifras, funciones, sistemas y ejemplos
completos para cambiarles los números. Lo que lleve `\` se toma como LaTeX.

<details>
<summary><b>Todo lo que se puede escribir</b></summary>

<br>

| Se escribe | Es |
|---|---|
| `(x+1)/(x-2)` | una fracción, sin los paréntesis |
| `x^2`, `x_1`, `e^(-t)`, `x_(n+1)` | exponentes y subíndices |
| `raiz(3x)`, `raiz(x, 3)` | raíz cuadrada y cúbica |
| `integral(0, 1, x^2, x)` | integral de 0 a 1 de x² dx |
| `suma(n=1, inf, 1/n^2)` | sumatoria con sus límites |
| `limite(x, 0, sen(x)/x)` | límite cuando x tiende a 0 |
| `dy/dx`, `parcial(u, t)`, `x''` | derivadas |
| `punto(x)`, `puntos(x)`, `vec(F)` | x con uno o dos puntos, vector |
| `matriz(a, b; c, d)`, `[a, b; c, d]` | matriz con paréntesis o corchetes |
| `casos(x, x>=0; -x, x<0)` | función a trozos |
| `pasos(2x+3 = 7; x = 2)` | pasos alineados por el = |
| `alfa`, `omega`, `Delta`, `inf`, `<=`, `->`, `+-` | α, ω, Δ, ∞, ≤, →, ± |
| `"velocidad media"` | palabras |

En una gráfica también valen `2x`, `xsen(x)`, `sen²(x)`, `|x|`, `√x` y `0,5x`; varias funciones se
separan con `;`. Como en una calculadora, `1/2x` es (1/2)·x.

**Respuesta de un sistema.** Una función puede ser `escalon(G)`, `impulso(G)` o `rampa(G)`, con la
función de transferencia en s: `y(t) = escalon(1/(s^2 + 0.5s + 1))`. Los ejes se ajustan solos.

</details>

## Y además

<p align="center">
  <img src="docs/oscuro.webp" width="100%" alt="La clase del circuito RLC en modo oscuro.">
</p>

- **Modo oscuro**, con la luna o la tecla D. La pizarra se guarda igual: solo cambia cómo se ve.
- **Dibujo a mano**, líneas, flechas, figuras y texto, con agrupar y hasta 500 pasos para deshacer.
- **Gráficas en su cuadro**, que se mueven, se estiran y tienen su propio zoom.
- **Ordenar** en vertical, en horizontal o por pizarras, todo o solo lo seleccionado.
- **Compartir** como imagen PNG, por el portapapeles o como copia editable. Nunca pisa un archivo.

## Instalar

Descarga el archivo de tu sistema de la tabla de arriba o de la
[última versión](https://github.com/freddxvill/pizarra/releases/latest). Se instala solo para tu usuario, sin
permisos de administrador.

- **Windows**: ejecuta el instalador. Deja puesta la orden `pizarra` y conecta los agentes.
- **macOS**: abre el `.dmg` y lleva Pizarra a Aplicaciones.
- **Linux**: descomprime el archivo y ejecuta `./instala.sh`. También pone la orden y conecta los agentes.

> [!NOTE]
> Los programas aún no llevan la firma de pago de Microsoft y Apple, y el sistema avisa la primera vez.
> En **Windows**: *Más información › Ejecutar de todas formas*. En **macOS**: *Ajustes › Privacidad y
> seguridad › Abrir igualmente*. En macOS, los agentes y la orden se conectan con el botón **Agentes**.

Desinstalar no toca tus pizarras. En Linux es `./instala.sh --quita`.

## Atajos

<details>
<summary><b>Teclas y ratón</b></summary>

<br>

| Tecla | Herramienta | Tecla | Herramienta |
|---|---|---|---|
| V | Mover y seleccionar | O | Elipse |
| P | Lápiz | T | Texto |
| L | Línea | E | Ecuación |
| A | Flecha | F | Función |
| R | Rectángulo | B | Borrador |

- **M** oculta o muestra el menú de herramientas, y **D** cambia el modo oscuro.
- Rueda: zoom, del 10 % al 1000 %. **Inicio** o **Ctrl+0**: vista inicial.
- Arrastrar en vacío, o con el botón central o derecho: desplazar. Flechas: pizarra de al lado.
- Doble clic: editar una ecuación, un texto o una gráfica. **Enter** termina y **Mayús+Enter** sigue abajo.
- **Mayús** al dibujar: cuadrado, círculo o ángulos de 15°. **Mayús+clic**: añadir a la selección.
- **Ctrl+Z** deshacer · **Ctrl+Y** rehacer · **Ctrl+A** todo · **Supr** borrar.
- **Ctrl+G** agrupar · **Ctrl+Mayús+G** soltar.
- **Ctrl+N** nueva · **Ctrl+O** abrir · **Ctrl+S** guardar.
- En una gráfica seleccionada: las esquinas la estiran, la rueda acerca sus ejes y el botón derecho los
  desplaza.

En macOS, **Cmd** hace de Ctrl.

</details>

## Compilar

Con [Rust](https://rustup.rs):

```sh
cargo build --release -p pizarra
```

En Linux bastan las bibliotecas de cualquier escritorio X11; en Windows hacen falta las herramientas de
C++ de Visual Studio, y en macOS las de Xcode.

GitHub compila, prueba y empaqueta los tres sistemas en cada cambio. Si quieres ayudar, empieza por
[CONTRIBUTING.md](CONTRIBUTING.md).

## Hoja de ruta

- [x] Ecuaciones, gráficas, dibujo, modo oscuro y compartir
- [x] Clases dadas por agentes, por MCP
- [x] Instaladores para Linux, Windows y macOS
- [ ] PDF con una página por pizarra
- [ ] Gráficas interactivas: deslizadores, tangentes y áreas
- [ ] Lecciones, ejercicios y simulaciones

## Créditos

Pizarra se apoya en [GPUI](https://www.gpui.rs), la interfaz de Zed; [RaTeX](https://crates.io/crates/ratex-layout),
para las ecuaciones, con las letras de [KaTeX](https://katex.org); y [resvg](https://github.com/linebender/resvg),
para las imágenes. Este proyecto tomó ideas de [Quiet](https://github.com/s1dashu/quiet-md) y de
[Excalidraw](https://excalidraw.com).

## Licencia

[MIT](LICENSE): puedes usarla, cambiarla y compartirla, también en un producto de pago, si conservas el aviso
de autoría. Cada instalador lleva las licencias de los componentes que incluye.

<p align="center">
  <br>
  Creada por <a href="https://github.com/freddxvill">@freddxvill</a> y desarrollada con <a href="https://claude.com/claude-code">Claude</a>, de Anthropic.
</p>
