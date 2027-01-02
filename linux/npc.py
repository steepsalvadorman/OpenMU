#!/usr/bin/env python3
"""La ventana de un personaje del juego en los dos clientes, en capturas/npc.png (original a la izquierda):

  linux/npc.py CUENTA PERSONAJE NUMERO X,Y [PX,PY]   numero del monstruo, casilla a la que ir, y donde dejar el raton

MAPA=3 va antes a ese mapa. SALIDA=baul guarda la imagen como capturas/npc_baul.png.
"""
import json
import os
import pathlib
import subprocess
import sys
import time

from PIL import Image

AQUI = pathlib.Path(__file__).resolve().parent.parent
cuenta, personaje, numero, casilla = sys.argv[1:5]
x, y = map(int, casilla.split(","))
raton = sys.argv[5] if len(sys.argv) > 5 else None


def o(**d):
    r = subprocess.run([AQUI / "linux/original.py", json.dumps(d)], capture_output=True, text=True).stdout.strip().splitlines()
    return json.loads(r[-1]).get("result", {}) if r else {}


subprocess.run([AQUI / "linux/original.py", "abrir", "es"], capture_output=True)
time.sleep(3)
o(cmd="login", account=cuenta, password=cuenta)
time.sleep(2)
o(cmd="select-char", name=personaje)
time.sleep(8)
mapa = os.environ.get("MAPA")
o(cmd="teleport", map=int(mapa), x=x, y=y) if mapa else o(cmd="move", x=x, y=y)
ident = None
for _ in range(20):
    time.sleep(1)
    l = [n for n in o(cmd="nearby").get("nearby", []) if n.get("monster") == int(numero)]
    if not l or not l[0]["pixel"]:
        continue
    ident = l[0]["id"]
    o(cmd="click-ui", **l[0]["pixel"])
    time.sleep(2)
    if {"npc_shop", "storage", "mix", "npc_quest", "message_box", "mix_inventory", "generic_menu_dialog"} & set(o(cmd="ui").get("windows", [])):
        break
if raton:
    px, py = map(int, raton.split(","))
    o(cmd="hover-ui", x=px, y=py)
    time.sleep(1)
    o(cmd="hover-ui", x=px + 1, y=py)
o(cmd="screenshot", out=str(AQUI / "capturas/npc.jpg"))
time.sleep(0.5)
o(cmd="quit")
time.sleep(3)
encima = f"raton {raton}; esperar 1; " if raton else ""
guion = f"mundo; esperar 6; {f"decir /move {personaje} {mapa} {x} {y}" if mapa else f"andar {casilla}"}; esperar 7; hablar {ident}; esperar 3; {encima}captura capturas/npc.png; esperar 0.5; salir"
subprocess.run(["bash", "linux/guion.sh", guion, "--cuenta", cuenta, "--personaje", personaje], cwd=AQUI, env={**os.environ, "LIMITE": "70"}, capture_output=True)
a, b = (Image.open(AQUI / f"capturas/npc.{e}").convert("RGB") for e in ("jpg", "png"))
w = Image.new("RGB", (a.width + b.width, a.height))
w.paste(a, (0, 0))
w.paste(b, (a.width, 0))
w.save(AQUI / f"capturas/npc_{os.environ.get('SALIDA', 'par')}.png")
print("npc", ident)
