//! Pelear: elegir un objetivo, acercarse, golpear, y ver los danos y las muertes.

use crate::{
    idioma::{con, txt},
    hechizos::{Hechizo, Parte},
    acciones::*,
    actores::{Actor, Andar, Catalogos, Criatura, Heroe, Jugador, RatonEnVentana, Una, centro},
    ejes::*,
    figuras::{Gesto, Huesos},
    guion::{Orden, decir},
    mapas::Terreno,
    mundo::{Recibido, Red},
    vestuario::CUADROS,
};
use bevy::{prelude::*, window::PrimaryWindow};
use mu_datos::{Objetos, mapa::CASILLA, monstruos::{Clase as ClaseMonstruo, Cuerpo}, objetos::Arma};
use mu_red::{Aspecto, paquetes::{envio, juego}};

/// La accion «golpear» en los mensajes.
const GOLPE: u8 = 120;

/// Lo que se sabe del propio personaje.
#[derive(Resource, Default, Debug, Clone)]
pub struct Ficha {
    pub vida: (u32, u32),
    pub mana: (u32, u32),
    pub escudo: (u32, u32),
    pub energia: (u32, u32),
    pub experiencia: u64,
    pub siguiente: u64,
    pub nivel: u16,
    pub puntos: u16,
    /// Fuerza, agilidad, vitalidad, energia y mando.
    pub atributos: [u32; 5],
    pub zen: u32,
    pub velocidad: u16,
    pub velocidad_magica: u16,
    pub resets: u16,
    /// Si es heroe o asesino, de 0 a 6.
    pub estado: u8,
    /// Los puntos de frutas: dados y quitados, cada uno con su tope.
    pub frutas: [u16; 4],
}

/// Con quien se hablo por ultima vez: su numero de monstruo.
#[derive(Resource, Default)]
pub struct Hablado(pub u16);

/// A quien se ataca.
#[derive(Resource, Default)]
pub struct Objetivo(pub Option<u16>);

/// Ya no se puede atacar: se cae y desaparece.
/// La parte de la vida que le queda a alguien, desde que recibe un golpe.
#[derive(Component)]
pub struct Salud(pub f32);

#[derive(Component)]
pub struct Muerto(pub Timer);

pub struct CombatePlugin;

impl Plugin for CombatePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Ficha>().init_resource::<Objetivo>().init_resource::<Hablado>().add_systems(
            Update,
            (recibir, atacar, gesticular, rematar, retirar, ordenes).chain().run_if(resource_exists::<Red>).run_if(resource_exists::<Terreno>),
        );
        app.add_systems(Update, apuntar.before(crate::actores::elegir_destino).run_if(resource_exists::<Red>));
        app.add_systems(Update, estadisticas.before(recibir).run_if(resource_exists::<Red>));
    }
}

/// El actor que hay bajo el raton: el mas cercano a la camara cuyo cuerpo toca el rayo.
pub fn bajo_el_raton<'a>(
    ventana: &Window,
    camara: (&Camera, &GlobalTransform),
    actores: impl Iterator<Item = (&'a Actor, &'a GlobalTransform)>,
) -> Option<u16> {
    let rayo = camara.0.viewport_to_world(camara.1, ventana.cursor_position()?).ok()?;
    actores
        .filter_map(|(a, t)| {
            let pies = t.translation();
            let alto = 1.7 * (t.scale().y / (0.9 * U)).clamp(0.5, 3.0);
            // La distancia mas corta entre el rayo y el eje del cuerpo.
            (0..=6).map(|i| pies + Vec3::Y * alto * i as f32 / 6.0).map(|p| {
                let lejos = (p - rayo.origin).dot(*rayo.direction);
                (rayo.get_point(lejos).distance(p), lejos)
            }).filter(|(d, _)| *d < 0.45).map(|(_, l)| (l, a.id)).min_by(|a, b| a.0.total_cmp(&b.0))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id)| id)
}

fn apuntar(
    botones: Res<ButtonInput<MouseButton>>,
    encima: Res<RatonEnVentana>,
    ventana: Single<&Window, With<PrimaryWindow>>,
    camara: Single<(&Camera, &GlobalTransform), With<crate::camara::CamaraMapa>>,
    catalogos: Res<Catalogos>,
    actores: Query<(&Actor, &GlobalTransform, &Criatura), Without<Muerto>>,
    mut objetivo: ResMut<Objetivo>,
    red: Res<Red>,
    mut hablado: ResMut<Hablado>,
) {
    if !botones.just_pressed(MouseButton::Left) || encima.0 {
        return;
    }
    let Some(id) = bajo_el_raton(&ventana, *camara, actores.iter().map(|(a, t, _)| (a, t))) else {
        objetivo.0 = None;
        return;
    };
    let npc = actores.iter().find(|a| a.0.id == id).map(|a| a.2.numero).filter(|n| catalogos.monstruos.de(*n).is_some_and(|m| m.clase == ClaseMonstruo::Npc));
    if let Some(n) = npc {
        hablado.0 = n;
        objetivo.0 = None;
        red.enviar(envio::talk_to_npc_request(id));
    } else {
        objetivo.0 = Some(id);
    }
}

/// El alcance de un golpe, en casillas.
fn alcance(a: &Aspecto, objetos: &Objetos) -> f32 {
    let [derecha, izquierda] = a.armas.map(|p| p.map_or(Arma::Otra, |p| objetos.arma(p.grupo, p.numero)));
    if izquierda == Arma::Bow || derecha == Arma::Crossbow {
        6.0
    } else if derecha == Arma::Spear {
        2.2
    } else {
        1.8
    }
}

/// Los gestos que piden los programas de cada ataque.
pub fn gesticular(mut commands: Commands, mut sueltos: ResMut<crate::efectos::Sueltos>, mut actores: Query<(&mut Gesto, Option<&mut Huesos>), Without<Muerto>>) {
    for (e, accion, velocidad) in sueltos.gestos.drain(..) {
        if let Ok((mut g, h)) = actores.get_mut(e) {
            // `SetAction` no hace nada si ya esta en ella: algunos ataques la piden en cada fotograma.
            if g.accion == accion && !g.repite && h.as_ref().is_some_and(|h| !h.termino()) {
                continue;
            }
            golpear(&mut commands, e, &mut g, h.map(Mut::into_inner), accion, velocidad);
        }
    }
}

/// Un golpe del luchador a medio dar: los suyos llegan en mitad del gesto (`UseSkillRagePosition`).
#[derive(Component)]
pub struct Furia {
    habilidad: u16,
    objetivo: u16,
    gesto: usize,
    /// En que fotograma crea sus efectos, si no lo hizo al empezar.
    crea: Option<f32>,
    /// En que fotogramas da.
    da: &'static [f32],
    /// Lo que se espera a que empiece el gesto.
    espera: f32,
}

/// Empieza una habilidad del luchador: avisa al servidor y dice que se ve ya. `None` si es de otra clase de habilidad.
pub fn enfurecer(commands: &mut Commands, base: u16, n: u16, (e, yo): (Entity, u16), objetivo: Option<u16>, red: &Red) -> Option<&'static [Parte]> {
    let (todo, a): (&'static [Parte], u16) = (&[Parte::Gesto, Parte::Efecto], objetivo.unwrap_or(0));
    let mut furia = |gesto, crea, da| {
        commands.entity(e).insert(Furia { habilidad: n, objetivo: a, gesto, crea, da, espera: 0.5 });
    };
    match base {
        261 => furia(SKILL_STAMP, Some(2.0), &[3.0, 7.0]),
        262 => furia(SKILL_GIANTSWING, None, &[3.0, 12.0]),
        265 => furia(SKILL_DRAGONKICK, None, &[3.0]),
        263 => {
            red.enviar(envio::rage_attack_range_request(n, a));
            red.enviar(envio::rage_attack_request(n, a));
            return Some(todo);
        }
        // El gesto de la Carga lo pone la respuesta.
        269 => {
            red.enviar(envio::targeted_skill(n, a));
            return Some(&[Parte::Efecto]);
        }
        266..=268 => {
            red.enviar(envio::targeted_skill(n, yo));
            return Some(todo);
        }
        270 => return Some(todo),
        _ => return None,
    }
    red.enviar(envio::rage_attack_request(n, a));
    Some(if base == 261 { &[Parte::Gesto] } else { todo })
}

fn rematar(mut commands: Commands, tiempo: Res<Time>, red: Res<Red>, mut furias: Query<(Entity, &mut Furia, &mut Actor, &Gesto, &Huesos)>, otros: Query<&Actor, Without<Furia>>) {
    for (e, mut f, mut yo, gesto, huesos) in &mut furias {
        if gesto.accion != f.gesto {
            f.espera -= tiempo.delta_secs();
            if f.espera <= 0.0 {
                commands.entity(e).try_remove::<Furia>();
            }
            continue;
        }
        f.espera = 0.0;
        let (blanco, cuadro) = (red.actor(f.objetivo), huesos.cuadro());
        let Some(a) = blanco.and_then(|b| otros.get(b).ok()).map(|a| a.pos) else { continue };
        if f.crea.is_some_and(|c| cuadro >= c) {
            f.crea = None;
            commands.write_message(Hechizo { habilidad: f.habilidad, quien: e, blanco, de: yo.pos, a, exito: true, parte: Parte::Efecto });
        }
        if let Some((c, quedan)) = f.da.split_first().filter(|(c, _)| cuadro >= **c) {
            // Con el segundo golpe del Giro el blanco ya sale despedido: no se vuelve a mirar.
            let d = a - yo.pos;
            if !(f.gesto == SKILL_GIANTSWING && *c > 3.0) && d.length() > 1.0 {
                yo.giro = d.x.atan2(-d.y).to_degrees();
            }
            f.da = quedan;
            red.enviar(envio::targeted_skill(f.habilidad, f.objetivo));
        }
    }
}

/// Un golpe se ve entero antes de volver a la postura normal.
fn golpear(commands: &mut Commands, e: Entity, gesto: &mut Gesto, huesos: Option<&mut Huesos>, accion: usize, velocidad: f32) {
    if gesto.accion == accion && let Some(h) = huesos {
        h.reiniciar();
    }
    *gesto = Gesto { accion, velocidad, repite: false };
    commands.entity(e).try_insert(Una);
}

fn atacar(
    mut commands: Commands,
    tiempo: Res<Time>,
    red: Res<Red>,
    terreno: Res<Terreno>,
    catalogos: Res<Catalogos>,
    mut objetivo: ResMut<Objetivo>,
    mut heroe: Query<(Entity, &mut Actor, &Jugador, Has<Una>), With<Heroe>>,
    otros: Query<&Actor, (Without<Heroe>, Without<Muerto>)>,
    mut espera: Local<f32>,
    mut andar: MessageWriter<Andar>,
) {
    *espera -= tiempo.delta_secs();
    let Some(id) = objetivo.0 else { return };
    let Some(otro) = red.actor(id).and_then(|e| otros.get(e).ok()) else {
        objetivo.0 = None;
        return;
    };
    let Ok((e, mut yo, jugador, golpeando)) = heroe.single_mut() else { return };
    if yo.estado.segura {
        objetivo.0 = None;
        return;
    }
    let distancia = yo.pos.distance(otro.pos) / CASILLA;
    if distancia > alcance(&jugador.aspecto, &catalogos.objetos) {
        // Se acerca; si el objetivo se mueve, corrige el camino.
        let cerca = yo.camino.back().is_some_and(|f| centro(*f).distance(otro.pos) < 1.8 * CASILLA);
        if !cerca && *espera <= 0.0 {
            let destino = otro.casilla();
            let camino = terreno.mapa.camino(yo.apoyo(), destino);
            let junto: Vec<_> = camino.iter().copied().take_while(|c| *c != destino).collect();
            let Some(&fin) = junto.last().or(camino.last()) else {
                objetivo.0 = None;
                return;
            };
            yo.caminar_a(&terreno, fin);
            andar.write(Andar);
            *espera = 0.4;
        }
        return;
    }
    if *espera > 0.0 || golpeando {
        return;
    }
    let hacia = otro.pos - yo.pos;
    yo.camino.clear();
    yo.giro = hacia.x.atan2(-hacia.y).to_degrees();
    // Lo que dura el gesto lo decide su programa: hasta que acabe no hay otro.
    *espera = 0.1;
    let direccion = ((yo.giro + 22.5).rem_euclid(360.0) / 45.0 + 1.0) as u8 % 8;
    red.enviar(envio::hit_request(id, GOLPE, direccion));
    commands.write_message(Hechizo { habilidad: 0, quien: e, blanco: red.actor(id), de: yo.pos, a: otro.pos, exito: true, parte: Parte::Entera });
}

fn estadisticas(mut recibidos: MessageReader<Recibido>, red: Res<Red>, mut f: ResMut<Ficha>, mut charla: ResMut<crate::charla::Charla>) {
    for Recibido(m) in recibidos.read() {
        if let Some(i) = juego::CharacterInformationExtended::leer(m) {
            // El nivel no viene aqui: lo dio la lista de personajes.
            let nivel = red.elegido().map_or(f.nivel, |e| e.nivel);
            *f = Ficha {
                vida: (i.current_health(), i.maximum_health()),
                mana: (i.current_mana(), i.maximum_mana()),
                escudo: (i.current_shield(), i.maximum_shield()),
                energia: (i.current_ability(), i.maximum_ability()),
                experiencia: i.current_experience(),
                siguiente: i.experience_for_next_level(),
                nivel,
                puntos: i.level_up_points(),
                atributos: [i.strength(), i.agility(), i.vitality(), i.energy(), i.leadership()].map(u32::from),
                zen: i.money(),
                velocidad: i.attack_speed(),
                velocidad_magica: i.magic_speed(),
                estado: i.hero_state(),
                frutas: [i.used_fruit_points(), i.max_fruit_points(), i.used_negative_fruit_points(), i.max_negative_fruit_points()],
                resets: i.resets(),
            };
        } else if let Some(s) = juego::CurrentStatsExtended::leer(m) {
            (f.vida.0, f.escudo.0, f.mana.0, f.energia.0) = (s.health(), s.shield(), s.mana(), s.ability());
            (f.velocidad, f.velocidad_magica) = (s.attack_speed(), s.magic_speed());
        } else if let Some(s) = juego::MaximumStatsExtended::leer(m) {
            (f.vida.1, f.escudo.1, f.mana.1, f.energia.1) = (s.health(), s.shield(), s.mana(), s.ability());
        } else if let Some(s) = juego::BaseStatsExtended::leer(m) {
            f.atributos = [s.strength(), s.agility(), s.vitality(), s.energy(), s.command()];
        } else if let Some(s) = juego::CharacterStatIncreaseResponseExtended::leer(m) {
            if let Some(a) = f.atributos.get_mut(usize::from(s.attribute())) {
                *a += u32::from(s.added_amount());
            }
            f.puntos = f.puntos.saturating_sub(s.added_amount());
            (f.vida.1, f.mana.1, f.escudo.1, f.energia.1) =
                (s.updated_maximum_health(), s.updated_maximum_mana(), s.updated_maximum_shield(), s.updated_maximum_ability());
        } else if let Some(s) = juego::CharacterLevelUpdateExtended::leer(m) {
            (f.nivel, f.puntos) = (s.level(), s.level_up_points());
            (f.vida, f.mana) = ((s.maximum_health(), s.maximum_health()), (s.maximum_mana(), s.maximum_mana()));
            (f.escudo.1, f.energia.1) = (s.maximum_shield(), s.maximum_ability());
            f.frutas = [s.fruit_points(), s.maximum_fruit_points(), s.negative_fruit_points(), s.maximum_negative_fruit_points()];
        } else if let Some(e) = juego::ExperienceGainedExtended::leer(m) {
            f.experiencia = f.experiencia.saturating_add(e.added_experience().into());
            // Estas tres el original las dice en ingles.
            let tope = match e.type_() {
                0x10 => Some("You already reached maximum Level."),
                0x20 => Some("You already reached maximum master Level."),
                0x21 => Some("You need to kill stronger monsters to gain master experience."),
                _ => None,
            };
            if let Some(t) = tope {
                charla.decir(t, "system");
            } else if e.added_experience() > 0 {
                charla.decir(con(if e.type_() == 2 { "MasterEXPAchievementD" } else { "ObtainedDExp" }, &[&e.added_experience()]), "system");
            }
        } else if let Some(d) = juego::InventoryMoneyUpdate::leer(m) {
            if d.money() > f.zen {
                charla.decir(format!("{} {} {}", d.money() - f.zen, txt("Zen"), txt("Obtained")), "system");
            }
            f.zen = d.money();
        } else if let Some(r) = juego::RespawnAfterDeathExtended::leer(m) {
            (f.vida.0, f.mana.0, f.escudo.0, f.energia.0) = (r.current_health(), r.current_mana(), r.current_shield(), r.current_ability());
            (f.experiencia, f.zen) = (r.experience(), r.money());
        }
    }
}

fn recibir(
    mut commands: Commands,
    mut recibidos: MessageReader<Recibido>,
    red: Res<Red>,
    catalogos: Res<Catalogos>,
    mut objetivo: ResMut<Objetivo>,
    mut actores: Query<(&mut Actor, &GlobalTransform, &mut Gesto, Option<&mut Huesos>, Option<&Jugador>, Option<&Criatura>)>,
    mut puntos: ResMut<crate::efectos::Puntos>,
) {
    for Recibido(m) in recibidos.read() {
        if let Some(h) = juego::ObjectHitExtended::leer(m) {
            let id = h.object_id() & 0x7FFF;
            let Some((_, t, ..)) = red.actor(id).and_then(|e| actores.get(e).ok()) else { continue };
            // En partes de 250; 255 es que el servidor no lo dice.
            if let Some(e) = red.actor(id) {
                let queda = if h.health_status() == 255 { 1.0 } else { f32::from(h.health_status()) / 250.0 };
                commands.entity(e).try_insert(Salud(queda));
            }
            let (dano, escudo, yo) = (h.health_damage(), h.shield_damage(), id == red.yo());
            // El golpe que mata va siempre en rojo.
            let mata = h.object_id() & 0x8000 != 0;
            let (color, escala) = match h.kind() {
                _ if mata => ([1.0, 0.0, 0.0], 15.0),
                _ if dano == 0 => ([if yo { 1.0 } else { 0.5 }; 3], 15.0),
                0 => ([1.0, if yo { 0.0 } else { 0.6 }, 0.0], 15.0),
                1 => ([0.0, 1.0, 1.0], 50.0),
                2 => ([0.0, 1.0, 0.6], 50.0),
                3 => ([0.0, 0.6, 1.0], 50.0),
                4 => ([1.0, 0.0, 1.0], 15.0),
                5 => ([0.0, 1.0, 0.0], 15.0),
                6 => ([0.7, 0.4, 1.0], 15.0),
                _ => ([1.0; 3], 15.0),
            };
            let lugar = t.translation();
            let escala = if h.is_triple_damage() && dano > 0 { 50.0 } else { escala };
            // Los golpes dobles y los combos dejan debajo copias mas oscuras, cada una algo mayor.
            if dano > 0 && !mata && (h.is_double_damage() || h.is_triple_damage()) {
                let capas = [(0.4, 0.0), (0.2, 5.0), (0.0, 10.0)];
                for (i, (menos, mas)) in capas.into_iter().take(if h.is_triple_damage() { 3 } else { 2 }).enumerate() {
                    puntos.poner(lugar, i as f32 * 10.0, Some(dano), color.map(|c: f32| c - menos), escala + mas);
                }
            }
            puntos.poner(lugar, 0.0, (dano > 0 || mata).then_some(dano), color, escala);
            if escudo > 0 {
                puntos.poner(lugar, 25.0, Some(escudo), [0.8, 1.0, 0.0], 15.0);
            }
        } else if let Some(k) = juego::ObjectGotKilled::leer(m) {
            let id = k.killed_id() & 0x7FFF;
            if objetivo.0 == Some(id) {
                objetivo.0 = None;
            }
            let Some(e) = red.actor(id) else { continue };
            let Ok((mut a, _, mut g, h, _, criatura)) = actores.get_mut(e) else { continue };
            a.camino.clear();
            let m = criatura.and_then(|c| catalogos.monstruos.de(c.numero));
            let (accion, velocidad) = match m {
                Some(m) if m.cuerpo != Cuerpo::Jugador => (6, m.velocidad(6)),
                _ => (DIE1, 0.45),
            };
            golpear(&mut commands, e, &mut g, h.map(Mut::into_inner), accion, velocidad * CUADROS);
            if id != red.yo() {
                commands.entity(e).try_insert(Muerto(Timer::from_seconds(crate::nieblas::ESPERA + crate::nieblas::SE_VA, TimerMode::Once)));
            }
        } else if let Some(x) = juego::ExperienceGainedExtended::leer(m).filter(|x| x.damage_of_last_hit() > 0) {
            if let Some((_, t, ..)) = red.actor(x.killed_object_id() & 0x7FFF).and_then(|e| actores.get(e).ok()) {
                puntos.poner(t.translation(), 0.0, Some(x.damage_of_last_hit()), [1.0, 0.6, 0.0], 15.0);
            }
        } else if let Some(s) = juego::ObjectAnimation::leer(m) {
            let id = s.object_id() & 0x7FFF;
            if id == red.yo() {
                continue;
            }
            let Some(e) = red.actor(id) else { continue };
            let Ok((mut a, ..)) = actores.get_mut(e) else { continue };
            a.giro = crate::actores::giro_de(s.direction());
            if s.animation() != GOLPE {
                continue;
            }
            // El gesto, las flechas, la sangre y lo que suelta cada monstruo al pegar.
            let (de, blanco) = (a.pos, red.actor(s.target_id() & 0x7FFF));
            let a = blanco.and_then(|b| actores.get(b).ok()).map_or(de, |b| b.0.pos);
            commands.write_message(Hechizo { habilidad: 0, quien: e, blanco, de, a, exito: true, parte: Parte::Entera });
        }
    }
}

fn retirar(mut commands: Commands, tiempo: Res<Time>, mut red: ResMut<Red>, mut muertos: Query<(Entity, &Actor, &mut Muerto)>) {
    for (e, a, mut m) in &mut muertos {
        if m.0.tick(tiempo.delta()).just_finished() {
            red.olvidar(a.id, e);
            commands.entity(e).try_despawn();
        }
    }
}

/// Las ordenes de prueba de este modulo.
fn ordenes(
    mut recibidas: MessageReader<Orden>,
    ficha: Res<Ficha>,
    mut objetivo: ResMut<Objetivo>,
    heroe: Query<&Actor, With<Heroe>>,
    monstruos: Query<(&Actor, &Criatura), (Without<Heroe>, Without<Muerto>)>,
    catalogos: Res<Catalogos>,
) {
    for o in recibidas.read() {
        match o.nombre.as_str() {
            "ficha" => decir(&serde_json::json!({
                "vida": ficha.vida, "mana": ficha.mana, "nivel": ficha.nivel, "puntos": ficha.puntos,
                "experiencia": ficha.experiencia, "zen": ficha.zen, "atributos": ficha.atributos,
            })),
            "atacar" => {
                let Ok(yo) = heroe.single() else { continue };
                let cerca = monstruos
                    .iter()
                    .filter(|(_, c)| catalogos.monstruos.de(c.numero).is_some_and(|m| m.clase == ClaseMonstruo::Monster))
                    .min_by(|a, b| a.0.pos.distance(yo.pos).total_cmp(&b.0.pos.distance(yo.pos)));
                objetivo.0 = cerca.map(|(a, _)| a.id);
                decir(&serde_json::json!({
                    "atacar": cerca.map(|(a, c)| (a.id, catalogos.monstruos.de(c.numero).map(|m| m.nombre("es").to_owned()), a.casilla())),
                }));
            }
            _ => {}
        }
    }
}
