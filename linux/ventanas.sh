#!/usr/bin/env bash
# Abre las mismas ventanas en los dos clientes, una a una, y las junta en capturas/ventanas_N.png (original a la izquierda):
#   linux/ventanas.sh CUENTA PERSONAJE c p g f t u tab
set -euo pipefail
cd "$(dirname "$0")/.."
cuenta="$1"; personaje="$2"; shift 2
mkdir -p capturas
linux/original.py abrir "${IDIOMA:-es}" > /dev/null; sleep 3
linux/original.py "{\"cmd\":\"login\",\"account\":\"$cuenta\",\"password\":\"$cuenta\"}" > /dev/null; sleep 2
linux/original.py "{\"cmd\":\"select-char\",\"name\":\"$personaje\"}" > /dev/null; sleep 9
guion="mundo; esperar ${ESPERA:-9}"
for t in "$@"; do
  linux/original.py "{\"cmd\":\"hotkey\",\"key\":\"$t\"}" > /dev/null; sleep 1.2
  linux/original.py "{\"cmd\":\"screenshot\",\"out\":\"$PWD/capturas/v_$t.jpg\"}" > /dev/null
  linux/original.py "{\"cmd\":\"hotkey\",\"key\":\"$t\"}" > /dev/null; sleep 0.6
  guion="$guion; tecla $t; esperar 1.5; captura capturas/v_$t.png; esperar 0.5; tecla $t; esperar 0.5"
done
linux/original.py '{"cmd":"quit"}' > /dev/null; sleep 3
LIMITE=100 linux/guion.sh "$guion; salir" --cuenta "$cuenta" --personaje "$personaje"
python3 -I - "$@" <<'P'
import sys
from PIL import Image
l = sys.argv[1:]
for n in range(0, len(l), 2):
    w = Image.new("RGB", (2048, 768 * len(l[n:n + 2])))
    for y, t in enumerate(l[n:n + 2]):
        for x, e in enumerate(("jpg", "png")):
            w.paste(Image.open(f"capturas/v_{t}.{e}").convert("RGB"), (1024 * x, 768 * y))
    w.save(f"capturas/ventanas_{n // 2}.png")
P
