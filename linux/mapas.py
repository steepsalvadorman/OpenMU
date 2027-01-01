#!/usr/bin/env python3
"""Los mismos mapas en los dos clientes, en capturas/mapas_N.png (original a la izquierda, tres por imagen):

  linux/mapas.py CUENTA PERSONAJE VIAJE...      los numeros de Data/Maps/Warps.json
"""
import json
import os
import pathlib
import subprocess
import sys
import time

from PIL import Image

AQUI = pathlib.Path(__file__).resolve().parent.parent
cuenta, personaje, *viajes = sys.argv[1:]
WARPS = {str(w["index"]): w for w in json.loads((AQUI.parent / "MuMain/src/bin/Data/Maps/Warps.json").read_text(encoding="utf-8-sig"))["warps"]}


def o(**d):
    r = subprocess.run([AQUI / "linux/original.py", json.dumps(d)], capture_output=True, text=True).stdout.strip().splitlines()
    return json.loads(r[-1]).get("result", {}) if r else {}


subprocess.run([AQUI / "linux/original.py", "abrir", "es"], capture_output=True)
time.sleep(3)
o(cmd="login", account=cuenta, password=cuenta)
time.sleep(2)
o(cmd="select-char", name=personaje)
time.sleep(8)
donde = {}
for v in viajes:
    antes = o(cmd="state").get("map")
    o(cmd="warp", gate=WARPS[v]['command'])
    for _ in range(15):
        time.sleep(1)
        s = o(cmd="state")
        if s.get("map") != antes:
            break
    time.sleep(5)
    s = o(cmd="state")
    donde[v] = s.get("position", [0, 0])
    print(v, WARPS[v]["command"], s.get("map"), donde[v], flush=True)
    o(cmd="screenshot", out=str(AQUI / f"capturas/mapa_{v}.jpg"))
    time.sleep(0.5)
o(cmd="quit")
time.sleep(3)
guion = "mundo; esperar 8"
for v in viajes:
    x, y = donde[v]
    guion += f"; viajar {v}; esperar 8; andar {x},{y}; esperar 5; captura capturas/mapa_{v}.png; esperar 0.5"
subprocess.run(["bash", "linux/guion.sh", guion + "; salir", "--cuenta", cuenta, "--personaje", personaje], cwd=AQUI, env={**os.environ, "LIMITE": str(40 + 20 * len(viajes))}, capture_output=True)
for n in range(0, len(viajes), 3):
    l = viajes[n:n + 3]
    w = Image.new("RGB", (1600, 600 * len(l)))
    for y, v in enumerate(l):
        for x, e in enumerate(("jpg", "png")):
            p = AQUI / f"capturas/mapa_{v}.{e}"
            if p.exists():
                w.paste(Image.open(p).convert("RGB").resize((800, 600)), (800 * x, 600 * y))
    w.save(AQUI / f"capturas/mapas_{n // 3}.png")
