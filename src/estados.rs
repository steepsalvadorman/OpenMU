//! La tira con las mejoras y los males que lleva el heroe.

use crate::{
    ayuda::Ayuda,
    guion::{Orden, decir},
    dialogos::{Accion, Dialogos},
    idioma::{codigo, di, frase},
    mundo::{Fase, Recibido, Red},
    pantallas::{Abierta, Suceso},
};
use bevy::prelude::*;
use mu_datos::estados::{Estados, recorte};
use mu_red::paquetes::{envio, juego};
use mu_rml::Valor;
use std::collections::BTreeMap;

/// Con menos de estos segundos se ve la cuenta atras.
const CUENTA: f32 = 60.0;

#[derive(Resource)]
struct Catalogo(Estados);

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
        let c = Estados::cargar(&app.world().resource::<crate::Datos>().0).unwrap_or_else(|e| {
            error!("{e}");
            Estados::default()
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
            .add_systems(Update, (ordenes, pintar, atender.run_if(resource_exists::<Red>)).chain().after(recibir).run_if(in_state(Fase::Mundo)));
    }
}

fn recibir(mut recibidos: MessageReader<Recibido>, mut a: ResMut<Activos>, red: Res<Red>, tiempo: Res<Time>) {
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
