"""Envía pulsaciones de X11 solo a la ventana «Pizarra», no al escritorio.

Uso: teclas.py dead_acute a ctrl+z …   (nombres de keysym de X11)
CERRAR pide cerrar la ventana, como su botón.
Recorre el camino real del teclado: distribución, teclas muertas y composición.
"""
import ctypes as c, ctypes.util, os, sys, time

X = c.CDLL(ctypes.util.find_library("X11"))
L, V, I, U = c.c_ulong, c.c_void_p, c.c_int, c.c_uint


class Tecla(c.Structure):
    _fields_ = [("type", I), ("serial", L), ("send_event", I), ("display", V), ("window", L), ("root", L), ("subwindow", L), ("time", L),
                ("x", I), ("y", I), ("x_root", I), ("y_root", I), ("state", U), ("keycode", U), ("same_screen", I), ("relleno", L * 24)]


class Mensaje(c.Structure):
    _fields_ = [("type", I), ("serial", L), ("send_event", I), ("display", V), ("window", L), ("message_type", L), ("format", I), ("datos", c.c_long * 5), ("relleno", L * 24)]


def firma(f, res, *args):
    f.restype, f.argtypes = res, list(args)
    return f


abre = firma(X.XOpenDisplay, V, c.c_char_p)
raiz = firma(X.XDefaultRootWindow, L, V)
arbol = firma(X.XQueryTree, I, V, L, c.POINTER(L), c.POINTER(L), c.POINTER(c.POINTER(L)), c.POINTER(U))
nombre = firma(X.XFetchName, I, V, L, c.POINTER(c.c_char_p))
simbolo = firma(X.XStringToKeysym, L, c.c_char_p)
en_tecla = firma(X.XkbKeycodeToKeysym, L, V, c.c_ubyte, U, U)
envia = firma(X.XSendEvent, I, V, L, I, c.c_long, V)
atomo = firma(X.XInternAtom, L, V, c.c_char_p, I)
vacia = firma(X.XSync, I, V, I)

TITULO = os.environ.get("PIZARRA_TITULO", "Pizarra").encode()
d = abre(None) or sys.exit("no hay pantalla")
r = raiz(d)


def busca(w):
    n = c.c_char_p()
    if nombre(d, w, c.byref(n)) and n.value == TITULO:
        return w
    a, b, hijos, cuantos = L(), L(), c.POINTER(L)(), U()
    arbol(d, w, c.byref(a), c.byref(b), c.byref(hijos), c.byref(cuantos))
    return next((v for v in (busca(hijos[i]) for i in range(cuantos.value)) if v), None)


w = busca(r) or sys.exit("no encuentro la ventana")
# Nivel de la distribución -> modificadores: nada, Mayús, AltGr, AltGr+Mayús.
MODS = (0, 0x01, 0x80, 0x81)
t = int(time.monotonic() * 1000) & 0x7FFFFFFF
for n in sys.argv[1:]:
    if n == "CERRAR":
        m = Mensaje(type=33, display=d, window=w, message_type=atomo(d, b"WM_PROTOCOLS", 0), format=32)
        m.datos[0] = atomo(d, b"WM_DELETE_WINDOW", 0)
        envia(d, w, 0, 0, c.byref(m))
        vacia(d, 0)
        continue
    ctrl, n = (4, n[5:]) if n.startswith("ctrl+") else (0, n)
    s = simbolo(n.encode()) or sys.exit(f"keysym desconocido: {n}")
    sitio = next(((k, m) for m in range(4) for k in range(8, 256) if en_tecla(d, k, 0, m) == s), None)
    if not sitio:
        sys.exit(f"esta distribución no tiene {n}")
    for tipo, mascara in ((2, 1), (3, 2)):
        t += 40
        e = Tecla(type=tipo, display=d, window=w, root=r, time=t, state=MODS[sitio[1]] | ctrl, keycode=sitio[0], same_screen=1)
        envia(d, w, 1, mascara, c.byref(e))
        vacia(d, 0)
        time.sleep(0.03)
