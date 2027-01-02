//! Lo que hay tirado en el suelo: cae dando un salto y girando, las armas quedan algo levantadas, el zen es un monton de
//! monedas y todo destella de vez en cuando (`CreateItemDrop`, `MoveItems`, `RenderZen`).

use crate::{
    bolsa::{EnSuelo, lustre},
    efectos::{Sueltos, en_mu},
    ejes::{U, pos, rot},
    figuras::{Figurante, Gesto, Sombra},
    mapas::{LuzSuelo, Terreno},
    vestuario::JUGADOR,
};
use bevy::{mesh::MeshTag, prelude::*};
use mu_datos::{guiones::{De, Nace, guiones}, mapa::CASILLA, objetos::Objetos};

/// Lo que se levantan del suelo todas las cosas, y ademas las armas.
const ALTO: f32 = 30.0;
const ARMAS: f32 = 40.0;
/// Lo que se ilumina cada cosa ademas de la luz del suelo.
const LUZ: f32 = 0.3;
const ICARO: u8 = 10;

/// Como cae algo, en unidades del MU y fotogramas de los del original.
#[derive(Component)]
pub struct Caida {
    lugar: Vec3,
    sube: f32,
    /// Sobre el suelo, donde se para.
    alto: f32,
    giro: [f32; 3],
    escudo: bool,
    /// Lo que le falta para el siguiente destello.
    destello: f32,
    /// Lo que se mece en Icaro, que no tiene suelo.
    mece: f32,
}

/// Una moneda del monton, y a que distancia esta de su centro.
#[derive(Component)]
struct Moneda(Vec2);

/// Un numero siempre igual para cada cosa: las monedas no cambian de sitio.
fn barajar(n: u32) -> u32 {
    let n = (n ^ n >> 15).wrapping_mul(0x2C1B_3C6D);
    let n = (n ^ n >> 12).wrapping_mul(0x297A_2D39);
    n ^ n >> 15
}

/// Las monedas de un monton: la mitad de la raiz de lo que vale, entre tres y doce.
fn monedas(zen: u32) -> u32 {
    (((zen as f32).sqrt() as u32) / 2).clamp(3, 12)
}

/// Deja algo en el suelo. `nuevo`, si acaba de caer.
pub fn poner(commands: &mut Commands, t: &Terreno, objetos: &Objetos, que: EnSuelo, nuevo: bool) {
    let c = crate::actores::centro(que.casilla);
    let suelo = t.mapa.altura(c.x, c.y);
    let (grupo, numero) = que.objeto.as_ref().map_or((14, 15), |o| (o.grupo, o.numero));
    let brillo = que.objeto.as_ref().map(lustre);
    let modelo = brillo.map_or_else(|| objetos.modelo(grupo, numero), |l| objetos.modelo_de(l, false));
    let (giro, escala) = modelo.map_or((None, None), |m| (m.ground.rotation, m.ground.scale));
    let giro = giro.unwrap_or([0.0, 0.0, -45.0]);
    let arma = grupo <= 5;
    let escala = escala.unwrap_or(if matches!((grupo, numero), (3 | 4, _) | (5, ..=13)) { 0.7 } else { 0.8 });
    let caida = Caida {
        lugar: Vec3::new(c.x, c.y, suelo + if nuevo { 180.0 } else { 0.0 }),
        sube: if nuevo { 20.0 } else { 0.0 },
        alto: ALTO + if arma { ARMAS } else { 0.0 },
        giro,
        escudo: grupo == 6,
        destello: 0.0,
        mece: if t.lugar.mapas.contains(&ICARO) { f32::from(que.id) * 1237.0 } else { f32::NAN },
    };
    let (zen, id) = (que.zen, que.id);
    let yo = commands.spawn((que, caida, Transform { translation: pos(c.x, c.y, suelo), rotation: rot(giro), scale: Vec3::splat(escala * U) }, Visibility::default())).id();
    let Some((m, archivo)) = modelo.and_then(|m| Some((m, m.archivo()?))) else { return };
    let quieto = Gesto { velocidad: 0.0, ..default() };
    if (7..=11).contains(&grupo) {
        // La ropa se dibuja puesta en un cuerpo, bajada hasta el suelo.
        commands.spawn((
            Figurante { esqueleto: JUGADOR.to_owned(), piezas: vec![archivo.to_owned()], lustres: vec![brillo], sombra: Sombra::Ninguna, ..default() },
            quieto,
            Transform::from_translation(Vec3::Y * m.ground.body_height),
            Visibility::default(),
            ChildOf(yo),
        ));
        return;
    }
    let figura = Figurante { esqueleto: archivo.to_owned(), lustre: brillo, sombra: Sombra::Ninguna, ..default() };
    if zen > 0 {
        let n = monedas(zen);
        for i in 0..n {
            let a = (barajar(u32::from(id) * 20 + i) % 360) as f32;
            let lejos = (barajar(u32::from(id) + i * 7919) % (n + 20)) as f32;
            commands.spawn((Moneda(Vec2::from_angle(a.to_radians()) * lejos), figura.clone(), quieto, Transform::default(), Visibility::default(), ChildOf(yo)));
        }
    }
    commands.entity(yo).insert((figura, quieto));
}

fn caer(tiempo: Res<Time>, terreno: Option<Res<Terreno>>, mut cosas: Query<(&mut Caida, &mut Transform)>, mut monedas: Query<(&Moneda, &ChildOf, &mut Transform), Without<Caida>>, mut sueltos: ResMut<Sueltos>, mut semilla: Local<u32>) {
    let Some(t) = terreno else { return };
    let paso = (tiempo.delta_secs() * 25.0).clamp(0.0, 1.0);
    let brillito = guiones().tipos.destello;
    for (mut c, mut tr) in &mut cosas {
        let suelo = t.mapa.altura(c.lugar.x, c.lugar.y) + c.alto;
        c.lugar.z += c.sube * paso;
        c.sube -= 6.0 * paso;
        let mut giro = c.giro;
        if c.lugar.z <= suelo {
            (c.lugar.z, c.sube) = (suelo, 0.0);
        } else {
            let [x, y, _] = &mut giro;
            *(if c.escudo { y } else { x }) = -c.sube * 10.0;
        }
        let mece = if c.mece.is_nan() { 0.0 } else { 10.0 * ((c.mece + tiempo.elapsed_secs_wrapped() * 1000.0) * 0.002).sin() };
        tr.translation = pos(c.lugar.x, c.lugar.y, c.lugar.z + mece);
        tr.rotation = rot(giro);
        c.destello -= paso;
        if c.destello <= 0.0 {
            c.destello = 48.0;
            let mut azar = || {
                *semilla = semilla.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                16.0 + (*semilla >> 8) as f32 / (1 << 24) as f32 * 32.0
            };
            let p = tr.translation + tr.rotation * pos(azar(), 0.0, azar());
            for sub in 0..2 {
                sueltos.particulas.push((Nace { tipo: brillito, sub, pos: en_mu(p), angulo: giro, luz: [1.0; 3], escala: 1.0, de: De::Nadie }, None));
            }
        }
    }
    // Las monedas estan alrededor en el suelo, gire como gire el monton.
    for (m, padre, mut tr) in &mut monedas {
        if let Ok((_, p)) = cosas.get(padre.parent()) {
            tr.translation = p.rotation.inverse() * pos(m.0.x, m.0.y, 0.0) / p.scale.x;
        }
    }
}

/// Algo mas claras que el suelo que pisan.
fn aclarar(mut commands: Commands, luz: Option<Res<LuzSuelo>>, cosas: Query<(Entity, &Caida)>, hijos: Query<&Children>, mallas: Query<Option<&MeshTag>, With<Mesh3d>>) {
    let Some(luz) = luz else { return };
    for (e, c) in &cosas {
        let (x, y) = ((c.lugar.x / CASILLA) as usize, (c.lugar.y / CASILLA) as usize);
        let [r, g, b, _] = luz.base.get(y * 256 + x).copied().unwrap_or([1.0; 4]).map(|v| ((v + LUZ).clamp(0.0, 1.0) * 255.0) as u32);
        // El cero es la luz de siempre.
        let t = (r | g << 8 | b << 16).max(1);
        for h in hijos.iter_descendants(e) {
            if mallas.get(h).is_ok_and(|m| m.map_or(0, |m| m.value) != t) {
                commands.entity(h).try_insert(MeshTag::new(t));
            }
        }
    }
}

pub struct SueloPlugin;

impl Plugin for SueloPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (caer, aclarar));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_monton_crece_con_el_zen() {
        assert_eq!([0, 100, 400, 10_000_000].map(monedas), [3, 5, 10, 12]);
    }
}
