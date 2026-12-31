"""Reúne los avisos de licencia de los componentes que lleva Pizarra.

Uso: python3 paquetes/licencias.py carpeta
Deja en ella LICENSE y LICENCIAS-DE-TERCEROS.txt. Se hace al empaquetar, así
que siempre corresponde a los componentes de esa versión.
"""
import json, re, shutil, subprocess, sys
from pathlib import Path

NUESTROS = ("pizarra", "consola")
AVISO = re.compile(r"licen[sc]e|copying|copyright|notice|^ofl", re.I)

datos = json.loads(subprocess.run(["cargo", "metadata", "--locked", "--format-version", "1"], stdout=subprocess.PIPE, check=True).stdout)
paquetes = {p["id"]: p for p in datos["packages"]}
nodos = {n["id"]: n for n in datos["resolve"]["nodes"]}

# Los que acaban dentro del programa, en cualquiera de los tres sistemas: no
# los que solo sirven para compilar o para las pruebas.
quedan, dentro = [i for i in datos["workspace_members"] if paquetes[i]["name"] in NUESTROS], set()
while quedan:
    i = quedan.pop()
    if i not in dentro:
        dentro.add(i)
        quedan += [d["pkg"] for d in nodos[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
ajenos = sorted((paquetes[i] for i in dentro if paquetes[i]["source"]), key=lambda p: (p["name"], p["version"]))


def avisos(p):
    """Sus archivos de licencia. Si deja elegir y una es MIT, basta con esa."""
    raiz = Path(p["manifest_path"]).parent
    v = sorted(f for c in (raiz, *(d for d in raiz.iterdir() if d.is_dir() and d.name.lower() in ("fonts", "licenses", "license"))) for f in c.iterdir() if f.is_file() and AVISO.search(f.name) and f.suffix not in (".rs", ".html"))
    mit = [f for f in v if "mit" in f.name.lower()]
    if mit and re.search(r" OR |/", p["license"] or ""):
        v = mit + [f for f in v if "notice" in f.name.lower()]
    return v


textos, sin = {}, []
for p in ajenos:
    v = avisos(p)
    if not v or all(f.name.lower().startswith("ofl") for f in v):
        sin.append(p)
    for f in v:
        t = f.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip()
        textos.setdefault(" ".join(t.split()), (t, []))[1].append(f'{p["name"]} {p["version"]}')
if any(not p["license"] and p in sin for p in ajenos):
    sys.exit("hay componentes sin licencia: " + ", ".join(p["name"] for p in sin if not p["license"]))
for l in ("Apache License", "Mozilla Public License"):
    if not any(l in t for t, _ in textos.values()):
        sys.exit(f"falta el texto de la {l}")

raya = "=" * 78
s = ["Pizarra lleva dentro los componentes de esta lista, cada uno con su licencia.", "Pizarra tiene la suya, MIT, en el archivo LICENSE.", ""]
s += [f'{p["name"]} {p["version"]} · {p["license"] or "ver su aviso"} · {p["repository"] or "https://crates.io/crates/" + p["name"]}' for p in ajenos]
if sin:
    mit = Path("LICENSE").read_text(encoding="utf-8").split("\n\n", 2)[2]
    s += ["", raya, "Estos no traen el texto de su licencia. El de la MIT es el que sigue, y los de la Apache-2.0 y la MPL-2.0 están más abajo:", ""]
    s += [f'{p["name"]} {p["version"]} · {p["license"]} · {re.sub(" *<[^>]*>", "", ", ".join(p["authors"])) or "sus autores"}' for p in sin]
    s += ["", mit.strip()]
for t, de in sorted(textos.values(), key=lambda x: x[1]):
    s += ["", raya, ", ".join(dict.fromkeys(de)), raya, "", t]
en = Path(sys.argv[1])
en.mkdir(parents=True, exist_ok=True)
(en / "LICENCIAS-DE-TERCEROS.txt").write_text("\n".join(s) + "\n", encoding="utf-8", newline="\n")
shutil.copyfile("LICENSE", en / "LICENSE")
print(f"licencias: {len(ajenos)} componentes")
otras = {p["license"] for p in sin if not re.search(r"MIT|Apache-2.0|MPL-2.0", p["license"])}
if otras:
    sys.exit(f"falta el texto de {otras}")
