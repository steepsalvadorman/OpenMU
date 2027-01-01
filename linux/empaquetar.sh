#!/usr/bin/env bash
# Prepara lo que se entrega a los jugadores de Linux en paquete/MU-linux.tar.gz
#   linux/empaquetar.sh [direccion-del-servidor]
set -euo pipefail
cd "$(dirname "$0")/.."
datos="${MU_DATA:-../MuMain/src/bin/Data}"
cargo build --release
p=paquete/MU-linux
rm -rf -- "$p"; mkdir -p "$p/juego"
cp target/release/mu-rust "$p/juego/"
cp -r "$datos" "$p/juego/Data"
cp linux/instalar.sh "$p/"; chmod +x "$p/instalar.sh"
if [ -n "${1:-}" ]; then printf '# La direccion del servidor.\n%s\n' "$1" > "$p/juego/servidor.txt"; else cp instalador/servidor.txt "$p/juego/"; fi
echo "$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1) $(git rev-parse --short HEAD)" > "$p/version.txt"
ls "$datos" | grep -qix sound || echo 'Aviso: faltan las carpetas Sound y Music; el juego ira sin sonido.'
tar czf paquete/MU-linux.tar.gz -C paquete MU-linux
ls -lh paquete/MU-linux.tar.gz
