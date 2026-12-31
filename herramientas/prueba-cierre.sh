#!/bin/sh
# Cerrar la ventana justo después de un cambio no debe perderlo.
# Uso: herramientas/prueba-cierre.sh binario
. herramientas/entorno.sh
export PIZARRA_TITULO="Pizarra-prueba-$$"
C=$(mktemp -d /tmp/pizarra-prueba.XXXXXX)
export PIZARRA_CARPETA="$C"
A="$C/cierre.pizarra"
cuenta() { python3 -I -c 'import json,sys; print(len(json.load(open(sys.argv[1]))["objetos"]))' "$A"; }
python3 -I - "$A" <<'P'
import json, sys
o = [{"id": i, "color": "#1971c2", "tipo": "recta", "de": [0, i], "a": [3, i], "grosor": 0.03, "flecha": False} for i in (1, 2, 3)]
json.dump({"formato": "pizarra", "version": 1, "vista": {"centro": [0, 0], "escala": 70}, "objetos": o}, open(sys.argv[1], "w"))
P
"$1" "$A" & p=$!
sleep 2
echo "abiertos: $(cuenta)"
python3 -I herramientas/teclas.py ctrl+a Delete ctrl+z ctrl+a Delete CERRAR
for i in 1 2 3 4 5 6 7 8 9 10; do kill -0 $p 2>/dev/null || break; sleep 0.2; done
if kill -0 $p 2>/dev/null; then echo "FALLO: sigue abierta"; kill $p; else wait $p; echo "se cerró, salida $?"; fi
[ "$(cuenta)" = 0 ] && echo "bien: el borrado quedó guardado" || echo "FALLO: quedan $(cuenta) objetos"
ls "$C"; rm -r "$C"
