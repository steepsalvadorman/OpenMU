#!/usr/bin/env python3
"""Los mismos monstruos en los dos clientes, en capturas/monstruos_N.png (el original a la izquierda de cada pareja):

  linux/monstruos.py CUENTA PERSONAJE NUMERO...      la cuenta debe ser de un maestro del juego, como testgm

Cada uno se crea al lado del personaje, quieto, en un sitio distinto a partir de LUGAR=6:60,110, y se quita al final.
"""
import importlib.util
import os
import pathlib
import subprocess
import sys
import time

from PIL import Image, ImageDraw

AQUI = pathlib.Path(__file__).resolve().parent.parent
_e = importlib.util.spec_from_file_location("original", AQUI / "linux/original.py")
original = importlib.util.module_from_spec(_e)
_e.loader.exec_module(original)
cuenta, personaje, *lista = sys.argv[1:]
MAPA, LUGAR = os.environ.get("LUGAR", "6:60,110").split(":")
X, Y = (int(n) for n in LUGAR.split(","))


def o(**d):
    return original.pedir(d)


def criaturas():
    return [n for n in o(cmd="state").get("result", {}).get("nearby", []) if n["kind"] in ("monster", "npc") and n["alive"]]


original.abrir("es")
time.sleep(2)
o(cmd="login", account=cuenta, password=cuenta)
time.sleep(2)
o(cmd="select-char", name=personaje)
time.sleep(8)
sitios, libres = [], ((X + dx, Y + dy) for dy in range(-60, 200, 12) for dx in range(-24, 60, 12) if X + dx < 250 and Y + dy < 250)
for i, n in enumerate(lista):
    # El primer sitio donde se pueda estar y no haya nadie.
    for x, y in libres:
        o(cmd="teleport", map=int(MAPA), x=x, y=y)
        time.sleep(2.5 if i else 6)
        if o(cmd="state")["result"]["position"] == [x, y] and not criaturas():
            break
    sitios.append((x, y))
    o(cmd="say", text=f"/createmonster {n}")
    time.sleep(3.5)
    c = criaturas()
    o(cmd="screenshot", out=str(AQUI / f"capturas/monstruo_o_{i}.jpg"))
    time.sleep(0.3)
try:
    o(cmd="quit")
except (OSError, ValueError):
    pass
time.sleep(3)
guion = "mundo; esperar 6"
for i, (x, y) in enumerate(sitios):
    guion += f"; decir /move {personaje} {MAPA} {x} {y}; esperar {5 if i else 8}; foto capturas/monstruo_r_{i}.png; esperar 0.3; decir /removenpc {{cerca}}; esperar 0.3"
r = subprocess.run(["bash", "linux/guion.sh", guion + "; salir", "--cuenta", cuenta, "--personaje", personaje], cwd=AQUI, env={**os.environ, "LIMITE": str(60 + 8 * len(lista))}, capture_output=True, text=True)
print("\n".join(l for l in r.stdout.splitlines() if "ERROR" in l or "panicked" in l)[:1500])
for g in range(0, len(lista), 8):
    w = Image.new("RGB", (1608, 300 * ((len(lista[g:g + 8]) + 1) // 2)))
    for k, n in enumerate(lista[g:g + 8]):
        for c, (cual, ext) in enumerate((("o", "jpg"), ("r", "png"))):
            p = AQUI / f"capturas/monstruo_{cual}_{g + k}.{ext}"
            if p.exists():
                im = Image.open(p).convert("RGB").resize((1024, 768)).crop((112, 40, 912, 640)).resize((400, 300))
                w.paste(im, ((k % 2) * 808 + c * 400, k // 2 * 300))
        ImageDraw.Draw(w).text(((k % 2) * 808 + 4, k // 2 * 300 + 4), n, fill=(255, 255, 0))
    w.save(AQUI / f"capturas/monstruos_{g // 8}.png")
