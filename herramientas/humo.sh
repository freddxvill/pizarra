#!/bin/sh
# Prueba corta que vale igual en Linux, Windows y macOS: un agente abre la
# pizarra, da una clase, la captura y la exporta. Es lo que comprueba GitHub.
# Uso: herramientas/humo.sh programa carpeta-de-capturas
set -u
case $(uname -s) in MINGW* | MSYS*) win=1 ;; *) win= ;; esac
nativa() { if [ $win ]; then cygpath -m "$1"; else echo "$1"; fi; }
B=$1
mkdir -p "$2/agentes ñ"
S=$(cd "$2" && pwd)
# Corta: la ruta de un socket no puede pasar de unas cien letras.
C=$(mktemp -d "${RUNNER_TEMP:-/tmp}/pz.XXXX")
mkdir "$C/casa"
export PIZARRA_CARPETA=$(nativa "$C") PIZARRA_CANAL=$(nativa "$C")/canal
fallos=0
mira() {
    if printf '%s\n' "$3" | grep -qF -- "$2"; then echo "  bien  $1"; else fallos=$((fallos + 1)); echo " FALLO  $1: $(printf '%s' "$3" | head -c 600)"; fi
}

# Un Claude Code de mentira, en una carpeta con espacio y ñ.
if [ $win ]; then
    printf '@echo %%*>> "%%~dp0pedido.txt"\r\n' > "$S/agentes ñ/claude.cmd"
else
    printf '#!/bin/sh\necho "$@" >> "$(dirname "$0")/pedido.txt"\n' > "$S/agentes ñ/claude"
    chmod +x "$S/agentes ñ/claude"
fi
# Otra carpeta personal, para no tocar los agentes de verdad (en Windows no
# basta: allí esta prueba es solo para GitHub).
r=$(HOME="$C/casa" CODEX_HOME="$C/casa" CLAUDE_CONFIG_DIR="$C/casa" PATH="$S/agentes ñ:/usr/bin:/bin" "$B" --conecta 2>&1)
mira "se registra en un agente" 'Claude Code: conectado' "$r"
mira "con la orden que espera" 'mcp add --scope user pizarra --' "$(cat "$S/agentes ñ/pedido.txt" 2>&1)"

mira "cerrada, no hay canal" 'no hay ninguna Pizarra abierta' "$("$B" --orden '{"orden":"leer"}' 2>&1)"
t0=$(date +%s)
r=$("$B" --mcp <<'FIN'
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"nueva","arguments":{"nombre":"Humo"}}}
FIN
)
echo "        tardó $(($(date +%s) - t0)) s en abrirse"
mira "un agente la abre" '\"ok\":true' "$r"
r=$("$B" --orden - < herramientas/clases/rlc.jsonl 2>&1)
mira "da la clase del RLC" '"ok":true' "$r"
mira "sin errores" 'ninguno' "$(printf '%s\n' "$r" | grep -F '"ok":false' || echo ninguno)"
"$B" --orden '{"orden":"mira"}' > /dev/null 2>&1
# Aparte: el sh de macOS, muy antiguo, rompe las comillas dentro de "$(...)".
pide=$(printf '{"orden":"captura","ruta":"%s/humo-ventana.png"}' "$(nativa "$S")")
r=$("$B" --orden "$pide" 2>&1)
mira "captura lo que se ve" '"ok":true' "$r"
mira "exporta la clase" '"ok":true' "$("$B" --orden '{"orden":"exporta"}' 2>&1)"
cp "$C"/Compartido/*.png "$S/humo-clase.png"
sleep 2
mira "la guarda sola" '"tipo"' "$(cat "$C/Humo.pizarra" 2>&1)"
for f in ventana clase; do
    n=$(wc -c < "$S/humo-$f.png")
    mira "la imagen de la $f no está vacía ($n bytes)" si "$([ "$n" -gt 20000 ] && echo si || echo no)"
done
# La pantalla de verdad, para mirarla: lo anterior no pasa por la tarjeta gráfica.
if [ "${GITHUB_ACTIONS:-}" ]; then
    case $(uname -s) in
    Darwin) screencapture -x "$S/pantalla.png" ;;
    MINGW* | MSYS*) powershell -NoProfile -ExecutionPolicy Bypass -File herramientas/pantalla.ps1 "$(nativa "$S")/pantalla.png" ;;
    esac || echo "        no se pudo capturar la pantalla"
fi
# En Linux se cierra la ventana; en los demás se va con el equipo de GitHub.
for p in $(pgrep -x pizarra 2> /dev/null); do
    tr '\0' '\n' 2> /dev/null < "/proc/$p/environ" | grep -qxF "PIZARRA_CANAL=$PIZARRA_CANAL" && kill "$p"
done
echo "humo: $fallos fallos"
[ $fallos = 0 ]
