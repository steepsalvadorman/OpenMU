# Cliente de MU en Rust

Todos los mapas con un personaje, sobre los datos de `MuMain/src/bin/Data`. No se conecta al servidor todavia.

- `crates/datos`: lectura de mapas, modelos, texturas y reglas. Sin motor, sin `unsafe` y con cada archivo tratado como
  no fiable.
- `src`: el juego, con Bevy.
- `PORTING.md`: que cuenta como igual que el original, que se comprobo y que falta.

| Que | Como |
|---|---|
| Abrir | `..\prototipo-rust.cmd` (clic para caminar, rueda para acercar, AvPag y RePag para cambiar de mapa) |
| Compilar mientras se trabaja | `cargo build` |
| Pruebas | `cargo test --workspace` |
| Analisis estricto | `cargo clippy --workspace --all-targets` y `cargo audit` |
| Recorrer todos los mapas | `mu-rust --recorrer carpeta --vueltas 2` |
| Captura y medidas | `powershell -File ver.ps1 nombre --segundos 9 --casilla 104,127` |
| Estado de la migracion | `python migracion/inventario.py --verificar` |

La carpeta de datos es `MU_DATA`, o `Data` junto al programa, o la del cliente original.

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
