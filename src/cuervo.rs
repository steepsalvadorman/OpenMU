//! El cuervo oscuro del senor oscuro: vuela a su alrededor, se posa en su brazo en la ciudad, embiste o dispara a quien le
//! mandan, y obedece cuatro ordenes (`CSPetDarkSpirit`).

use crate::{
    actores::{Actor, Bestia, Estados, Heroe, Jugador},
    bolsa::{Almacen, Bolsa},
    charla::MisHabilidades,
    efectos::{Sueltos, en_mu},
    ejes::{U, pos, rot, rot_mu},
    figuras::{Figurante, Gesto, Huesos, Sombra},
    idioma::txt,
    mapas::Terreno,
    mundo::{Fase, Recibido, Red},
    pantallas::Suceso,
    vestuario::CUADROS,
};
use bevy::prelude::*;
use mu_datos::guiones::{De, Nace, NaceEfecto, NaceEstela, guiones};
use mu_red::paquetes::{envio, juego};
use std::collections::HashSet;

/// Las ordenes ocupan estos numeros entre las habilidades.
pub const ORDENES: std::ops::Range<u16> = 120..124;
const A_UNO: u16 = 123;
const OCULTO: u8 = 18;
/// Mas cerca que esto de su dueno, da vueltas sin rumbo.
const RONDA: f32 = 150.0;

/// Si uno lleva un cuervo vivo en la mano izquierda.
pub fn lo_lleva(b: &Bolsa) -> bool {
    b.mochila.get(&1).is_some_and(|o| (o.grupo, o.numero) == (13, 5) && o.durabilidad > 0)
}

/// Como se llama cada orden y lo que hace.
pub fn orden(n: u16) -> Option<[&'static str; 2]> {
    Some(match n {
        120 => [txt("BasicAction"), txt("FollowAroundTheCharacter")],
        121 => [txt("RandomAutomaticAttack"), txt("AttackAnyMonstersAroundTheCharacter")],
        122 => [txt("AttackWithOwner"), txt("AttackTheMonsterTogetherWithTheCharacter")],
        123 => [txt("AttackTarget"), txt("AttackTheMonsterSelectedByTheCharacter")],
        _ => return None,
    })
}

/// Manda una orden; la de atacar a uno necesita a quien.
pub fn mandar(red: &Red, n: u16, objetivo: Option<u16>) {
    if n != A_UNO || objetivo.is_some() {
        red.enviar(envio::pet_command_request(0, (n - ORDENES.start) as u8, if n == A_UNO { objetivo.unwrap_or(0xFFFF) } else { 0xFFFF }));
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hace {
    Planea,
    Vuela,
    /// Va a posarse, o ya esta posado.
    Baja,
    Posa,
    Embiste,
    Escapa,
    Dispara,
}

#[derive(Component)]
struct Cuervo {
    dueno: Entity,
    hace: Hace,
    /// En los ejes y los grados del MU.
    lugar: Vec3,
    angulo: Vec3,
    avance: Vec3,
    velocidad: f32,
    gravedad: f32,
    /// Lo que lleva haciendo lo mismo, para no perderse.
    lleva: f32,
    blanco: Option<Entity>,
    /// Va a por su blanco y no con su dueno.
    sigue: bool,
    /// Le mandaron atacar solo a uno.
    fijo: bool,
    ataque: f32,
    salto: bool,
}

fn girar(de: f32, a: f32, cuanto: f32) -> f32 {
    let falta = (a - de + 180.0).rem_euclid(360.0) - 180.0;
    de + falta.clamp(-cuanto, cuanto)
}

impl Cuervo {
    fn nuevo(dueno: Entity, lugar: Vec3) -> Self {
        Self { dueno, hace: Hace::Planea, lugar: lugar + Vec3::Z * 300.0, angulo: Vec3::ZERO, avance: Vec3::ZERO, velocidad: 1.0, gravedad: 13.0, lleva: 0.0, blanco: None, sigue: false, fijo: false, ataque: 0.0, salto: false }
    }

    fn pone(&mut self, hace: Hace) {
        (self.hace, self.lleva) = (hace, 0.0);
    }

    fn mover(&mut self, v: Vec3, paso: f32) {
        self.lugar += rot_mu(self.angulo.to_array()) * v * paso;
    }

    /// Se vuelve hacia un punto, tambien hacia arriba y abajo (`MoveHumming`). Dice a que distancia esta.
    fn zumbar(&mut self, meta: Vec3, giro: f32) -> f32 {
        let d = meta - self.lugar;
        self.angulo.z = girar(self.angulo.z, d.x.atan2(-d.y).to_degrees(), giro);
        self.angulo.x = girar(self.angulo.x, -d.z.atan2(d.truncate().length()).to_degrees(), giro);
        d.length()
    }

    fn posarse(&mut self, lejos: f32) {
        if matches!(self.hace, Hace::Posa | Hace::Baja) {
            return;
        }
        if lejos > 50.0 || self.hace == Hace::Vuela {
            self.velocidad = 3.0;
            self.pone(Hace::Baja);
        } else {
            self.pone(Hace::Posa);
        }
    }

    /// Un fotograma: `suyo` es donde esta su dueno, `meta` su blanco, y `manos`, las dos del dueno.
    #[allow(clippy::too_many_arguments)]
    fn vivir(&mut self, paso: f32, (suyo, giro, seguro, montado): (Vec3, f32, bool, bool), meta: Option<Vec3>, manos: [Option<Vec3>; 2], azar: &mut impl FnMut(f32, f32) -> f32) {
        let lejos = self.lugar.truncate().distance(suyo.truncate());
        if seguro {
            self.posarse(lejos);
        } else if matches!(self.hace, Hace::Posa | Hace::Baja) {
            self.pone(Hace::Vuela);
        }
        let destino = meta.filter(|_| self.sigue).unwrap_or(suyo);
        let distancia = self.lugar.truncate().distance(destino.truncate());
        match self.hace {
            Hace::Planea | Hace::Vuela => {
                self.sigue = false;
                if distancia >= RONDA {
                    let d = destino - self.lugar;
                    self.angulo.z = girar(self.angulo.z, d.x.atan2(-d.y).to_degrees(), azar(5.0, 19.0) * paso);
                }
                self.mover(self.avance, paso);
                let alto = destino.z + if montado { 350.0 } else { 250.0 };
                let cada = if self.lugar.z < alto {
                    self.angulo.x = (self.angulo.x - 2.0 * paso).max(-15.0);
                    10.0
                } else if self.lugar.z > alto + 100.0 {
                    self.angulo.x = (self.angulo.x + 2.0 * paso).min(15.0);
                    20.0
                } else {
                    28.0
                };
                if azar(0.0, cada) < paso {
                    let corre = if distancia >= RONDA {
                        azar(128.0, 191.0)
                    } else {
                        self.angulo.z += azar(0.0, 59.0);
                        azar(32.0, 39.0)
                    };
                    self.avance = Vec3::new(0.0, (self.avance.y - corre * 0.1) / 2.0, azar(-3.2, 3.1));
                }
                self.hace = if self.avance.y < -12.0 { Hace::Vuela } else { Hace::Planea };
            }
            Hace::Embiste => {
                self.mover(Vec3::NEG_Y * self.velocidad, paso);
                let d = self.zumbar(destino + Vec3::Z * 50.0, self.velocidad * paso);
                self.lleva += paso;
                if d < 20.0 || self.lleva > 20.0 {
                    self.pone(Hace::Escapa);
                    self.angulo.x = -45.0;
                    self.sigue &= self.fijo;
                }
                self.velocidad += self.gravedad * paso;
                self.gravedad += 0.2 * paso;
            }
            Hace::Escapa => {
                self.mover(Vec3::NEG_Y * self.velocidad, paso);
                if distancia >= RONDA + 100.0 {
                    self.pone(Hace::Vuela);
                }
                self.velocidad -= paso;
            }
            Hace::Dispara => {
                if let Some(m) = meta {
                    let d = m - self.lugar;
                    self.angulo.z = girar(self.angulo.z, d.x.atan2(-d.y).to_degrees(), 40.0 * paso);
                }
            }
            Hace::Posa => {
                if let [Some(m), _] = manos {
                    self.lugar = m;
                }
                self.angulo = Vec3::new(0.0, 0.0, giro - 120.0);
            }
            Hace::Baja => {
                self.mover(Vec3::NEG_Y * self.velocidad, paso);
                let d = self.zumbar(manos.last().copied().flatten().unwrap_or(suyo), self.velocidad);
                self.velocidad += paso;
                if d < 50.0 {
                    self.pone(Hace::Posa);
                }
            }
        }
        // Si se pierde, vuelve con su dueno.
        if self.lugar.z < suyo.z - 200.0 || self.lugar.truncate().distance(suyo.truncate()) > 640.0 {
            self.lleva += paso;
        }
        if self.lleva > 90.0 {
            self.lleva = 0.0;
            self.lugar = suyo + Vec3::Z * 250.0;
        }
    }
}

/// Saca y guarda el de cada uno.
fn sacar(mut commands: Commands, terreno: Option<Res<Terreno>>, bolsa: Res<Bolsa>, duenos: Query<(Entity, &Jugador, &GlobalTransform, Option<&Estados>, Has<Heroe>)>, mut sueltos: Query<(Entity, &Cuervo, &mut Figurante)>) {
    let caos = terreno.is_none_or(|t| t.lugar.mapas.iter().any(|m| matches!(m, 18..=23 | 53)));
    let lleva = |j: &Jugador| !caos && j.aspecto.armas.last().copied().flatten().is_some_and(|p| (p.grupo, p.numero) == (13, 5));
    // Del propio se sabe el nivel, que le cambia las plumas.
    let figura = |heroe: bool| {
        let nivel = bolsa.mascotas.get(&(Almacen::Mochila, 1)).filter(|_| heroe).map_or(0, |m| m.nivel);
        format!("Skill/DarkSpirit.glb#{}", if nivel >= 40 { 40 } else if nivel >= 20 { 20 } else { 0 })
    };
    let mut tienen = HashSet::new();
    for (e, c, mut f) in &mut sueltos {
        match duenos.get(c.dueno) {
            Ok((_, j, _, _, heroe)) if lleva(j) && tienen.insert(c.dueno) => {
                let suya = figura(heroe);
                if f.esqueleto != suya {
                    f.esqueleto = suya;
                }
            }
            _ => commands.entity(e).try_despawn(),
        }
    }
    for (dueno, j, lugar, estados, heroe) in &duenos {
        if !lleva(j) || tienen.contains(&dueno) || estados.is_some_and(|e| e.0.contains(&OCULTO)) {
            continue;
        }
        let c = Cuervo::nuevo(dueno, en_mu(lugar.translation()).into());
        commands.spawn((
            Transform { translation: pos(c.lugar.x, c.lugar.y, c.lugar.z), scale: Vec3::splat(0.7 * U), ..default() },
            c,
            Bestia,
            DespawnOnExit(Fase::Mundo),
            Figurante { esqueleto: figura(heroe), sombra: Sombra::Ninguna, ..default() },
            Gesto { accion: 0, velocidad: 0.4 * CUADROS, repite: true },
            Visibility::default(),
        ));
    }
}

fn escuchar(mut recibidos: MessageReader<Recibido>, red: Res<Red>, heroe: Query<Entity, With<Heroe>>, mut cuervos: Query<&mut Cuervo>, mut azar: Local<u32>) {
    for Recibido(m) in recibidos.read() {
        if let Some(a) = juego::PetAttack::leer(m).filter(|a| a.pet() == 0) {
            let (Some(dueno), Some(blanco)) = (red.actor(a.owner_id() & 0x7FFF), red.actor(a.target_id() & 0x7FFF)) else { continue };
            let Some(mut c) = cuervos.iter_mut().find(|c| c.dueno == dueno) else { continue };
            (c.blanco, c.ataque, c.salto) = (Some(blanco), 0.0, false);
            // El que da a uno se lanza sobre el; el que da a varios dispara desde donde esta.
            if a.skill_type() == juego::pet_skill_type::SINGLE_TARGET {
                *azar = azar.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                c.pone(Hace::Embiste);
                (c.sigue, c.velocidad, c.gravedad) = (true, 20.0 + (*azar >> 8) as f32 / (1 << 24) as f32 * 9.0, 0.5);
            } else {
                c.pone(Hace::Dispara);
            }
        } else if let Some(o) = juego::PetMode::leer(m).filter(|o| o.pet() == 0) {
            let Some(mut c) = heroe.single().ok().and_then(|h| cuervos.iter_mut().find(|c| c.dueno == h)) else { continue };
            c.fijo = u16::from(o.pet_command_mode()) + ORDENES.start == A_UNO;
            if !matches!(c.hace, Hace::Embiste | Hace::Dispara) {
                c.sigue = false;
            }
            if c.fijo {
                c.blanco = red.actor(o.target_id() & 0x7FFF);
                c.sigue = c.blanco.is_some();
            }
        }
    }
}

fn volar(
    tiempo: Res<Time>,
    duenos: Query<(&GlobalTransform, &Actor, &Jugador, &Huesos, Option<&Estados>), Without<Cuervo>>,
    lugares: Query<&GlobalTransform>,
    mut cuervos: Query<(&mut Cuervo, &mut Transform, &mut Gesto, Option<&Huesos>)>,
    mut sueltos: ResMut<Sueltos>,
    mut semilla: Local<u32>,
) {
    let (paso, t) = ((tiempo.delta_secs() * 25.0).clamp(0.0, 1.0), guiones().tipos);
    let mut azar = |de: f32, a: f32| {
        *semilla = semilla.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        de + (*semilla >> 8) as f32 / (1 << 24) as f32 * (a - de)
    };
    for (mut c, mut tr, mut g, huesos) in &mut cuervos {
        let Ok((lugar, actor, j, suyos, estados)) = duenos.get(c.dueno) else { continue };
        let suyo = Vec3::from(en_mu(lugar.translation()));
        let oculto = estados.is_some_and(|e| e.0.contains(&OCULTO));
        let hueso = |h: &Huesos, n: usize, p: Vec3| h.junta(n).and_then(|e| lugares.get(e).ok()).map(|l| Vec3::from(en_mu(l.transform_point(p))));
        let meta = c.blanco.and_then(|b| lugares.get(b).ok()).map(|l| Vec3::from(en_mu(l.translation())));
        if oculto && matches!(c.hace, Hace::Embiste | Hace::Escapa | Hace::Dispara) {
            c.blanco = None;
            c.pone(Hace::Vuela);
        }
        // Lo que suelta, antes de moverse: cada cosa una vez por fotograma de los de antes.
        let ahora = azar(0.0, 1.0) < paso;
        let (en, angulo) = (c.lugar.to_array(), c.angulo.to_array());
        let junta = |tipo, sub, pos: Vec3, destino: Vec3, angulo, escala, clave| NaceEstela { tipo, sub, pos: pos.to_array(), destino: destino.to_array(), angulo, escala, clave, de: De::Yo, color: None };
        let alguno = |azar: &mut dyn FnMut(f32, f32) -> f32| huesos.and_then(|h| hueso(h, azar(0.0, 66.0) as usize, Vec3::ZERO));
        match c.hace {
            Hace::Planea | Hace::Vuela if ahora && !oculto => {
                if let Some(p) = alguno(&mut azar) {
                    sueltos.particulas.push((Nace { tipo: t.centella, sub: 5, pos: p.to_array(), angulo, luz: [0.3, 0.4, 0.7], escala: 0.8, de: De::Nadie }, None));
                }
            }
            Hace::Embiste => {
                c.ataque = (c.ataque + paso).min(15.0);
                if c.ataque <= 2.0 && ahora {
                    for _ in 0..10 {
                        sueltos.estelas.push((junta(t.resplandor, 1, c.lugar, c.lugar, angulo, azar(20.0, 59.0), -1), None));
                    }
                }
                let n = |tipo, sub, pos, angulo, luz| NaceEfecto { tipo, sub, pos, angulo, luz, escala: 0.0, de: De::Yo, clave: -1.0, indice: 0, clase: 0, blanco: -1 };
                if c.ataque >= 1.0 && !std::mem::replace(&mut c.salto, true) {
                    sueltos.efectos.push((n(t.golpe_oscuro, 3, en, [45.0, azar(-90.0, 89.0), 0.0], [1.0, 0.8, 0.6]), None));
                }
                if c.ataque > 3.0 && c.ataque as i32 % 2 == 1 && ahora && c.lugar.z > suyo.z + 100.0
                    && let Some(p) = huesos.and_then(|h| hueso(h, 6, Vec3::X * 50.0))
                {
                    sueltos.efectos.push((n(t.viento, 0, p.to_array(), angulo, [0.5; 3]), Some(c.dueno)));
                }
            }
            Hace::Dispara => {
                c.ataque = (c.ataque + paso).min(15.0);
                if c.ataque < 15.0 {
                    let desde = azar(0.0, 2.0) as usize;
                    for p in (desde..66).step_by(2).filter(|_| ahora).filter_map(|i| huesos.and_then(|h| hueso(h, i, Vec3::ZERO))) {
                        sueltos.particulas.push((Nace { tipo: t.resplandor, sub: 6, pos: p.to_array(), angulo, luz: [1.0, 0.6, 0.4], escala: 1.3, de: De::Nadie }, None));
                    }
                } else {
                    // Los proyectiles salen de todo su cuerpo.
                    if let (Some(m), Some(b), Some(h)) = (meta, c.blanco, huesos) {
                        for p in (0..66).filter_map(|i| hueso(h, i, Vec3::ZERO)) {
                            let giro = [-azar(0.0, 90.0), 0.0, c.angulo.z + azar(-60.0, 60.0)];
                            sueltos.estelas.push((junta(t.espiritu, 13, p, m, giro, 20.0, 0), Some(b)));
                        }
                    }
                    c.ataque = 0.0;
                    c.pone(Hace::Vuela);
                }
            }
            _ => {}
        }
        let montado = j.aspecto.mascota.is_some_and(|m| (m.grupo, m.numero) == (13, 4));
        let manos = [hueso(suyos, 37, Vec3::new(-10.0, 0.0, 10.0)), hueso(suyos, 42, Vec3::ZERO)];
        c.vivir(paso, (suyo, actor.giro, actor.estado.segura, montado), meta, manos, &mut azar);
        let accion = match c.hace {
            Hace::Planea | Hace::Dispara => 0,
            Hace::Vuela | Hace::Baja => 1,
            Hace::Posa => 2,
            Hace::Embiste | Hace::Escapa => 3,
        };
        if g.accion != accion {
            g.accion = accion;
        }
        tr.translation = pos(c.lugar.x, c.lugar.y, c.lugar.z);
        tr.rotation = rot(c.angulo.to_array());
    }
}

/// Las ordenes se eligen en la barra como una habilidad, o con Alt y de 1 a 4.
fn elegir(mut sucesos: MessageReader<Suceso>, teclas: Res<ButtonInput<KeyCode>>, escribe: Query<(), With<crate::ventanas::Cuadro>>, bolsa: Res<Bolsa>, mut mias: ResMut<MisHabilidades>) {
    let pulsada = sucesos.read().filter(|s| s.pantalla == "main_frame" && s.nombre == "skill_pet_click").filter_map(|s| Some(s.argumentos.first()?.numero() as u16)).last();
    let tecla = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4].into_iter().zip(ORDENES).find(|(k, _)| escribe.is_empty() && teclas.pressed(KeyCode::AltLeft) && teclas.just_pressed(*k)).map(|t| t.1);
    if let Some(n) = pulsada.or(tecla).filter(|n| ORDENES.contains(n) && lo_lleva(&bolsa)) {
        mias.elegida = Some(n);
        mias.abierta = false;
    }
    if mias.elegida.is_some_and(|n| ORDENES.contains(&n)) && !lo_lleva(&bolsa) {
        mias.elegida = None;
    }
}

pub struct CuervoPlugin;

impl Plugin for CuervoPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (sacar, escuchar.run_if(resource_exists::<Red>), volar, elegir).chain().run_if(in_state(Fase::Mundo)));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn vuela(c: &mut Cuervo, n: usize, suyo: Vec3, seguro: bool, meta: Option<Vec3>) {
        let mut s = 7u32;
        for _ in 0..n {
            c.vivir(0.5, (suyo, 0.0, seguro, false), meta, [Some(suyo + Vec3::Z * 100.0); 2], &mut |de, a| {
                s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                de + (s >> 8) as f32 / (1 << 24) as f32 * (a - de)
            });
        }
    }

    #[test]
    fn acompana_embiste_y_se_posa() {
        let suyo = Vec3::new(1000.0, 1000.0, 200.0);
        let mut c = Cuervo::nuevo(Entity::PLACEHOLDER, suyo);
        vuela(&mut c, 2000, suyo, false, None);
        assert!(c.lugar.distance(suyo) < 900.0, "{}", c.lugar);
        // Sobre su blanco llega, sale por el otro lado y vuelve a volar.
        let meta = suyo + Vec3::new(400.0, 0.0, 0.0);
        c.pone(Hace::Embiste);
        (c.sigue, c.velocidad, c.gravedad, c.lugar) = (true, 25.0, 0.5, suyo + Vec3::Z * 250.0);
        let mut cerca = f32::MAX;
        for _ in 0..60 {
            vuela(&mut c, 1, suyo, false, Some(meta));
            cerca = cerca.min(c.lugar.distance(meta));
        }
        assert!(cerca < 120.0, "{cerca}");
        vuela(&mut c, 400, suyo, false, None);
        assert!(matches!(c.hace, Hace::Planea | Hace::Vuela), "{:?}", c.hace);
        vuela(&mut c, 400, suyo, true, None);
        assert_eq!((c.hace, c.lugar), (Hace::Posa, suyo + Vec3::Z * 100.0));
    }
}
