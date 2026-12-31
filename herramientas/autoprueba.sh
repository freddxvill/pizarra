#!/bin/sh
# Pasa la autoprueba en la pantalla del equipo, con una carpeta temporal.
# Uso: herramientas/autoprueba.sh binario carpeta-de-capturas [--autoprueba-ecuaciones|--autoprueba-funciones]
. herramientas/entorno.sh
export PIZARRA_TITULO="Pizarra-prueba-$$"
mkdir -p "$2"
PIZARRA_CARPETA=$(mktemp -d /tmp/pizarra-prueba.XXXXXX)
export PIZARRA_CARPETA
# «Abrir carpeta» no debe abrir ventanas en la pantalla de nadie: solo se apunta.
mkdir "$PIZARRA_CARPETA/bin"
printf '#!/bin/sh\necho "$1" > "%s/abierto"\n' "$PIZARRA_CARPETA" > "$PIZARRA_CARPETA/bin/xdg-open"
chmod +x "$PIZARRA_CARPETA/bin/xdg-open"
# Tampoco se tocan los agentes de nadie: otra carpeta personal, con dos de mentira.
export HOME="$PIZARRA_CARPETA/casa"
mkdir "$HOME"
cat > "$PIZARRA_CARPETA/bin/claude" <<'FIN'
#!/bin/sh
echo "$@" >> "$HOME/claude.txt"
[ "$2" = remove ] && exit 1
printf '{"mcpServers": {"pizarra": {"command": "%s"}}}' "$7" > "$HOME/.claude.json"
FIN
printf '#!/bin/sh\necho "sin permiso" >&2\nexit 1\n' > "$PIZARRA_CARPETA/bin/codex"
chmod +x "$PIZARRA_CARPETA/bin/claude" "$PIZARRA_CARPETA/bin/codex"
export PATH="$PIZARRA_CARPETA/bin:/usr/bin:/bin"
{ timeout 110 "$1" "${3:---autoprueba}" 2>&1; echo "salida: $?"; } | while IFS= read -r l; do
    case $l in
        "CAPTURA "*) herramientas/captura.sh "$2/${l#CAPTURA }.png" > /dev/null || echo "sin captura: $l" ;;
        "TECLAS "*) python3 -I herramientas/teclas.py ${l#TECLAS } ;;
        *) printf '%s\n' "$l" ;;
    esac
done
ls -l "$PIZARRA_CARPETA"
rm -r "$PIZARRA_CARPETA"
