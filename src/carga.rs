//! Lo que se ve mientras no hay mapa: al abrir el juego, la portada con su barra (`TitleSceneUI`), y al viajar, la otra lamina
//! (`loading.rml`).

use crate::{mapas::Terreno, mundo::Fase, pantallas::Abierta};
use bevy::prelude::*;
use mu_rml::Valor;

/// Por encima de todo menos del cursor.
const PLANO: i32 = 90;
/// Las laminas de la portada: su archivo, donde va y cuanto mide, en partes de una pantalla de 800x600 y de una de 1280x1024.
const DE_800: [(&str, [f32; 4]); 4] = [("New_lo_back_01", [0.0, 0.0, 400.0, 69.0]), ("New_lo_back_02", [400.0, 0.0, 400.0, 69.0]), ("lo_back_s5_03", [0.0, 500.0, 400.0, 100.0]), ("lo_back_s5_04", [400.0, 500.0, 400.0, 100.0])];
const DE_1280: [[f32; 4]; 6] = [[0.0, 119.0, 512.0, 512.0], [512.0, 119.0, 512.0, 512.0], [1024.0, 119.0, 256.0, 512.0], [0.0, 631.0, 512.0, 223.0], [512.0, 631.0, 512.0, 223.0], [1024.0, 631.0, 256.0, 223.0]];
const BARRA: [f32; 4] = [72.0, 540.0, 656.0, 15.0];
/// Lo que se queda la portada como poco: tapa las texturas que aun van llegando.
const PORTADA: f32 = 1.5;
/// Lo que tarda la barra en llenarse por la mitad: no se sabe cuanto falta, y nunca llega al final.
const MITAD: f32 = 0.5;

#[derive(Component)]
pub struct Lamina;

/// La barra, y desde cuando se llena.
#[derive(Component)]
struct Barra(f32);

pub struct CargaPlugin;

impl Plugin for CargaPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (tapar, llenar));
    }
}

fn en(x: [f32; 4], (w, h): (f32, f32)) -> Node {
    let [a, b, c, d] = x;
    Node { position_type: PositionType::Absolute, left: percent(a / w * 100.0), top: percent(b / h * 100.0), width: percent(c / w * 100.0), height: percent(d / h * 100.0), ..default() }
}

fn tapar(
    mut commands: Commands,
    terreno: Option<Res<Terreno>>,
    (fase, tiempo): (Res<State<Fase>>, Res<Time<Real>>),
    servir: Res<AssetServer>,
    puestas: Query<Entity, With<Lamina>>,
    volver: Option<Res<crate::volver::Volver>>,
    mut ya: Local<bool>,
) {
    let portada = !*ya && !puestas.is_empty() && tiempo.elapsed_secs() < PORTADA;
    // Al volver a conectar se queda su ventana.
    if portada {
        return;
    }
    if terreno.is_some() || *fase.get() == Fase::SinConexion || volver.is_some() {
        *ya |= terreno.is_some();
        for e in &puestas {
            commands.entity(e).try_despawn();
        }
        return;
    }
    if !puestas.is_empty() {
        return;
    }
    let entera = Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() };
    let mut fondo = commands.spawn((Lamina, GlobalZIndex(PLANO), BackgroundColor(Color::BLACK), entera, crate::ventanas::Tapa));
    if *ya {
        fondo.insert(Abierta { nombre: "loading", datos: Valor::Nulo });
        return;
    }
    let lamina = |n: String| ImageNode { image_mode: NodeImageMode::Stretch, ..ImageNode::new(servir.load(format!("Interface/{n}.jpg"))) };
    // Una de cada dos veces sale la otra portada.
    let cual = if std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).is_ok_and(|t| t.as_millis() % 2 == 0) { "lo_back_im" } else { "lo_back_s5_im" };
    fondo.with_children(|p| {
        for (n, x) in DE_800 {
            p.spawn((lamina(n.to_owned()), en(x, (800.0, 600.0)), Pickable::IGNORE));
        }
        for (i, x) in DE_1280.into_iter().enumerate() {
            p.spawn((lamina(format!("{cual}{:02}", i + 1)), en(x, (1280.0, 1024.0)), Pickable::IGNORE));
        }
        p.spawn((Barra(tiempo.elapsed_secs()), lamina("lo_lo".into()), Node { width: percent(0), ..en(BARRA, (800.0, 600.0)) }, Pickable::IGNORE));
    });
}

fn llenar(tiempo: Res<Time<Real>>, mut barra: Query<(&Barra, &mut Node)>) {
    for (b, mut n) in &mut barra {
        let lleva = (tiempo.elapsed_secs() - b.0) / MITAD;
        let [_, _, ancho, _] = BARRA;
        n.width = percent(ancho / 8.0 * (1.0 - 0.5_f32.powf(lleva)));
    }
}
