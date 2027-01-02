//! Hacia donde mira cada uno: el heroe sigue al raton, primero con la cabeza y despues con el cuerpo (`MoveHero` y
//! `SnapToCursor`), y los demas vuelven la cabeza de vez en cuando (`MoveHead`).

use crate::{
    actores::{Actor, Criatura, Estados, Heroe, RatonEnVentana},
    figuras::{Gesto, Huesos},
    mundo::{Fase, Red},
};
use bevy::{prelude::*, window::PrimaryWindow};
use mu_red::paquetes::envio;

/// Lo que tiene vuelta la cabeza, hacia un lado y hacia arriba, y hasta donde va, en grados.
#[derive(Component, Default)]
pub struct Cabeza {
    pub ahora: [f32; 2],
    meta: [f32; 2],
}

/// Endurecido, aturdido, dormido y las tres mejoras del grupo dejan quieta la cabeza.
const QUIETOS: [u8; 9] = [57, 61, 72, 129, 130, 131, 153, 154, 155];
const ATURDIDOS: [u8; 2] = [61, 72];
/// El giro de la camara del original.
const CAMARA: f32 = -45.0;
/// Cada cuantos fotogramas se gira el cuerpo hacia el raton.
const ESPERA: f32 = 40.0;
const DE_PIE: u8 = 122;

/// Como `CreateAngle`: hacia donde queda un punto de la pantalla desde otro.
fn hacia(x: f32, y: f32) -> f32 {
    if x.abs() < f32::EPSILON && y.abs() < f32::EPSILON { 0.0 } else { x.atan2(-y).to_degrees().rem_euclid(360.0) }
}

pub fn direccion(giro: f32) -> u8 {
    ((giro + 22.5).rem_euclid(360.0) / 45.0 + 1.0) as u8 % 8
}

fn mirar(
    mut commands: Commands,
    tiempo: Res<Time>,
    (ventana, encima, red): (Single<&Window, With<PrimaryWindow>>, Res<RatonEnVentana>, Option<Res<Red>>),
    mut todos: Query<(Entity, &mut Actor, &Gesto, Option<&mut Cabeza>, Option<&Estados>, Has<Criatura>, Has<Heroe>), With<Huesos>>,
    mut parado: Local<f32>,
    mut semilla: Local<u32>,
) {
    let paso = (tiempo.delta_secs() * 25.0).clamp(0.0, 1.0);
    let mut azar = || {
        *semilla = semilla.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (*semilla >> 8) as f32 / (1 << 24) as f32
    };
    for (e, mut actor, gesto, cabeza, estados, criatura, heroe) in &mut todos {
        let Some(mut cabeza) = cabeza else {
            commands.entity(e).try_insert(Cabeza::default());
            continue;
        };
        let lleva = |l: &[u8]| estados.is_some_and(|s| l.iter().any(|n| s.0.contains(n)));
        if heroe && let Some(p) = ventana.cursor_position().filter(|_| !lleva(&ATURDIDOS)) {
            // El heroe esta siempre en el mismo punto de una pantalla de 480 de alto.
            let (x, y) = ((p.x - ventana.width() / 2.0) * 480.0 / ventana.height(), p.y * 480.0 / ventana.height());
            let lado = (actor.giro + hacia(x, y - 180.0) + CAMARA).rem_euclid(360.0).clamp(120.0, 240.0);
            cabeza.meta = [(lado + 180.0) % 360.0, (180.0 - y.min(480.0)) * 0.05];
            let quieto = gesto.repite && actor.camino.is_empty() && !actor.posa && !encima.0;
            *parado = if actor.camino.is_empty() { *parado + paso } else { 0.0 };
            if *parado >= ESPERA && quieto {
                *parado = 0.0;
                let giro = -(hacia(-x, 180.0 - y) + CAMARA).rem_euclid(360.0) + 360.0;
                if direccion(giro) != direccion(actor.giro) {
                    actor.giro = giro;
                    if let Some(red) = &red {
                        red.enviar(envio::animation_request(direccion(giro), DE_PIE));
                    }
                }
            }
        } else if heroe {
            cabeza.meta = [0.0; 2];
        } else if criatura && gesto.accion != 0 {
            cabeza.meta = [0.0; 2];
        } else if azar() < paso / 32.0 {
            cabeza.meta = [azar() * 127.0 - 64.0, azar() * if criatura { 47.0 } else { 31.0 } - 16.0];
        }
        if lleva(&QUIETOS) {
            continue;
        }
        let cuanto = 1.0 - 0.8_f32.powf(paso);
        let (ahora, meta) = (cabeza.ahora, cabeza.meta);
        cabeza.ahora = std::array::from_fn(|i| {
            let (a, m) = (ahora.get(i).copied().unwrap_or(0.0), meta.get(i).copied().unwrap_or(0.0));
            a + ((m - a + 180.0).rem_euclid(360.0) - 180.0) * cuanto
        });
    }
}

pub struct CabezasPlugin;

impl Plugin for CabezasPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, mirar.run_if(in_state(Fase::Mundo)));
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::indexing_slicing)]
mod pruebas {
    use super::*;

    #[test]
    fn las_ocho_direcciones() {
        for d in 0..8 {
            assert_eq!(direccion(crate::actores::giro_de(d)), d);
        }
        // Un raton justo debajo del heroe queda hacia la camara.
        assert!((hacia(0.0, 10.0) - 180.0).abs() < 0.01);
    }
}
