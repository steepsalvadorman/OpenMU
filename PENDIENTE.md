# Lo que falta migrar

Estado del 2 de enero de 2027. De 5.699 elementos hay 31 terminados con una prueba, 2.983 empezados y 2.685 sin empezar. El detalle de cada
uno está en `migracion/estado.json`, y `python migracion/inventario.py --verificar` lo cuenta. «Empezado» no es «casi hecho»: muchos mensajes
solo se leen y aún no hacen nada.

El orden es el recomendado: primero lo que más nota quien juega.

## 0. Idéntico al original (meta del 1 de enero de 2027; el sonido, al final)

Los clientes de prueba se abren en una pantalla oculta (`linux/oculto.sh`; `VISIBLE=1` los enseña). Se compara con el cliente original compilado en este PC: `linux/comparar.sh` pone las dos pantallas juntas en `capturas/par.png`.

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
- [x] Baúl con su clave, su tarifa y su zen; comercio, con el aviso de que algo ha empeorado; y la mezcla del Duende del caos, con la receta calculada aquí. Comparados con el original
- [x] Manejo de los objetos: se cogen por donde se pulsa, las casillas se colorean, y el botón derecho guarda, vende, ofrece, usa, pone o tira según la ventana, con lo que el original no deja hacer
- [x] Menús del Entrenador y del Duende, y los iconos de lo que se está rompiendo, comparados. Sin comparar: los de Elpis y los puntos, las barras del cuervo y de la invocación, y la cuenta de flechas
- [x] La entrada: el paseo de la cámara por la fortaleza, el logotipo, los grupos y servidores con su barra, la cuenta, los avisos y el menú de Esc. La selección: la puerta oscura, los globos, la luz y la aurora del elegido, crear con las siete caras animadas y borrar con clave. Comparadas con el original
- [x] También comparadas: tienda personal, crear gremio, amigos, menú del sistema, Lahap, semillas y Osbourne
- [ ] De la entrada faltan los créditos y la pantalla de carga con su barra. La sombra de los personajes en la selección es algo más corta que la del original
- [x] La ventana de opciones con sus seis pestañas: salen las filas de lo que aquí se puede elegir, y las teclas de 34 acciones se pueden cambiar
- [x] El chat entero: los canales (grupo, gremio y Gens), susurros con el botón derecho, lo último que se dijo con las flechas, el marco, los tamaños y la transparencia. La ventana de órdenes a otros jugadores (D), las barras de vida (F8), recoger con Espacio, reparar con L y la tienda con S
- [ ] Ventanas que faltan por comparar: cartas
- [x] Clima, partículas y efectos de los objetos de los 67 mapas que los tienen: se traducen del código del original (`migracion/efectos.py`) y se ejecutan con sus números: nieve, lluvia, hojas, arena, nubes, fuegos, humo, burbujas y destellos
- [x] Comparados con el original 25 puntos de 18 mapas (`linux/mapas.py`): Lorencia, Noria, Devias, Mazmorra (2), Atlans (3), Torre perdida (2), Arena, Tarkán (2), Ícaro, Aída (2), Kanturu (3), Ruinas de Kanturu, Elveland (2), Pantano, Raklion y Karutan
- [x] Cómo se dibuja cada objeto (reflejos, mallas que suman luz, las que corren y las que laten) y lo que sueltan 241 monstruos también salen del código traducido; los rayos y estelas (`CreateJoint`), igual
- [x] La luz: los objetos grandes reciben más, las luces del suelo se suman sin tope y una capa con luz propia no se oscurece
- [x] Los monstruos llevan su malla luminosa, su estilo (los dorados), su sombra y su equipo excelente
- [x] Animales del ambiente: pájaros, murciélagos, mariposas, cuervos, ratas, bichos, peces, y las cintas y dragones de Ícaro. Aparecen creciendo, no aclarándose, y no dan la sombra tenue del original
- [x] Los daños y «Miss» con las cifras del original, y el orbe de vida verde con veneno
- [x] Los 465 efectos con modelo propio (`CreateEffect`), las 188 habilidades y los rastros de las armas salen del código traducido. Comparadas: mago, caballero, elfa, gladiador y señor oscuro (`linux/habilidades.py`, `linux/efectos.py`)
- [x] Luchador: todas sus habilidades comparadas, con las sombras del Lado Oscuro, los golpes en mitad del gesto y lo que no puede usar montado o sin guantes. Invocadora: también todas, con las tres criaturas del libro, su anillo en la muñeca y la cabeza que asoma. Drenar Vida se ve aquí y en el original, con este servidor, no
- [x] Una habilidad que se apunta a alguien lejano camina hasta tenerlo a su alcance, y las de ayuda se pueden lanzar sobre otro jugador
- [x] Los gestos de saludar, reír o bailar, al escribir su palabra y los de los demás. Faltan los de los anillos de calabaza y de Navidad, y sentarse en los bancos
- [x] Mejoras y males (auras, hielo, calaveras), brillo de las armas y las alas, conjunto de +10 a +15, y los efectos de las monturas
- [x] Los personajes y monstruos cuyo modelo empieza por `MODEL_` sueltan lo suyo: el herrero, el portero en llamas, los duendes con su color
- [x] El personaje y su cabeza siguen al ratón, y el emblema de los maestros del juego
- [ ] Telas que son una malla del propio modelo: tres pantalones de mago, caballero y Alma Oscura, el esqueleto mágico y la melena del Fénix Oscuro
- [x] El temblor de la cámara, quien llega aparece poco a poco dentro de su círculo, y los cadáveres se hunden y se desvanecen
- [ ] Las pasadas de dibujo propias de algunos personajes (la luz del suelo de los duendes)
- [ ] El reflejo que oscurece (`RENDER_DARK`) de algunos objetos, y el clima que manda el servidor en Crywolf y en los fuertes del Imperio
- [x] Comparados también Vulcano, el pueblo de Santa, el mercado de Loren y el valle de Loren
- [ ] Mapas que aún no se compararon: Plaza del Diablo, castillos, Kalima, Crywolf y los de eventos
- [ ] Los iconos con brillo cambian de tono sin parar en el original, y aquí son una foto
- [ ] La luz de las habilidades sobre el suelo
- [ ] En la ficha, lo que suman las pociones y las mejoras pasajeras, y los avisos al pasar el ratón por el daño, los críticos y el mando

## 1. Terminar lo jugable (fase 3)

- [x] Detalle completo del objeto: cada opción excelente, conjunto antiguo, armonía, opción 380 y engarces
- [ ] Del detalle: la fecha de caducidad, que el servidor manda en otro mensaje, y los niveles de maestro en los requisitos
- [ ] Engarces (sockets): ponerlos, quitarlos y sus mezclas
- [ ] Ampliaciones de la mochila y del baúl (`inventory_extension`, `storage_ext`)
- [ ] Misiones de cambio de clase (`npc_quest`, `Quest.bmd`) y probar la entrega de una misión normal
- [ ] Árbol maestro: 289 habilidades (`master_level`)
- [x] El gesto de cada habilidad, y el Nova que se carga con el botón apretado
- [ ] El tiempo de espera de cada habilidad
- [x] Borrar personaje, y selección de servidor

## 2. Pantallas (fase 4): 36 de 113 conectadas

- [ ] Uso diario: `item_explanation`, `pet_info`, `quick_command`, `help_window`, `map_name`
- [ ] Eventos: `blood_castle_*`, `devil_square_enter`, `chaos_castle_time`, `cursed_temple_*`, `doppelganger_*`, `empire_guardian_*`, `kanturu_*`, `crywolf`
- [ ] Asedio y duelos: `siege_warfare`, `castle_window`, `guard_window`, `gate_switch`, `gateman`, `catapult`, `duel_*`
- [ ] Tienda del juego: `in_game_shop`, `igs_*`. Gens: `gens_ranking`. MU Helper: `mu_helper_*`
- [ ] Sorteos y cambios: `gold_bowman*`, `lucky_*`, `united_market_place`
- [ ] El resto: `python migracion/inventario.py` las lista
- [ ] Las acciones de teclado que faltan: de las 80, están las 34 que ya hacen algo (`src/teclas.rs`)

## 3. Aspecto (fase 5)

- [x] Mascotas que acompañan: ángel, diablillo, demonio, espíritu, reno, panda, unicornio y esqueleto
- [x] El cuervo oscuro: vuela, se posa en la ciudad, embiste, dispara y obedece sus cuatro órdenes (en la barra, o con Alt y de 1 a 4). Sin comparar: el ataque a varios y las plumas de los niveles 20 y 40
- [x] Capas de tela con movimiento, y la melena del señor oscuro
- [ ] Adornos del +15 y el brillo de pantalla del original
- [x] La escena de selección de personaje

## 4. Mapas y eventos (fase 6)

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
