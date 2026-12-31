#!/bin/sh
# Pasa todas las pruebas de ventana, varias a la vez, y resume.
# Uso: herramientas/pruebas.sh binario carpeta-de-capturas
# La autoprueba principal envía teclas reales y necesita el foco: se abre la última.
d=$(mktemp -d /tmp/pizarra-pruebas.XXXXXX)
{ herramientas/prueba-clases.sh "$1" "$2/clases"; herramientas/prueba-agente.sh "$1" "$2/agente"; } > "$d/agentes" 2>&1 &
herramientas/autoprueba.sh "$1" "$2" --autoprueba-ecuaciones > "$d/ecuaciones" 2>&1 &
herramientas/autoprueba.sh "$1" "$2" --autoprueba-funciones > "$d/funciones" 2>&1 &
sleep 5
herramientas/autoprueba.sh "$1" "$2" > "$d/pizarra" 2>&1
wait
herramientas/prueba-cierre.sh "$1" > "$d/cierre" 2>&1 &
herramientas/prueba-arranque.sh "$1" "$2" > "$d/arranque" 2>&1
wait
for f in pizarra ecuaciones funciones agentes cierre arranque; do
    echo "== $f"
    grep -E "FALLO|fallos|^bien|^mal|salida|sin captura|panicked|^  [^ ].*->|llegó" "$d/$f" || tail -5 "$d/$f"
done
rm -r "$d"
