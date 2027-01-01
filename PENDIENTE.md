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
- [ ] El equipo +15: rayos, destellos y la fuerza del brillo, en el personaje y en los iconos
- [ ] Hojas y vallas recortadas, luz de antorchas y habilidades sobre el suelo, el cursor y la tira de ayuda de arriba
- [ ] Precio de compra y venta en el detalle, y el cuadro de las mascotas del Señor Oscuro
- [ ] Ventanas que aún no se compararon: personaje, tienda, baúl, comercio, gremio, grupo, misiones, mapa, chat, entrada y selección
- [ ] Mapas que aún no se compararon: todos menos Lorencia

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
- [ ] Estelas de las armas (31), destellos (53), partículas (96) y efectos (465); hoy hay una aproximación para 92 habilidades
- [ ] Adornos del +15 y el brillo de pantalla del original
- [ ] La escena de selección de personaje

## 4. Mapas y eventos (fase 6)

- [ ] Las reglas propias de 26 mapas, y 6 sistemas: clima, animales y otros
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
