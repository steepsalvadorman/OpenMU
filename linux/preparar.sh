#!/usr/bin/env bash
# Deja el proyecto listo en un Linux recien instalado:
#   bash preparar.sh ~/mu-respaldo ~/mu
# El primer dato es la copia que se hizo en Windows; el segundo, donde va el proyecto.
set -euo pipefail
copia="$(cd "${1:?falta la carpeta de la copia}" && pwd)"
destino="${2:-$HOME/mu}"
[ -f "$copia/openmu/cambios.patch" ] || { echo "En $copia no esta la copia del servidor"; exit 1; }
mkdir -p "$destino"; cd "$destino"
[ -d mu-rust ] || git clone https://github.com/steepsalvadorman/OpenRMU.git mu-rust
if [ ! -d MuMain ]; then
  git clone --filter=blob:none --no-checkout https://github.com/sven-n/MuMain.git
  git -C MuMain checkout -b mi-mu "$(cat "$copia/COMMIT-MuMain.txt")"
fi
if [ ! -d OpenMU ]; then
  git clone --filter=blob:none --no-checkout https://github.com/MUnique/OpenMU.git
  git -C OpenMU checkout -b mi-mu "$(cat "$copia/openmu/COMMIT.txt")"
  git -C OpenMU apply --whitespace=nowarn "$copia/openmu/cambios.patch"
  tar xzf "$copia/openmu/nuevos.tar.gz" -C OpenMU
fi
cp -n "$copia/raiz/CLAUDE.md" "$copia/raiz/PLAN.md" . 2>/dev/null || true
echo "Listo en $destino. Sigue con: cd $destino/mu-rust && linux/paquetes.sh"
