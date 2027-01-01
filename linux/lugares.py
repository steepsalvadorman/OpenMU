#!/usr/bin/env python3
"""El mismo sitio en los dos clientes, en capturas/lugares_N.png (original a la izquierda):

  linux/lugares.py CUENTA PERSONAJE MAPA:X,Y...      la cuenta debe ser de un maestro del juego, como testgm

MAPA es el numero del servidor: 0 Lorencia, 2 Devias, 3 Noria... RECORTE=1 deja solo el centro.
"""
import importlib.util
import os
import pathlib
import subprocess
import sys
import time

from PIL import Image

AQUI = pathlib.Path(__file__).resolve().parent.parent
_e = importlib.util.spec_from_file_location("original", AQUI / "linux/original.py")
original = importlib.util.module_from_spec(_e)
_e.loader.exec_module(original)
cuenta, personaje, *sitios = sys.argv[1:]
sitios = [(int(m), *map(int, c.split(","))) for m, c in (s.split(":") for s in sitios)]


def o(**d):
    return original.pedir(d).get("result", {})


original.abrir("es")
time.sleep(2)
o(cmd="login", account=cuenta, password=cuenta)
time.sleep(2)
o(cmd="select-char", name=personaje)
time.sleep(8)
for i, (m, x, y) in enumerate(sitios):
    print(m, x, y, original.pedir({"cmd": "teleport", "map": m, "x": x, "y": y}).get("error", ""), flush=True)
    time.sleep(9)
    s = o(cmd="state")
    print(s.get("map"), s.get("position"), flush=True)
    o(cmd="screenshot", out=str(AQUI / f"capturas/lugar_{i}.jpg"))
    time.sleep(0.5)
try:
    o(cmd="quit")
except (OSError, ValueError):
    pass
time.sleep(3)
guion = "mundo; esperar 6" + "".join(f"; decir /move {personaje} {m} {x} {y}; esperar 10; captura capturas/lugar_{i}.png; esperar 0.5" for i, (m, x, y) in enumerate(sitios))
r = subprocess.run(["bash", "linux/guion.sh", guion + "; salir", "--cuenta", cuenta, "--personaje", personaje], cwd=AQUI, env={**os.environ, "LIMITE": str(40 + 20 * len(sitios))}, capture_output=True, text=True)
print("\n".join(l for l in r.stdout.splitlines() if "panicked" in l or "ERROR" in l))
for n in range(0, len(sitios), 2):
    w = Image.new("RGB", (1600, 600 * len(sitios[n:n + 2])))
    for y in range(len(sitios[n:n + 2])):
        for x, e in enumerate(("jpg", "png")):
            p = AQUI / f"capturas/lugar_{n + y}.{e}"
            if p.exists():
                im = Image.open(p).convert("RGB")
                if os.environ.get("RECORTE"):
                    a, b = im.size
                    im = im.crop((a // 4, b // 6, a * 3 // 4, b * 2 // 3))
                w.paste(im.resize((800, 600)), (800 * x, 600 * y))
    w.save(AQUI / f"capturas/lugares_{n // 2}.png")
