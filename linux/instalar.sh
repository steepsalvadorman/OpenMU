#!/usr/bin/env bash
# Instala el juego para este usuario, sin permisos de administrador.
#   ./instalar.sh            instala o actualiza
#   ./instalar.sh --quitar   lo desinstala
set -euo pipefail
aqui="$(cd "$(dirname "$0")" && pwd)"
datos="${XDG_DATA_HOME:-$HOME/.local/share}"
destino="$datos/mu-rust"
acceso="$datos/applications/mu-rust.desktop"
if [ "${1:-}" = --quitar ]; then
  # Solo se borra una carpeta que creo este instalador.
  [ -f "$destino/instalado.txt" ] || { echo "No hay ninguna instalacion en $destino"; exit 1; }
  rm -rf -- "$destino"; rm -f -- "$acceso"
  echo 'Desinstalado. Tus ajustes siguen en ~/.config/mu-rust.'
  exit 0
fi
if [ -e "$destino" ] && [ ! -f "$destino/instalado.txt" ]; then echo "$destino ya existe y tiene otras cosas."; exit 1; fi
mkdir -p "$destino" "$(dirname "$acceso")"
# Una direccion de servidor ya elegida no se pisa al actualizar.
guardada=''; [ -f "$destino/servidor.txt" ] && guardada="$(cat "$destino/servidor.txt")"
rm -rf -- "$destino/Data" "$destino/mu-rust"
cp -r "$aqui/juego/." "$destino/"
if [ -n "$guardada" ]; then printf '%s\n' "$guardada" > "$destino/servidor.txt"; fi
chmod +x "$destino/mu-rust"
cp "$aqui/version.txt" "$destino/instalado.txt"
cat > "$acceso" <<FIN
[Desktop Entry]
Type=Application
Name=MU
Exec="$destino/mu-rust"
Path=$destino
Categories=Game;
Terminal=false
FIN
echo 'Listo. Abre MU desde el menu de aplicaciones.'
