# Cliente de MU en Rust

Entra en el servidor OpenMU con una cuenta, elige o crea un personaje y camina, pelea, sube de nivel, usa objetos, compra, vende,
guarda en el baul, habla y viaja entre mapas. Usa los datos de `MuMain/src/bin/Data`.

Teclas: clic para caminar, atacar, hablar y recoger; boton derecho para la habilidad elegida (1 a 5); Enter para el chat, I inventario, C personaje, G gremio, P party, F amigos, T misiones, M viajar, Tab mapa y U menu
(`@nombre texto` susurra); I o V inventario; C personaje; M viajar; Q, W, E y R pociones.

- `crates/datos`: lectura de mapas, modelos, texturas y reglas. Sin motor, sin `unsafe` y con cada archivo tratado como
  no fiable.
- `crates/red`: el protocolo: cifrado, mensajes generados desde los XML del servidor y conexion.
- `crates/rml`: interprete de las pantallas originales (RML y RCSS).
- `src`: el juego, con Bevy.
- `PORTING.md`: que cuenta como igual que el original, que se comprobo y que falta.

| Que | Como |
|---|---|
| Abrir | `..\servidor.cmd` y despues `..\prototipo-rust.cmd` (clic para caminar, rueda para acercar) |
| Mirar mapas sin servidor | `mu-rust --sin-red` (AvPag y RePag cambian de mapa) |
| Otro servidor | `mu-rust --servidor direccion --puerto 44406` |
| Probar con un guion | `powershell -File guion.ps1 "mundo; andar 134,105; estado; salir" -Cuenta test0 -Personaje test0Dk` |
| Prueba contra el servidor encendido | `MU_SERVIDOR=localhost cargo test -p mu-red --test servidor` |
| Regenerar mensajes y acciones | `python migracion/paquetes.py` y `python migracion/acciones.py` |
| Compilar mientras se trabaja | `cargo build` |
| Pruebas | `cargo test --workspace` |
| Analisis estricto | `cargo clippy --workspace --all-targets` y `cargo audit` |
| Recorrer todos los mapas | `mu-rust --recorrer carpeta --vueltas 2` |
| Captura y medidas | `powershell -File ver.ps1 nombre --segundos 9 --casilla 104,127` |
| Estado de la migracion | `python migracion/inventario.py --verificar` |

La carpeta de datos es `MU_DATA`, o `Data` junto al programa, o la del cliente original.

En Linux, las mismas ordenes estan en `linux/`: ver `LINUX.md`. Lo que falta por migrar, en `PENDIENTE.md`.

## Cosas aprendidas

- Bevy enlaza las texturas al cargarlas: modificarlas un fotograma despues no cambia los materiales (`texturas.rs`).
- `TerrainLight.jpg` se lee de abajo arriba.
- Lo que otros sistemas dan por existente se cambia en `PreUpdate`, no en `Update`: en paralelo, cerraba el juego
  de vez en cuando.
- Hanabi 0.20 dibuja con las imagenes de uno todos los efectos que tienen las mismas ranuras: todos reciben la
  misma lista de texturas (`efectos.rs`).
- Los modelos estan en los ejes del MU (Z arriba) y traen un giro en `mu_root`; lo que cuelga de un hueso debe
  deshacerlo (`personaje.rs`).
- El MU multiplica la luz sobre el color sRGB; aqui se eleva a 2,2 para dar lo mismo en lineal (`preparar.rs`).

## Entregar el juego

`.\empaquetar.ps1 -Servidor direccion` deja en `paquete\MU.zip` lo que recibe cada jugador. Sin `-Servidor` se conecta a este PC.
Para que tenga sonido, copia antes `Sound` y `Music` de un cliente de MU en la carpeta `Data` del cliente original.
