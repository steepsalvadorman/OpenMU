# Contrato de paridad y notas de la migración

Estado final elegido: **sustitución**. Un programa propio en Rust; el cliente en C++ se retira al terminar y no se
enlazan el uno con el otro. Se comparan como dos programas que leen los mismos datos y hablan con el mismo servidor.

## Qué se compara

| Unidad | Cómo |
|---|---|
| Datos de un mapa | Las mismas casillas, alturas, objetos y luz que lee el cliente en C++ |
| Imagen | Capturas de los dos clientes en la misma casilla y con la misma cámara |
| Mensajes de red (fase 2) | Los mismos bytes enviados y aceptados por el servidor |
| Reglas de juego (fase 3 en adelante) | El mismo resultado contra el servidor real |

**Diferencias aceptadas:** la iluminación (sombras reales en vez de manchas), el instante exacto de cada animación y el
orden de dibujo cuando no se nota.

**Diferencias no aceptadas:** posición, tamaño u orientación de un objeto, por dónde se puede pasar, textos, tiempos y
números que el jugador usa para decidir, y que falte algo que el original dibuja.

Mientras se migra no se mejora: una mejora se anota abajo y se hace cuando la paridad esté demostrada.

## Correspondencias

| Original | Aquí |
|---|---|
| `Render/Terrain/ZzzLodTerrain.cpp`, `MapFileCipher.h`, `TerrainFileFormat.cpp` | `crates/datos/src/mapa.rs`, `src/preparar.rs` |
| `World/MapInfra/MapManager.cpp` | `crates/datos/src/catalogo.rs`, `src/mapas.rs` |
| `Engine/Object/ZzzObject.cpp` y `World/GameMaps/*.cpp`, reglas de objetos | `crates/datos/reglas/objetos.json`, extraído con `migracion/reglas.py` |
| `Render/Effects/ZzzEffectParticle.cpp`, `ZzzEffectFireLeave.cpp` y lo que hace cada objeto de mapa | `crates/datos/reglas/efectos.json`, traducido con `migracion/efectos.py` (analizador en `cpp.py`); lo ejecuta `crates/datos/src/guiones.rs`, lo dibuja `src/efectos.rs`, y `src/pasadas.rs` aplica `BMD::DrawMesh` |
| `Engine/AI/GOBoid.cpp`, animales del ambiente | `src/fauna.rs` |
| `Render/Sprites/TextureScript.cpp` | `crates/datos/src/textura.rs`, `Marcas` |
| `Render/Models/Gltf/*` | `crates/datos/src/modelo.rs` |
| `Camera/DefaultCamera.cpp` | `src/camara.rs` |

## Divergencias a propósito

- Un archivo roto o que falta da un aviso o un error en pantalla. El original cierra el programa.
- «A place of exile» se abre como un llano vacío: a sus datos les faltan alturas, luz y objetos. El original muestra un error.
- El cifrado de mapas de temporadas posteriores (`MAP\x01`, `ATT\x01`) se rechaza: ningún mapa de estos datos lo usa.
- La animación de los objetos se calcula en la tarjeta gráfica con posiciones ya preparadas, no con huesos.

## Verificación de la fase 1

| Comprobación | Resultado |
|---|---|
| Lugares del catálogo | 44; 42 completos, 1 incompleto de origen y 1 sin archivos (Crywolf, mapa 35) |
| Modelos y texturas de mapas leídos | 2.303 modelos y 1.835 texturas, sin errores; 46 modelos no existen tampoco en el original |
| Archivos dañados a propósito | 60.000 (20.000 modelos, 20.000 mapas y 20.000 texturas), sin un cierre |
| Cambios de mapa seguidos | 880, sin un cierre; los recursos vivos no crecen |
| Comparación con el cliente en C++ | 42 capturas en la misma casilla; 41 útiles (en Karutan 2 el original no cambió de mapa) |

Repetir: `cargo test --workspace`, `MU_ROTOS=20000 cargo test -p mu-datos --test datos_rotos`,
`mu-rust --recorrer carpeta --vueltas 20 --prisa` y `python migracion/medidas.py carpeta/medidas.csv`.

## Pendiente, visto al migrar

- Nubes de Ícaro y de la Torre de Refinería, y el suelo especial de esta última.
- Hierba alta donde el original no la muestra (zona de GM y La Cleón).
- Pozos del castillo del caos, sables de luz del templo de la ilusión y conos de las lámparas de Ruinas de Kanturu.
- El primer mapa tarda cerca de un segundo en verse mientras se preparan los sombreadores.
- La memoria oscila entre 765 y 805 MB tras cientos de viajes. Los recursos no crecen; conviene mirarlo en la auditoría.
- Reflejos metálicos de objetos, partículas propias de cada mapa (`particulas_pendientes` en las reglas) y mallas cuyo
  brillo late.
- El agua de Kalima, que en el original es una superficie con olas.
- Puertas que se abren al acercarse, portales y demás objetos con comportamiento.
- Del nivel +15: los adornos de la armadura y los destellos del arma. Las partículas, rayos y sombras que sueltan alas y objetos: de `Effects.json` se dibujan las luces fijas sobre los huesos, más tenues que en el original, que además añade un resplandor de pantalla.
- Los iconos con brillo son una imagen fija; en el original el brillo se mueve.
- El escenario propio de la selección de personaje.
- Mascotas que vuelan al lado (ángel, diablillo y demás). Las monturas se dibujan y siguen al jinete, pero sin polvo, rayos ni luces.
- Capas de tela, que en el original ondean.
- NPC con piezas propias (`part` en `Monsters.json`), como los mercaderes errantes: salen con ropa de caballero.

## Verificación de la fase 2

| Comprobación | Resultado |
|---|---|
| Mensajes leídos y escritos contra la biblioteca C# del servidor | 752 lecturas y 205 escrituras, con los mismos valores y bytes; uno sin comparar (`AreaSkillHit`) |
| Cifrado contra la misma biblioteca | 600 mensajes, iguales byte a byte |
| Basura aleatoria como respuesta del servidor | 200.000 mensajes, sin un cierre |
| Dos cuentas contra el servidor real | Entran, se ven, una camina y la otra la ve llegar a la misma casilla |
| Con el cliente en C++ a la vez | Cada uno ve al otro en la misma casilla, y desaparecer al salir |
| Modelos con esqueleto | 1.771 leídos sin errores; 1.755 en la misma postura que el lector de la fase 1 |
| Modelos con esqueleto dañados | 6.000, sin un cierre |
| Entrada a mano | Escribir la cuenta, clave mala, clave buena, elegir personaje y caminar con un clic |

## Decisiones de la fase 2

- **Sin `tokio`:** una sola conexión se atiende mejor con dos hilos normales, uno para leer y otro para escribir.
- **Los modelos de personajes ya no pasan por el lector de Bevy.** Todo archivo de modelo entra por `mu-datos`, que convierte en un
  error los fallos de la biblioteca `gltf`.
- **Las cinco piezas de un personaje comparten un esqueleto**, como en el original; antes cada una animaba el suyo.
- El usuario y la clave viajan con el cifrado del MU, cuyas claves son públicas. Para abrir el servidor a internet hace falta otra
  protección.

## Verificación de la fase 3

| Comprobación | Resultado |
|---|---|
| Objetos, suelo, chat y viajes contra el servidor | Prueba automática: mueve una joya y la devuelve, la tira y la recoge, habla con tildes y viaja a Noria y vuelta |
| Combate | Jugando: daño, fallos, muerte del monstruo y experiencia, contra el servidor real |
| Tienda y baúl | Jugando: comprar resta el precio, vender lo suma, guardar y sacar |
| Atributos, pociones, equipo | Jugando: repartir puntos, beber, quitarse y ponerse armadura con sus requisitos |
| Subida de nivel | Un jugador automático fue del nivel 1 al 57 y otro murió, perdió experiencia y reapareció. **No se ha llegado a 400**: caza cerca de los guardias, que matan a los monstruos antes |
| Reset | Jugando: con nivel 400 y 10 millones de zen, vuelve a la lista en nivel 1 |

Errores que salieron al probar, ya corregidos: la raíz del esqueleto avanzaba al andar y el personaje se veía desplazado; la mochila
llegaba antes que el mapa y se perdía; y el juego se cerraba, en la versión de desarrollo, si alguien cambiaba de ropa mientras se montaba su
arma.

**Falta de la fase 3:** poner y quitar engarces, ampliaciones de la mochila, las mezclas con engarces, las misiones de
cambio de clase y el gesto exacto de cada habilidad. Las de área ya se probaron cazando (41, 42 y 43): dan experiencia y gastan maná.

## Fase 4: las pantallas originales

Las pantallas del cliente están escritas en RML y RCSS. En vez de rehacerlas, `crates/rml` las interpreta y `src/pantallas.rs` las
dibuja: las mismas medidas, imágenes y textos, con los tres temas (`legacy`, `classic` y `modern`).

| Comprobación | Resultado |
|---|---|
| Pantallas leídas y montadas | 102 por 3 temas, sin un selector, expresión ni imagen sin entender |
| Archivos dañados | 3.000, sin un cierre |
| Barra inferior | Con los mismos datos que el original a la vista |
| Ventana del personaje | Reparte puntos contra el servidor |
| Lista de viajes | Pulsar una fila lleva al mapa |
| Entrada y personajes | Ventana de cuenta original; los personajes, en 3D con su equipo |
| Chat | Escribir y leer con las dos pantallas originales |
| Party | Dos clientes: invitar, aceptar, ver la vida del otro, expulsar y salir |
| Misiones | Hablar, aceptar una, ver lo que pide y dejarla; la entrega está sin probar |
| Gremio | Dos clientes: crearlo dibujando el escudo, pedir la entrada, aceptar, ver miembros y disolver |
| Mezclas | Una joya de bendición se convierte en poción; el servidor calcula receta, éxito y precio |
| Comercio | Dos clientes cambian un objeto y zen; al cancelar vuelve todo |
| Zen del baúl y reparar | Contra el servidor: 5.000 zen guardados y un hacha de 17 a 18 |
| Menú del juego | Cambiar de personaje vuelve a la lista sin cerrar |
| Mapa grande | El héroe cae en el centro, comprobado con una prueba |
| Inventario, tienda y baúl | Comprar, vender, guardar, sacar y mover con el ratón contra el servidor |

**Falta:** dar datos y atender los botones de las demás (cada una tiene su propio modelo en el código C++), desplazar listas, los degradados
y marcos de nueve piezas, las animaciones, y los textos en los demás idiomas. La ventana de crear personaje sigue con una versión propia.

Van 25 conectadas: `main_frame`, `character_info`, `move_command`, `login`, `char_sel_main`, `char_info_balloon`, `chat_log`, `chat_input`,
`my_inventory`, `npc_shop`, `storage`, `generic_menu_dialog`, `generic_confirm_dialog`, `window_shell`, `window_menu`, `party_list`,
`party_info`, `mini_map`, `trade`,
`guild_make`, `guild_info`, `mix_inventory`, `npc_dialogue`, `quest_progress` y `my_quest_info`.

## Fase 5: brillos de los objetos

`crates/datos/src/brillo.rs` decide qué capas se suman a cada objeto según su nivel, si es excelente o de un conjunto antiguo, con las
reglas de `RenderPartObjectEffect` y los colores de `GlowColors.json`, `Shines.json` y la entrada `glow` de cada modelo.
`src/reflejo.wesl` mueve la imagen sobre la malla con las nueve fórmulas de `BMD::RenderMesh`, por píxel en vez de por vértice.

Comparado a la vista con el original en la cuenta `test400`: los mismos colores en los conjuntos +15 de las cinco clases.

## Fase 5: efectos de las habilidades

`src/hechizos.rs` tiene una receta por habilidad: piezas que vuelan, caen, brotan, giran o estallan, con las imágenes, los modelos y el
sonido del original. Es una aproximación con pocas piezas, no una copia de cada partícula. Una prueba comprueba que todos los archivos
de las recetas existen. Las habilidades master usan la receta de la habilidad que mejoran. `hechizo n` en un guion enseña una.

La barra de abajo y la lista que se abre sobre ella son las de `main_frame`, con los recortes de `SkillIconAtlas.cpp`. Falta pintar el
tiempo de espera y las órdenes de la mascota.

## Fases 8 y 9: sonido, ajustes e instalador

- **Textos de misiones:** `QuestWords_spn.bmd` perdió cada letra con acento y la siguiente. `migracion/misiones.py` las reconstruye y guarda
  solo el diccionario de palabras, no los textos.
- **Sonido** (`src/sonido.rs`): pasos, golpes, monstruos, objetos, ventanas, ruido de fondo y música, con las tablas del original. Los archivos
  (`Data/Sound` y `Data/Music`) no vienen con el código y hay que copiarlos de un cliente de MU; sin ellos el juego va mudo. Probado con
  pitidos generados. Los de las habilidades salen con sus efectos. Faltan los de los objetos del mapa.
- **Ajustes** (`src/ajustes.rs`): volumen, tres calidades y pantalla completa, guardados en `%APPDATA%\mu-rust`. La calidad baja quita
  sombras, hierba, suavizado y brillo. Falta medirla en una gráfica integrada.
- **Instalador:** `empaquetar.ps1` prepara `paquete\MU.zip` con el programa, los datos y `Instalar.cmd`, que instala sin permisos de
  administrador, actualiza conservando `servidor.txt` y desinstala con `-Quitar`. Falta el actualizador por Internet y firmar el programa.
- **Idiomas** (`src/idioma.rs`): español e inglés. Cada texto del programa se escribe junto a su traducción con `di` o `frase!`, así que no
  compila si falta una. Mapas, objetos, monstruos y misiones salen de los datos del original. Empieza con el idioma de Windows y se cambia
  en las opciones sin reiniciar. Los avisos que escribe el servidor llegan en su propio idioma.
- **Tienda personal** (`src/puestos.rs`): comprobada entre dos clientes, con el zen que pasa de uno a otro. El rótulo sobre el vendedor la
  abre con un clic. Los precios de otra sesión los guarda el servidor y el cliente no los recibe hasta que se vuelven a poner.
- **Amigos y cartas** (`src/amigos.rs`): pedir amistad, aceptarla, enviar, recibir y leer, comprobado entre dos clientes. Falta la sala
  de chat, que necesita conectarse al servidor de chat. Una carta a alguien desconectado se envía, pero en el servidor de prueba en memoria
  no aparece al entrar; falta verlo con la base de datos.
- **Mejoras** (`src/estados.rs`) y **carteles de ayuda** (`src/ayuda.rs`): la tira de arriba y la explicación de botones y habilidades.
- **Reconexión** (`src/volver.rs`): comprobada cerrando el servidor en mitad de la partida y volviéndolo a abrir. La clave solo está en la
  memoria. Salir o cambiar de servidor desde el menú no la dispara.
- **Linux** (`LINUX.md`, `linux/`): probado en un Arch limpio dentro de Docker con dibujo por procesador: pruebas, partida contra el servidor
  compilado allí, paquete e instalador. Después, en CachyOS con una RTX 5080 y Wayland: pruebas y partida. Falta oírlo.
- **Detalle de los objetos** (`crates/datos/src/detalle.rs`, `src/detalle.rs`): las líneas, condiciones, colores, fórmulas, cortes de línea y
  frases salen del original. Se compara con su orden `tooltip-snapshot`: 438.240 descripciones por personaje, con `test0Dk` y `test0Dl`, y 0
  diferencias en inglés (`cargo run -p mu-datos --example volcado` y `migracion/comparar.py`). En español hay 9.888 distintas, porque
  el original muestra rotas las tildes de los engarces y de la armonía, y porque dos frases se parten una palabra antes.
  Con una tienda abierta en el original, el volcado lleva el precio: `volcado ... tienda` da también 0 diferencias. Falta la fecha de caducidad.
- **Luz** (`src/luz_mu.wesl`, `src/cuerpo.wesl`, `src/sombra.wesl`): se quitaron el sol, la luz ambiente, la niebla y el resplandor, que el modo
  Classic no tiene. El suelo lleva la luz pintada, que baja en las cuestas; los cuerpos y los objetos, esa luz por `0,8 · (normal · luz) + 0,4`;
  y las sombras son la figura tumbada en negro. Comparado en Lorencia. Fuegos, farolas y velas
  se suman a esa luz en cada fotograma (`iluminar_suelo`, en `src/efectos.rs`); las habilidades, aún no.
- **Interfaz comparada con el original** a 1024x768: inventario, barra, cartel del mapa, montura, avisos del sistema y nombre del mapa.
  Los iconos usan su cámara, su escala y su anclaje (`src/iconos.rs`). Las teclas rápidas las guarda el servidor (`src/atajos.rs`).
- **Ficha del personaje** (`crates/datos/src/detalle/calculo.rs`, `src/personaje.rs`): el servidor no manda el daño ni la defensa, y el original
  los calcula con lo que se lleva puesto. Se copian sus cuentas, también las que fallan: las opciones de conjunto que suben atributos no cuentan.
- **Color de la interfaz** (`src/motor/`, `src/camara.rs`): el motor mezcla en lineal y el original, con los colores guardados. Dos sombreadores
  del motor van copiados con ese cambio, y la corrección se hace después de dibujar la interfaz. Al subir de versión de Bevy hay que volver a copiarlos.
- **Nombres, cursor y rótulos** (`src/nombres.rs`, `src/rotulos.rs`): lo que hay bajo el ratón se calcula una vez (`Senalado`) y lo usan el cursor,
  el borde y los nombres.
- **Listas largas:** las cajas con `overflow: scroll` bajan con la rueda o tirando del mando, y recuerdan dónde estaban.
