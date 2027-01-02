//! Quien entra en la vista aparece poco a poco, y los cadaveres se hunden y se desvanecen (`Alpha`, `DeadCharacter`).

use crate::{
    actores::{Actor, Heroe, Jugador, Nuevo},
    combate::Muerto,
    efectos::{Sueltos, en_mu},
    ejes::U,
    figuras::{Huesos, Velo},
    mapas::Llegada,
};
use bevy::prelude::*;
use mu_datos::guiones::{De, NaceEfecto, guiones};

/// Lo que tarda un cadaver en empezar a irse, y en irse del todo.
pub const ESPERA: f32 = 2.0;
pub const SE_VA: f32 = 2.0;

/// Cuanto se ve ya de alguien que aparece.
#[derive(Component)]
struct Aparece(f32);

pub struct NieblasPlugin;

impl Plugin for NieblasPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (estrenar, aparecer).chain()).add_systems(PostUpdate, hundir.before(TransformSystems::Propagate));
    }
}

/// Solo quien nace o llega de otro sitio, no quien entra andando en la vista; los jugadores, ademas, dentro de un circulo.
fn estrenar(
    mut commands: Commands,
    nuevos: Query<(Entity, &Actor, &GlobalTransform, Has<Jugador>), Changed<Nuevo>>,
    heroe: Query<(Entity, &Actor, &GlobalTransform), (With<Heroe>, With<Huesos>)>,
    mut llegadas: MessageReader<Llegada>,
    mut llega: Local<bool>,
    mut sueltos: ResMut<Sueltos>,
) {
    *llega |= llegadas.read().last().is_some();
    let yo = heroe.iter().next().filter(|_| std::mem::take(&mut *llega)).map(|(e, a, t)| (e, a, t, true));
    for (e, a, t, jugador) in nuevos.iter().chain(yo) {
        commands.entity(e).try_insert((Aparece(0.0), Velo::Niebla(0.0)));
        if jugador {
            let n = NaceEfecto { tipo: guiones().tipos.llegada, sub: 0, pos: en_mu(t.translation()), angulo: [0.0, 0.0, a.giro], luz: [1.0; 3], escala: 0.0, de: De::Yo, clave: -1.0, indice: 0, clase: 0, blanco: -1 };
            sueltos.efectos.push((n, Some(e)));
        }
    }
}

/// Cada fotograma del original cubre la decima parte de lo que falta.
fn aparecer(mut commands: Commands, tiempo: Res<Time>, mut nuevos: Query<(Entity, &mut Aparece), (With<Huesos>, Without<Muerto>)>) {
    for (e, mut a) in &mut nuevos {
        a.0 += (1.0 - a.0) * (1.0 - 0.9f32.powf(tiempo.delta_secs() * 25.0));
        if a.0 > 0.98 {
            commands.entity(e).try_remove::<(Aparece, Velo)>();
        } else {
            commands.entity(e).try_insert(Velo::Niebla(a.0));
        }
    }
}

fn hundir(mut commands: Commands, mut muertos: Query<(Entity, &Muerto, &mut Transform)>) {
    for (e, m, mut t) in &mut muertos {
        let lleva = m.0.elapsed_secs() - ESPERA;
        if lleva > 0.0 {
            t.translation.y -= lleva * 10.0 * U;
            commands.entity(e).try_insert(Velo::Niebla((1.0 - lleva / SE_VA).max(0.0)));
        }
    }
}
