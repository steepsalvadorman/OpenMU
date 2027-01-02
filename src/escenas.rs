//! Los escenarios de antes del mundo: el paseo por la fortaleza mientras se escribe la cuenta (`LoginScene.cpp`) y la puerta
//! donde esperan los personajes (`CharacterScene.cpp`).

use crate::{
    camara::{Mirada, Toma},
    efectos::{LucesVivas, Sueltos, en_mu},
    figuras::MaterialCuerpo,
    mapas::{Lugares, Terreno, Viajar},
    mundo::{Aterrizaje, Automatico, Fase, Red},
    volver::Volver,
};
use bevy::{mesh::MeshTag, prelude::*};
use mu_datos::{catalogo::{ENTRADA, PERSONAJES}, guiones::{Calca, De, Nace, guiones}, mapa::CASILLA, recorrido::{ALTURA, Recorrido}};

/// Donde espera cada personaje de la cuenta, y hacia donde mira.
pub const SITIOS: [([f32; 2], f32); 5] = [([8008.0, 18885.0], 115.0), ([7986.0, 19145.0], 90.0), ([8046.0, 19400.0], 75.0), ([8133.0, 19645.0], 60.0), ([8282.0, 19845.0], 35.0)];
/// La altura a la que pisan.
pub const PISO: f32 = 163.0;
/// La luz de los personajes, y la que se le suma al elegido. El primero, que el original toma por el heroe, tiene algo mas.
const LUZ: f32 = 0.4;
const LUZ_PRIMERO: f32 = 0.5;
const LUZ_ELEGIDO: f32 = 1.0;

/// Un personaje de la cuenta, de pie delante de la camara.
#[derive(Component)]
pub struct EnFila(pub usize);

/// El personaje senalado en la lista.
#[derive(Resource, Default, PartialEq)]
pub struct Elegido(pub Option<usize>);

/// Por donde va la camara de la entrada.
#[derive(Resource)]
struct Paseo(Recorrido);

pub struct EscenasPlugin;

impl Plugin for EscenasPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Elegido>()
            // Al salir del mundo si se pasa por ellos.
            .add_systems(OnEnter(Fase::Mundo), |mut a: ResMut<Automatico>| a.directo = false)
            .add_systems(Update, (ir, pasear, mirar).chain())
            .add_systems(Update, (alumbrar, rodear).run_if(in_state(Fase::Personajes)).run_if(resource_exists::<Terreno>));
    }
}

/// Lleva al escenario de cada fase, si no es solo un paso para volver a entrar o ya se viaja al mundo.
fn ir(fase: Res<State<Fase>>, lugares: Res<Lugares>, auto: Res<Automatico>, (volver, aterriza, red): (Option<Res<Volver>>, Option<Res<Aterrizaje>>, Option<Res<Red>>), mut viajar: MessageWriter<Viajar>) {
    let carpeta = match fase.get() {
        Fase::Entrada => ENTRADA,
        Fase::Personajes => PERSONAJES,
        Fase::SinConexion | Fase::Mundo => return,
    };
    if auto.directo || volver.is_some() || aterriza.is_some() || red.is_some_and(|r| r.elegido().is_some()) {
        return;
    }
    if lugares.todos.get(lugares.elegido).is_none_or(|l| l.carpeta != carpeta)
        && let Some(i) = lugares.todos.iter().position(|l| l.carpeta == carpeta)
    {
        viajar.write(Viajar(i));
    }
}

/// El paseo empieza de nuevo cada vez que se llega a la entrada.
fn pasear(mut commands: Commands, tiempo: Res<Time>, datos: Res<crate::Datos>, terreno: Option<Res<Terreno>>, paseo: Option<ResMut<Paseo>>, portada: Query<(), With<crate::carga::Lamina>>) {
    let aqui = terreno.as_ref().is_some_and(|t| t.lugar.carpeta == ENTRADA);
    match paseo {
        Some(mut p) if aqui => if portada.is_empty() { p.0.avanzar((tiempo.delta_secs() * 25.0).min(5.0)) },
        Some(_) => commands.remove_resource::<Paseo>(),
        None if terreno.is_some_and(|t| t.is_added() && t.lugar.carpeta == ENTRADA) => match Recorrido::cargar(&datos.0.join(format!("World{ENTRADA}/CWScript{ENTRADA}.cws"))) {
            Ok(r) => commands.insert_resource(Paseo(r)),
            Err(e) => warn!("Sin paseo por la entrada: {e}"),
        },
        None => {}
    }
}

fn mirar(terreno: Option<Res<Terreno>>, paseo: Option<Res<Paseo>>, mut toma: ResMut<Toma>) {
    let carpeta = terreno.map(|t| t.lugar.carpeta);
    let nueva = match (carpeta, paseo) {
        (Some(ENTRADA), Some(p)) => {
            let [x, y] = p.0.lugar();
            // El original baja la camara 40 grados y la tuerce 5 para corregir los puntos del paseo.
            Some(Mirada { ojo: [x, y, ALTURA], baja: 112.5 - 40.0, gira: p.0.angulo() - 5.0, ancho: 90.0, lejos: 3995.0 })
        }
        (Some(PERSONAJES), _) => Some(Mirada { ojo: [9758.93, 18913.11, 675.5], baja: 84.5, gira: -75.0, ancho: 40.0, lejos: 4100.0 }),
        _ => None,
    };
    if toma.0 != nueva {
        toma.0 = nueva;
    }
}

/// Los personajes no toman la luz del suelo: estan casi a oscuras, menos el elegido. Las monturas si la toman.
fn alumbrar(
    mut commands: Commands,
    elegido: Res<Elegido>,
    fila: Query<(Entity, &EnFila)>,
    hijos: Query<&Children>,
    bestias: Query<(), With<crate::actores::Bestia>>,
    mallas: Query<Option<&MeshTag>, With<MeshMaterial3d<MaterialCuerpo>>>,
) {
    for (e, n) in &fila {
        let suya = elegido.0 == Some(n.0);
        let luz = if n.0 == 0 { LUZ_PRIMERO } else { LUZ } + if suya { LUZ_ELEGIDO } else { 0.0 };
        // La mitad, con la marca que la dobla en el sombreador.
        let v = (luz * 0.5 * 255.0).round() as u32;
        let t = v | v << 8 | v << 16 | 1 << 28;
        let mut faltan: Vec<Entity> = vec![e];
        while let Some(x) = faltan.pop() {
            faltan.extend(hijos.get(x).into_iter().flatten().copied().filter(|h| !bestias.contains(*h)));
            if mallas.get(x).is_ok_and(|m| m.map_or(0, |m| m.value) != t) {
                commands.entity(x).try_insert(MeshTag::new(t));
            }
        }
    }
}

/// La aurora que gira bajo el elegido, y lo que flota a su alrededor.
fn rodear(tiempo: Res<Time>, elegido: Res<Elegido>, fila: Query<(&EnFila, &Transform)>, mut luces: ResMut<LucesVivas>, mut sueltos: ResMut<Sueltos>, mut falta: Local<f32>) {
    let Some((_, lugar)) = fila.iter().find(|(n, _)| elegido.0 == Some(n.0)) else { return };
    let (pos, ms) = (en_mu(lugar.translation), tiempo.elapsed_secs_wrapped() * 1000.0);
    let [x, y, _] = pos;
    luces.0.push((Vec2::new(x, y) / CASILLA, Vec3::ONE, 1));
    let (t, brilla) = (guiones().tipos, (ms * 0.0015).sin() * 0.3 + 0.5);
    for (lado, giro) in [(1.8, ms * 0.01), (1.2, ms * -0.01)] {
        sueltos.calcas.push(Calca { textura: t.aurora, lugar: [x, y], lado: [lado; 2], luz: [brilla; 3], giro, alfa: 1.0, agua: false });
    }
    *falta -= tiempo.delta_secs() * 25.0;
    if *falta <= 0.0 {
        *falta = (*falta + 1.0).max(0.0);
        for sub in [4, 5] {
            sueltos.particulas.push((Nace { tipo: t.elegido, sub, pos, angulo: [0.0; 3], luz: [0.15; 3], escala: 1.0, de: De::Nadie }, None));
        }
    }
}
