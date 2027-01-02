//! El Lado Oscuro del luchador: mientras se prepara, su sombra embiste a cada blanco y otras cinco caen sobre el
//! (`CMonkSystem::StepDarkside`).

use crate::{
    acciones::{SKILL_DARKSIDE_ATTACK, SKILL_DARKSIDE_READY},
    actores::{Actor, Heroe},
    charla::Saberes,
    efectos::{Sueltos, en_mu},
    ejes::pos,
    figuras::{Figurante, Gesto, Huesos, Sombra, Velo},
    hechizos::{Hechizo, Parte},
    mundo::{Recibido, Red},
};
use bevy::prelude::*;
use mu_datos::guiones::{De, Nace, NaceEfecto, guiones};
use mu_red::paquetes::juego;

pub const LADO_OSCURO: u16 = 263;
/// El original daba un paso por cada pieza de la ropa que dibujaba.
const PASOS: f32 = 5.0 * 25.0;
/// Las sombras que caen sobre el blanco.
const SOMBRAS: usize = 5;

/// Una de las sombras que caen (`CDummyUnit`).
struct Caida {
    de: Vec3,
    en: Vec3,
    hacia: Vec3,
    avance: f32,
    cuadro: f32,
    alfa: f32,
}

/// Como se ve una sombra ahora mismo.
#[derive(Clone, Copy)]
struct Vista {
    en: Vec3,
    giro: f32,
    cuadro: f32,
    alfa: f32,
}

/// Alguien en pleno Lado Oscuro.
#[derive(Component)]
pub struct LadoOscuro {
    /// A quien apunto.
    blanco: Option<Entity>,
    /// A quienes embiste, uno detras de otro; los cuenta el servidor, pero solo a quien lo lanza.
    blancos: Vec<Entity>,
    /// Donde estaba el ultimo blanco, por si desaparece.
    lugar: Vec3,
    dados: usize,
    hechos: usize,
    /// Fotogramas desde el ultimo golpe.
    ataque: f32,
    distancia: f32,
    solto: bool,
    caidas: Vec<Caida>,
    resto: f32,
    empezado: bool,
    espera: f32,
    /// Las figuras que se ven: la que embiste y las que caen.
    figuras: Vec<Entity>,
}

/// La figura de una sombra, y de quien es.
#[derive(Component)]
struct Espectro(Entity);

pub struct SombrasPlugin;

impl Plugin for SombrasPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (empezar, apuntar.run_if(resource_exists::<Red>), embestir, disipar).chain().after(crate::combate::gesticular));
    }
}

fn giro_hacia(d: Vec3) -> f32 {
    d.x.atan2(-d.y).to_degrees()
}

fn empezar(mut commands: Commands, mut hechizos: MessageReader<Hechizo>, saberes: Res<Saberes>, mut viejos: Query<&mut LadoOscuro>) {
    for h in hechizos.read().filter(|h| h.parte == Parte::Gesto && saberes.0.base(h.habilidad) == LADO_OSCURO) {
        let figuras = viejos.get_mut(h.quien).map(|mut l| std::mem::take(&mut l.figuras)).unwrap_or_default();
        commands.entity(h.quien).try_insert(LadoOscuro {
            blanco: h.blanco,
            blancos: vec![],
            lugar: Vec3::new(h.a.x, h.a.y, 0.0),
            dados: 0,
            hechos: 0,
            ataque: 1.0,
            distancia: 0.0,
            solto: false,
            caidas: vec![],
            resto: 0.0,
            empezado: false,
            espera: 0.5,
            figuras,
        });
    }
}

/// Los blancos que elige el servidor para quien lo lanza.
fn apuntar(mut recibidos: MessageReader<Recibido>, red: Res<Red>, mut heroe: Query<&mut LadoOscuro, With<Heroe>>) {
    for Recibido(m) in recibidos.read() {
        let (Some(r), Ok(mut l)) = (juego::RageAttackRangeResponse::leer(m), heroe.single_mut()) else { continue };
        l.blancos = r.targets().filter_map(|t| red.actor(t.target_id() & 0x7FFF)).collect();
        (l.dados, l.hechos, l.distancia, l.solto) = (0, 0, 0.0, false);
    }
}

fn efecto(tipo: i32, sub: i32, en: Vec3, giro: f32, luz: f32) -> NaceEfecto {
    NaceEfecto { tipo, sub, pos: en.to_array(), angulo: [90.0, 0.0, giro - 180.0], luz: [luz; 3], escala: 0.8, de: De::Yo, clave: -1.0, indice: 0, clase: 0, blanco: -1 }
}

impl LadoOscuro {
    /// Un paso del original. Devuelve lo que se ve: la embestida y las caidas.
    fn paso(&mut self, yo: Vec3, objetivo: impl Fn(Entity) -> Option<Vec3>, cuadro: f32, quien: Entity, sueltos: &mut Sueltos) -> [Option<Vista>; SOMBRAS + 1] {
        let (t, mut r) = (guiones().tipos, [None; SOMBRAS + 1]);
        let golpe = |en: Vec3, giro: f32| (Nace { tipo: t.impacto, sub: 0, pos: en.to_array(), angulo: [0.0, 0.0, giro], luz: [1.0; 3], escala: 1.0, de: De::Nadie }, None);
        let embiste = self.blancos.get(self.hechos).copied();
        if let Some(b) = embiste {
            self.lugar = objetivo(b).unwrap_or(self.lugar);
            let d = self.lugar - yo;
            let (lejos, hacia, giro) = (d.length(), d.normalize_or_zero(), giro_hacia(d));
            self.distancia += 1.0;
            let avance = |f: f32| f * f * 0.05;
            let (ahora, luego) = (avance(self.distancia), avance(self.distancia + 1.0));
            let en = yo + hacia * ahora;
            if ahora > 30.0 && !self.solto {
                self.solto = true;
                sueltos.efectos.push((efecto(t.onda, 3, en, giro, 1.0), Some(quien)));
            }
            if lejos > ahora && lejos < luego {
                sueltos.particulas.push(golpe(self.lugar, giro));
            }
            if let Some(v) = r.first_mut() {
                *v = Some(Vista { en, giro, cuadro: ((self.ataque.floor() + 1.0) * 0.2).min(1.9), alfa: 1.0 });
            }
            if self.dados > self.hechos {
                self.hechos += 1;
                (self.distancia, self.solto) = (0.0, false);
            }
        }
        if self.dados > 0 {
            let n = self.caidas.len();
            if n < SOMBRAS && cuadro > n as f32 * 2.0 {
                if let Some(p) = self.blancos.get(self.hechos).copied().or(self.blanco).and_then(objetivo) {
                    self.lugar = p;
                }
                let de = self.lugar + Quat::from_rotation_z((60.0 * n as f32).to_radians()) * Vec3::new(150.0, 150.0, 0.0);
                self.caidas.push(Caida { de, en: de, hacia: (self.lugar - de).normalize_or_zero(), avance: 0.0, cuadro: 0.0, alfa: 0.2 });
            }
            let quedan = self.hechos < self.blancos.len();
            for (c, v) in self.caidas.iter_mut().zip(r.iter_mut().skip(1)) {
                let lejos = c.de.distance(c.en);
                c.alfa = if lejos > 300.0 { (c.alfa - 0.07).max(0.0) } else { (c.alfa + 0.02).min(0.6) };
                if lejos > 500.0 {
                    continue;
                }
                c.avance += 0.7;
                let antes = c.cuadro;
                c.cuadro = (c.cuadro + 0.05).min(1.9);
                c.en += c.hacia * c.avance * 0.7;
                let giro = giro_hacia(c.en - c.de);
                let pasa = |n: f32| antes < n && c.cuadro >= n;
                // Duraba dos pasos.
                if pasa(1.5) || pasa(1.55) {
                    sueltos.efectos.push((efecto(t.onda, 4, c.en, giro, 0.2), Some(quien)));
                }
                if quedan && (pasa(1.0) || pasa(1.05)) {
                    sueltos.particulas.push(golpe(self.lugar, giro));
                }
                *v = Some(Vista { en: c.en, giro, cuadro: c.cuadro, alfa: c.alfa });
            }
        }
        r
    }
}

fn embestir(
    mut commands: Commands,
    tiempo: Res<Time>,
    mut oscuros: Query<(Entity, &mut LadoOscuro, &mut Actor, &Gesto, &Huesos, &Figurante, &Transform, Has<Heroe>), Without<Espectro>>,
    lugares: Query<&GlobalTransform>,
    mut espectros: Query<(&mut Transform, &mut Visibility, &mut Huesos, &mut Velo), (With<Espectro>, Without<LadoOscuro>)>,
    mut sueltos: ResMut<Sueltos>,
) {
    let fotogramas = tiempo.delta_secs() * 25.0;
    for (e, mut l, mut actor, gesto, huesos, figura, lugar, heroe) in &mut oscuros {
        if gesto.accion != SKILL_DARKSIDE_READY || l.empezado && huesos.termino() {
            l.espera -= tiempo.delta_secs();
            if l.empezado || l.espera <= 0.0 {
                commands.entity(e).try_remove::<(LadoOscuro, Velo)>();
            }
            continue;
        }
        l.empezado = true;
        // Se vuelve siempre hacia el mismo lado (`UpdateDrawnCharacterEffects`).
        actor.giro = 45.0;
        // Su cuerpo se desvanece y vuelve (`RageFighterEffect`).
        let parte = huesos.cuadro() / huesos.claves().max(1) as f32;
        commands.entity(e).try_insert(Velo::Alfa((1.0 - (parte * std::f32::consts::PI).sin() * 0.7).clamp(0.0, 1.0)));
        // `UseSkillRagePosition`: cada tantos fotogramas, el siguiente blanco. De los demas solo se sabe el primero.
        l.ataque += fotogramas;
        let cuantos = if heroe { l.blancos.len() } else { 1 };
        if l.dados < cuantos && l.ataque >= (62.5 / gesto.velocidad.max(1.0)).floor() {
            l.dados += 1;
            l.ataque = 1.0;
        }
        l.resto += tiempo.delta_secs().min(0.1) * PASOS;
        let yo = Vec3::from(en_mu(lugar.translation));
        let objetivo = |b: Entity| lugares.get(b).ok().map(|t| Vec3::from(en_mu(t.translation())));
        let mut vistas = None;
        while l.resto >= 1.0 {
            l.resto -= 1.0;
            vistas = Some(l.paso(yo, objetivo, huesos.cuadro(), e, &mut sueltos));
        }
        while l.figuras.len() <= SOMBRAS {
            // Solo la ropa, sin los brillos de su nivel, ni lo que cuelga, ni sombra.
            let f = Figurante { esqueleto: figura.esqueleto.clone(), piezas: figura.piezas.clone(), oculta: figura.oculta.clone(), lustres: vec![None; figura.piezas.len()], sombra: Sombra::Ninguna, ..default() };
            let s = commands.spawn((Espectro(e), f, Gesto { accion: SKILL_DARKSIDE_ATTACK, velocidad: 0.0, repite: false }, Transform::from_scale(lugar.scale), Visibility::Hidden, Velo::Suma(0.0)));
            l.figuras.push(s.id());
        }
        for (s, v) in l.figuras.iter().zip(vistas.into_iter().flatten()) {
            let Ok((mut t, mut visible, mut h, mut velo)) = espectros.get_mut(*s) else { continue };
            let Some(v) = v else {
                visible.set_if_neq(Visibility::Hidden);
                continue;
            };
            (t.translation, t.rotation) = (pos(v.en.x, v.en.y, v.en.z), Quat::from_rotation_y(v.giro.to_radians()));
            h.poner(v.cuadro);
            velo.set_if_neq(Velo::Suma(v.alfa));
            visible.set_if_neq(Visibility::Inherited);
        }
    }
}

/// Las sombras de quien ya ha acabado, o ya no esta.
fn disipar(mut commands: Commands, espectros: Query<(Entity, &Espectro)>, oscuros: Query<(), With<LadoOscuro>>) {
    for (e, _) in espectros.iter().filter(|(_, s)| !oscuros.contains(s.0)) {
        commands.entity(e).try_despawn();
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::indexing_slicing)]
mod pruebas {
    use super::*;

    #[test]
    fn embiste_y_luego_caen_las_sombras() {
        let quien = Entity::PLACEHOLDER;
        let mut l = LadoOscuro { blanco: Some(quien), blancos: vec![quien], lugar: Vec3::ZERO, dados: 0, hechos: 0, ataque: 1.0, distancia: 0.0, solto: false, caidas: vec![], resto: 0.0, empezado: true, espera: 0.0, figuras: vec![] };
        let (meta, mut sueltos) = (Vec3::new(60.0, 0.0, 0.0), Sueltos::default());
        for _ in 0..40 {
            let v = l.paso(Vec3::ZERO, |_| Some(meta), 1.0, quien, &mut sueltos);
            assert!(v[0].is_some() && v[1].is_none());
        }
        // Ha llegado a los 80: solto la onda a los 30 y el impacto al cruzar a quien embiste.
        assert_eq!((sueltos.efectos.len(), sueltos.particulas.len()), (1, 1));
        l.dados = 1;
        l.paso(Vec3::ZERO, |_| Some(meta), 9.0, quien, &mut sueltos);
        for _ in 0..60 {
            let v = l.paso(Vec3::ZERO, |_| Some(meta), 9.0, quien, &mut sueltos);
            assert!(v[0].is_none());
        }
        assert_eq!(l.caidas.len(), SOMBRAS);
        // Cada una empieza a unos dos pasos y acaba al otro lado.
        for c in &l.caidas {
            assert!((c.de.distance(meta) - 212.1).abs() < 0.1 && c.de.distance(c.en) > 500.0);
        }
    }
}
