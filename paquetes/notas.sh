#!/bin/sh
# Las notas de una versión: las descargas y su parte de CHANGELOG.md.
# Uso: paquetes/notas.sh 1.0.0 cuenta/repositorio
set -e
# Cada punto, en una línea: ahí GitHub respeta los saltos y saldría cortado.
cambios=$(awk -v v="$1" '/^## / { p = ($2 == v); next } !p { next } /^  / { sub(/^ +/, " "); printf "%s", $0; next } { printf "\n%s", $0 }' CHANGELOG.md)
[ "$cambios" ] || { echo "CHANGELOG.md no cuenta la versión $1" >&2; exit 1; }
d=https://github.com/$2/releases/download/v$1/pizarra-$1
cat <<FIN
## Descargas

- **[Windows · Instalador]($d-windows-x64-setup.exe)**, para Windows 10 o posterior
- **[Mac con Apple Silicon · DMG]($d-macos-arm64.dmg)**, para macOS 13 o posterior
- **[Mac con Intel · DMG]($d-macos-x86_64.dmg)**, para macOS 13 o posterior
- **[Linux x86-64 · tar.gz]($d-linux-x86_64.tar.gz)**: descomprimir y ejecutar \`./instala.sh\`

<details>
<summary>El sistema avisa al abrirla la primera vez</summary>

Los programas aún no llevan la firma de pago de Microsoft y Apple.

- **Windows**: *Más información › Ejecutar de todas formas*.
- **macOS**: *Ajustes › Privacidad y seguridad › Abrir igualmente*.

Para comprobar que la descarga es la original, compara su suma con la de \`SHA256SUMS\`.

</details>

## Novedades
$cambios
FIN
