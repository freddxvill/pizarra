#!/bin/sh
# Empaqueta lo ya compilado. Uso: paquetes/linux.sh carpeta-de-salida
set -e
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
nombre=pizarra-$version-linux-$(uname -m)
mkdir -p "$1/$nombre"
cp target/release/pizarra paquetes/instala.sh paquetes/pizarra.desktop paquetes/icono.png "$1/$nombre/"
python3 paquetes/licencias.py "$1/$nombre"
strip "$1/$nombre/pizarra"
chmod 755 "$1/$nombre/instala.sh" "$1/$nombre/pizarra"
tar -czf "$1/$nombre.tar.gz" -C "$1" "$nombre"
rm -r "${1:?}/$nombre"
