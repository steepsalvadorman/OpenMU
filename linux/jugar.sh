#!/usr/bin/env bash
# Compila el juego si hace falta y lo abre. Lo que se escriba detras se le pasa: linux/jugar.sh --sin-red
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release
exec target/release/mu-rust "$@"
