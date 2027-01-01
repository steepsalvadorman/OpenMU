# Pasar a Linux (CachyOS, KDE Plasma)

## Antes de formatear

Copia `C:\dev\mu-respaldo` **fuera de este PC** (otro disco que no vayas a borrar, una memoria o la nube). Guarda lo que no está en GitHub:
los cambios del servidor, `PLAN.md`, `CLAUDE.md`, los `scripts` y la memoria de Claude. Si tienes `Sound` y `Music` de un cliente, cópialas también.

El cliente en Rust ya está en <https://github.com/steepsalvadorman/OpenRMU>. El cliente y el servidor originales se vuelven a descargar.

## En Linux

```sh
git clone https://github.com/steepsalvadorman/OpenRMU.git
bash OpenRMU/linux/preparar.sh ~/mu-respaldo ~/mu    # descarga los originales y recupera tus cambios
cd ~/mu/mu-rust
linux/paquetes.sh                                    # instala lo necesario; pide tu clave
linux/servidor.sh                                    # en una terminal: servidor de prueba
linux/jugar.sh                                       # en otra: el juego
```

| Windows | Linux |
|---|---|
| `servidor.cmd` | `linux/servidor.sh` (el panel, en <http://localhost:8080>) |
| `servidor.cmd -BaseDatos` | `linux/servidor.sh --base-datos` |
| `prototipo-rust.cmd` | `linux/jugar.sh` |
| `guion.ps1 "..." -Cuenta x -Personaje y` | `linux/guion.sh "..." --cuenta x --personaje y` |
| `empaquetar.ps1 -Servidor x` | `linux/empaquetar.sh x`, que crea `paquete/MU-linux.tar.gz` |
| `%APPDATA%\mu-rust` | `~/.config/mu-rust` |

- **Gráfica:** el juego usa Vulkan. En CachyOS instala el controlador de NVIDIA con su gestor de hardware y comprueba que
  `vulkaninfo --summary` nombra tu tarjeta. Si solo sale `llvmpipe`, dibuja el procesador y va lento.
- **Guiones:** `linux/guion.sh` usa XWayland, porque Wayland no deja que un programa mueva el ratón. El juego normal va en Wayland.
- **Mayúsculas:** los datos vienen de Windows y sus nombres no siempre coinciden. `mu_datos::hallar` los busca sin distinguirlas.
- **El cliente original en C++** no hace falta para jugar; aquí solo se usan sus datos.
- **Windows:** los jugadores siguen necesitando el programa de Windows. Hay que compilarlo allí o con una tarea de GitHub, aún sin hacer.

## Comparar con el cliente original

El original se compila aquí y se maneja por guion, para ver las dos pantallas juntas.

```sh
sudo pacman -S --needed cmake ninja crypto++        # y el SDK de .NET 10 junto al 11
cd ../MuMain && git submodule update --init --depth 1
cmake --preset linux-x64 -DENABLE_CONTROL_SOCKET=ON -DBUILD_TESTING=OFF
cmake --build out/build/linux-x64 --config Release --target Main
cd ../mu-rust                                       # con el servidor de prueba encendido:
linux/ventanas.sh test0 test0Dk c f t u       # ventanas por su tecla, en capturas/ventanas_N.png
linux/fichas.sh test0 test0Dw test0Elf         # la ficha de varias clases, en capturas/fichas.png
linux/npc.py test0 test0Dk 251 118,141         # la ventana de un vendedor, en capturas/npc_par.png
linux/mapas.py test0 test0Dk 3 4 21            # los mismos mapas en los dos, en capturas/mapas_N.png (números de Warps.json)
linux/comparar.sh test0 test0Dk "andar 136,130; esperar 8" '{"cmd":"move","x":136,"y":130}'
```

## Seguir con Claude Code

Abre Claude Code en `~/mu` y pídele que lea `CLAUDE.md`, `mu-rust/PENDIENTE.md` y la carpeta `claude/memory` de la copia.
