#!/usr/bin/env bash
# Instala lo que hace falta en CachyOS o Arch para compilar el cliente y el servidor.
set -euo pipefail
sudo pacman -S --needed base-devel git rust python unzip \
  alsa-lib systemd-libs wayland libxkbcommon libxkbcommon-x11 libx11 libxcursor libxi libxrandr vulkan-icd-loader vulkan-tools icu nodejs
echo
echo "Falta el SDK de .NET 11 para el servidor: linux/servidor.sh lo descarga en ~/.dotnet si no lo encuentra."
echo "Comprueba la grafica con: vulkaninfo --summary"
