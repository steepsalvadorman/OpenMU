#!/usr/bin/env python3
"""Los mismos efectos en los dos clientes, en capturas/efectos_N.png: a la izquierda el original y a la derecha este,
cada uno en tres instantes.

  linux/efectos.py CUENTA PERSONAJE EFECTO...      NOMBRE[:VARIANTE], como MODEL_STORM:0 o junta/BITMAP_FLARE:2

VIAJE=3 elige el mapa y LUGAR=130,120 la casilla; TIEMPOS=0.15,0.5,1.0, los instantes.
"""
import importlib.util
import json
import os
import pathlib
import subprocess
import sys
import time

from PIL import Image, ImageDraw

AQUI = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(AQUI / "migracion"))
import cpp
import efectos as codigo

_e = importlib.util.spec_from_file_location("original", AQUI / "linux/original.py")
original = importlib.util.module_from_spec(_e)
_e.loader.exec_module(original)
cuenta, personaje, *pedidos = sys.argv[1:]
TIEMPOS = [float(t) for t in os.environ.get("TIEMPOS", "0.15,0.5,1.0").split(",")]
VIAJE = os.environ.get("VIAJE", "2")
LUGAR = [int(n) for n in os.environ.get("LUGAR", "0,0").split(",")]
ENTRE = float(os.environ.get("ENTRE", "2.5"))
WARPS = {str(w["index"]): w for w in json.loads((AQUI.parent / "MuMain/src/bin/Data/Maps/Warps.json").read_text(encoding="utf-8-sig"))["warps"]}
CLASES = {"efecto": "effect", "particula": "particle", "junta": "joint"}
lista = []
for p in pedidos:
    clase, _, resto = p.rpartition("/")
    nombre, _, sub = resto.partition(":")
    lista.append((clase or "efecto", nombre, int(sub or 0), codigo.cte(cpp.Analizador(nombre).expresion())))


def o(**d):
    return original.pedir(d).get("result", {})


def foto(cual, i, t):
    return str(AQUI / f"capturas/efecto_{cual}_{i}_{t}.{'jpg' if cual == 'o' else 'png'}")


original.abrir("es")
time.sleep(2)
o(cmd="login", account=cuenta, password=cuenta)
time.sleep(2)
o(cmd="select-char", name=personaje)
time.sleep(8)
o(cmd="warp", gate=WARPS[VIAJE]["command"])
time.sleep(7)
if LUGAR != [0, 0]:
    o(cmd="move", x=LUGAR[0], y=LUGAR[1])
    time.sleep(6)
x, y = o(cmd="state")["position"]
# Los dos acaban de andar hacia el mismo lado: asi miran igual.
for d in (3, 0):
    o(cmd="move", x=x, y=y + d)
    time.sleep(2.5)
x, y = o(cmd="state")["position"]
print("casilla", x, y, flush=True)
for i, (clase, nombre, sub, _) in enumerate(lista):
    r = original.pedir({"cmd": "spawn-effect", "kind": CLASES[clase], "type": nombre, "subtype": sub})
    desde = time.time()
    if "error" in r:
        print(nombre, r, flush=True)
    for k, t in enumerate(TIEMPOS):
        time.sleep(max(0, desde + t - time.time()))
        o(cmd="screenshot", out=foto("o", i, k))
    time.sleep(ENTRE)
try:
    o(cmd="quit")
except (OSError, ValueError):
    pass
time.sleep(3)
guion = f"mundo; esperar 6; viajar {VIAJE}; esperar 7; andar {x},{y + 3}; esperar 6; andar {x},{y}; esperar 2.5"
for i, (clase, _, sub, tipo) in enumerate(lista):
    guion += f"; {clase} {tipo} {sub}"
    antes = 0
    for k, t in enumerate(TIEMPOS):
        guion += f"; esperar {t - antes:.2f}; foto {foto('r', i, k)}"
        antes = t
    guion += f"; esperar {ENTRE}"
r = subprocess.run(["bash", "linux/guion.sh", guion + "; salir", "--cuenta", cuenta, "--personaje", personaje], cwd=AQUI, env={**os.environ, "LIMITE": str(60 + int((ENTRE + 3) * len(lista)))}, capture_output=True, text=True)
print("\n".join(l for l in r.stdout.splitlines() if "ERROR" in l or "WARN" in l or "panicked" in l)[:1500])
ancho, n = 264, len(TIEMPOS)
for pagina in range(0, len(lista), 4):
    l = lista[pagina:pagina + 4]
    w = Image.new("RGB", (ancho * 2 * n + 8, 236 * len(l)))
    for f, (clase, nombre, sub, _) in enumerate(l):
        for c, cual in enumerate("or"):
            for k in range(n):
                p = pathlib.Path(foto(cual, pagina + f, k))
                if p.exists():
                    # El centro de la pantalla, donde esta el personaje.
                    im = Image.open(p).convert("RGB").resize((1024, 768)).crop((232, 70, 792, 560)).resize((ancho, 231))
                    w.paste(im, (c * (ancho * n + 8) + k * ancho, 236 * f))
        ImageDraw.Draw(w).text((4, 236 * f + 4), f"{nombre}:{sub}", fill=(255, 255, 0))
    w.save(AQUI / f"capturas/efectos_{pagina // 4}.png")
