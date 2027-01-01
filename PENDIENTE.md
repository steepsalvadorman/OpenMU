# Lo que falta migrar

Estado del 1 de enero de 2027. De 5.699 elementos hay 31 terminados con una prueba, 2.983 empezados y 2.685 sin empezar. El detalle de cada
uno está en `migracion/estado.json`, y `python migracion/inventario.py --verificar` lo cuenta. «Empezado» no es «casi hecho»: muchos mensajes
solo se leen y aún no hacen nada.

El orden es el recomendado: primero lo que más nota quien juega.

## 0. Idéntico al original (meta del 1 de enero de 2027; el sonido, al final)

Se compara con el cliente original compilado en este PC: `linux/comparar.sh` pone las dos pantallas juntas en `capturas/par.png`.

- [x] Detalle de los objetos: 438.240 descripciones en inglés sin ninguna diferencia, con dos clases de personaje
- [x] Inventario, barra de abajo, cartel del mapa, barra de la montura, avisos, nombre del mapa y teclas rápidas
- [x] Luz del mundo y de los cuerpos sin sol, como el modo Classic, y sombras planas
- [x] El equipo +15 en el personaje: rayos, destellos, chispas y la fuerza del brillo
- [x] Hojas y vallas recortadas, la luz de fuegos, farolas y velas sobre el suelo, el cursor, la tira de ayuda de arriba y los avisos del centro
- [x] Precio de compra, de venta y de reparar: los 438.240 cuadros con una tienda abierta, sin ninguna diferencia. El cuadro del caballo y del cuervo
- [x] La ficha del personaje: daño, acierto, defensa, magia y críticos iguales con las cinco clases de `test0` (`linux/fichas.sh`)
- [x] Ventanas comparadas: personaje, misiones, amigos, menú, grupo, gremio, mapa, viajes, inventario y tienda (`linux/ventanas.sh`, `linux/npc.py`)
- [x] Las frases de las ventanas y de los mensajes son las del original (`txt` y `con`, en `src/idioma.rs`), también las mal traducidas
- [x] La interfaz mezcla los colores como el original: la letra pesa lo mismo y los velos oscurecen igual
- [x] Nombres y bocadillos sobre cada uno, borde del que se señala, nombre del monstruo arriba y de lo que hay en el suelo
- [x] Los tejados desaparecen al entrar en una casa
- [ ] Ventanas que faltan por comparar: baúl, comercio, mezclas, tienda personal, crear gremio, cartas, chat, menú del sistema, opciones, entrada y selección
- [x] Clima, partículas y efectos de los objetos de los 67 mapas que los tienen: se traducen del código del original (`migracion/efectos.py`) y se ejecutan con sus números: nieve, lluvia, hojas, arena, nubes, fuegos, humo, burbujas y destellos
- [x] Comparados con el original 13 mapas (`linux/mapas.py`): Lorencia, Noria, Devias, Mazmorra, Atlans, Torre perdida, Tarkán, Ícaro, Aída, Kanturu, Ruinas de Kanturu, Elveland y Karutan
- [ ] De esos mapas falta: los rayos y las estelas (`CreateJoint`), los efectos con modelo propio (`CreateEffect`), el reflejo metálico de 52 objetos (las lámparas de las Ruinas de Kanturu) y los monstruos demasiado oscuros de Ícaro
- [ ] Mapas que aún no se compararon: Arena, Plaza del Diablo, castillos, Crywolf, Raklion, pantano, Vulcanus, santuarios y demás
- [ ] Los iconos con brillo cambian de tono sin parar en el original, y aquí son una foto
- [ ] Animales del mapa (pájaros, peces, murciélagos), las chispas del herrero y la luz de las habilidades sobre el suelo
- [ ] En la ficha, lo que suman las pociones y las mejoras pasajeras, y los avisos al pasar el ratón por el daño, los críticos y el mando
- [ ] Las alas alrededor del +15 completo y las estelas de sus articulaciones

## 1. Terminar lo jugable (fase 3)

- [x] Detalle completo del objeto: cada opción excelente, conjunto antiguo, armonía, opción 380 y engarces
- [ ] Del detalle: la fecha de caducidad, que el servidor manda en otro mensaje, y los niveles de maestro en los requisitos
- [ ] Engarces (sockets): ponerlos, quitarlos y sus mezclas
- [ ] Ampliaciones de la mochila y del baúl (`inventory_extension`, `storage_ext`)
- [ ] Misiones de cambio de clase (`npc_quest`, `Quest.bmd`) y probar la entrega de una misión normal
- [ ] Árbol maestro: 289 habilidades (`master_level`)
- [ ] El gesto exacto y el tiempo de espera de cada habilidad
- [ ] Borrar personaje, y selección de servidor

## 2. Pantallas (fase 4): 36 de 113 conectadas

- [ ] Uso diario: `item_explanation`, `item_endurance`, `pet_info`, `command_window`, `quick_command`, `help_window`, `server_select`, `map_name`
- [ ] Eventos: `blood_castle_*`, `devil_square_enter`, `chaos_castle_time`, `cursed_temple_*`, `doppelganger_*`, `empire_guardian_*`, `kanturu_*`, `crywolf`
- [ ] Asedio y duelos: `siege_warfare`, `castle_window`, `guard_window`, `gate_switch`, `gateman`, `catapult`, `duel_*`
- [ ] Tienda del juego: `in_game_shop`, `igs_*`. Gens: `gens_ranking`. MU Helper: `mu_helper_*`
- [ ] Sorteos y cambios: `gold_bowman*`, `lucky_*`, `united_market_place`
- [ ] El resto: `python migracion/inventario.py` las lista
- [ ] Las 80 acciones de teclado configurables

## 3. Aspecto (fase 5)

- [ ] Mascotas que acompañan: ángel, diablillo, cuervo y demás
- [ ] Capas de tela con movimiento
- [ ] Estelas de las armas (31) y efectos (465); hoy hay una aproximación para 92 habilidades. Las 98 clases de partículas y los destellos ya se ejecutan con el código traducido: falta que los suelten los monstruos y las habilidades
- [ ] Adornos del +15 y el brillo de pantalla del original
- [ ] La escena de selección de personaje

## 4. Mapas y eventos (fase 6)

- [ ] De los 6 sistemas de mapa faltan los animales; el clima y las reglas de los objetos ya están
- [ ] Jugar de principio a fin cada evento

## 5. Comunidad (fase 7)

- [ ] Alianzas y enemistades de gremio, rangos y expulsar sin probar
- [ ] Duelos, Gens y asedio
- [ ] Sala de chat con amigos (servidor de chat) y el retrato de las cartas
- [ ] Tienda personal con precios en joyas o WCoin

## 6. Acabado (fase 8)

- [ ] Copiar `Sound` y `Music` de un cliente de MU en la carpeta `Data` y escuchar si coinciden
- [ ] Sonidos de los objetos del mapa
- [ ] Medir en una gráfica integrada, que es el mínimo decidido
- [ ] Sesiones largas y memoria

## 7. Entregarlo (fase 9)

- [ ] Actualizador por Internet y firma del programa de Windows
- [ ] Servidor público: PostgreSQL, dominio, panel con clave y sin cuentas de prueba
- [ ] Un cifrado mejor para el usuario y la clave: las claves del MU son públicas
- [ ] Decidir el nombre y los recursos propios
