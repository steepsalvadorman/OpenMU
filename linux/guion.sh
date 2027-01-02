#!/usr/bin/env bash
# Abre el juego con un guion y muestra sus respuestas y los errores:
#   linux/guion.sh "mundo; estado; salir" --cuenta test0 --personaje test0Dk
# LIMITE=90 cambia los segundos; MU_EXE, el programa: si no, el compilado mas reciente.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p capturas
guion="$1"; shift
# Wayland no deja mover el raton desde un programa, y los guiones lo hacen: se usa XWayland si esta.
if [ -n "${DISPLAY:-}" ]; then unset WAYLAND_DISPLAY; fi
# Los ajustes del jugador no se tocan: las pruebas tienen los suyos.
export XDG_CONFIG_HOME="$PWD/capturas/ajustes"
mkdir -p "$XDG_CONFIG_HOME/mu-rust"
[ -f "$XDG_CONFIG_HOME/mu-rust/ajustes.json" ] || echo '{"idioma": "Espanol"}' > "$XDG_CONFIG_HOME/mu-rust/ajustes.json"
salida=0
timeout "${LIMITE:-60}" bash linux/oculto.sh "${MU_EXE:-$(ls -t target/{release,debug}/mu-rust 2>/dev/null | head -1)}" --guion "$guion" "$@" > capturas/guion.log 2> capturas/guion.err || salida=$?
[ "$salida" = 124 ] && echo 'detenido por tiempo'
sed -n 's/^GUION //p' capturas/guion.log
cat capturas/guion.log capturas/guion.err | sed 's/\x1b\[[0-9;]*m//g' | grep -E 'WARN|ERROR|panicked' | sed -E 's/^[^ ]+ +//' | sort | uniq -c | cut -c1-260 | head -20 || true
exit "$salida"
