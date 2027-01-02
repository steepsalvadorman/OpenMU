//! Cuanta vida le queda a los monstruos: la barra de arriba del que se senala, y con F8 una sobre cada uno (`DrawHealthBar`).

use crate::{
    actores::{Actor, Criatura},
    combate::{Muerto, Salud},
    ejes::U,
    iconos::Dibujo,
    mapas::Terreno,
    mundo::Fase,
    nombres::{Que, Senalado},
};
use bevy::prelude::*;
use std::collections::HashMap;

/// El alto de la barra, lo que mide su via a escala uno, y el hueco entre dos tramos.
const ALTO: f32 = 5.0;
const VIA: f32 = 80.0;
const HUECO: f32 = 1.0;
const MARGEN: f32 = 2.0;
/// La de arriba, y las que van sobre cada uno: sus tramos y su escala.
const DE_ARRIBA: (usize, f32) = (20, 1.0);
const DE_CADA_UNO: (usize, f32) = (8, 3.0 / 7.0);
/// Donde va la de arriba, y cuanto sobresale de la cabeza la de cada uno, en metros.
const ARRIBA: Vec2 = Vec2::new(320.0, 15.0);
const SOBRE: f32 = 0.6;

/// Si se ven todas.
#[derive(Resource, Default)]
struct Todas(bool);

/// La barra de alguien: de quien es, y si es la de arriba.
#[derive(Component)]
struct Barra(Entity, bool);

/// Un tramo lleno, y su numero.
#[derive(Component)]
struct Tramo(usize);

#[derive(Resource)]
struct Tintas([Handle<Dibujo>; 3]);

pub struct VidasPlugin;

impl Plugin for VidasPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Todas>()
            .add_systems(Startup, |mut commands: Commands, mut d: ResMut<Assets<Dibujo>>| {
                // Todas se suman a lo que tienen detras: el fondo, la via y los tramos llenos.
                let tinta = [[0.2, 0.0, 0.0], [0.196, 0.039, 0.0], [0.98, 0.039, 0.0]].map(|c| d.add(Dibujo::luz(Handle::default(), c)));
                commands.insert_resource(Tintas(tinta));
            })
            .add_systems(Update, |t: Res<ButtonInput<KeyCode>>, mut v: ResMut<Todas>| if t.just_pressed(KeyCode::F8) { v.0 = !v.0 })
            .add_systems(PostUpdate, pintar.after(TransformSystems::Propagate).before(bevy::ui::UiSystems::Layout).run_if(in_state(Fase::Mundo)).run_if(resource_exists::<Terreno>));
    }
}

/// Un nodo suelto de la barra.
fn trozo(x: f32, y: f32, ancho: f32, alto: f32) -> Node {
    Node { position_type: PositionType::Absolute, left: px(x), top: px(y), width: px(ancho), height: px(alto), ..default() }
}

fn ancho(escala: f32) -> f32 {
    (VIA + 2.0 * (MARGEN - HUECO)) * escala
}

fn nacer(commands: &mut Commands, t: &Tintas, quien: Entity, de_arriba: bool) {
    let (tramos, e) = if de_arriba { DE_ARRIBA } else { DE_CADA_UNO };
    let (total, via, paso) = (ancho(e), (VIA - 2.0 * HUECO) * e, VIA * e / tramos as f32);
    let [fondo, hueco, lleno] = &t.0;
    commands.spawn((Barra(quien, de_arriba), DespawnOnExit(Fase::Mundo), Node { position_type: PositionType::Absolute, width: px(total), height: px(ALTO), ..default() }, GlobalZIndex(-2), Visibility::Hidden, Pickable::IGNORE)).with_children(|p| {
        p.spawn((trozo(1.0, 1.0, total, ALTO), BackgroundColor(Color::BLACK.with_alpha(0.5)), Pickable::IGNORE));
        p.spawn((trozo(0.0, 0.0, total, ALTO), MaterialNode(fondo.clone()), Pickable::IGNORE));
        p.spawn((trozo(MARGEN * e, MARGEN, via, 1.0), MaterialNode(hueco.clone()), Pickable::IGNORE));
        for i in 0..tramos {
            p.spawn((Tramo(i), trozo(MARGEN * e + i as f32 * paso, MARGEN, paso - HUECO * e, 2.0), MaterialNode(lleno.clone()), Pickable::IGNORE));
        }
    });
}

fn pintar(
    mut commands: Commands,
    (todas, senalado, tintas, escala): (Res<Todas>, Res<Senalado>, Res<Tintas>, Res<UiScale>),
    camara: Single<(&Camera, &GlobalTransform), With<crate::camara::CamaraMapa>>,
    catalogos: Res<crate::actores::Catalogos>,
    monstruos: Query<(Entity, &GlobalTransform, &Criatura, &InheritedVisibility, Option<&Salud>), (With<Actor>, Without<Muerto>)>,
    mut barras: Query<(Entity, &Barra, &mut Node, &mut Visibility, &Children), Without<Tramo>>,
    mut tramos: Query<(&Tramo, &mut Visibility), Without<Barra>>,
) {
    let de_arriba = senalado.0.filter(|s| s.1 == Que::Monstruo).map(|s| s.0);
    let mut faltan: HashMap<(Entity, bool), (Vec2, f32)> = HashMap::new();
    for (e, lugar, c, visto, salud) in &monstruos {
        let vida = salud.map_or(1.0, |s| s.0);
        if Some(e) == de_arriba && vida > 0.0 {
            faltan.insert((e, true), (ARRIBA, vida));
        }
        let Some(m) = catalogos.monstruos.de(c.numero).filter(|m| todas.0 && visto.get() && m.clase == mu_datos::monstruos::Clase::Monster) else { continue };
        let cima = lugar.translation() + Vec3::Y * (m.caja * U + SOBRE);
        if let Ok(p) = camara.0.world_to_viewport(camara.1, cima) {
            faltan.insert((e, false), (p / escala.0, vida));
        }
    }
    for (e, b, mut n, mut v, hijos) in &mut barras {
        let Some((p, vida)) = faltan.remove(&(b.0, b.1)) else {
            commands.entity(e).try_despawn();
            continue;
        };
        let (cuantos, ancha) = if b.1 { DE_ARRIBA } else { DE_CADA_UNO };
        (n.left, n.top) = (px((p.x - ancho(ancha) / 2.0).round()), px(p.y.round()));
        v.set_if_neq(Visibility::Inherited);
        let llenos = (vida * cuantos as f32) as usize;
        for h in hijos {
            if let Ok((t, mut v)) = tramos.get_mut(*h) {
                v.set_if_neq(if t.0 < llenos { Visibility::Inherited } else { Visibility::Hidden });
            }
        }
    }
    for (e, de_arriba) in faltan.into_keys() {
        nacer(&mut commands, &tintas, e, de_arriba);
    }
}
