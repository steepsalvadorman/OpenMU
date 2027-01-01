//! El aspecto de las habilidades. El original tiene un codigo distinto para cada una; aqui cada una es una lista corta de piezas
//! (proyectil, lluvia, anillo, rayo...) con los modelos, las imagenes y los sonidos originales.

use crate::{
    actores::{Actor, Heroe},
    ajustes::{Ajustes, Calidad},
    charla::Saberes,
    ejes::*,
    figuras::{Chispa, Figurante, Figuras, Gesto},
    guion::Orden,
    mapas::Terreno,
    mundo::{Recibido, Red},
    sonido::Suena,
    vestuario::CUADROS,
};
use bevy::{light::NotShadowCaster, prelude::*};
use mu_datos::estilos::Numero;
use mu_red::paquetes::juego;

/// Las piezas vivas a la vez; una avalancha de habilidades no frena el juego.
const TOPE: usize = 600;

/// Alguien lanza una habilidad. Los puntos son del mapa, en unidades del MU.
#[derive(Message, Clone, Copy)]
pub struct Hechizo {
    pub habilidad: u16,
    pub de: Vec2,
    pub a: Vec2,
    pub giro: f32,
}

#[derive(Clone, Copy)]
enum Donde {
    Origen,
    Destino,
}
use Donde::{Destino, Origen};

/// Colores en la escala de luces del original.
type Luz = [f32; 3];

#[derive(Clone, Copy)]
enum Pieza {
    /// Un modelo que va de quien lanza a su destino y deja una estela.
    Vuela { modelo: &'static str, escala: f32, rapidez: f32, estela: Luz },
    /// Varios a la vez, abiertos en abanico.
    Abanico { modelo: &'static str, cuantos: u8, grados: f32, escala: f32, rapidez: f32, estela: Luz },
    /// Cosas que caen del cielo sobre una zona.
    Cae { modelo: &'static str, cuantos: u8, radio: f32, escala: f32, chispas: Luz },
    /// Un modelo que aparece en un sitio y hace su movimiento una vez.
    Brota { modelo: &'static str, escala: f32, segundos: f32, donde: Donde },
    /// Una imagen en el suelo que crece y se apaga.
    Anillo { imagen: &'static str, luz: Luz, de: f32, a: f32, segundos: f32, donde: Donde },
    /// Luces que salen en todas direcciones.
    Estalla { imagen: &'static str, luz: Luz, cuantos: u8, fuerza: f32, tamano: f32, segundos: f32, donde: Donde },
    /// Luces que suben dando vueltas.
    Sube { imagen: &'static str, luz: Luz, cuantos: u8, radio: f32, segundos: f32, donde: Donde },
    /// Un relampago entre los dos puntos.
    Rayo { luz: Luz, ancho: f32, segundos: f32 },
    /// Espiritus que se alejan en espiral desde quien lanza.
    Espiral { luz: Luz, cuantos: u8, radio: f32, segundos: f32 },
}
use Pieza::*;

const DESTELLO: &str = "Effect/flare01.jpg";
const CHISPA: &str = "Effect/Spark03.jpg";
const SUELO: &str = "Effect/Magic_Ground2.jpg";
const ONDA: &str = "Effect/Shockwave.jpg";
const LLAMA: &str = "Effect/Flame01.jpg";
const HUMO: &str = "Effect/smoke01.jpg";

const FUEGO: Luz = [1.0, 0.5, 0.15];
const HIELO: Luz = [0.5, 0.8, 1.0];
const AZUL: Luz = [0.3, 0.5, 1.0];
const VERDE: Luz = [0.3, 1.0, 0.4];
const ROJO: Luz = [1.0, 0.25, 0.2];
const ORO: Luz = [1.0, 0.75, 0.3];
const MORADO: Luz = [0.7, 0.35, 1.0];
const BLANCO: Luz = [0.9, 0.9, 1.0];

const FLECHA: &str = "Skill/Arrow01.glb";

/// Las piezas de cada habilidad y su sonido.
fn receta(n: u16) -> (&'static [Pieza], &'static str) {
    match n {
        1 => (&[Brota { modelo: "Skill/Poison01.glb", escala: 1.0, segundos: 1.2, donde: Destino }, Estalla { imagen: HUMO, luz: [0.3, 0.7, 0.3], cuantos: 10, fuerza: 60.0, tamano: 1.2, segundos: 1.2, donde: Destino }], "SOUND_HEART"),
        2 => (&[Cae { modelo: "Skill/Fire01.glb", cuantos: 1, radio: 0.0, escala: 1.2, chispas: FUEGO }], "SOUND_METEORITE01"),
        3 => (&[Rayo { luz: AZUL, ancho: 40.0, segundos: 0.45 }, Estalla { imagen: CHISPA, luz: AZUL, cuantos: 10, fuerza: 160.0, tamano: 1.0, segundos: 0.5, donde: Destino }], "SOUND_THUNDER01"),
        4 => (&[Vuela { modelo: "Skill/Fire01.glb", escala: 0.9, rapidez: 1100.0, estela: FUEGO }], "SOUND_METEORITE01"),
        5 => (&[Sube { imagen: LLAMA, luz: FUEGO, cuantos: 18, radio: 90.0, segundos: 1.4, donde: Destino }, Anillo { imagen: DESTELLO, luz: FUEGO, de: 200.0, a: 320.0, segundos: 1.2, donde: Destino }], "SOUND_FLAME"),
        6 | 15 => (&[Anillo { imagen: SUELO, luz: AZUL, de: 120.0, a: 260.0, segundos: 0.7, donde: Origen }, Sube { imagen: DESTELLO, luz: AZUL, cuantos: 14, radio: 50.0, segundos: 0.7, donde: Origen }, Sube { imagen: DESTELLO, luz: AZUL, cuantos: 14, radio: 50.0, segundos: 0.7, donde: Destino }], "SOUND_TELEKINESIS"),
        7 => (&[Brota { modelo: "Skill/Ice01.glb", escala: 0.9, segundos: 1.4, donde: Destino }, Estalla { imagen: CHISPA, luz: HIELO, cuantos: 10, fuerza: 120.0, tamano: 1.0, segundos: 0.8, donde: Destino }], "SOUND_ICE"),
        8 => (&[Abanico { modelo: "Skill/Storm01.glb", cuantos: 1, grados: 0.0, escala: 1.0, rapidez: 350.0, estela: [0.3, 0.4, 0.6] }], "SOUND_STORM"),
        9 => (&[Espiral { luz: MORADO, cuantos: 8, radio: 650.0, segundos: 1.6 }], "SOUND_EVIL"),
        10 | 40 => (&[Brota { modelo: "Skill/Circle01.glb", escala: 1.0, segundos: 1.6, donde: Origen }, Anillo { imagen: ONDA, luz: FUEGO, de: 100.0, a: 1100.0, segundos: 0.9, donde: Origen }, Estalla { imagen: LLAMA, luz: FUEGO, cuantos: 26, fuerza: 420.0, tamano: 1.6, segundos: 1.0, donde: Origen }], if n == 40 { "SOUND_NUKE2" } else { "SOUND_HELLFIRE" }),
        11 => (&[Vuela { modelo: "Skill/Magic02.glb", escala: 1.0, rapidez: 900.0, estela: AZUL }], "SOUND_MAGIC"),
        12 => (&[Rayo { luz: [0.3, 0.7, 1.0], ancho: 110.0, segundos: 0.9 }, Estalla { imagen: DESTELLO, luz: AZUL, cuantos: 12, fuerza: 200.0, tamano: 1.2, segundos: 0.7, donde: Destino }], "SOUND_FLASH"),
        13 => (&[Cae { modelo: "Skill/Blast01.glb", cuantos: 2, radio: 90.0, escala: 1.0, chispas: BLANCO }, Anillo { imagen: ONDA, luz: AZUL, de: 80.0, a: 420.0, segundos: 0.7, donde: Destino }], "SOUND_THUNDER01"),
        14 => (&[Brota { modelo: "Skill/Inferno01.glb", escala: 1.0, segundos: 1.3, donde: Origen }, Sube { imagen: LLAMA, luz: FUEGO, cuantos: 24, radio: 320.0, segundos: 1.3, donde: Origen }], "SOUND_FLAME"),
        17 => (&[Vuela { modelo: "Skill/Ball01.glb", escala: 0.8, rapidez: 1000.0, estela: AZUL }], "SOUND_MAGIC"),
        16 | 46 | 233 => (&[Anillo { imagen: SUELO, luz: AZUL, de: 160.0, a: 220.0, segundos: 1.2, donde: Destino }, Sube { imagen: DESTELLO, luz: AZUL, cuantos: 20, radio: 60.0, segundos: 1.2, donde: Destino }], "SOUND_SOULBARRIER"),
        26 | 234 => (&[Anillo { imagen: SUELO, luz: VERDE, de: 160.0, a: 220.0, segundos: 1.0, donde: Destino }, Sube { imagen: DESTELLO, luz: VERDE, cuantos: 16, radio: 50.0, segundos: 1.0, donde: Destino }], "SOUND_SKILL_DEFENSE"),
        27 | 18 | 217 => (&[Anillo { imagen: SUELO, luz: HIELO, de: 160.0, a: 220.0, segundos: 1.0, donde: Destino }, Sube { imagen: DESTELLO, luz: HIELO, cuantos: 16, radio: 50.0, segundos: 1.0, donde: Destino }], "SOUND_SKILL_DEFENSE"),
        28 | 64 | 218 => (&[Anillo { imagen: SUELO, luz: ROJO, de: 160.0, a: 220.0, segundos: 1.0, donde: Destino }, Sube { imagen: DESTELLO, luz: ROJO, cuantos: 16, radio: 50.0, segundos: 1.0, donde: Destino }], "SOUND_CRITICAL"),
        30..=36 => (&[Anillo { imagen: SUELO, luz: ORO, de: 120.0, a: 260.0, segundos: 1.2, donde: Origen }, Sube { imagen: DESTELLO, luz: ORO, cuantos: 18, radio: 60.0, segundos: 1.2, donde: Origen }], "SOUND_MAGIC"),
        48 | 69 | 266..=268 => (&[Anillo { imagen: ONDA, luz: ORO, de: 60.0, a: 420.0, segundos: 0.9, donde: Origen }, Sube { imagen: DESTELLO, luz: ORO, cuantos: 20, radio: 60.0, segundos: 1.1, donde: Origen }], "SOUND_SWELLLIFE"),
        19..=23 | 44 | 57 | 260 | 261 => (&[Estalla { imagen: CHISPA, luz: ORO, cuantos: 12, fuerza: 220.0, tamano: 1.2, segundos: 0.4, donde: Destino }, Estalla { imagen: DESTELLO, luz: BLANCO, cuantos: 3, fuerza: 30.0, tamano: 2.0, segundos: 0.25, donde: Destino }], "SOUND_SKILL_SWORD1"),
        55 | 56 | 49 => (&[Vuela { modelo: "Skill/SwordForce.glb", escala: 1.0, rapidez: 1100.0, estela: FUEGO }, Estalla { imagen: LLAMA, luz: FUEGO, cuantos: 8, fuerza: 120.0, tamano: 1.0, segundos: 0.5, donde: Destino }], "SOUND_SKILL_SWORD3"),
        41 | 232 => (&[Anillo { imagen: ONDA, luz: BLANCO, de: 160.0, a: 480.0, segundos: 0.5, donde: Origen }, Espiral { luz: [0.5, 0.6, 1.0], cuantos: 6, radio: 260.0, segundos: 0.7 }], "SOUND_SKILL_SWORD4"),
        42 => (&[Brota { modelo: "Skill/EarthQuake01.glb", escala: 1.0, segundos: 1.6, donde: Destino }, Anillo { imagen: ONDA, luz: ORO, de: 80.0, a: 620.0, segundos: 0.6, donde: Destino }, Estalla { imagen: HUMO, luz: [0.5, 0.42, 0.32], cuantos: 14, fuerza: 260.0, tamano: 2.0, segundos: 1.0, donde: Destino }], "SOUND_FURY_STRIKE1"),
        43 => (&[Estalla { imagen: CHISPA, luz: HIELO, cuantos: 18, fuerza: 260.0, tamano: 1.3, segundos: 0.5, donde: Destino }, Rayo { luz: HIELO, ancho: 30.0, segundos: 0.3 }], "SOUND_SKILL_SWORD3"),
        47 | 45 => (&[Vuela { modelo: "Skill/Piercing.glb", escala: 1.0, rapidez: 1400.0, estela: HIELO }], "SOUND_ATTACK_SPEAR"),
        24 | 235 => (&[Abanico { modelo: FLECHA, cuantos: 3, grados: 14.0, escala: 1.0, rapidez: 1500.0, estela: BLANCO }], "SOUND_BOW01"),
        51 => (&[Vuela { modelo: FLECHA, escala: 1.0, rapidez: 1500.0, estela: HIELO }, Brota { modelo: "Skill/Ice02.glb", escala: 0.9, segundos: 1.2, donde: Destino }], "SOUND_BOW01"),
        52 | 77 => (&[Abanico { modelo: "Skill/ArrowSteel01.glb", cuantos: 1, grados: 0.0, escala: 1.0, rapidez: 1700.0, estela: ORO }], "SOUND_BOW01"),
        38 => (&[Cae { modelo: "Skill/Fire01.glb", cuantos: 2, radio: 110.0, escala: 1.1, chispas: VERDE }, Estalla { imagen: HUMO, luz: [0.3, 0.7, 0.2], cuantos: 18, fuerza: 190.0, tamano: 2.0, segundos: 1.6, donde: Destino }], "SOUND_DEATH_POISON1"),
        39 => (&[Cae { modelo: "Skill/blizzard.glb", cuantos: 10, radio: 220.0, escala: 1.0, chispas: HIELO }], "SOUND_SUDDEN_ICE1"),
        60 | 66 | 65 | 230 => (&[Vuela { modelo: "Skill/m_waves.glb", escala: 1.0, rapidez: 1200.0, estela: AZUL }], "SOUND_ATTACK_SPEAR"),
        61 | 74 => (&[Abanico { modelo: "Skill/PierPart.glb", cuantos: 3, grados: 10.0, escala: 1.0, rapidez: 1200.0, estela: FUEGO }, Estalla { imagen: LLAMA, luz: FUEGO, cuantos: 10, fuerza: 200.0, tamano: 1.3, segundos: 0.6, donde: Destino }], "SOUND_METEORITE01"),
        62 => (&[Anillo { imagen: ONDA, luz: ORO, de: 80.0, a: 900.0, segundos: 0.8, donde: Origen }, Estalla { imagen: HUMO, luz: [0.5, 0.42, 0.32], cuantos: 22, fuerza: 420.0, tamano: 2.4, segundos: 1.1, donde: Origen }], "SOUND_EARTH_QUAKE"),
        63 => (&[Anillo { imagen: SUELO, luz: MORADO, de: 120.0, a: 420.0, segundos: 1.2, donde: Origen }], "SOUND_PART_TELEPORT"),
        78 => (&[Abanico { modelo: "Skill/darkfirescrem01.glb", cuantos: 3, grados: 16.0, escala: 1.0, rapidez: 800.0, estela: FUEGO }], "SOUND_FIRE_SCREAM"),
        76 => (&[Rayo { luz: MORADO, ancho: 60.0, segundos: 0.6 }, Estalla { imagen: DESTELLO, luz: MORADO, cuantos: 16, fuerza: 260.0, tamano: 1.4, segundos: 0.8, donde: Destino }], "SOUND_FENRIR_SKILL"),
        214 => (&[Rayo { luz: ROJO, ancho: 45.0, segundos: 0.6 }, Estalla { imagen: DESTELLO, luz: BLANCO, cuantos: 8, fuerza: 120.0, tamano: 1.0, segundos: 0.5, donde: Destino }], "SOUND_SKILL_CHAIN_LIGHTNING"),
        215 => (&[Rayo { luz: AZUL, ancho: 45.0, segundos: 0.6 }, Estalla { imagen: DESTELLO, luz: BLANCO, cuantos: 8, fuerza: 120.0, tamano: 1.0, segundos: 0.5, donde: Destino }], "SOUND_SKILL_CHAIN_LIGHTNING"),
        219 | 221 | 222 => (&[Anillo { imagen: SUELO, luz: MORADO, de: 200.0, a: 320.0, segundos: 1.3, donde: Destino }, Sube { imagen: DESTELLO, luz: MORADO, cuantos: 18, radio: 90.0, segundos: 1.3, donde: Destino }], "SOUND_SUMMON_SKILL_SLEEP"),
        223..=225 => (&[Cae { modelo: "Skill/Fire01.glb", cuantos: 4, radio: 200.0, escala: 1.1, chispas: MORADO }, Anillo { imagen: ONDA, luz: MORADO, de: 80.0, a: 560.0, segundos: 0.8, donde: Destino }], "SOUND_METEORITE01"),
        236 => (&[Abanico { modelo: "Skill/SwordForce.glb", cuantos: 3, grados: 18.0, escala: 1.2, rapidez: 1100.0, estela: FUEGO }], "SOUND_SKILL_FLAME_STRIKE"),
        237 => (&[Cae { modelo: "Skill/Blast01.glb", cuantos: 6, radio: 320.0, escala: 1.0, chispas: AZUL }, Anillo { imagen: ONDA, luz: AZUL, de: 100.0, a: 900.0, segundos: 0.9, donde: Origen }], "SOUND_SKILL_GIGANTIC_STORM"),
        238 => (&[Abanico { modelo: "Skill/darkspirit.glb", cuantos: 3, grados: 16.0, escala: 0.9, rapidez: 700.0, estela: MORADO }], "SOUND_SKILL_CAOTIC"),
        262..=265 | 269 | 270 => (&[Anillo { imagen: ONDA, luz: ORO, de: 80.0, a: 480.0, segundos: 0.5, donde: Destino }, Estalla { imagen: CHISPA, luz: ORO, cuantos: 18, fuerza: 320.0, tamano: 1.4, segundos: 0.6, donde: Destino }], "SOUND_RAGESKILL_STAMP_ATTACK"),
        _ => (&[Estalla { imagen: DESTELLO, luz: BLANCO, cuantos: 8, fuerza: 120.0, tamano: 1.0, segundos: 0.5, donde: Destino }], "SOUND_MAGIC"),
    }
}

/// Lo que dura algo de un efecto, y lo que hace al acabar.
#[derive(Component)]
struct Vida {
    pasado: f32,
    total: f32,
}

/// Va de un punto a otro durante su vida, sobre el suelo o cayendo.
#[derive(Component)]
struct Viaje {
    de: Vec3,
    a: Vec3,
    /// La luz de su estela y de su choque.
    luz: Luz,
    falta: f32,
}

/// Un trozo que se mueve por su cuenta, en metros por segundo.
#[derive(Component)]
struct Suelto {
    rapidez: Vec3,
    peso: f32,
}

/// Gira alrededor de un punto mientras se aleja.
#[derive(Component)]
struct Orbita {
    centro: Vec3,
    angulo: f32,
    radio: f32,
    falta: f32,
    luz: Luz,
}

/// Una imagen cuya luz se apaga y cuyo tamano cambia.
#[derive(Component)]
struct Apaga {
    material: Handle<StandardMaterial>,
    luz: Luz,
    /// Solo lo plano cambia de tamano; los destellos lo llevan en su chispa.
    plano: Option<(f32, f32)>,
}

pub struct HechizosPlugin;

impl Plugin for HechizosPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Hechizo>()
            .add_systems(Update, (ordenes, escuchar.run_if(resource_exists::<Red>), lanzar, mover, orbitar, apagar).chain().run_if(resource_exists::<Terreno>));
    }
}

/// Las habilidades de los demas, que cuenta el servidor. Las propias las avisa quien las lanza.
fn escuchar(mut recibidos: MessageReader<Recibido>, red: Res<Red>, actores: Query<&Actor>, mut hechizos: MessageWriter<Hechizo>) {
    for Recibido(m) in recibidos.read() {
        let (quien, habilidad, a) = if let Some(s) = juego::SkillAnimation::leer(m) {
            let a = red.actor(s.target_id() & 0x7FFF).and_then(|e| actores.get(e).ok()).map(|a| a.pos);
            (s.player_id(), s.skill_id(), a)
        } else if let Some(s) = juego::AreaSkillAnimation::leer(m) {
            (s.player_id(), s.skill_id(), Some(crate::actores::centro((s.point_x().into(), s.point_y().into()))))
        } else {
            continue;
        };
        let id = quien & 0x7FFF;
        if id == red.yo() {
            continue;
        }
        if let Some(q) = red.actor(id).and_then(|e| actores.get(e).ok()) {
            hechizos.write(Hechizo { habilidad, de: q.pos, a: a.unwrap_or(q.pos), giro: q.giro });
        }
    }
}

/// `hechizo n`: el aspecto de una habilidad, desde el heroe hacia cuatro casillas mas alla, sin lanzarla de verdad.
fn ordenes(mut recibidas: MessageReader<Orden>, heroe: Query<&Actor, With<Heroe>>, mut hechizos: MessageWriter<Hechizo>) {
    for o in recibidas.read().filter(|o| o.nombre == "hechizo") {
        if let (Ok(h), Ok(habilidad)) = (heroe.single(), o.resto.trim().parse()) {
            hechizos.write(Hechizo { habilidad, de: h.pos, a: h.pos + Vec2::new(300.0, 260.0), giro: h.giro });
        }
    }
}

/// Un numero entre 0 y 1 que cambia con cada llamada.
struct Azar(u32);

impl Azar {
    fn uno(&mut self) -> f32 {
        // Xorshift: basta para repartir chispas.
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 % 10_000) as f32 / 10_000.0
    }

    fn giro(&mut self) -> f32 {
        self.uno() * std::f32::consts::TAU
    }
}

/// Lo que hace falta para crear las piezas.
struct Taller<'a, 'w, 's> {
    commands: Commands<'w, 's>,
    figuras: &'a mut Figuras,
    imagenes: &'a mut Assets<Image>,
    materiales: &'a mut Assets<StandardMaterial>,
    terreno: &'a Terreno,
    azar: Azar,
    /// Cuantas piezas caben aun.
    caben: usize,
    /// Con calidad baja salen la mitad.
    parte: f32,
}

impl Taller<'_, '_, '_> {
    fn punto(&self, p: Vec2, alto: f32) -> Vec3 {
        pos(p.x, p.y, self.terreno.mapa.altura(p.x, p.y) + alto)
    }

    fn material(&mut self, imagen: &str, luz: Luz) -> Option<Handle<StandardMaterial>> {
        let ruta = self.figuras.ruta(imagen);
        let imagen = self.figuras.textura(&ruta, self.imagenes)?;
        let mut m = StandardMaterial { base_color_texture: Some(imagen), base_color: claro(luz, 1.0), ..crate::mapas::mate() };
        crate::mapas::sumar_luz(&mut m);
        Some(self.materiales.add(m))
    }

    fn cuantos(&mut self, n: u8) -> usize {
        let n = ((f32::from(n) * self.parte).ceil() as usize).min(self.caben);
        self.caben -= n;
        n
    }

    /// Luces sueltas que comparten material y se apagan juntas.
    fn luces(&mut self, imagen: &str, luz: Luz, segundos: f32, tamano: f32, donde: &[(Vec3, Vec3, f32)], malla: &Handle<Mesh>) {
        let Some(material) = self.material(imagen, luz) else { return };
        let lado = if imagen == CHISPA { 32.0 } else { 64.0 };
        for (i, (en, rapidez, peso)) in donde.iter().enumerate() {
            let mut e = self.commands.spawn((
                Vida { pasado: 0.0, total: segundos },
                Suelto { rapidez: *rapidez, peso: *peso },
                Chispa::suelta(Numero::Fijo(tamano), lado),
                Mesh3d(malla.clone()),
                MeshMaterial3d(material.clone()),
                NotShadowCaster,
                Transform::from_translation(*en),
            ));
            // Una sola se encarga de apagar el material de todas.
            if i == 0 {
                e.insert(Apaga { material: material.clone(), luz, plano: None });
            }
        }
    }

    fn modelo(&mut self, archivo: &str, en: Vec3, giro: f32, escala: f32, segundos: f32, repite: bool) -> Entity {
        self.commands
            .spawn((
                Vida { pasado: 0.0, total: segundos },
                Figurante { esqueleto: archivo.to_owned(), ..default() },
                Gesto { accion: 0, velocidad: 0.25 * CUADROS, repite },
                Transform { translation: en, rotation: rot([0.0, 0.0, giro]), scale: Vec3::splat(escala * U) },
                Visibility::default(),
            ))
            .id()
    }
}

/// Las luces del original se suman en la pantalla sin corregir; aqui, para que se vean igual de fuertes, van en lineal.
fn claro(luz: Luz, fuerza: f32) -> Color {
    let [r, g, b] = luz.map(|c| c * fuerza * 1.6);
    Color::linear_rgb(r, g, b)
}

/// El giro del original para mirar hacia una direccion del mapa.
fn hacia(d: Vec2) -> f32 {
    d.x.atan2(-d.y).to_degrees()
}

fn lanzar(
    commands: Commands,
    mut pedidos: MessageReader<Hechizo>,
    saberes: Res<Saberes>,
    terreno: Res<Terreno>,
    ajustes: Res<Ajustes>,
    tiempo: Res<Time>,
    mut figuras: ResMut<Figuras>,
    mut imagenes: ResMut<Assets<Image>>,
    mut materiales: ResMut<Assets<StandardMaterial>>,
    mut mallas: ResMut<Assets<Mesh>>,
    vivas: Query<(), With<Vida>>,
    mut suena: MessageWriter<Suena>,
) {
    if pedidos.is_empty() {
        return;
    }
    let figuras = figuras.bypass_change_detection();
    let malla = figuras.cuadrado(&mut mallas);
    let mut t = Taller {
        commands,
        figuras,
        imagenes: &mut imagenes,
        materiales: &mut materiales,
        terreno: &terreno,
        azar: Azar((tiempo.elapsed_secs() * 1000.0) as u32 | 1),
        caben: TOPE.saturating_sub(vivas.iter().len()),
        parte: if ajustes.calidad == Calidad::Baja { 0.5 } else { 1.0 },
    };
    for h in pedidos.read() {
        let (piezas, sonido) = receta(saberes.0.base(h.habilidad));
        suena.write(Suena::En(sonido, h.de));
        for p in piezas {
            if t.caben == 0 {
                break;
            }
            poner(&mut t, p, h, &malla);
        }
    }
}

fn poner(t: &mut Taller, p: &Pieza, h: &Hechizo, malla: &Handle<Mesh>) {
    let en = |d: Donde| if matches!(d, Origen) { h.de } else { h.a };
    let d = h.a - h.de;
    let rumbo = if d.length() > 1.0 { hacia(d) } else { h.giro };
    match *p {
        Vuela { modelo, escala, rapidez, estela } => {
            t.caben -= 1;
            let segundos = (d.length() / rapidez).clamp(0.05, 1.5);
            let (de, a) = (t.punto(h.de, 110.0), t.punto(h.a, 90.0));
            let e = t.modelo(modelo, de, rumbo, escala, segundos, true);
            t.commands.entity(e).insert(Viaje { de, a, luz: estela, falta: 0.0 });
        }
        Abanico { modelo, cuantos, grados, escala, rapidez, estela } => {
            let lejos = 700.0;
            for i in 0..cuantos {
                let g = rumbo + (f32::from(i) - f32::from(cuantos - 1) / 2.0) * grados;
                let r = g.to_radians();
                let fin = h.de + Vec2::new(r.sin(), -r.cos()) * lejos;
                let (de, a) = (t.punto(h.de, 110.0), t.punto(fin, 110.0));
                let e = t.modelo(modelo, de, g, escala, lejos / rapidez, true);
                t.commands.entity(e).insert(Viaje { de, a, luz: estela, falta: 0.0 });
            }
            t.caben = t.caben.saturating_sub(cuantos.into());
        }
        Cae { modelo, cuantos, radio, escala, chispas } => {
            for i in 0..t.cuantos(cuantos) {
                let (g, r) = (t.azar.giro(), t.azar.uno().sqrt() * radio);
                let a = t.punto(h.a + Vec2::from_angle(g) * r, 10.0);
                // Cada uno sale un poco mas arriba y llega un poco mas tarde.
                let tarde = i as f32 * 0.06;
                let de = a + Vec3::new(1.2, 7.0 + tarde * 14.0, 1.2);
                let e = t.modelo(modelo, de, rumbo, escala, 0.45 + tarde, true);
                t.commands.entity(e).insert(Viaje { de, a, luz: chispas, falta: 0.0 });
            }
        }
        Brota { modelo, escala, segundos, donde } => {
            t.caben -= 1;
            let lugar = t.punto(en(donde), 0.0);
            t.modelo(modelo, lugar, rumbo, escala, segundos, false);
        }
        Anillo { imagen, luz, de, a, segundos, donde } => {
            let lugar = t.punto(en(donde), 12.0);
            let Some(material) = t.material(imagen, luz) else { return };
            t.caben -= 1;
            t.commands.spawn((
                Vida { pasado: 0.0, total: segundos },
                Apaga { material: material.clone(), luz, plano: Some((de * U, a * U)) },
                Mesh3d(malla.clone()),
                MeshMaterial3d(material),
                NotShadowCaster,
                Transform { translation: lugar, rotation: Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2), scale: Vec3::splat(de * U) },
            ));
        }
        Estalla { imagen, luz, cuantos, fuerza, tamano, segundos, donde } => {
            let centro = t.punto(en(donde), 80.0);
            let trozos: Vec<_> = (0..t.cuantos(cuantos))
                .map(|_| {
                    let (g, alto, r) = (t.azar.giro(), t.azar.uno() * 1.4 - 0.3, 0.4 + t.azar.uno() * 0.6);
                    (centro, Vec3::new(g.cos(), alto, g.sin()) * fuerza * U * r / segundos.max(0.1), if imagen == CHISPA { 6.0 } else { 0.0 })
                })
                .collect();
            t.luces(imagen, luz, segundos, tamano, &trozos, malla);
        }
        Sube { imagen, luz, cuantos, radio, segundos, donde } => {
            let centro = en(donde);
            let trozos: Vec<_> = (0..t.cuantos(cuantos))
                .map(|_| {
                    let (g, r, alto) = (t.azar.giro(), t.azar.uno().sqrt() * radio, t.azar.uno());
                    (t.punto(centro + Vec2::from_angle(g) * r, alto * 60.0), Vec3::Y * (0.5 + alto) * 1.6 / segundos, 0.0)
                })
                .collect();
            t.luces(imagen, luz, segundos, if imagen == LLAMA { 1.5 } else { 0.7 }, &trozos, malla);
        }
        Rayo { luz, ancho, segundos } => rayo(t, (t.punto(h.de, 120.0), t.punto(h.a, 70.0)), luz, ancho, segundos, malla),
        Espiral { luz, cuantos, radio, segundos } => {
            let centro = t.punto(h.de, 90.0);
            for i in 0..cuantos {
                t.commands.spawn((
                    Vida { pasado: 0.0, total: segundos },
                    Orbita { centro, angulo: f32::from(i) / f32::from(cuantos) * std::f32::consts::TAU, radio: radio * U, falta: 0.0, luz },
                    Transform::from_translation(centro),
                ));
            }
            t.caben = t.caben.saturating_sub(cuantos.into());
        }
    }
}

/// Un relampago: tramos quebrados de la imagen original, de cara a la camara, que nunca gira.
fn rayo(t: &mut Taller, (de, a): (Vec3, Vec3), luz: Luz, ancho: f32, segundos: f32, malla: &Handle<Mesh>) {
    let Some(material) = t.material("Effect/JointThunder01.jpg", luz) else { return };
    let d = a - de;
    if d.length() < 0.2 {
        return;
    }
    let camara = crate::camara::MIRA;
    for doble in 0..2 {
        let n = ((d.length() / 0.8).ceil() as usize).clamp(2, 14).min(t.caben);
        t.caben -= n;
        let mut antes = de;
        for i in 1..=n {
            let recto = de + d * i as f32 / n as f32;
            let desvio = if i == n { Vec3::ZERO } else { Vec3::new(t.azar.uno() - 0.5, t.azar.uno() - 0.5, t.azar.uno() - 0.5) * 0.7 };
            let ahora = recto + desvio;
            let tramo = ahora - antes;
            let x = tramo.normalize_or(Vec3::X);
            let y = camara.cross(x).normalize_or(Vec3::Y);
            let mut e = t.commands.spawn((
                Vida { pasado: 0.0, total: segundos },
                Mesh3d(malla.clone()),
                MeshMaterial3d(material.clone()),
                NotShadowCaster,
                Transform {
                    translation: (antes + ahora) / 2.0,
                    rotation: Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))),
                    scale: Vec3::new(tramo.length() * 1.1, ancho * U, 1.0),
                },
            ));
            if i == 1 && doble == 0 {
                e.insert(Apaga { material: material.clone(), luz, plano: None });
            }
            antes = ahora;
        }
    }
}

/// Mueve los proyectiles y lo suelto, deja estelas y quita lo que termina.
fn mover(
    mut commands: Commands,
    tiempo: Res<Time>,
    mut vivas: Query<(Entity, &mut Vida, Option<&mut Viaje>, Option<&mut Suelto>, &mut Transform)>,
    mut figuras: ResMut<Figuras>,
    mut imagenes: ResMut<Assets<Image>>,
    mut materiales: ResMut<Assets<StandardMaterial>>,
    mut mallas: ResMut<Assets<Mesh>>,
    terreno: Res<Terreno>,
) {
    let dt = tiempo.delta_secs();
    let mut estelas: Vec<(Vec3, Luz, bool)> = vec![];
    for (_, v, viaje, suelto, mut t) in &mut vivas {
        if let Some(mut s) = suelto {
            s.rapidez.y -= s.peso * dt;
            t.translation += s.rapidez * dt;
        }
        let Some(mut w) = viaje else { continue };
        let k = (v.pasado / v.total).clamp(0.0, 1.0);
        t.translation = w.de.lerp(w.a, k);
        w.falta -= dt;
        let llega = v.pasado + dt >= v.total;
        if w.falta <= 0.0 || llega {
            w.falta = 0.035;
            estelas.push((t.translation, w.luz, llega));
        }
    }
    if !estelas.is_empty() {
        let caben = TOPE.saturating_sub(vivas.iter().len());
        let figuras = figuras.bypass_change_detection();
        let malla = figuras.cuadrado(&mut mallas);
        let mut t = Taller { commands: commands.reborrow(), figuras, imagenes: &mut imagenes, materiales: &mut materiales, terreno: &terreno, azar: Azar((tiempo.elapsed_secs() * 917.0) as u32 | 1), caben, parte: 1.0 };
        for (en, luz, llega) in estelas.into_iter().take(caben / 8) {
            if llega {
                let trozos: Vec<_> = (0..8)
                    .map(|_| {
                        let (g, alto) = (t.azar.giro(), t.azar.uno());
                        (en, Vec3::new(g.cos(), alto, g.sin()) * 2.6, 5.0)
                    })
                    .collect();
                t.luces(CHISPA, luz, 0.45, 1.1, &trozos, &malla);
                t.luces(DESTELLO, luz, 0.25, 2.2, &[(en, Vec3::ZERO, 0.0)], &malla);
            } else {
                t.luces(DESTELLO, luz, 0.28, 0.8, &[(en, Vec3::ZERO, 0.0)], &malla);
            }
        }
    }
    for (e, mut v, ..) in &mut vivas {
        v.pasado += dt;
        if v.pasado >= v.total {
            commands.entity(e).try_despawn();
        }
    }
}

/// Los espiritus se alejan girando y dejan su rastro.
fn orbitar(
    commands: Commands,
    tiempo: Res<Time>,
    mut orbitas: Query<(&Vida, &mut Orbita)>,
    vivas: Query<(), With<Vida>>,
    mut figuras: ResMut<Figuras>,
    mut imagenes: ResMut<Assets<Image>>,
    mut materiales: ResMut<Assets<StandardMaterial>>,
    mut mallas: ResMut<Assets<Mesh>>,
    terreno: Res<Terreno>,
) {
    if orbitas.is_empty() {
        return;
    }
    let figuras = figuras.bypass_change_detection();
    let malla = figuras.cuadrado(&mut mallas);
    let caben = TOPE.saturating_sub(vivas.iter().len());
    let mut t = Taller { commands, figuras, imagenes: &mut imagenes, materiales: &mut materiales, terreno: &terreno, azar: Azar(1), caben, parte: 1.0 };
    for (v, mut o) in &mut orbitas {
        o.falta -= tiempo.delta_secs();
        if o.falta > 0.0 || t.caben == 0 {
            continue;
        }
        o.falta = 0.03;
        t.caben -= 1;
        let k = v.pasado / v.total;
        let g = o.angulo + k * 7.0;
        let en = o.centro + Vec3::new(g.cos(), (k * 9.0 + o.angulo).sin() * 0.15, g.sin()) * o.radio * k.sqrt();
        t.luces(DESTELLO, o.luz, 0.35, 1.3, &[(en, Vec3::ZERO, 0.0)], &malla);
    }
}

fn apagar(mut apagan: Query<(&Vida, &Apaga, &mut Transform)>, mut materiales: ResMut<Assets<StandardMaterial>>) {
    for (v, a, mut t) in &mut apagan {
        let k = (v.pasado / v.total).clamp(0.0, 1.0);
        // Aparece de golpe y se va apagando.
        let fuerza = 1.0 - k * k;
        if let Some(mut m) = materiales.get_mut(&a.material) {
            m.base_color = claro(a.luz, fuerza);
        }
        if let Some((de, hasta)) = a.plano {
            t.scale = Vec3::splat(de + (hasta - de) * k);
        }
    }
}

/// Los archivos de modelos que se dibujan sumando luz: cada uno con las mallas que brillan, o todas si no hay ninguna.
pub const BRILLANTES: [(&str, &[u16]); 20] = [
    ("Skill/Fire01.glb", &[1]),
    ("Skill/Ice01.glb", &[0]),
    ("Skill/Circle01.glb", &[0]),
    ("Skill/Storm01.glb", &[0]),
    ("Skill/Magic02.glb", &[0]),
    ("Skill/Blast01.glb", &[0]),
    ("Skill/Inferno01.glb", &[]),
    ("Skill/blizzard.glb", &[]),
    ("Skill/Piercing.glb", &[0]),
    ("Skill/m_waves.glb", &[]),
    ("Skill/PierPart.glb", &[]),
    ("Skill/SwordForce.glb", &[]),
    ("Skill/Ball01.glb", &[]),
    ("Skill/darkfirescrem01.glb", &[]),
    ("Skill/darkspirit.glb", &[]),
    ("Skill/EarthQuake01.glb", &[0]),
    ("Skill/EarthQuake02.glb", &[0]),
    ("Skill/Circle02.glb", &[]),
    ("Skill/Laser01.glb", &[0]),
    ("Skill/Poison01.glb", &[]),
];

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_recetas_usan_archivos_y_sonidos_que_existen() {
        let datos = std::env::var_os("MU_DATA").map_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../MuMain/src/bin/Data").into(), std::path::PathBuf::from);
        let sonidos = mu_datos::sonidos::Sonidos::cargar(&datos).unwrap_or_default();
        let faltan = std::cell::RefCell::new(std::collections::BTreeSet::new());
        let pedir = |a: &'static str| {
            if mu_datos::hallar(&datos.join(a)).is_none() {
                faltan.borrow_mut().insert(a);
            }
        };
        BRILLANTES.iter().for_each(|b| pedir(b.0));
        for n in 1..600 {
            let (piezas, sonido) = receta(n);
            assert!(!piezas.is_empty());
            for p in piezas {
                match *p {
                    Vuela { modelo, .. } | Abanico { modelo, .. } | Cae { modelo, .. } | Brota { modelo, .. } => pedir(modelo),
                    Anillo { imagen, .. } | Estalla { imagen, .. } | Sube { imagen, .. } => pedir(imagen),
                    Rayo { .. } | Espiral { .. } => {}
                }
            }
            if sonidos.archivo(sonido).is_none() {
                faltan.borrow_mut().insert(sonido);
            }
        }
        assert!(faltan.borrow().is_empty(), "{faltan:?}");
    }
}
