#!/usr/bin/env bash
# Abre un programa en una pantalla que no se ve, con su propio raton, para probar sin estorbar a quien usa el PC:
#   linux/oculto.sh PROGRAMA ARGUMENTOS...
# VISIBLE=1 lo abre como siempre.
set -euo pipefail
if [ -n "${VISIBLE:-}" ] || ! command -v gamescope > /dev/null; then exec "$@"; fi
unset WAYLAND_DISPLAY DISPLAY
# gamescope se cae a veces al cerrar, con el programa ya terminado: cuenta la salida del programa, no la suya.
ulimit -c 0
fin="$(mktemp)"
trap 'rm -f "$fin"' EXIT
# Lo que se prueba se queda en los cuatro ultimos hilos: CachyOS sube la prioridad de los juegos y `nice` no basta.
n="$(nproc)"
taskset -c "$((n > 8 ? n - 4 : 0))-$((n - 1))" gamescope --backend headless -W "${ANCHO:-1024}" -H "${ALTO:-768}" -w "${ANCHO:-1024}" -h "${ALTO:-768}" -r 60 -- \
    bash -c 'f="$1"; shift; "$@"; echo $? > "$f"' _ "$fin" "$@" || true
exit "$(cat "$fin" | grep . || echo 1)"
