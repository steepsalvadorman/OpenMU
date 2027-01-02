//! Quien lanza cada habilidad y sobre quien. Lo que se ve lo crean los programas del original en `efectos`; aqui se
//! escucha al servidor y se elige el sonido.

use crate::{
    actores::{Actor, Heroe},
    efectos::Sueltos,
    guion::Orden,
    mundo::{Recibido, Red},
    sonido::Suena,
};
use bevy::prelude::*;
use mu_datos::guiones::{De, NaceEfecto, guiones};
use mu_red::paquetes::juego;

/// Que trozo de una habilidad se ve. Las del luchador van por partes: su gesto sale antes que lo que crean.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Parte {
    Entera,
    Gesto,
    Efecto,
    /// Lo que hace uno mismo cuando el servidor contesta.
    Eco,
}

/// Alguien lanza una habilidad. Los puntos son del mapa, en unidades del MU.
#[derive(Message, Clone, Copy)]
pub struct Hechizo {
    pub habilidad: u16,
    pub quien: Entity,
    /// Quien la recibe; `None` si va a un lugar.
    pub blanco: Option<Entity>,
    pub de: Vec2,
    pub a: Vec2,
    /// El servidor dice que ha tenido efecto.
    pub exito: bool,
    pub parte: Parte,
}

/// El sonido de cada habilidad.
fn sonido(n: u16) -> &'static str {
    match n {
        1 => "SOUND_HEART",
        2 => "SOUND_METEORITE01",
        3 => "SOUND_THUNDER01",
        4 => "SOUND_METEORITE01",
        5 => "SOUND_FLAME",
        6 | 15 => "SOUND_TELEKINESIS",
        7 => "SOUND_ICE",
        8 => "SOUND_STORM",
        9 => "SOUND_EVIL",
        58 => "SOUND_NUKE1",
        10 | 40 => if n == 40 { "SOUND_NUKE2" } else { "SOUND_HELLFIRE" },
        11 => "SOUND_MAGIC",
        12 => "SOUND_FLASH",
        13 => "SOUND_THUNDER01",
        14 => "SOUND_FLAME",
        17 => "SOUND_MAGIC",
        16 | 46 | 233 => "SOUND_SOULBARRIER",
        26 | 234 => "SOUND_SKILL_DEFENSE",
        27 | 18 | 217 => "SOUND_SKILL_DEFENSE",
        28 | 64 | 218 => "SOUND_CRITICAL",
        30..=36 => "SOUND_MAGIC",
        48 | 69 | 266..=268 => "SOUND_SWELLLIFE",
        19..=23 | 44 | 57 | 260 | 261 => "SOUND_SKILL_SWORD1",
        55 | 56 | 49 => "SOUND_SKILL_SWORD3",
        41 | 232 => "SOUND_SKILL_SWORD4",
        42 => "SOUND_FURY_STRIKE1",
        43 => "SOUND_SKILL_SWORD3",
        47 | 45 => "SOUND_ATTACK_SPEAR",
        24 | 235 => "SOUND_BOW01",
        51 => "SOUND_BOW01",
        52 | 77 => "SOUND_BOW01",
        38 => "SOUND_DEATH_POISON1",
        39 => "SOUND_SUDDEN_ICE1",
        60 | 66 | 65 | 230 => "SOUND_ATTACK_SPEAR",
        61 | 74 => "SOUND_METEORITE01",
        62 => "SOUND_EARTH_QUAKE",
        63 => "SOUND_PART_TELEPORT",
        78 => "SOUND_FIRE_SCREAM",
        76 => "SOUND_FENRIR_SKILL",
        214 => "SOUND_SKILL_CHAIN_LIGHTNING",
        215 => "SOUND_SKILL_CHAIN_LIGHTNING",
        219 | 221 | 222 => "SOUND_SUMMON_SKILL_SLEEP",
        223..=225 => "SOUND_METEORITE01",
        236 => "SOUND_SKILL_FLAME_STRIKE",
        237 => "SOUND_SKILL_GIGANTIC_STORM",
        238 => "SOUND_SKILL_CAOTIC",
        262..=265 | 269 | 270 => "SOUND_RAGESKILL_STAMP_ATTACK",
        _ => "SOUND_MAGIC",
    }
}

/// La Cadena de Rayos de la invocadora.
pub const CADENA: u16 = 215;
/// El numero con que el servidor cuenta un combo.
const COMBO: u16 = 59;

pub struct HechizosPlugin;

impl Plugin for HechizosPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Hechizo>().add_systems(Update, (escuchar.run_if(resource_exists::<Red>), ordenes, sonar).chain());
    }
}

/// Las habilidades de los demas, que cuenta el servidor. Las propias las avisa quien las lanza.
fn escuchar(mut recibidos: MessageReader<Recibido>, red: Res<Red>, saberes: Res<crate::charla::Saberes>, actores: Query<&Actor>, mut hechizos: MessageWriter<Hechizo>, mut sueltos: ResMut<Sueltos>) {
    let g = guiones();
    for Recibido(m) in recibidos.read() {
        // La cadena de rayos salta de uno a otro (`ReceiveChainMagic`).
        if let Some(c) = juego::ChainLightningHitInfo::leer(m) {
            let Some((quien, q)) = red.actor(c.player_id() & 0x7FFF).and_then(|e| Some((e, actores.get(e).ok()?))) else { continue };
            let mut antes = quien;
            for (i, t) in c.targets().enumerate() {
                let Some(blanco) = red.actor(t.target_id() & 0x7FFF) else { continue };
                if blanco != antes {
                    sueltos.apuntados.push((NaceEfecto { tipo: g.tipos.cadena, sub: i as i32, pos: [q.pos.x, q.pos.y, 0.0], angulo: [-60.0, 0.0, q.giro], luz: [1.0; 3], escala: 0.0, de: De::Yo, clave: -1.0, indice: 0, clase: 0, blanco: 0 }, antes, blanco));
                }
                antes = blanco;
            }
            hechizos.write(Hechizo { habilidad: c.skill_number(), quien, blanco: None, de: q.pos, a: q.pos, exito: true, parte: Parte::Gesto });
            continue;
        }
        // Un luchador empieza uno de sus golpes: los dos que dan en medio del gesto dejan sus efectos para entonces.
        if let Some(s) = juego::RageAttack::leer(m) {
            let id = s.source_id() & 0x7FFF;
            let Some((e, q)) = red.actor(id).filter(|_| id != red.yo()).and_then(|e| Some((e, actores.get(e).ok()?))) else { continue };
            let (habilidad, blanco) = (s.skill_id(), red.actor(s.target_id() & 0x7FFF));
            let a = blanco.and_then(|b| actores.get(b).ok()).map_or(q.pos, |b| b.pos);
            let partes = if matches!(saberes.0.base(habilidad), 262 | 265) { &[Parte::Gesto][..] } else { &[Parte::Gesto, Parte::Efecto] };
            for parte in partes {
                hechizos.write(Hechizo { habilidad, quien: e, blanco, de: q.pos, a, exito: true, parte: *parte });
            }
            continue;
        }
        if let Some(c) = juego::SkillStageUpdate::leer(m) {
            sueltos.cargas.extend(red.actor(c.object_id() & 0x7FFF).map(|e| (e, c.stage())));
            continue;
        }
        let (quien, habilidad, blanco, a, exito) = if let Some(s) = juego::SkillAnimation::leer(m) {
            let blanco = red.actor(s.target_id() & 0x7FFF);
            (s.player_id(), s.skill_id(), blanco, blanco.and_then(|e| actores.get(e).ok()).map(|a| a.pos), s.target_id() & 0x8000 != 0)
        } else if let Some(s) = juego::AreaSkillAnimation::leer(m) {
            (s.player_id(), s.skill_id(), None, Some(crate::actores::centro((s.point_x().into(), s.point_y().into()))), false)
        } else {
            continue;
        };
        let id = quien & 0x7FFF;
        // La cadena mueve a quien la lanza cuando llega su paquete.
        if guiones().luchador(habilidad).is_some() && saberes.0.base(habilidad) == CADENA {
            continue;
        }
        // De lo propio, que ya se ve al lanzarlo, solo cuentan el combo y los golpes del luchador.
        let parte = match id == red.yo() {
            false => Parte::Entera,
            true if habilidad == COMBO => Parte::Entera,
            true if blanco.is_some() && g.luchador(habilidad).is_some() && !matches!(saberes.0.base(habilidad), 260) => Parte::Eco,
            true => continue,
        };
        if let Some((e, q)) = red.actor(id).and_then(|e| Some((e, actores.get(e).ok()?))) {
            hechizos.write(Hechizo { habilidad, quien: e, blanco, de: q.pos, a: a.unwrap_or(q.pos), exito, parte });
        }
    }
}

/// `hechizo n [id]`: lo que se ve de una habilidad sin lanzarla de verdad: sobre alguien o, si no, hacia un lugar.
fn ordenes(mut recibidas: MessageReader<Orden>, red: Option<Res<Red>>, heroe: Query<(Entity, &Actor), With<Heroe>>, actores: Query<&Actor>, mut hechizos: MessageWriter<Hechizo>) {
    for o in recibidas.read().filter(|o| o.nombre == "hechizo") {
        let mut n = o.resto.split_whitespace().filter_map(|n| n.parse().ok());
        if let (Ok((quien, h)), Some(habilidad)) = (heroe.single(), n.next()) {
            let blanco = n.next().zip(red.as_ref()).and_then(|(id, red)| if id == 0 { Some(quien) } else { red.actor(id) });
            let a = blanco.and_then(|b| actores.get(b).ok()).map_or(h.pos + Vec2::new(300.0, 260.0), |a| a.pos);
            hechizos.write(Hechizo { habilidad, quien, blanco, de: h.pos, a, exito: true, parte: Parte::Entera });
        }
    }
}

fn sonar(mut pedidos: MessageReader<Hechizo>, saberes: Res<crate::charla::Saberes>, mut suena: MessageWriter<Suena>) {
    // El golpe normal suena por su cuenta.
    for h in pedidos.read().filter(|h| h.habilidad != 0 && matches!(h.parte, Parte::Entera | Parte::Gesto)) {
        suena.write(Suena::En(sonido(saberes.0.base(h.habilidad)), h.de));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_sonidos_existen() {
        let datos = std::env::var_os("MU_DATA").map_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../MuMain/src/bin/Data").into(), std::path::PathBuf::from);
        let sonidos = mu_datos::sonidos::Sonidos::cargar(&datos).unwrap_or_default();
        let faltan: std::collections::BTreeSet<_> = (1..600).map(sonido).filter(|s| sonidos.archivo(s).is_none()).collect();
        assert!(faltan.is_empty(), "{faltan:?}");
    }
}
