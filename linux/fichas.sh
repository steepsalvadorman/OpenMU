#!/usr/bin/env bash
# La ficha de varios personajes de una cuenta en los dos clientes, en capturas/fichas.png (original a la izquierda):
#   linux/fichas.sh CUENTA PERSONAJE...
set -euo pipefail
cd "$(dirname "$0")/.."
cuenta="$1"; shift
mkdir -p capturas
for p in "$@"; do
  linux/original.py abrir "${IDIOMA:-es}" > /dev/null; sleep 3
  linux/original.py "{\"cmd\":\"login\",\"account\":\"$cuenta\",\"password\":\"$cuenta\"}" > /dev/null; sleep 2
  linux/original.py "{\"cmd\":\"select-char\",\"name\":\"$p\"}" > /dev/null; sleep 7
  linux/original.py '{"cmd":"hotkey","key":"c"}' > /dev/null; sleep 1.5
  linux/original.py "{\"cmd\":\"screenshot\",\"out\":\"$PWD/capturas/ficha_$p.jpg\"}" > /dev/null; sleep 0.5
  linux/original.py '{"cmd":"quit"}' > /dev/null; sleep 3
  LIMITE=60 linux/guion.sh "mundo; esperar 6; tecla c; esperar 2; captura capturas/ficha_$p.png; salir" --cuenta "$cuenta" --personaje "$p" > /dev/null 2>&1 || true
  sleep 1
done
python3 -I - "$@" <<'P'
import sys
from PIL import Image
l = sys.argv[1:]
w = Image.new("RGB", (608 * min(len(l), 3), 600 * ((len(l) + 2) // 3)))
for n, p in enumerate(l):
    for x, e in enumerate(("jpg", "png")):
        w.paste(Image.open(f"capturas/ficha_{p}.{e}").convert("RGB").crop((720, 0, 1024, 600)), (608 * (n % 3) + 304 * x, 600 * (n // 3)))
w.save("capturas/fichas.png")
P
