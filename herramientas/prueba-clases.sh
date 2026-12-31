#!/bin/sh
# Da las clases de herramientas/clases en una ventana de prueba, por el canal y
# por MCP, y captura cada una entera.
# Uso: herramientas/prueba-clases.sh binario carpeta-de-capturas
. herramientas/entorno.sh
export PIZARRA_TITULO="Pizarra-prueba-$$"
PIZARRA_CARPETA=$(mktemp -d /tmp/pizarra-prueba.XXXXXX)
export PIZARRA_CARPETA PIZARRA_CANAL="$PIZARRA_CARPETA/canal"
mkdir -p "$2"
fallos=0
mira() { if echo "$3" | grep -qF -- "$2"; then echo "  bien  $1"; else fallos=$((fallos + 1)); echo " FALLO  $1 -> $(echo "$3" | cut -c1-400)"; fi; }
"$1" & p=$!
for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do [ -S "$PIZARRA_CANAL" ] && break; sleep 0.2; done
sleep 1
for c in herramientas/clases/*.jsonl; do
    n=$(basename "$c" .jsonl)
    mira "pizarra nueva «$n»" '"ok":true' "$("$1" --orden "{\"orden\":\"nueva\",\"nombre\":\"$n\"}")"
    r=$("$1" --orden - < "$c")
    mira "clase $n: $(echo "$r" | grep -c '"ok":true') pasos" "bien $(grep -c . "$c");" "bien $(echo "$r" | grep -c '"ok":true'); $r"
    mira "clase $n: sin avisos" "avisos 0;" "avisos $(echo "$r" | grep -c '"avisos"'); $r"
    mira "captura del final" '"ok":true' "$("$1" --orden "{\"orden\":\"captura\",\"ruta\":\"$2/$n-final.png\"}")"
    mira "vuelve al principio" '"ok":true' "$("$1" --orden '{"orden":"mira"}')"
    mira "captura del principio" '"ok":true' "$("$1" --orden "{\"orden\":\"captura\",\"ruta\":\"$2/$n-inicio.png\"}")"
done
# Pasar de un modo de ordenar a otro no mezcla los pasos de una clase.
for c in herramientas/clases/*.jsonl; do
    n=$(basename "$c" .jsonl)
    r=$({ echo "{\"orden\":\"abre\",\"nombre\":\"$n\"}"
        for m in pizarras vertical pizarras horizontal pizarras horizontal vertical; do echo "{\"orden\":\"ordena\",\"modo\":\"$m\"}"; done
        echo '{"orden":"leer","detalle":true}'; } | "$1" --orden - | tail -1 | python3 -I -c '
import json, sys
g = {}
for o in json.load(sys.stdin)["objetos"]:
    c = g.setdefault(o.get("grupo", o["id"]), [9e9, -9e9])
    c[0], c[1] = min(c[0], o["caja"][1]), max(c[1], o["caja"][3])
v = [g[k] for k in sorted(g)]
print(len(v), "bloques en orden" if all(b[1] < a[0] for a, b in zip(v, v[1:])) else "bloques MEZCLADOS")')
    mira "ordenar no mezcla «$n»" 'bloques en orden' "$r"
done
mira "no pisa una pizarra que ya existe" 'ya hay una pizarra' "$("$1" --orden '{"orden":"nueva","nombre":"rlc"}')"
mira "no sale de su carpeta" 'no vale como nombre' "$("$1" --orden '{"orden":"nueva","nombre":"../fuera"}')"
mira "una captura no pisa otros archivos" 'termina en .png' "$("$1" --orden '{"orden":"captura","ruta":"/tmp/x.txt"}')"
# Lo mismo que hace un agente por MCP.
r=$("$1" --mcp <<'M'
{"jsonrpc":"2.0","id":0,"method":"server/discover","params":{}}
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"prueba","version":"1"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"abre","arguments":{"nombre":"masa-resorte-amortiguador"}}}
{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"mueve","arguments":{"ids":[3],"en":[-5.4,-4]}}}
{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"deshace","arguments":{}}}
{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"escribe","arguments":{"objetos":[{"tipo":"grafica","funciones":["escalon(sin(s))"]}]}}}
{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"captura","arguments":{}}}
M
)
linea() { echo "$r" | grep "\"id\":$1[,}]"; }
mira "MCP: una respuesta por petición" 8 "$(echo "$r" | grep -c jsonrpc)"
mira "MCP: saludo" '"protocolVersion":"2025-11-25"' "$(linea 1)"
mira "MCP: herramientas" '"name":"escribe"' "$(linea 2)"
mira "MCP: abre otra pizarra" 'masa-resorte-amortiguador.pizarra' "$(linea 3)"
mira "MCP: mueve el dibujo entero" '\"caja\":[-5.4,' "$(linea 4)"
mira "MCP: deshace" 'deshecho\":true' "$(linea 5)"
mira "MCP: los errores se explican" 'solo lleva sumas' "$(linea 6)"
mira "MCP: la captura es una imagen" '"type":"image"' "$(linea 7)"
kill $p
wait 2> /dev/null
ls "$PIZARRA_CARPETA"
rm -r "$PIZARRA_CARPETA"
echo "clases: $fallos fallos"
[ $fallos = 0 ]
