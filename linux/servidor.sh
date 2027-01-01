#!/usr/bin/env bash
# Compila y arranca el servidor (OpenMU) con tu codigo.
#   linux/servidor.sh                       modo demo: datos en memoria, limpios en cada arranque
#   linux/servidor.sh --base-datos          guarda el progreso en PostgreSQL (necesita docker y docker-compose)
#   linux/servidor.sh --base-datos --reiniciar   BORRA la base de datos y la crea de nuevo
# Panel web: http://localhost:8080   Para detenerlo: Ctrl+C
# OPENMU dice donde esta el codigo del servidor, si no es la carpeta de al lado.
set -euo pipefail
aqui="$(cd "$(dirname "$0")" && pwd)"
servidor="${OPENMU:-$aqui/../../OpenMU}"
base=no; opciones=(-autostart -resolveIP:loopback)
for a in "$@"; do
  case "$a" in
    --base-datos) base=si ;;
    --reiniciar) opciones+=(-reinit) ;;
    *) echo "No conozco la opcion $a"; exit 1 ;;
  esac
done
[ "$base" = si ] || opciones=(-autostart -resolveIP:loopback -demo)
if [ -x "$HOME/.dotnet/dotnet" ]; then export DOTNET_ROOT="$HOME/.dotnet"; PATH="$HOME/.dotnet:$PATH"; fi
if ! dotnet --list-sdks 2>/dev/null | grep -q '^11\.'; then
  echo 'Descargando el SDK de .NET 11 en ~/.dotnet (instalador oficial de Microsoft)...'
  temporal="$(mktemp)"; trap 'rm -f "$temporal"' EXIT
  curl -fsSL https://dot.net/v1/dotnet-install.sh -o "$temporal"
  bash "$temporal" --channel 11.0 --install-dir "$HOME/.dotnet"
  export DOTNET_ROOT="$HOME/.dotnet"; PATH="$HOME/.dotnet:$PATH"
fi
export DOTNET_CLI_TELEMETRY_OPTOUT=1
proyecto="$servidor/src/Startup/MUnique.OpenMU.Startup.csproj"
dotnet build "$proyecto" -nologo -v q '-clp:ErrorsOnly;Summary'
if [ "$base" = si ]; then docker compose -f "$aqui/base-datos.yml" up -d --wait; fi
programa="$(dotnet msbuild "$proyecto" -getProperty:TargetPath | tr -d '\r')"
export ASPNETCORE_ENVIRONMENT=Development
# Solo accesible desde este PC: sin usuarios creados, el panel no pide clave. En Linux, el puerto 80 es del administrador.
export ASPNETCORE_URLS=http://localhost:8080
cd "$(dirname "$programa")"
exec dotnet "$programa" "${opciones[@]}"
