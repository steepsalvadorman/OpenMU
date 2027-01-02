//! La tira con las mejoras y los males que lleva el heroe.

use crate::{
    actores::{Criatura, Estados, Heroe},
    figuras::{Colgante, Velo},
    ayuda::Ayuda,
    guion::{Orden, decir},
    dialogos::{Accion, Dialogos},
    efectos::Sueltos,
    mapas::Llegada,
    idioma::{codigo, di, frase},
    mundo::{Fase, Recibido, Red},
    pantallas::{Abierta, Suceso},
};
use bevy::{mesh::MeshTag, prelude::*};
use mu_datos::estados::{Estados as Tabla, recorte};
use mu_red::paquetes::{envio, juego};
use mu_rml::Valor;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Con menos de estos segundos se ve la cuenta atras.
const CUENTA: f32 = 60.0;

#[derive(Resource)]
struct Catalogo(Tabla);

/// Cada estado del heroe: cuando acaba y cuanto duraba. Algunos no se acaban solos.
#[derive(Resource, Default)]
pub struct Activos(BTreeMap<u8, Option<(f32, f32)>>);

impl Activos {
    pub fn tiene(&self, cual: u8) -> bool {
        self.0.contains_key(&cual)
    }
}

#[derive(Component)]
struct Tira;

pub struct EstadosPlugin;

impl Plugin for EstadosPlugin {
    fn build(&self, app: &mut App) {
        let c = Tabla::cargar(&app.world().resource::<crate::Datos>().0).unwrap_or_else(|e| {
            error!("{e}");
            Tabla::default()
        });
        app.insert_resource(Catalogo(c))
            .init_resource::<Activos>()
            .add_systems(OnEnter(Fase::Mundo), |mut commands: Commands| {
                commands.spawn((
                    Tira,
                    DespawnOnExit(Fase::Mundo),
                    Abierta { nombre: "buff_strip", datos: Valor::Nulo },
                    Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: percent(100), height: px(90), ..default() },
                    Pickable::IGNORE,
                ));
            })
            .add_systems(OnExit(Fase::Mundo), |mut a: ResMut<Activos>| a.0.clear())
            // Llegan antes que el mapa.
            .add_systems(Update, recibir.run_if(resource_exists::<Red>))
            .add_systems(Update, (ordenes, avisar, pintar, tenir, atender.run_if(resource_exists::<Red>)).chain().after(recibir).run_if(in_state(Fase::Mundo)));
    }
}

/// La luz con que se dibuja un monstruo envenenado o helado (`TintByDebuffs`), y si se vuelve a dibujar encima
/// (`DrawDebuffPass`), como lo lee `cuerpo.wesl`.
fn tinte(e: &Estados) -> u32 {
    const DOBLE: u32 = 1 << 24;
    let tiene = |n: u8| e.0.contains(&n);
    let color = |r: u32, g: u32, b: u32| r | g << 8 | b << 16;
    match (tiene(crate::hud::VENENO), tiene(HIELO), tiene(DESTRUCCION)) {
        (true, true, _) => color(77, 255, 204) | DOBLE,
        (true, false, golpe) => color(77, 255, 128) | if golpe { DOBLE } else { 0 },
        (_, true, _) | (_, _, true) => color(77, 128, 255) | DOBLE,
        _ => 0,
    }
}

/// Con toda la luz, mire hacia donde mire.
const PLENO: u32 = 1 << 25;
const HIELO: u8 = 56;
const DESTRUCCION: u8 = 86;

/// Desde aqui, la fama es de asesino y sus armas se ven rojas.
const ASESINO: u8 = 6;
const ROJO: u32 = 255 | 26 << 8 | 26 << 16;

/// Tine las mallas de los monstruos con males, y lo que llevan en las manos los asesinos; lo que se monta despues, tambien.
fn tenir(
    mut commands: Commands,
    (catalogos, ficha): (Res<crate::actores::Catalogos>, Res<crate::combate::Ficha>),
    actores: Query<(Entity, &Estados, Option<&Criatura>, Option<&crate::nombres::Fama>, Has<Heroe>), Without<Velo>>,
    hijos: Query<&Children>,
    (cuelgan, padres): (Query<(), With<Colgante>>, Query<&ChildOf>),
    mallas: Query<Option<&MeshTag>, With<Mesh3d>>,
    mut tenidos: Local<HashSet<Entity>>,
) {
    for (e, estados, c, fama, heroe) in &actores {
        let m = c.and_then(|c| catalogos.monstruos.de(c.numero));
        // Los que llevan el cuerpo de un jugador no se tinen.
        let cuerpo = match m.filter(|m| m.cuerpo != mu_datos::monstruos::Cuerpo::Jugador) {
            None => 0,
            Some(m) => match tinte(estados) {
                0 if m.pleno => PLENO,
                t => t,
            },
        };
        let fama = if heroe { ficha.estado } else { fama.map_or(0, |f| f.0) };
        let manos = if fama >= ASESINO || m.is_some_and(|m| m.asesino) {
            ROJO
        } else if m.is_some_and(|m| m.pleno) {
            PLENO
        } else {
            0
        };
        if cuerpo | manos == 0 {
            if !tenidos.remove(&e) {
                continue;
            }
        } else {
            tenidos.insert(e);
        }
        for h in hijos.iter_descendants(e) {
            let Ok(ahora) = mallas.get(h) else { continue };
            let t = if padres.iter_ancestors(h).take_while(|p| *p != e).any(|p| cuelgan.contains(p)) { manos } else { cuerpo };
            if ahora.map_or(0, |m| m.value) != t {
                commands.entity(h).insert(MeshTag::new(t));
            }
        }
    }
    tenidos.retain(|e| actores.contains(*e));
}

fn recibir(mut recibidos: MessageReader<Recibido>, mut a: ResMut<Activos>, mut todos: Query<&mut Estados>, red: Res<Red>, tiempo: Res<Time>, mut sueltos: ResMut<Sueltos>) {
    for Recibido(m) in recibidos.read() {
        let ahora = tiempo.elapsed_secs();
        // El largo solo se usa para uno mismo, y trae el tiempo.
        let (quien, cual, activo, dura) = if let Some(e) = juego::MagicEffectStatusExtended::leer(m) {
            (e.player_id(), e.effect_id(), e.is_active(), e.remaining_seconds())
        } else if let Some(e) = juego::MagicEffectStatus::leer(m) {
            (e.player_id(), e.effect_id(), e.is_active(), 0)
        } else {
            continue;
        };
        if let Some((quien_es, mut e)) = red.actor(quien & 0x7FFF).and_then(|e| Some((e, todos.get_mut(e).ok()?))) {
            if activo {
                // Ponerse otra vez una que ya se lleva vuelve a empezarla.
                if !e.0.insert(cual) {
                    sueltos.mejoras.push((quien_es, cual, true));
                }
            } else {
                e.0.remove(&cual);
            }
        }
        if quien & 0x7FFF != red.yo() {
            continue;
        }
        if activo {
            // Mas de un dia es para siempre.
            let dura = (1..86_400).contains(&dura).then_some((ahora + dura as f32, dura as f32));
            a.0.insert(cual, dura);
        } else {
            a.0.remove(&cual);
        }
    }
}

/// Avisa de lo que cada uno se pone y se quita. Al llegar a un mapa, todo es nuevo.
fn avisar(mut llegadas: MessageReader<Llegada>, cambian: Query<(Entity, Ref<Estados>)>, mut antes: Local<HashMap<Entity, BTreeSet<u8>>>, mut sueltos: ResMut<Sueltos>) {
    if llegadas.read().last().is_some() {
        antes.clear();
    }
    antes.retain(|e, _| cambian.contains(*e));
    for (e, ahora) in &cambian {
        if !ahora.is_changed() && antes.contains_key(&e) {
            continue;
        }
        let antes = antes.entry(e).or_default();
        sueltos.mejoras.extend(antes.difference(&ahora.0).map(|n| (e, *n, false)).chain(ahora.0.difference(antes).map(|n| (e, *n, true))));
        antes.clone_from(&ahora.0);
    }
}

/// `estados` cuenta los que hay.
fn ordenes(mut recibidas: MessageReader<Orden>, a: Res<Activos>, c: Res<Catalogo>) {
    for _ in recibidas.read().filter(|o| o.nombre == "estados") {
        decir(&serde_json::json!(a.0.iter().map(|(n, t)| (n, c.0.de(*n).map(|e| (e.nombre("es"), e.hidden)), t)).collect::<Vec<_>>()));
    }
}

/// Los que se ven, en su orden: primero las mejoras.
fn orden<'a>(a: &'a Activos, c: &'a Catalogo) -> impl Iterator<Item = (u8, Option<(f32, f32)>)> + 'a {
    let de = move |malo: bool| a.0.iter().filter(move |(n, _)| c.0.de(**n).is_some_and(|e| !e.hidden && e.malo() == malo)).map(|(n, t)| (*n, *t));
    de(false).chain(de(true))
}

fn pintar(a: Res<Activos>, c: Res<Catalogo>, tiempo: Res<Time>, mut tira: Query<&mut Abierta, With<Tira>>) {
    let Ok(mut tira) = tira.single_mut() else { return };
    let ahora = tiempo.elapsed_secs();
    let filas = orden(&a, &c).map(|(n, t)| {
        let t = t.filter(|_| c.0.de(n).is_some_and(|e| e.show_time)).map(|(fin, total)| ((fin - ahora).max(0.0), total)).filter(|t| t.0 > 0.0);
        Valor::mapa([
            ("decorator", Valor::from(format!("image({})", recorte(n)))),
            ("countdown", t.filter(|t| t.0 <= CUENTA).map_or(String::new(), |t| format!("{:.0}", t.0.ceil())).into()),
            ("has_bar", t.is_some().into()),
            ("bar_width", t.map_or(String::new(), |t| format!("{:.0}%", (t.0 / t.1 * 100.0).ceil())).into()),
            ("debuff", c.0.de(n).is_some_and(|e| e.malo()).into()),
        ])
    });
    // Solo cambia cuando cambia un dibujo, un tanto por ciento o un segundo.
    let datos = Valor::mapa([("--world-left", Valor::from("0px")), ("--world-right", "640px".into()), ("buffs", filas.collect::<Vec<_>>().into())]);
    if tira.datos != datos {
        tira.datos = datos;
    }
}

/// Su nombre al pasar por encima, y quitarselo al pulsar los que se dejan.
fn atender(mut sucesos: MessageReader<Suceso>, a: Res<Activos>, c: Res<Catalogo>, red: Res<Red>, tiempo: Res<Time>, mut ayuda: ResMut<Ayuda>, mut dialogos: ResMut<Dialogos>) {
    for s in sucesos.read().filter(|s| s.pantalla == "buff_strip") {
        let i = s.argumentos.first().map_or(0, |x| x.numero() as usize);
        let cual = orden(&a, &c).nth(i).and_then(|(n, t)| Some((c.0.de(n)?, t)));
        match (s.nombre.as_str(), cual) {
            ("buff_hover", Some((e, t))) => {
                let mut l = vec![e.nombre(codigo()).to_owned(), e.descripcion(codigo()).to_owned()];
                if let Some((fin, _)) = t.filter(|_| e.show_time) {
                    let s = (fin - tiempo.elapsed_secs()).max(0.0) as u32;
                    l.push(if s >= 60 { frase!("Quedan {} min", "{} min left", s.div_ceil(60)) } else { frase!("Quedan {s} s", "{s} s left") });
                }
                l.retain(|t| !t.is_empty());
                ayuda.poner(l.join("\n"));
            }
            ("buff_leave", _) => ayuda.quitar(),
            ("buff_cancel", Some((e, _))) => {
                if let Some(h) = e.cancel_skill.filter(|h| *h > 0) {
                    dialogos.preguntar(vec![e.nombre(codigo()).to_owned(), di("¿Quitártelo?", "Remove it?").into()], Accion::Enviar(envio::magic_effect_cancel_request(h, red.yo())), Accion::Nada);
                }
            }
            _ => {}
        }
    }
}
