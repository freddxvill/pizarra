#!/bin/sh
# Un agente usa la pizarra estando cerrada: se abre sola y no se cierra con él.
# Uso: herramientas/prueba-arranque.sh binario carpeta-de-capturas
. herramientas/entorno.sh
B=$(realpath "$1")
C=$(mktemp -d /tmp/pizarra-prueba.XXXXXX)
mkdir -p "$2" "$C/casa/.local/bin"
fallos=0
mira() {
    if echo "$3" | grep -qF -- "$2"; then echo "  bien  $1"; else fallos=$((fallos + 1)); echo " FALLO  $1: $3" | cut -c1-400; fi
}
# Un agente que, como algunos, no le dice a su servidor dónde está la pantalla.
# Primero con ella (el agente sí la conoce) y luego sin ella (una sesión remota).
agente() {
    env -i "$@" sh -c 'env -i HOME="$0/casa" PATH=/usr/bin:/bin PIZARRA_CARPETA="$0" PIZARRA_CANAL="$0/canal" PIZARRA_TITULO=Pizarra-arranque "$1" --mcp; true' "$C" "$B" <<'FIN'
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"escribe","arguments":{"objetos":[{"tipo":"texto","texto":"Hola"}]}}}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"leer","arguments":{}}}
FIN
}
mira "sin pantalla lo dice y no se queda esperando" 'pide a la persona que la abra' "$(agente PATH=/usr/bin:/bin)"
# Un agente sin conectar: la primera ventana lo ofrece, y solo esa.
printf '#!/bin/sh\n' > "$C/casa/.local/bin/claude"
r=$(agente PATH=/usr/bin:/bin DISPLAY="$DISPLAY" XAUTHORITY="$XAUTHORITY" XDG_RUNTIME_DIR="$XDG_RUNTIME_DIR")
mira "se abre sola y escribe" '\"ids\":[1]' "$r"
mira "la misma ventana atiende lo siguiente" '1 texto: Hola' "$r"
export PIZARRA_CANAL="$C/canal" PIZARRA_TITULO=Pizarra-arranque
mira "sigue abierta cuando el agente ya no está" '1 texto: Hola' "$("$B" --orden '{"orden":"leer"}' 2>&1)"
mira "ofrece conectar la primera vez" '"agentes_ofrecidos":true' "$(cat "$C/.ajustes.json" 2>&1)"
# Que esté escrito no basta: tiene que verse.
sleep 0.5
herramientas/captura.sh "$2/arranque.png" > /dev/null
for p in $(pgrep -x pizarra); do tr '\0' '\n' < "/proc/$p/environ" | grep -qxF "PIZARRA_CANAL=$C/canal" && v=$p; done
padre=$(ps -o comm= -p "$(ps -o ppid= -p "$v" | tr -d ' ')")
mira "no depende del agente" "systemd" "$padre"
kill "$v"
sleep 0.5
rm -r "$C"
echo "arranque: $fallos fallos"
[ $fallos = 0 ]
