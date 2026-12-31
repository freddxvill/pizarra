#!/bin/sh
# Captura solo la ventana «Pizarra» (no el escritorio) en un PNG.
# Uso: herramientas/captura.sh salida.png
set -e
xwd -silent -name "${PIZARRA_TITULO:-Pizarra}" | python3 -I -c '
import struct, sys, zlib
d = sys.stdin.buffer.read()
h = struct.unpack(">25I", d[:100])
cab, ancho, alto, orden, bpp, linea, colores = h[0], h[4], h[5], h[7], h[11], h[12], h[19]
assert bpp == 32 and orden == 0, (bpp, orden)
ini = cab + colores * 12
filas = bytearray()
for y in range(alto):
    f = d[ini + y * linea : ini + y * linea + ancho * 4]
    rgb = bytearray(ancho * 3)
    rgb[0::3], rgb[1::3], rgb[2::3] = f[2::4], f[1::4], f[0::4]
    filas += b"\0" + rgb
trozo = lambda t, c: struct.pack(">I", len(c)) + t + c + struct.pack(">I", zlib.crc32(t + c))
open(sys.argv[1], "wb").write(b"\x89PNG\r\n\x1a\n" + trozo(b"IHDR", struct.pack(">2I5B", ancho, alto, 8, 2, 0, 0, 0)) + trozo(b"IDAT", zlib.compress(bytes(filas), 6)) + trozo(b"IEND", b""))
print(f"{ancho}x{alto}")
' "$1"
