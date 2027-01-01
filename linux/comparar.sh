#!/usr/bin/env bash
# La misma escena en los dos clientes, uno detras de otro, y las dos capturas juntas en capturas/par.png:
#   linux/comparar.sh CUENTA PERSONAJE "ordenes de nuestro guion" '{"cmd":...}' ...    (las del original; linux/original.py)
# El original tiene que estar compilado. El nuestro hace la captura al final de su guion; el original, al acabar sus ordenes.
set -euo pipefail
cd "$(dirname "$0")/.."
cuenta="$1"; personaje="$2"; guion="$3"; shift 3
mkdir -p capturas
linux/original.py abrir "${IDIOMA:-es}" > /dev/null
sleep 3
linux/original.py "{\"cmd\":\"login\",\"account\":\"$cuenta\",\"password\":\"$cuenta\"}" > /dev/null
sleep 2
linux/original.py "{\"cmd\":\"select-char\",\"name\":\"$personaje\"}" > /dev/null
sleep 4
for o in "$@"; do linux/original.py "$o" > capturas/original.json; sleep 1; done
linux/original.py "{\"cmd\":\"screenshot\",\"out\":\"$PWD/capturas/par_original.jpg\"}" > /dev/null
linux/original.py '{"cmd":"quit"}' > /dev/null
sleep 3
LIMITE="${LIMITE:-60}" linux/guion.sh "mundo; $guion; esperar 1; captura capturas/par_nuestra.png; esperar 1; salir" --cuenta "$cuenta" --personaje "$personaje"
python3 -I - <<'P'
from PIL import Image
a, b = (Image.open(f"capturas/par_{n}").convert("RGB") for n in ("original.jpg", "nuestra.png"))
w = Image.new("RGB", (a.width + b.width, max(a.height, b.height)))
w.paste(a, (0, 0)); w.paste(b, (a.width, 0)); w.save("capturas/par.png")
P
