#!/usr/bin/env python3
"""Las mismas habilidades en los dos clientes, en capturas/habilidades_N.png: a la izquierda el original y a la derecha
este, cada una en varios instantes.

  linux/habilidades.py CUENTA PERSONAJE HABILIDAD...      la cuenta debe ser de un maestro del juego: testgm o testgm2

El personaje aprende antes lo que le falte, con objetos que crea el mismo, y pone un monstruo al lado al que apuntar
(MONSTRUO=61). A_PIE=1 le quita antes la montura. LUGAR=6:60,110 elige el sitio; TIEMPOS=0.3,0.6,1.0, los instantes.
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
lista = [int(n) for n in lista]
TIEMPOS = [float(t) for t in os.environ.get("TIEMPOS", "0.3,0.6,1.0").split(",")]
MAPA, LUGAR = os.environ.get("LUGAR", "6:60,110").split(":")
X, Y = (int(n) for n in LUGAR.split(","))
ENTRE = float(os.environ.get("ENTRE", "2.5"))
MONSTRUO = os.environ.get("MONSTRUO", "61")
# El pergamino o el orbe que ensena cada una.
ENSENA = {1: (15, 0), 2: (15, 1), 3: (15, 2), 4: (15, 3), 5: (15, 4), 6: (15, 5), 7: (15, 6), 8: (15, 7), 9: (15, 8), 10: (15, 9), 11: (15, 10), 12: (15, 11), 13: (15, 12), 14: (15, 13), 15: (15, 14), 16: (15, 15), 38: (15, 16), 39: (15, 17), 40: (15, 18),
          215: (15, 19), 214: (15, 20), 230: (15, 21), 217: (15, 22), 218: (15, 23), 219: (15, 24), 221: (15, 26), 222: (15, 27), 233: (15, 28), 237: (15, 29), 262: (15, 30), 263: (15, 31), 264: (15, 32), 265: (15, 33), 266: (15, 34), 267: (15, 35), 268: (15, 36),
          41: (12, 7), 26: (12, 8), 27: (12, 9), 28: (12, 10), 42: (12, 12), 47: (12, 13), 48: (12, 14), 55: (12, 16), 52: (12, 17), 51: (12, 18), 43: (12, 19), 232: (12, 44), 235: (12, 45), 234: (12, 46), 236: (12, 47), 61: (12, 21), 63: (12, 22), 64: (12, 23), 65: (12, 24), 78: (12, 35), 238: (12, 48)}


def o(**d):
    return original.pedir(d)


def estado():
    return o(cmd="state").get("result", {})


def foto(cual, i, t):
    return str(AQUI / f"capturas/habilidad_{cual}_{i}_{t}.{'jpg' if cual == 'o' else 'png'}")


original.abrir("es")
time.sleep(2)
o(cmd="login", account=cuenta, password=cuenta)
time.sleep(2)
o(cmd="select-char", name=personaje)
time.sleep(8)
for n in lista:
    if n not in estado().get("skills", []) and n in ENSENA:
        antes = {i["slot"] for i in estado()["inventory"]}
        o(cmd="say", text="/item {} {}".format(*ENSENA[n]))
        time.sleep(1.2)
        nuevos = [i for i in estado()["inventory"] if i["slot"] not in antes]
        for i in nuevos[:1]:
            o(cmd="use", slot=i["slot"])
            time.sleep(0.8)
sabe = estado().get("skills", [])
print("no sabe", [n for n in lista if n not in sabe], flush=True)
# A pie, para las que no se lanzan montado. El servidor lo recuerda, asi que vale para los dos.
if os.environ.get("A_PIE"):
    # El juego solo suelta la montura con el raton: se cambia su hueco por uno libre de la mochila.
    o(cmd="hotkey", key="i")
    time.sleep(1)
    lleva = {i["slot"]: i for i in estado()["inventory"]}
    llenos = {s + f * 8 + c for s, i in lleva.items() for f in range(i["height"]) for c in range(i["width"])}
    libre = next((n for n in range(12, 67) if (n - 12) % 8 < 7 and not {n, n + 1, n + 8, n + 9} & llenos), None)
    de, a = (o(cmd="slot-pixel", grid=g, slot=n).get("result") for g, n in (("equipment", 8), ("inventory", libre)))
    if any(i["slot"] == 8 for i in estado()["equipment"]) and de and a:
        print("a pie", o(cmd="drag-ui", x=de["x"], y=de["y"], to_x=a["x"], to_y=a["y"]).get("ok"), flush=True)
        time.sleep(2)
    print("monta", any(i["slot"] == 8 for i in estado()["equipment"]), flush=True)
    o(cmd="hotkey", key="i")
o(cmd="teleport", map=int(MAPA), x=X, y=Y)
time.sleep(6)
# Las que se lanzan sobre uno mismo.
PROPIAS = {16, 26, 27, 28, 48, 64, 217, 218, 221, 222, 233, 234, 266, 267, 268, *range(30, 37)}


def blanco():
    """El monstruo vivo mas cercano; si no queda ninguno, otro nuevo."""
    for _ in range(2):
        l = [n for n in estado()["nearby"] if n["kind"] == "monster" and n["alive"]]
        if l:
            return min(l, key=lambda n: (n["position"][0] - X) ** 2 + (n["position"][1] - Y) ** 2)["id"]
        o(cmd="say", text=f"/createmonster {MONSTRUO}")
        time.sleep(2)


for i, n in enumerate(lista):
    a = estado()["id"] if n in PROPIAS else blanco()
    r = o(cmd="skill", skill=n, target=a) if a else o(cmd="skill", skill=n)
    desde = time.time()
    if not r.get("ok"):
        print(n, r, flush=True)
    for k, t in enumerate(TIEMPOS):
        time.sleep(max(0, desde + t - time.time()))
        o(cmd="screenshot", out=foto("o", i, k))
    time.sleep(ENTRE)
try:
    o(cmd="quit")
except (OSError, ValueError):
    pass
time.sleep(3)
guion = f"mundo; esperar 6; decir /move {personaje} {MAPA} {X} {Y}; esperar 8; decir /createmonster {MONSTRUO}; esperar 2"
for i, n in enumerate(lista):
    guion += f"; lanzar {n} {'yo' if n in PROPIAS else 'cerca'}"
    antes = 0
    for k, t in enumerate(TIEMPOS):
        guion += f"; esperar {t - antes:.2f}; foto {foto('r', i, k)}"
        antes = t
    guion += f"; esperar {ENTRE}"
r = subprocess.run(["bash", "linux/guion.sh", guion + "; salir", "--cuenta", cuenta, "--personaje", personaje], cwd=AQUI, env={**os.environ, "LIMITE": str(60 + int((ENTRE + 3) * len(lista)))}, capture_output=True, text=True)
print("\n".join(l for l in r.stdout.splitlines() if "ERROR" in l or "panicked" in l)[:1500])
ancho, n = 264, len(TIEMPOS)
for pagina in range(0, len(lista), 4):
    l = lista[pagina:pagina + 4]
    w = Image.new("RGB", (ancho * 2 * n + 8, 236 * len(l)))
    for f, cual_es in enumerate(l):
        for c, cual in enumerate("or"):
            for k in range(n):
                p = pathlib.Path(foto(cual, pagina + f, k))
                if p.exists():
                    im = Image.open(p).convert("RGB").resize((1024, 768)).crop((142, 20, 882, 668)).resize((ancho, 231))
                    w.paste(im, (c * (ancho * n + 8) + k * ancho, 236 * f))
        ImageDraw.Draw(w).text((4, 236 * f + 4), str(cual_es), fill=(255, 255, 0))
    w.save(AQUI / f"capturas/habilidades_{pagina // 4}.png")
