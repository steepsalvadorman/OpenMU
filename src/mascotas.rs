//! Las mascotas que van sueltas junto a su dueno: el angel, el demonio, el reno y las demas. Lo que brilla en ellas sale de
//! los programas del original; aqui estan sus vuelos (`MoveMount` y `PetAction*`). Las que recogen el zen van a por el.

use crate::{
    actores::{Actor, Bestia, Estados, Heroe, Jugador},
    bolsa::EnSuelo,
    efectos::en_mu,
    ejes::{U, pos},
    figuras::{Figurante, Gesto, Sombra},
    mapas::Terreno,
    mundo::{Fase, Red},
    vestuario::CUADROS,
};
use bevy::prelude::*;
use mu_red::paquetes::envio;
use std::{collections::HashMap, f32::consts::TAU};

/// Hasta donde ve una mascota lo que hay en el suelo.
const VISTA: f32 = 300.0;
const VUELTA: f32 = 50.0;
const OCULTO: u8 = 18;

/// Como va con su dueno.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Vuelo {
    /// A su aire, cambiando de rumbo.
    Angel,
    Demonio,
    Espiritu,
    /// Da vueltas alrededor, o va detras, y recoge el zen.
    Recoge { da_vueltas: bool },
}

struct Especie {
    archivo: &'static str,
    escala: f32,
    /// Lo que pasa de su animacion en cada fotograma.
    rapidez: f32,
    /// A que altura va.
    alto: f32,
    vuelo: Vuelo,
}

fn especie(numero: u16) -> Option<Especie> {
    let e = |archivo, escala, rapidez, alto, vuelo| Some(Especie { archivo, escala, rapidez, alto, vuelo });
    match numero {
        0 => e("Player/Helper01.glb", 0.7, 0.5, 100.0, Vuelo::Angel),
        64 => e("Item/partcharge4/demon.glb", 0.2, 0.5, 230.0, Vuelo::Demonio),
        65 => e("Item/partcharge4/maria.glb", 0.4, 0.5, 230.0, Vuelo::Espiritu),
        67 => e("Item/xmas/xmas_deer.glb", 0.8, 0.5, 20.0, Vuelo::Recoge { da_vueltas: true }),
        80 => e("Item/PandaPet.glb", 0.8, 0.5, 20.0, Vuelo::Recoge { da_vueltas: true }),
        106 => e("Item/partcharge7/pet_unicorn.glb", 0.6, 0.8, 200.0, Vuelo::Recoge { da_vueltas: false }),
        123 => e("Item/skeletonpet.glb", 0.4, 0.5, 50.0, Vuelo::Recoge { da_vueltas: false }),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Tarea {
    #[default]
    Quieta,
    Va,
    Coge,
    Vuelve,
}

#[derive(Component)]
pub struct Mascota {
    pub dueno: Entity,
    numero: u16,
    /// Donde esta y hacia donde mira, en unidades y grados del MU.
    lugar: Vec3,
    pub giro: f32,
    /// Lo que avanza en cada fotograma, segun hacia donde mira.
    avance: Vec3,
    tarea: Tarea,
    /// El zen que va a recoger.
    meta: Option<(u16, Vec2)>,
    desde: f32,
    pedido: f32,
}

impl Mascota {
    /// Lo que esta haciendo, como lo numera el original.
    pub fn tarea(&self) -> f32 {
        match self.tarea {
            Tarea::Quieta => 0.0,
            Tarea::Va => 1.0,
            Tarea::Coge => 2.0,
            Tarea::Vuelve => 3.0,
        }
    }

    fn girar(&mut self, hacia: Vec2, cuanto: f32) {
        let d = hacia - self.lugar.truncate();
        if d.length_squared() > 1e-4 {
            let falta = (d.x.atan2(-d.y).to_degrees() - self.giro + 180.0).rem_euclid(360.0) - 180.0;
            self.giro = (self.giro + falta.clamp(-cuanto, cuanto)).rem_euclid(360.0);
        }
    }

    /// Avanza lo que decidio el fotograma anterior.
    fn avanzar(&mut self, paso: f32) {
        self.lugar += Quat::from_rotation_z(self.giro.to_radians()) * self.avance * paso;
    }

    /// Cuanto corre para llegar a algo que esta a esa distancia.
    fn apretar(&mut self, distancia: f32, cerca: f32, cuanto: f32, mas: f32) -> bool {
        let quieta = distancia <= cerca;
        self.avance = if quieta { Vec3::ZERO } else { Vec3::NEG_Y * (distancia.ln() * cuanto + mas) };
        quieta
    }
}

/// Saca y guarda la mascota de cada uno.
fn sacar(mut commands: Commands, terreno: Option<Res<Terreno>>, duenos: Query<(Entity, &Jugador, &GlobalTransform, Option<&Estados>)>, sueltas: Query<(Entity, &Mascota)>) {
    let caos = terreno.is_none_or(|t| t.lugar.mapas.iter().any(|m| matches!(m, 18..=23 | 53)));
    let mut tienen: HashMap<Entity, u16> = HashMap::new();
    for (e, m) in &sueltas {
        let sigue = duenos.get(m.dueno).is_ok_and(|(_, j, ..)| !caos && j.aspecto.mascota.is_some_and(|p| (p.grupo, p.numero) == (13, m.numero)));
        if sigue && tienen.insert(m.dueno, m.numero).is_none() {
            continue;
        }
        commands.entity(e).try_despawn();
    }
    for (dueno, j, lugar, estados) in &duenos {
        let Some(numero) = j.aspecto.mascota.filter(|p| p.grupo == 13 && !caos && !tienen.contains_key(&dueno)).map(|p| p.numero) else { continue };
        let Some(s) = especie(numero).filter(|_| estados.is_none_or(|e| !e.0.contains(&OCULTO))) else { continue };
        // El angel llega volando desde cerca, y el esqueleto nace un poco apartado.
        let aparte = match numero {
            0 => Vec2::new(180.0, -140.0),
            123 => Vec2::new(0.0, 54.0),
            _ => Vec2::ZERO,
        };
        let lugar = Vec3::from(en_mu(lugar.translation())) + aparte.extend(s.alto);
        commands.spawn((
            Mascota { dueno, numero, lugar, giro: 0.0, avance: Vec3::ZERO, tarea: Tarea::Quieta, meta: None, desde: 0.0, pedido: 0.0 },
            Bestia,
            DespawnOnExit(Fase::Mundo),
            Figurante { esqueleto: s.archivo.to_owned(), sombra: Sombra::Ninguna, ..default() },
            Gesto { accion: 0, velocidad: s.rapidez * CUADROS, repite: true },
            Transform { translation: pos(lugar.x, lugar.y, lugar.z), scale: Vec3::splat(s.escala * U), ..default() },
            Visibility::default(),
        ));
    }
}

fn volar(
    tiempo: Res<Time>,
    duenos: Query<(&GlobalTransform, &Actor, Has<Heroe>)>,
    suelo: Query<(&EnSuelo, &GlobalTransform)>,
    red: Option<Res<Red>>,
    mut mascotas: Query<(&mut Mascota, &mut Transform, &mut Gesto)>,
    mut semilla: Local<u32>,
) {
    let paso = (tiempo.delta_secs() * 25.0).clamp(0.0, 1.0);
    let ahora = tiempo.elapsed_secs();
    let mut azar = |n: f32| {
        *semilla = semilla.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (*semilla >> 8) as f32 / (1 << 24) as f32 * n
    };
    let gira = |segundos: f32| {
        let a = ahora.rem_euclid(segundos) / segundos * TAU;
        Vec2::new(a.sin(), a.cos())
    };
    for (mut m, mut t, mut g) in &mut mascotas {
        let (Ok((lugar, actor, heroe)), Some(s)) = (duenos.get(m.dueno), especie(m.numero)) else { continue };
        let suyo = Vec3::from(en_mu(lugar.translation()));
        let escala = lugar.scale().x / U;
        let plano = suyo.truncate();
        let lejos = m.lugar.truncate().distance(plano);
        match s.vuelo {
            Vuelo::Angel => {
                if lejos >= 150.0 {
                    m.girar(plano, 20.0 * paso);
                }
                if lejos > 1500.0 {
                    m.lugar = suyo + Vec3::Z * 150.0;
                }
                m.avanzar(paso);
                m.lugar.z += (azar(16.0) - 8.0) * paso;
                if azar(32.0) < paso {
                    let corre = if lejos >= 150.0 {
                        azar(64.0) + 128.0
                    } else {
                        m.giro = azar(360.0);
                        azar(64.0) + 16.0
                    };
                    m.avance = Vec3::new(0.0, -corre * 0.1, (azar(64.0) - 32.0) * 0.1);
                }
                let z = m.lugar.z - suyo.z;
                m.avance.z += if z < 100.0 { 1.5 } else if z > 200.0 { -1.5 } else { 0.0 } * paso;
            }
            Vuelo::Demonio | Vuelo::Espiritu => {
                m.lugar.z = suyo.z + s.alto * escala;
                if lejos >= 2500.0 {
                    m.lugar = suyo.truncate().extend(m.lugar.z);
                    m.giro = actor.giro;
                } else if lejos >= 50.0 {
                    m.girar(plano, 10.0 * paso);
                }
                m.avanzar(paso);
                // El original mide el cuadrado de la distancia.
                let (cuanto, mas) = if s.vuelo == Vuelo::Demonio { (1.0, 5.0) } else { (1.8, 0.0) };
                m.apretar(lejos * lejos, 2500.0, cuanto, mas);
            }
            Vuelo::Recoge { da_vueltas } => {
                let recoge = suelo.iter().filter(|(z, _)| z.zen > 0).map(|(z, l)| (z.id, Vec3::from(en_mu(l.translation())).truncate())).filter(|(_, p)| p.distance(plano) < VISTA);
                if m.meta.is_none_or(|(id, _)| !suelo.iter().any(|(z, _)| z.id == id)) {
                    m.meta = None;
                }
                if m.meta.is_none() && m.tarea == Tarea::Quieta {
                    m.meta = recoge.min_by(|a, b| a.1.distance(plano).total_cmp(&b.1.distance(plano)));
                    if m.meta.is_some() {
                        (m.tarea, m.desde) = (Tarea::Va, ahora);
                    }
                }
                m.lugar.z = suyo.z + s.alto * if da_vueltas { 1.0 } else { escala };
                if lejos > VISTA * 3.0 {
                    m.lugar = (plano + gira(4.0) * VUELTA).extend(m.lugar.z);
                    (m.giro, m.tarea, m.meta) = (actor.giro, Tarea::Quieta, None);
                }
                let mut ritmo = 1.0;
                match m.tarea {
                    Tarea::Quieta => {
                        let (meta, cerca) = if da_vueltas { (plano + gira(4.0) * VUELTA, 10.0) } else { (plano, 100.0) };
                        let d = m.lugar.truncate().distance(meta);
                        m.girar(meta, 8.0 * paso);
                        m.avanzar(paso);
                        let quieta = m.apretar(d, cerca, 2.3, 0.0);
                        // El unicornio aletea despacio cuando esta quieto.
                        if m.numero == 106 {
                            ritmo = if quieta { 0.35 } else { 1.2 };
                        }
                    }
                    Tarea::Va => match m.meta {
                        None => m.tarea = Tarea::Vuelve,
                        Some((_, zen)) => {
                            let meta = zen + gira(2.0) * VUELTA;
                            let d = m.lugar.truncate().distance(meta);
                            if d >= 10.0 {
                                m.girar(meta, 20.0 * paso);
                            }
                            m.avanzar(paso);
                            if m.apretar(d, 20.0, 2.5, 0.0) {
                                (m.tarea, m.desde, m.pedido) = (Tarea::Coge, ahora, ahora);
                            }
                        }
                    },
                    Tarea::Coge => match m.meta.filter(|_| lejos <= VISTA && ahora - m.desde <= 3.0) {
                        None => (m.tarea, m.desde, m.meta) = (Tarea::Vuelve, ahora, None),
                        Some((id, zen)) => {
                            m.girar(zen, 10.0 * paso);
                            if ahora - m.pedido > 1.0 {
                                m.pedido = ahora;
                                if let Some(red) = red.as_ref().filter(|_| heroe) {
                                    red.enviar(envio::pickup_item_request(id));
                                }
                            }
                        }
                    },
                    Tarea::Vuelve => {
                        let meta = plano + gira(4.0) * VUELTA;
                        let d = m.lugar.truncate().distance(meta);
                        if d >= 10.0 {
                            m.girar(meta, 20.0 * paso);
                        }
                        m.avanzar(paso);
                        if m.apretar(d, 10.0, 2.5, 0.0) || ahora - m.desde > 3.0 {
                            m.tarea = Tarea::Quieta;
                        }
                    }
                }
                let velocidad = s.rapidez * ritmo * CUADROS;
                if g.velocidad != velocidad {
                    g.velocidad = velocidad;
                }
            }
        }
        t.translation = pos(m.lugar.x, m.lugar.y, m.lugar.z);
        t.rotation = Quat::from_rotation_y(m.giro.to_radians());
    }
}

pub struct MascotasPlugin;

impl Plugin for MascotasPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (sacar, volar).chain().run_if(in_state(Fase::Mundo)));
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::indexing_slicing)]
mod pruebas {
    use super::*;

    #[test]
    fn los_modelos_existen() {
        let datos = std::env::var_os("MU_DATA").map_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../MuMain/src/bin/Data").into(), std::path::PathBuf::from);
        for n in [0, 64, 65, 67, 80, 106, 123] {
            let s = especie(n).expect("es una mascota");
            assert!(mu_datos::hallar(&datos.join(s.archivo)).is_some(), "{}", s.archivo);
            assert!(mu_datos::guiones::guiones().montura(s.archivo).is_some(), "{}", s.archivo);
        }
    }

    #[test]
    fn se_gira_por_el_lado_corto() {
        let mut m = Mascota { dueno: Entity::PLACEHOLDER, numero: 0, lugar: Vec3::ZERO, giro: 350.0, avance: Vec3::ZERO, tarea: Tarea::Quieta, meta: None, desde: 0.0, pedido: 0.0 };
        m.girar(Vec2::new(0.0, -100.0), 20.0);
        assert!(m.giro.abs() < 0.01 || (m.giro - 360.0).abs() < 0.01, "{}", m.giro);
    }
}
