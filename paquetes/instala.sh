#!/bin/sh
# Instala Pizarra solo para ti, sin permisos de administrador: el programa y la
# orden `pizarra`, su entrada en el menú y su registro en los agentes que haya
# (Claude Code, Codex, OpenCode).
#   ./instala.sh            instala o actualiza
#   ./instala.sh --quita    la quita; tus pizarras no se tocan
set -e
aqui=$(cd "$(dirname "$0")" && pwd)
bin="$HOME/.local/bin"
datos="${XDG_DATA_HOME:-$HOME/.local/share}"
menu="$datos/applications/pizarra.desktop"
icono="$datos/icons/hicolor/512x512/apps/pizarra.png"

if [ "$1" = --quita ]; then
    [ -x "$bin/pizarra" ] && { "$bin/pizarra" --desconecta || true; }
    rm -f "$bin/pizarra" "$menu" "$icono"
    echo "Pizarra ya no está. Tus pizarras siguen en Documentos/Pizarra."
    exit 0
fi

mkdir -p "$bin" "$(dirname "$menu")" "$(dirname "$icono")"
# Se cambia de una vez: si hay una ventana abierta, sigue con la versión anterior.
cp "$aqui/pizarra" "$bin/.pizarra-nueva"
chmod 755 "$bin/.pizarra-nueva"
mv -f "$bin/.pizarra-nueva" "$bin/pizarra"
sed "s|^Exec=pizarra|Exec=\"$bin/pizarra\"|" "$aqui/pizarra.desktop" > "$menu"
cp "$aqui/icono.png" "$icono"
echo "Pizarra está en el menú de aplicaciones, en Educación."
case ":$PATH:" in
    *":$bin:"*) ;;
    *) echo "La orden «pizarra» funcionará al volver a iniciar sesión, si tu sistema usa $bin." ;;
esac
echo
"$bin/pizarra" --conecta || true
