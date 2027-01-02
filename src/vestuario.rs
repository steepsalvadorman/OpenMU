//! Que modelos lleva cada personaje y como se mueve, con las reglas del cliente original.

use crate::idioma::txt;
use crate::acciones::*;
use crate::figuras::{Colgado, Figurante, Gesto, lugar};
use bevy::prelude::*;
use mu_datos::{Objetos, brillo::Lustre, monstruos::{Cuerpo, Equipado, Monstruo}, objetos::Arma};
use mu_red::{Aspecto, Puesto};

pub const JUGADOR: &str = "Player/Player.glb";
/// Los fotogramas por segundo del original: sus velocidades estan en fotogramas de animacion por cada uno.
pub const CUADROS: f32 = 25.0;

const HUESO_ALAS: usize = 47;
const HUESO_CAPA: usize = 19;
const MANOS: [usize; 2] = [33, 42];
const ROPA: [&str; 5] = ["Helm", "Armor", "Pant", "Glove", "Boot"];

/// Las siete clases de partida.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Clase {
    Mago,
    Caballero,
    Elfa,
    Gladiador,
    Senor,
    Invocadora,
    Luchador,
}

/// La clase y su grado, de 0 a 2, a partir del numero del servidor.
pub fn clase(numero: u8) -> (Clase, u8) {
    match numero {
        0..=3 => (Clase::Mago, numero.saturating_sub(1)),
        4..=7 => (Clase::Caballero, (numero - 4).saturating_sub(1)),
        8..=11 => (Clase::Elfa, (numero - 8).saturating_sub(1)),
        12..=15 => (Clase::Gladiador, if numero > 12 { 2 } else { 0 }),
        16..=19 => (Clase::Senor, if numero > 16 { 2 } else { 0 }),
        20..=23 => (Clase::Invocadora, (numero - 20).saturating_sub(1)),
        _ => (Clase::Luchador, if numero > 24 { 2 } else { 0 }),
    }
}

/// El nombre de una clase, con las palabras del original.
pub fn nombre_clase(numero: u8) -> &'static str {
    match numero {
        0 => txt("DarkWizard"),
        2 => txt("SoulMaster"),
        3 => txt("GrandMaster"),
        4 => txt("DarkKnight"),
        6 => txt("BladeKnight"),
        7 => txt("BladeMaster"),
        8 => txt("Elf"),
        10 => txt("MuseElf"),
        11 => txt("HighElf"),
        12 => txt("MagicGladiator"),
        13 => txt("DualMaster"),
        16 => txt("DarkLord"),
        17 => txt("LordEmperor"),
        20 => txt("Summoner"),
        22 => txt("BloodySummoner"),
        23 => txt("DimensionMaster"),
        24 => txt("RageFighter"),
        25 => txt("FistMaster"),
        _ => txt("ErrorCode"),
    }
}

/// El tamano de cada clase en el mapa.
pub fn escala(c: Clase) -> f32 {
    match c {
        Clase::Mago | Clase::Caballero | Clase::Invocadora => 0.9,
        Clase::Elfa => 0.88,
        Clase::Gladiador => 0.95,
        Clase::Senor => 0.92,
        Clase::Luchador => 1.03,
    }
}

/// Lo que mide una clase mientras se elige personaje.
pub fn escala_en_fila(c: Clase) -> f32 {
    if c == Clase::Luchador { 1.35 } else { 1.2 }
}

/// El cuerpo sin ropa de una clase.
fn cuerpo(parte: &str, c: Clase, grado: u8) -> String {
    let n = c as u8 + 1;
    let grado = if grado > 0 { (grado + 1).to_string() } else { String::new() };
    format!("Player/{parte}Class{grado}{n:02}.glb")
}

/// Donde va un arma guardada en la espalda.
fn en_la_espalda(grupo: u8, n: u16, derecha: bool, luchador: bool) -> (Transform, Quat) {
    let ballesta = grupo == 4 && matches!(n, 8..=14 | 16 | 18 | 19);
    let mut t = match (grupo, n) {
        _ if ballesta => lugar([0.0, 20.0, 180.0], [-10.0, 8.0, 40.0]),
        (4, 20) => lugar([-60.0, 0.0, -80.0], [-5.0, 20.0, 0.0]),
        (4, 23) => lugar([-60.0, 0.0, -80.0], [-5.0, 20.0, -5.0]),
        (4, 24) => lugar([90.0, 0.0, -80.0], [10.0, 20.0, -5.0]),
        (4, _) | (5, 8) => lugar([70.0, 0.0, 90.0], [-10.0, 5.0, 10.0]),
        (5, 9) => lugar([70.0, 0.0, 90.0], [-10.0, 5.0, -10.0]),
        (6, 16) => lugar([30.0, 0.0, 90.0], [-20.0, 0.0, -20.0]),
        (6, 14 | 15) => lugar([50.0, 0.0, 90.0], [-28.0, 0.0, -25.0]),
        (6, 6) => lugar([30.0, 0.0, 90.0], [-15.0, 0.0, -25.0]),
        (6, _) => lugar([70.0, 0.0, 90.0], [-10.0, 0.0, 0.0]),
        _ => lugar([70.0, 0.0, 90.0], [-20.0, 5.0, 40.0]),
    };
    if luchador {
        t.translation += Vec3::new(0.0, 10.0, 25.0);
    }
    if !derecha && grupo != 6 && (grupo, n) != (4, 20) {
        if luchador {
            t.translation.y += 7.0;
        }
        return pisar(t, lugar([145.0, 0.0, if luchador { 265.0 } else { 275.0 }], [0.0, 10.0, -30.0]));
    }
    (t, Quat::IDENTITY)
}

/// El producto de dos lugares como lo hace el original con el arma izquierda: escribe el resultado encima del primero mientras lo lee,
/// y el arma queda casi plana. Devuelve un lugar que aplasta y el giro que hay que dar antes.
fn pisar(a: Transform, b: Transform) -> (Transform, Quat) {
    let (a, b) = (a.to_matrix().transpose(), b.to_matrix().transpose());
    let fila = |f: Vec4| {
        let x = f.x * b.x_axis.x + f.y * b.y_axis.x + f.z * b.z_axis.x;
        let y = x * b.x_axis.y + f.y * b.y_axis.y + f.z * b.z_axis.y;
        let z = x * b.x_axis.z + y * b.y_axis.z + f.z * b.z_axis.z;
        Vec4::new(x, y, z, x * b.x_axis.w + y * b.y_axis.w + z * b.z_axis.w + f.w)
    };
    let (x, y, z) = (fila(a.x_axis), fila(a.y_axis), fila(a.z_axis));
    let m = Mat3::from_cols(x.truncate(), y.truncate(), z.truncate()).transpose();
    // m = giro * escala * dentro: los ejes de dentro son los que `m` deja perpendiculares (Jacobi).
    let mut ejes = Mat3::IDENTITY;
    for (p, q) in [(0, 1), (0, 2), (1, 2)].into_iter().cycle().take(30) {
        let (u, v) = (m * ejes.col(p), m * ejes.col(q));
        let angulo = 0.5 * (2.0 * u.dot(v)).atan2(u.length_squared() - v.length_squared());
        let (s, c) = angulo.sin_cos();
        let (e, f) = (ejes.col(p), ejes.col(q));
        *ejes.col_mut(p) = e * c + f * s;
        *ejes.col_mut(q) = f * c - e * s;
    }
    let lado = |i: usize| m * ejes.col(i);
    let largos = Vec3::new(lado(0).length(), lado(1).length(), lado(2).length());
    // El mas corto sale de los otros dos: por si solo no da un giro fiable.
    let corto = largos.min_position();
    let (i, j) = ((corto + 1) % 3, (corto + 2) % 3);
    let mut giro = Mat3::IDENTITY;
    *giro.col_mut(i) = lado(i).normalize_or_zero();
    *giro.col_mut(j) = lado(j).normalize_or_zero();
    *giro.col_mut(corto) = giro.col(i).cross(giro.col(j));
    let escala = largos.max(Vec3::splat(0.001));
    (Transform { translation: Vec3::new(x.w, y.w, z.w), rotation: Quat::from_mat3(&giro), scale: escala }, Quat::from_mat3(&ejes).inverse())
}

/// La situacion de un personaje, que decide su postura.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Estado {
    pub segura: bool,
    pub anda: bool,
    pub corre: bool,
    /// Mapa bajo el agua: Atlans, Kalima y el segundo Doppelganger acuatico.
    pub nada: bool,
}

fn monta(a: &Aspecto, n: u16) -> bool {
    a.mascota.is_some_and(|m| (m.grupo, m.numero) == (13, n))
}

pub fn vuela(a: &Aspecto, e: Estado) -> bool {
    !e.segura && a.alas.is_some()
}

/// El brillo de lo que lleva un personaje: el servidor solo dice cada dos niveles.
pub fn lustre(p: &Puesto) -> Lustre {
    let nivel = if p.brillo > 0 { p.brillo * 2 + 1 } else { 0 };
    Lustre { grupo: p.grupo, numero: p.numero, nivel, excelente: p.excelente, antiguo: p.antiguo }
}

/// Los adornos de cada prenda de nivel 15, en el orden de `ROPA`: el modelo, su hueso, su giro y su sitio.
pub const ADORNOS: [(usize, &[(&str, usize, [f32; 3], [f32; 3])]); 5] = [
    (0, &[("Item/class15_head.glb", 20, [180.0, -90.0, 0.0], [28.0, 20.0, 0.0])]),
    (1, &[("Item/class15_bodyleft.glb", 35, [0.0, -90.0, 0.0], [5.0, -20.0, 0.0]), ("Item/class15_bodyright.glb", 26, [0.0, -90.0, 0.0], [5.0, -20.0, 0.0])]),
    (2, &[("Item/class15_pantleft.glb", 3, [0.0, 90.0, 180.0], [25.0, 5.0, -5.0]), ("Item/class15_pantright.glb", 10, [0.0, 90.0, 180.0], [25.0, 5.0, 5.0])]),
    (3, &[("Item/class15_armleft.glb", 36, [0.0, -90.0, 0.0], [30.0, 0.0, 20.0]), ("Item/class15_armright.glb", 27, [0.0, -90.0, 0.0], [30.0, 0.0, -20.0])]),
    (4, &[("Item/class15_bootleft.glb", 4, [0.0, 90.0, 180.0], [20.0, 15.0, -10.0]), ("Item/class15_bootright.glb", 11, [0.0, 90.0, 180.0], [20.0, 15.0, 10.0])]),
];

/// Lo que se ve de un jugador.
pub fn jugador(a: &Aspecto, e: Estado, objetos: &Objetos) -> Figurante {
    let (c, grado) = clase(a.clase);
    let luchador = c == Clase::Luchador;
    let modelo = |p: &Puesto| objetos.modelo(p.grupo, p.numero).and_then(|m| m.archivo()).map(str::to_owned);
    let mut piezas: Vec<String> = a
        .ropa
        .iter()
        .zip(ROPA)
        .map(|(p, parte)| p.as_ref().and_then(modelo).unwrap_or_else(|| cuerpo(parte, c, grado)))
        .collect();
    let mut lustres: Vec<_> = a.ropa.iter().map(|p| p.as_ref().map(lustre)).collect();
    // Estos cascos dejan ver la cara.
    if a.ropa.first().copied().flatten().is_some_and(|h| h.grupo == 7 && matches!(h.numero, 0 | 2 | 10..=13 | 63 | 65 | 68 | 70)) {
        piezas.push(cuerpo("Helm", c, grado));
    }
    let mut colgados = vec![];
    let de_quince = |p: &Puesto| lustre(p).nivel >= 15;
    for (i, adornos) in ADORNOS {
        if a.ropa.get(i).and_then(Option::as_ref).is_some_and(de_quince) {
            colgados.extend(adornos.iter().map(|&(archivo, hueso, giro, sitio)| Colgado { archivo: archivo.to_owned(), hueso, papel: None, dentro: Quat::IDENTITY, lugar: lugar(giro, sitio), accion: 0, velocidad: 0.0, lustre: None, mano: None }));
        }
    }
    for (i, arma) in a.armas.iter().enumerate() {
        // Los guantes del luchador son una prenda mas, distinta en cada mano.
        if let Some(g) = arma.as_ref().filter(|p| p.grupo == 0 && (32..=35).contains(&p.numero)) {
            let (mano, n) = (if i == 0 { 'R' } else { 'L' }, g.numero + 1);
            lustres.resize(piezas.len(), None);
            piezas.push(if g.numero == 35 { format!("Item/Sword{n}{mano}.glb") } else { format!("Item/Sword{mano}{n}.glb") });
            lustres.push(Some(lustre(g)));
            if g.numero == 35 {
                let (hueso, giro) = if i == 0 { (28, 80.0) } else { (37, 100.0) };
                colgados.push(Colgado { archivo: "Item/sword36wing.glb".into(), hueso, papel: None, dentro: Quat::IDENTITY, lugar: lugar([giro, 10.0, -75.0], [15.0, -5.0, 0.0]), accion: 0, velocidad: 0.25 * CUADROS, lustre: None, mano: None });
            }
            continue;
        }
        let Some((arma, archivo)) = arma.as_ref().and_then(|p| Some((p, modelo(p)?))) else { continue };
        let objeto = objetos.objeto(arma.grupo, arma.numero);
        // El libro no se ve, y el cuervo vuela por su cuenta.
        if objeto.is_some_and(|o| o.es("summonerBook")) || (arma.grupo, arma.numero) == (13, 5) {
            continue;
        }
        let (hueso, (lugar, dentro)) = if e.segura || (e.nada && e.anda) || objeto.is_some_and(|o| o.es("ammunition")) {
            (HUESO_ALAS, en_la_espalda(arma.grupo, arma.numero, i == 0, luchador && arma.grupo < 4))
        } else {
            (MANOS.get(i).copied().unwrap_or_default(), (Transform::IDENTITY, Quat::IDENTITY))
        };
        // A la espalda solo aletea el arco de aguijon; en la mano lo decide `empunar`.
        let espalda = hueso == HUESO_ALAS;
        let aletea = espalda && (arma.grupo, arma.numero) == (4, 23);
        let (accion, velocidad) = if aletea { (2, 0.25 * CUADROS) } else { (0, 0.0) };
        colgados.push(Colgado { archivo, hueso, papel: None, dentro, lugar, accion, velocidad, lustre: Some(lustre(arma)), mano: (!espalda).then_some(i) });
    }
    // El diablillo va sentado en el hombro.
    if a.mascota.is_some_and(|m| (m.grupo, m.numero) == (13, 1)) {
        let armadura = a.ropa.get(1).copied().flatten().is_some_and(|p| luchador && matches!(p.numero, 59..=61 | 73));
        let sitio = if armadura { [20.0, -5.0, 20.0] } else { [20.0, 0.0, 0.0] };
        colgados.push(Colgado { archivo: "Player/Helper02.glb".into(), hueso: 34, papel: None, dentro: Quat::IDENTITY, lugar: lugar([0.0; 3], sitio), accion: 0, velocidad: 0.5 * CUADROS, lustre: None, mano: None });
    }
    if let Some((alas, archivo)) = a.alas.as_ref().and_then(|p| Some((p, modelo(p)?))) {
        let volando = e.anda && vuela(a, e);
        let (hueso, lugar) = match (alas.grupo, alas.numero) {
            (12, 50) => (HUESO_CAPA, lugar([0.0, 90.0, 0.0], [10.0, -15.0, 0.0])),
            (12, 40) => (HUESO_CAPA, lugar([0.0, 90.0, 0.0], [-47.0, -7.0, 0.0])),
            _ => (HUESO_ALAS, Transform::from_xyz(0.0, 0.0, 15.0)),
        };
        let velocidad = match (alas.numero, volando) {
            (39, _) => 0.15,
            (36, true) => 0.5,
            (_, true) => 1.0,
            _ => 0.25,
        };
        // Las alas de la oscuridad se pliegan en la ciudad.
        let accion = usize::from(alas.grupo == 12 && alas.numero == 6 && e.segura);
        colgados.push(Colgado { archivo, hueso, papel: None, dentro: Quat::IDENTITY, lugar, accion, velocidad: velocidad * CUADROS, lustre: Some(lustre(alas)), mano: None });
    }
    Figurante { esqueleto: JUGADOR.into(), piezas, colgados, lustres, ..default() }
}

/// La postura y su velocidad, segun lo que lleva y lo que hace.
pub fn postura(a: &Aspecto, e: Estado, objetos: &Objetos) -> Gesto {
    let (c, _) = clase(a.clase);
    let [derecha, izquierda] = a.armas;
    let sin_armas = derecha.is_none() && izquierda.is_none();
    let tipo = |p: Option<Puesto>| p.map_or(Arma::Otra, |p| objetos.arma(p.grupo, p.numero));
    let (arco, ballesta) = (tipo(izquierda) == Arma::Bow, tipo(derecha) == Arma::Crossbow);
    let dos_manos = derecha.is_some_and(|p| objetos.objeto(p.grupo, p.numero).is_some_and(|o| o.dos_manos));
    let d = derecha.map_or((99, 0), |p| (p.grupo, p.numero));
    let baston = derecha.is_some_and(|p| objetos.objeto(p.grupo, p.numero).is_some_and(|o| o.es("summonerStick") || (p.grupo == 5 && (14..=20).contains(&p.numero))));
    let fuera = !e.segura;
    let femenina = matches!(c, Clase::Elfa | Clase::Invocadora);

    let luchador = c == Clase::Luchador;
    let lado = match (derecha.is_some(), izquierda.is_some()) {
        (true, true) => 1,
        (true, false) => 2,
        (false, true) => 3,
        (false, false) => 0,
    };
    let (accion, velocidad) = if fuera && monta(a, 37) {
        if luchador {
            // Aqui andar ordena las manos de otra forma.
            let al_andar = [0, 3, 1, 2].get(lado).copied().unwrap_or_default();
            match (e.anda, e.corre) {
                (false, _) => (RAGE_FENRIR_STAND + lado, 0.21),
                (true, false) => (RAGE_FENRIR_WALK + al_andar, 0.2),
                (true, true) => (RAGE_FENRIR_RUN + lado, 0.355),
            }
        } else {
            match (e.anda, e.corre) {
                (false, _) => (FENRIR_STAND + lado, 0.4),
                (true, false) => (FENRIR_WALK + lado, 0.4),
                (true, true) => (FENRIR_RUN + lado, 0.71),
            }
        }
    } else if fuera && monta(a, 4) {
        if e.anda { (RUN_RIDE_HORSE, 0.33) } else { (STOP_RIDE_HORSE, 0.3) }
    } else if fuera && (monta(a, 2) || monta(a, 3)) {
        match (e.anda, sin_armas) {
            (true, true) if luchador => (RAGE_UNI_RUN, 0.34),
            (true, false) if luchador => (RAGE_UNI_RUN_ONE_RIGHT, 0.34),
            (false, false) if luchador => (RAGE_UNI_STOP_ONE_RIGHT, 0.18),
            (false, true) => (STOP_RIDE, 0.28),
            (false, false) => (STOP_RIDE_WEAPON, 0.28),
            (true, true) => (RUN_RIDE, 0.34),
            (true, false) => (RUN_RIDE_WEAPON, 0.34),
        }
    } else if vuela(a, e) || (fuera && e.nada && !e.anda) {
        match (e.anda, ballesta) {
            (false, false) => (STOP_FLY, 0.28),
            (false, true) => (STOP_FLY_CROSSBOW, 0.28),
            (true, false) => (FLY, 0.34),
            (true, true) => (FLY_CROSSBOW, 0.34),
        }
    } else if fuera && e.nada {
        if e.corre { (RUN_SWIM, 0.35) } else { (WALK_SWIM, 0.35) }
    } else {
        let libre = match (e.anda, e.corre) {
            (true, true) => (RUN, 0.34),
            (true, false) => (if femenina { WALK_FEMALE } else { WALK_MALE }, if luchador { 0.32 } else { 0.33 }),
            (false, _) => match c {
                Clase::Elfa => (STOP_FEMALE, 0.28),
                Clase::Invocadora => (STOP_SUMMONER, 0.24),
                Clase::Luchador => (STOP_RAGEFIGHTER, 0.16),
                _ => (STOP_MALE, 0.28),
            },
        };
        let dos_espadas = izquierda.is_some() && tipo(izquierda) != Arma::Shield;
        // Parado, andando y corriendo.
        let posturas = match d {
            _ if sin_armas || e.segura => [libre; 3],
            (0, 21 | 23 | 25 | 31) if dos_manos => {
                [(STOP_TWO_HAND_SWORD_TWO, 0.24), (WALK_TWO_HAND_SWORD_TWO, 0.3), (RUN_TWO_HAND_SWORD_TWO, 0.3)]
            }
            (0..=2, _) if dos_manos => [(STOP_TWO_HAND_SWORD, 0.24), (WALK_TWO_HAND_SWORD, 0.33), (RUN_TWO_HAND_SWORD, 0.34)],
            (0..=2, _) => [(STOP_SWORD, 0.26), (WALK_SWORD, 0.33), (if dos_espadas { RUN_TWO_SWORD } else { RUN_SWORD }, 0.34)],
            (3, 1 | 2) => [(STOP_SPEAR, 0.24), (WALK_SPEAR, 0.33), (RUN_SPEAR, 0.34)],
            (3, _) => [if dos_manos { (STOP_SCYTHE, 0.28) } else { (STOP_SWORD, 0.26) }, (WALK_SCYTHE, 0.33), (RUN_TWO_HAND_SWORD, 0.34)],
            (5, _) if baston => [(STOP_WAND, 0.3), (WALK_WAND, 0.44), (RUN_WAND, 0.76)],
            (5, _) if dos_manos => [(STOP_SCYTHE, 0.28), (WALK_SCYTHE, 0.33), (RUN_TWO_HAND_SWORD, 0.34)],
            (5, _) => [(STOP_SWORD, 0.26), (WALK_SWORD, 0.33), (RUN_SWORD, 0.34)],
            _ if arco => [(STOP_BOW, 0.22), (WALK_BOW, 0.33), (RUN_BOW, 0.34)],
            _ if ballesta => [(STOP_CROSSBOW, 0.22), (WALK_CROSSBOW, 0.33), (RUN_CROSSBOW, 0.34)],
            _ => [libre; 3],
        };
        let [quieto, andando, corriendo] = posturas;
        match (e.anda, e.corre) {
            (false, _) => quieto,
            (true, false) => andando,
            (true, true) => corriendo,
        }
    };
    Gesto { accion, velocidad: velocidad * CUADROS, repite: true }
}

/// Unidades del MU por segundo.
pub fn rapidez(a: &Aspecto, e: Estado) -> f32 {
    let paso = if e.segura {
        12.0
    } else if monta(a, 37) {
        match (e.corre, a.variante > 0) {
            (false, _) => 15.0,
            (true, true) => 19.0,
            (true, false) => 17.0,
        }
    } else if monta(a, 4) {
        17.0
    } else if let Some(alas) = a.alas {
        // Las alas del dragon y las de la tormenta son mas rapidas.
        if alas.grupo == 12 && matches!(alas.numero, 5 | 36) { 16.0 } else { 15.0 }
    } else if monta(a, 2) || monta(a, 3) || e.corre {
        15.0
    } else {
        12.0
    };
    paso * CUADROS
}

/// Tras andar un rato fuera de la ciudad, estas clases o unas botas de nivel 5 echan a correr.
pub fn puede_correr(a: &Aspecto, nada: bool) -> bool {
    let (c, _) = clase(a.clase);
    // En el agua cuentan los guantes. El brillo 1 empieza en el nivel 3 y el 2 en el 5.
    let prenda = a.ropa.get(if nada { 3 } else { 4 }).copied().flatten();
    matches!(c, Clase::Gladiador | Clase::Senor | Clase::Luchador) || prenda.is_some_and(|p| p.brillo >= 2) || monta(a, 37)
}

/// Un animal montado, que va donde su jinete.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Montura {
    pub archivo: &'static str,
    pub gesto: Gesto,
    pub escala: f32,
    /// Cuanto baja respecto al jinete.
    pub baja: f32,
}

/// La montura de un personaje fuera de la ciudad, segun lo que hace el jinete. `cielo`: mapas donde el Dinorant vuela.
pub fn montura(a: &Aspecto, jinete: usize, cielo: bool) -> Option<Montura> {
    let m = a.mascota.filter(|m| m.grupo == 13)?;
    let (archivo, escala, (accion, velocidad)) = match m.numero {
        2 => {
            let accion = match jinete {
                WALK_MALE..=RUN_RIDE_WEAPON | FLY_RIDE | FLY_RIDE_WEAPON | RAGE_UNI_RUN | RAGE_UNI_RUN_ONE_RIGHT => 2,
                SKILL_RIDER | SKILL_RIDER_FLY => if cielo { 7 } else { 6 },
                ATTACK_FIST..=ATTACK_RIDE_CROSSBOW | RAGE_UNI_ATTACK | RAGE_UNI_ATTACK_ONE_RIGHT => 3,
                _ => 0,
            };
            ("Skill/Rider01.glb", 0.9, (accion, 0.34))
        }
        3 => {
            let accion = match jinete {
                WALK_MALE..=RUN_RIDE_WEAPON | FLY_RIDE | FLY_RIDE_WEAPON | RAGE_UNI_RUN | RAGE_UNI_RUN_ONE_RIGHT => 2,
                SKILL_RIDER | SKILL_RIDER_FLY => 6,
                ATTACK_FIST..=ATTACK_RIDE_CROSSBOW | RAGE_UNI_ATTACK | RAGE_UNI_ATTACK_ONE_RIGHT => 4,
                _ => 0,
            };
            ("Skill/Rider02.glb", 0.9, (accion + usize::from(cielo), 0.34))
        }
        4 => {
            let g = match jinete {
                ATTACK_DARKHORSE => (3, 0.34),
                RUN_RIDE_HORSE => (1, 0.34),
                ATTACK_RIDE_STRIKE..=ATTACK_RIDE_ATTACK_MAGIC => (2, 0.34),
                IDLE1_DARKHORSE => (5, 1.0),
                IDLE2_DARKHORSE => (6, 1.0),
                _ => (0, 0.3),
            };
            ("Skill/DarkHorse.glb", 1.0, g)
        }
        37 => {
            let g = match jinete {
                FENRIR_ATTACK..=FENRIR_ATTACK_BOW | RAGE_FENRIR_ATTACK_RIGHT => (3, 0.4),
                FENRIR_SKILL..=FENRIR_SKILL_ONE_LEFT | RAGE_FENRIR..=RAGE_FENRIR_ONE_LEFT => (4, 0.4),
                FENRIR_DAMAGE..=FENRIR_DAMAGE_ONE_LEFT | RAGE_FENRIR_DAMAGE..=RAGE_FENRIR_DAMAGE_ONE_LEFT => (5, 0.4),
                FENRIR_WALK..=FENRIR_WALK_ONE_LEFT | RAGE_FENRIR_WALK..=RAGE_FENRIR_WALK_TWO_SWORD => (1, 1.0),
                FENRIR_RUN..=FENRIR_RUN_ONE_LEFT_ELF | RAGE_FENRIR_RUN..=RAGE_FENRIR_RUN_ONE_LEFT => (2, 0.6),
                _ => (0, 0.4),
            };
            let archivo = match a.variante {
                1 => "Skill/fenril_black.glb",
                2 => "Skill/fenril_blue.glb",
                3 => "Skill/fenril_gold.glb",
                _ => "Skill/fenril_red.glb",
            };
            (archivo, 0.9, g)
        }
        _ => return None,
    };
    let baja = if m.numero == 3 { if cielo { 10.0 } else { 30.0 } } else { 0.0 };
    Some(Montura { archivo, gesto: Gesto { accion, velocidad: velocidad * CUADROS, repite: true }, escala, baja })
}

/// Lo que se ve de un monstruo o un NPC. `None` si no tiene modelo.
pub fn monstruo(numero: u16, m: &Monstruo, objetos: &Objetos) -> Option<Figurante> {
    let objeto = |e: &Option<Equipado>| match e {
        Some(Equipado::Objeto { group, number, .. }) => objetos.modelo(*group, *number).and_then(|m| m.archivo()).map(str::to_owned),
        _ => None,
    };
    let brillo = |e: &Option<Equipado>| match e {
        Some(Equipado::Objeto { group, number, level, excellent }) => Some(Lustre { grupo: *group, numero: *number, nivel: *level, excelente: *excellent != 0, ..default() }),
        _ => None,
    };
    let armas = m.equipo.weapons.iter().zip(MANOS).zip(m.manos.iter().cloned()).enumerate().filter_map(|(i, ((a, hueso), papel))| Some(((objeto(a)?, hueso, brillo(a)), papel, i)));
    let colgar = |((archivo, hueso, lustre), papel, mano)| Colgado { mano: Some(mano), archivo, hueso, papel, dentro: Quat::IDENTITY, lugar: Transform::IDENTITY, accion: 0, velocidad: 0.25 * CUADROS, lustre };
    let sombra = if m.sin_sombra { crate::figuras::Sombra::Ninguna } else { default() };
    Some(match &m.cuerpo {
        _ if m.invisible => return None,
        Cuerpo::Ninguno => return None,
        Cuerpo::Archivo(a) => Figurante {
            esqueleto: m.figura(numero).unwrap_or_else(|| a.clone()),
            sombra,
            colgados: armas.map(colgar).collect(),
            oculta: m.malla_oculta.clone(),
            piezas: m.piezas.clone(),
            ..default()
        },
        Cuerpo::Jugador => {
            let e = &m.equipo;
            let piezas = match m.disfraz.as_deref().and_then(|d| d.strip_prefix("MODEL_SKELETON")) {
                Some(n) if n.len() == 1 => vec![format!("Skill/Skeleton0{n}.glb")],
                _ => [&e.helm, &e.armor, &e.pants, &e.gloves, &e.boots]
                    .into_iter()
                    .zip(ROPA)
                    .map(|(p, parte)| objeto(p).unwrap_or_else(|| cuerpo(parte, Clase::Caballero, 0)))
                    .collect(),
            };
            let lustres = [&e.helm, &e.armor, &e.pants, &e.gloves, &e.boots].map(brillo).to_vec();
            Figurante { esqueleto: JUGADOR.into(), piezas, lustres, sombra, colgados: armas.map(colgar).collect(), ..default() }
        }
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// La matriz que sale de ejecutar `R_ConcatTransforms` del original con el mismo destino y origen.
    #[test]
    fn el_arma_izquierda_queda_como_la_deja_el_original() {
        let (t, dentro) = en_la_espalda(0, 26, false, false);
        let m = t.to_matrix() * Mat4::from_quat(dentro);
        let debe = Mat4::from_cols_array_2d(&[[0.341, 0.087, -0.936, 0.0], [0.285, -0.071, 0.893, 0.0], [-0.979, -0.046, 0.21, 0.0], [12.215, 5.676, 42.627, 1.0]]);
        assert!(m.abs_diff_eq(debe, 0.01), "{m:?}");
    }
}
