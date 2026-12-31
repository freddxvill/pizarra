#!/bin/sh
# Un agente escribe, corrige y ordena una clase en una ventana de prueba.
# Uso: herramientas/prueba-agente.sh binario carpeta-de-capturas
. herramientas/entorno.sh
export PIZARRA_TITULO="Pizarra-prueba-$$"
PIZARRA_CARPETA=$(mktemp -d /tmp/pizarra-prueba.XXXXXX)
export PIZARRA_CARPETA PIZARRA_CANAL="$PIZARRA_CARPETA/canal"
mkdir -p "$2"
fallos=0
# bien|mal  lo que se espera en la respuesta  petición
pide() {
    r=$("$B" --orden "$3" 2>&1); s=$?
    case "$1$s" in bien0 | mal1) ;; *) s=x ;; esac
    if [ $s != x ] && echo "$r" | grep -qF -- "$2"; then echo "  bien  $3" | cut -c1-110; else fallos=$((fallos + 1)); echo " FALLO  $3 -> $r"; fi
}
B=$1
pide mal "no hay ninguna Pizarra abierta" '{"orden":"leer"}'
"$B" & p=$!
for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do [ -S "$PIZARRA_CANAL" ] && break; sleep 0.2; done
sleep 1
pide bien '"ids":[1,2,3,4]' '{"orden":"escribe","objetos":[{"tipo":"texto","texto":"La derivada: la pendiente en un punto","color":"#1971c2","tam":0.36},{"tipo":"formula","latex":"f'"'"'(x) = \\lim_{h \\to 0} \\frac{f(x+h) - f(x)}{h}"},{"tipo":"texto","texto":"Ejemplo: f(x) = x²"},{"tipo":"formula","latex":"\\frac{(x+h)^2 - x^2}{h} = \\frac{2xh + h^2}{h} = 2x + h"}]}'
pide bien '"ids":[5]' '{"orden":"escribe","objetos":[{"tipo":"formula","latex":"\\Rightarrow\\ f'"'"'(x) = 2x","color":"#e03131"}]}'
pide bien '"ids":[6,7]' '{"orden":"escribe","objetos":[{"tipo":"grafica","funciones":["f(x) = x^2","y = 2x - 1"],"color":"#1971c2","centro":[0,2]},{"tipo":"texto","texto":"La recta toca la curva en x = 1 con pendiente 2"}]}'
herramientas/captura.sh "$2/agente-1.png" > /dev/null
pide bien '"ids":[8,9,10]' '{"orden":"escribe","objetos":[{"tipo":"texto","texto":"Y si la curva es un seno:"},{"tipo":"grafica","funciones":["sin(x)","cos(x)"]},{"tipo":"formula","latex":"\\frac{d}{dx}\\sin x = \\cos x"}]}'
sleep 0.5
herramientas/captura.sh "$2/agente-2.png" > /dev/null
pide bien '"caja"' '{"orden":"cambia","id":9,"campos":{"funciones":["2sin(x)","2cos(x)"],"escala":0.8}}'
pide mal 'no tiene «texto»' '{"orden":"cambia","id":9,"campos":{"texto":"a"}}'
pide mal 'objeto 2: ' '{"orden":"escribe","objetos":[{"tipo":"texto","texto":"a"},{"tipo":"grafica","funciones":["2 + z"]}]}'
pide mal 'no hay ningún objeto 99' '{"orden":"borra","ids":[99]}'
pide mal 'no entiendo la petición' '{"orden":"baila"}'
pide bien '9 grafica: 2sin(x); 2cos(x)' '{"orden":"leer"}'
pide bien '"caja":[' '{"orden":"leer","ids":[9]}'
pide mal 'no hay ningún objeto 99' '{"orden":"leer","ids":[99]}'
pide bien '"ok":true' '{"orden":"ordena","modo":"horizontal","ids":[6,9]}'
pide bien '"deshecho":true' '{"orden":"deshace"}'
pide bien '"borrados":1' '{"orden":"borra","ids":[8]}'
pide bien '"ok":true' '{"orden":"ordena","modo":"pizarras"}'
pide bien '"ok":true' '{"orden":"mira","ids":[10]}'
sleep 1.6
herramientas/captura.sh "$2/agente-3.png" > /dev/null
# Ampliar una clase sin calcular posiciones.
sin_avisos() { case "$r" in *avisos*) fallos=$((fallos + 1)); echo " FALLO  con avisos: $r";; *) echo "  bien  sin avisos";; esac; }
pide bien '"ids":[11,12],"pizarra":1,"ok":true' '{"orden":"escribe","tras":2,"objetos":[{"tipo":"texto","texto":"Con palabras: cuánto cambia f cuando x cambia un poco."},{"tipo":"formula","latex":"\\text{pendiente} = \\frac{\\text{lo que sube}}{\\text{lo que avanza}}"}]}'
sin_avisos
pide bien '"1 texto: La derivada: la pendiente en un punto","2 formula: f' '{"orden":"leer"}'
pide bien 'cambia un poco.","12 formula: ' '{"orden":"leer"}'
pide bien '"ids":[13,14]' '{"orden":"escribe","pizarra_nueva":true,"objetos":[{"tipo":"texto","texto":"Reglas de derivación","tam":0.4},{"tipo":"formula","tam":0.31,"latex":"(u+v)'"'"' = u'"'"' + v'"'"' \\qquad (uv)'"'"' = u'"'"'v + uv'"'"' \\qquad \\left(\\frac{u}{v}\\right)'"'"' = \\frac{u'"'"'v - uv'"'"'}{v^2} \\qquad (x^n)'"'"' = n\\,x^{n-1}"}]}'
sin_avisos
sleep 0.5
herramientas/captura.sh "$2/agente-4.png" > /dev/null
pide bien 'begin{aligned}' '{"orden":"leer","ids":[14]}'
pide bien '"caja"' '{"orden":"cambia","id":11,"campos":{"texto":"Con palabras: cuánto cambia el valor de f cuando x cambia un poco, comparado con lo que cambió x. Si la curva sube deprisa, la pendiente es grande; si está plana, vale cero."}}'
sin_avisos
pide bien '"ok":true' '{"orden":"mira"}'
sleep 0.5
herramientas/captura.sh "$2/agente-5.png" > /dev/null
pide bien '1 y 15 se tapan' '{"orden":"escribe","objetos":[{"tipo":"texto","texto":"encima","en":[-5,3.2]}]}'
pide bien '"ids":[16]' '{"orden":"escribe","tras":2,"objetos":[{"tipo":"texto","texto":"Un paso más."}]}'
sin_avisos
pide bien '"deshecho":true' '{"orden":"deshace"}'
pide mal 'quita «en»' '{"orden":"escribe","tras":1,"objetos":[{"tipo":"texto","texto":"a","en":[0,0]}]}'
pide mal 'no hay ningún objeto 99' '{"orden":"escribe","tras":99,"objetos":[{"tipo":"texto","texto":"a"}]}'
pide bien '"deshecho":true' '{"orden":"deshace"}'
echo "guardado: $(grep -c '"tipo"' "$PIZARRA_CARPETA/Pizarra 1.pizarra") objetos; $(stat -c '%A %U' "${XDG_RUNTIME_DIR}") la carpeta de sesión"
# Una segunda ventana no le quita el canal a la primera.
"$B" 2> "$PIZARRA_CARPETA/segunda.txt" & q=$!
sleep 1.5
grep -q "ya hay otra Pizarra" "$PIZARRA_CARPETA/segunda.txt" && echo "  bien  la segunda ventana no toma el canal" || { fallos=$((fallos + 1)); echo " FALLO  segunda ventana: $(cat "$PIZARRA_CARPETA/segunda.txt")"; }
kill $q $p
wait 2> /dev/null
rm -r "$PIZARRA_CARPETA"
echo "agente: $fallos fallos"
[ $fallos = 0 ]
