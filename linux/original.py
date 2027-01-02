#!/usr/bin/env python3
"""Maneja el cliente original por su canal de control, para compararlo con este.

  linux/original.py abrir [es|en] [ANCHOxALTO]    lo abre contra el servidor de este PC, con ajustes propios
  linux/original.py '{"cmd":"state"}' ...         una o varias ordenes; las explica MuMain/docs/control-socket.md
  linux/original.py cerrar

MuMain se compila con: cmake --preset linux-x64 -DENABLE_CONTROL_SOCKET=ON -DBUILD_TESTING=OFF
                       cmake --build out/build/linux-x64 --config Release --target Main
"""
import json
import os
import pathlib
import re
import socket
import subprocess
import sys
import time

AQUI = pathlib.Path(__file__).resolve().parent.parent
CLIENTE = AQUI.parent / "MuMain/out/build/linux-x64/src/Release"
CARPETA = AQUI / "capturas/original"
CANAL = pathlib.Path(os.environ.get("XDG_RUNTIME_DIR", "/tmp")) / "mu-original.sock"


def pedir(orden, limite=120):
    with socket.socket(socket.AF_UNIX) as s:
        s.settimeout(limite)
        s.connect(str(CANAL))
        s.sendall((json.dumps(orden) + "\n").encode())
        b = b""
        while not b.endswith(b"\n"):
            t = s.recv(1 << 20)
            if not t:
                break
            b += t
    return json.loads(b)


def abrir(idioma="en", medida="1024x768"):
    CARPETA.mkdir(parents=True, exist_ok=True)
    ini = CARPETA / "config.ini"
    texto = (CLIENTE / "config.ini.template").read_text(encoding="utf-8-sig")
    ancho, alto = medida.split("x")
    for clave, valor in {"Width": ancho, "Height": alto, "Mode": "Windowed", "Language": {"es": "Spn"}.get(idioma, "Eng"), "Locale": idioma, "SoundVolume": "0", "MusicVolume": "0"}.items():
        texto = re.sub(rf"(?mi)^({clave}\s*=).*$", rf"\g<1>{valor}", texto)
    ini.write_text(texto, encoding="utf-8")
    entorno = dict(os.environ, MU_CONTROL_SOCKET=str(CANAL), MU_CONFIG_PATH=str(ini))
    with open(CARPETA / "salida.log", "wb") as f:
        subprocess.Popen(["bash", str(AQUI / "linux/oculto.sh"), "./Main", "/u127.0.0.1", "/p44406"], cwd=CLIENTE, env=entorno, stdout=f, stderr=f, stdin=subprocess.DEVNULL, start_new_session=True)
    for _ in range(120):
        time.sleep(0.5)
        try:
            return pedir({"cmd": "ping"}, 5)
        except OSError:
            continue
    raise SystemExit((CARPETA / "salida.log").read_text(errors="replace")[-2000:])


if __name__ == "__main__":
    a = sys.argv[1:] or [""]
    if a[0] == "abrir":
        print(json.dumps(abrir(*a[1:]), ensure_ascii=False))
    elif a[0] == "cerrar":
        print(json.dumps(pedir({"cmd": "quit"}), ensure_ascii=False))
    elif a[0].startswith("{"):
        for o in a:
            print(json.dumps(pedir(json.loads(o)), ensure_ascii=False))
    else:
        raise SystemExit(__doc__)
