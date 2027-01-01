//! Pelear: elegir un objetivo, acercarse, golpear, y ver los danos y las muertes.

use crate::{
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
#[derive(Component)]
pub struct Muerto(Timer);

/// Un numero que sube sobre quien recibe un golpe.
#[derive(Component)]
struct Dano {
    lugar: Vec3,
    edad: f32,
}

pub struct CombatePlugin;

impl Plugin for CombatePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Ficha>().init_resource::<Objetivo>().init_resource::<Hablado>().add_systems(
            Update,
            (recibir, atacar, retirar, subir_danos, ordenes).chain().run_if(resource_exists::<Red>).run_if(resource_exists::<Terreno>),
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

/// El golpe que toca y su velocidad, segun las armas.
fn golpe(a: &Aspecto, segura: bool, cuenta: usize, velocidad: u16, objetos: &Objetos) -> (usize, f32) {
    let extra = f32::from(velocidad) * 0.004;
    let [derecha, izquierda] = a.armas;
    let tipo = |p: Option<mu_red::Puesto>| p.map_or(Arma::Otra, |p| objetos.arma(p.grupo, p.numero));
    let (d, i) = (tipo(derecha), tipo(izquierda));
    let cuerpo_a_cuerpo = |t| matches!(t, Arma::Sword | Arma::Axe | Arma::Mace | Arma::Glove);
    let dos_manos = derecha.is_some_and(|p| objetos.objeto(p.grupo, p.numero).is_some_and(|o| o.dos_manos));
    let (arco, ballesta) = (i == Arma::Bow, d == Arma::Crossbow);
    let monta = |n| !segura && a.mascota.is_some_and(|m| (m.grupo, m.numero) == (13, n));
    let senor = crate::vestuario::clase(a.clase).0 == crate::vestuario::Clase::Senor;
    let (accion, base) = if monta(37) {
        let accion = match (derecha.is_some(), izquierda.is_some()) {
            _ if senor => FENRIR_ATTACK_DARKLORD_SWORD,
            _ if d == Arma::Spear => FENRIR_ATTACK_SPEAR,
            _ if arco => FENRIR_ATTACK_BOW,
            _ if ballesta => FENRIR_ATTACK_CROSSBOW,
            (true, true) => FENRIR_ATTACK_TWO_SWORD,
            (false, false) => FENRIR_ATTACK,
            _ => FENRIR_ATTACK_ONE_SWORD,
        };
        (accion, 0.25)
    } else if monta(4) {
        (ATTACK_RIDE_HORSE_SWORD, 0.25)
    } else if monta(2) || monta(3) {
        match () {
            _ if arco => (ATTACK_RIDE_BOW, 0.3),
            _ if ballesta => (ATTACK_RIDE_CROSSBOW, 0.3),
            _ if d == Arma::Spear => (ATTACK_RIDE_SPEAR, 0.25),
            _ if dos_manos => (ATTACK_RIDE_TWO_HAND_SWORD, 0.25),
            _ => (ATTACK_RIDE_SWORD, 0.25),
        }
    } else if cuerpo_a_cuerpo(d) && !dos_manos {
        let lista = if cuerpo_a_cuerpo(i) {
            [ATTACK_SWORD_RIGHT1, ATTACK_SWORD_LEFT1, ATTACK_SWORD_RIGHT2, ATTACK_SWORD_LEFT2]
        } else {
            [ATTACK_SWORD_RIGHT1, ATTACK_SWORD_RIGHT2, ATTACK_SWORD_RIGHT1, ATTACK_SWORD_RIGHT2]
        };
        (lista.get(cuenta % 4).copied().unwrap_or(ATTACK_SWORD_RIGHT1), 0.25)
    } else if cuerpo_a_cuerpo(d) {
        let alta = derecha.is_some_and(|p| p.grupo == 0 && matches!(p.numero, 21 | 23 | 25 | 31));
        (if alta { ATTACK_TWO_HAND_SWORD_TWO } else { ATTACK_TWO_HAND_SWORD1 + cuenta % 3 }, 0.25)
    } else if cuerpo_a_cuerpo(i) {
        (ATTACK_SWORD_LEFT1 + cuenta % 2, 0.25)
    } else if d == Arma::Staff {
        (if dos_manos { SKILL_WEAPON1 } else { ATTACK_SWORD_RIGHT1 } + cuenta % 2, 0.25)
    } else if d == Arma::Spear {
        let lanza = derecha.is_some_and(|p| matches!(p.numero, 1 | 2));
        (if lanza { ATTACK_SPEAR1 } else { ATTACK_SCYTHE1 + cuenta % 3 }, 0.25)
    } else if arco {
        (if a.alas.is_some() { ATTACK_FLY_BOW } else { ATTACK_BOW }, 0.3)
    } else if ballesta {
        (if a.alas.is_some() { ATTACK_FLY_CROSSBOW } else { ATTACK_CROSSBOW }, 0.3)
    } else {
        (ATTACK_FIST, 0.6)
    };
    (accion, (base + extra) * CUADROS)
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
    ficha: Res<Ficha>,
    mut objetivo: ResMut<Objetivo>,
    mut heroe: Query<(Entity, &mut Actor, &Jugador, &mut Gesto, Option<&mut Huesos>), With<Heroe>>,
    otros: Query<&Actor, (Without<Heroe>, Without<Muerto>)>,
    mut espera: Local<f32>,
    mut cuenta: Local<usize>,
    mut andar: MessageWriter<Andar>,
) {
    *espera -= tiempo.delta_secs();
    let Some(id) = objetivo.0 else { return };
    let Some(otro) = red.actor(id).and_then(|e| otros.get(e).ok()) else {
        objetivo.0 = None;
        return;
    };
    let Ok((e, mut yo, jugador, mut gesto, huesos)) = heroe.single_mut() else { return };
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
    if *espera > 0.0 {
        return;
    }
    let hacia = otro.pos - yo.pos;
    yo.camino.clear();
    yo.giro = hacia.x.atan2(-hacia.y).to_degrees();
    let (accion, velocidad) = golpe(&jugador.aspecto, yo.estado.segura, *cuenta, ficha.velocidad, &catalogos.objetos);
    let claves = huesos.as_ref().map_or(6.0, |h| h.claves(accion));
    golpear(&mut commands, e, &mut gesto, huesos.map(Mut::into_inner), accion, velocidad);
    *cuenta += 1;
    *espera = (claves / velocidad).clamp(0.12, 2.0);
    let direccion = ((yo.giro + 22.5).rem_euclid(360.0) / 45.0 + 1.0) as u8 % 8;
    red.enviar(envio::hit_request(id, GOLPE, direccion));
}

fn estadisticas(mut recibidos: MessageReader<Recibido>, red: Res<Red>, mut f: ResMut<Ficha>) {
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
        } else if let Some(d) = juego::InventoryMoneyUpdate::leer(m) {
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
    mut cuenta: Local<usize>,
) {
    for Recibido(m) in recibidos.read() {
        if let Some(h) = juego::ObjectHitExtended::leer(m) {
            let id = h.object_id() & 0x7FFF;
            let Some((_, t, ..)) = red.actor(id).and_then(|e| actores.get(e).ok()) else { continue };
            let total = h.health_damage() + h.shield_damage();
            let color = match h.kind() {
                _ if total == 0 => Color::srgb(0.7, 0.7, 0.7),
                _ if id == red.yo() => Color::srgb(1.0, 0.25, 0.2),
                1 => Color::srgb(0.2, 1.0, 1.0),
                2 => Color::srgb(0.4, 1.0, 0.5),
                3 => Color::srgb(0.3, 0.6, 1.0),
                4 => Color::srgb(1.0, 0.6, 1.0),
                5 => Color::srgb(0.1, 0.7, 0.2),
                _ => Color::srgb(1.0, 0.6, 0.1),
            };
            let texto = if total == 0 { "fallo".to_owned() } else { total.to_string() };
            commands.spawn((
                Dano { lugar: t.translation() + Vec3::Y * 1.9, edad: 0.0 },
                crate::ventanas::letra(texto, 11.0, color),
                Node { position_type: PositionType::Absolute, ..default() },
                Pickable::IGNORE,
            ));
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
                commands.entity(e).try_insert(Muerto(Timer::from_seconds(3.0, TimerMode::Once)));
            }
        } else if let Some(s) = juego::ObjectAnimation::leer(m) {
            let id = s.object_id() & 0x7FFF;
            if id == red.yo() {
                continue;
            }
            let Some(e) = red.actor(id) else { continue };
            let Ok((mut a, _, mut g, h, jugador, criatura)) = actores.get_mut(e) else { continue };
            a.giro = crate::actores::giro_de(s.direction());
            if s.animation() != GOLPE {
                continue;
            }
            *cuenta += 1;
            let (accion, velocidad) = match (jugador, criatura.and_then(|c| catalogos.monstruos.de(c.numero))) {
                (Some(j), _) => golpe(&j.aspecto, a.estado.segura, *cuenta, 60, &catalogos.objetos),
                (_, Some(m)) if m.cuerpo == Cuerpo::Jugador => (ATTACK_SWORD_RIGHT1 + *cuenta % 2, 0.35 * CUADROS),
                (_, Some(m)) => {
                    let n = if *cuenta % 3 == 0 { 3 } else { 4 };
                    (n, m.velocidad(n) * CUADROS)
                }
                _ => continue,
            };
            golpear(&mut commands, e, &mut g, h.map(Mut::into_inner), accion, velocidad);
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

fn subir_danos(
    mut commands: Commands,
    tiempo: Res<Time>,
    escala: Res<UiScale>,
    camara: Single<(&Camera, &GlobalTransform), With<crate::camara::CamaraMapa>>,
    mut danos: Query<(Entity, &mut Dano, &mut Node, &mut TextColor)>,
) {
    for (e, mut d, mut n, mut c) in &mut danos {
        d.edad += tiempo.delta_secs();
        if d.edad > 1.1 {
            commands.entity(e).try_despawn();
            continue;
        }
        if let Ok(p) = camara.0.world_to_viewport(camara.1, d.lugar + Vec3::Y * d.edad * 0.9) {
            n.left = px(p.x / escala.0 - 8.0);
            n.top = px(p.y / escala.0);
        }
        c.0.set_alpha((1.4 - d.edad).clamp(0.0, 1.0));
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
