//! La camara fija del MU, con el sol y la niebla.

use crate::{ejes::*, mapas::{Llegada, Terreno}, actores::Heroe};
use bevy::{
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    input::mouse::MouseWheel,
    light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap},
    post_process::bloom::Bloom,
    prelude::*,
};

/// Distancia de la camara, en unidades del MU: de 1000 a 1700, como los niveles de zoom del original.
#[derive(Resource)]
struct Zoom(f32);

/// La camara que mira el mapa; hay otra para los iconos.
#[derive(Component)]
pub struct CamaraMapa;

pub struct CamaraPlugin;

impl Plugin for CamaraPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Zoom(1300.0))
            .insert_resource(DirectionalLightShadowMap { size: 4096 })
            .insert_resource(ClearColor(Color::BLACK))
            .insert_resource(GlobalAmbientLight { color: Color::srgb(0.86, 0.9, 1.0), brightness: 420.0, ..default() })
            .add_systems(Startup, crear)
            .add_systems(Update, ambientar.run_if(resource_exists::<Terreno>))
            .add_systems(PostUpdate, seguir.before(TransformSystems::Propagate));
    }
}

/// El resplandor suave de lo muy claro.
pub fn brillo() -> Bloom {
    Bloom { intensity: 0.12, ..Bloom::NATURAL }
}

/// Hacia donde mira la camara del mapa, que nunca gira: del suelo a ella.
pub const MIRA: Vec3 = Vec3::new(0.5, std::f32::consts::FRAC_1_SQRT_2, 0.5);

/// La luz del mapa; los iconos tienen la suya.
#[derive(Component)]
pub struct Sol;

fn crear(mut commands: Commands) {
    commands.spawn((
        CamaraMapa,
        Camera3d::default(),
        Projection::from(PerspectiveProjection {
            // 40 grados en horizontal sobre una pantalla 4:3, como el original.
            fov: 2.0 * ((20f32.to_radians()).tan() / (4.0 / 3.0)).atan(),
            near: 0.2,
            far: 80.0,
            ..default()
        }),
        Tonemapping::None,
        DebandDither::Disabled,
        brillo(),
        DistanceFog {
            color: Color::BLACK,
            falloff: FogFalloff::Linear { start: 28.0, end: 46.0 },
            ..default()
        },
    ));
    commands.spawn((
        Sol,
        DirectionalLight {
            color: Color::srgb(1.0, 0.95, 0.86),
            illuminance: 3600.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(0.5, 0.75, 0.5).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder {
            num_cascades: 3,
            minimum_distance: 5.0,
            first_cascade_far_bound: 17.0,
            maximum_distance: 45.0,
            ..default()
        }
        .build(),
    ));
}

/// El color de fondo de cada mapa y, en los interiores, una luz pareja sin sol.
fn ambientar(
    mut llegadas: MessageReader<Llegada>,
    terreno: Res<Terreno>,
    interiores: Res<crate::Interiores>,
    mut fondo: ResMut<ClearColor>,
    mut ambiente: ResMut<GlobalAmbientLight>,
    mut niebla: Single<&mut DistanceFog>,
    mut sol: Single<&mut DirectionalLight, With<Sol>>,
) {
    if llegadas.read().last().is_none() {
        return;
    }
    let (r, g, b) = match terreno.lugar.carpeta {
        1 => (10, 20, 14),
        3 => (0, 0, 10),
        11 => (3, 25, 44),
        25 | 37 => (30, 40, 40),
        47 => (9, 8, 33),
        52 => (178, 178, 178),
        66 => (148, 179, 223),
        _ => (0, 0, 0),
    };
    fondo.0 = Color::srgb_u8(r, g, b);
    niebla.color = fondo.0;
    let dentro = terreno.lugar.mapas.iter().any(|m| interiores.0.contains(m));
    // De las sombras se ocupan los ajustes.
    (sol.illuminance, ambiente.brightness) = if dentro { (1600.0, 720.0) } else { (3600.0, 420.0) };
}

fn seguir(
    mut rueda: MessageReader<MouseWheel>,
    tomada: Res<crate::pantallas::RuedaTomada>,
    mut zoom: ResMut<Zoom>,
    heroe: Query<&Transform, (With<Heroe>, Without<CamaraMapa>)>,
    terreno: Option<Res<Terreno>>,
    mut camara: Single<&mut Transform, With<CamaraMapa>>,
) {
    for r in rueda.read().filter(|_| !tomada.0) {
        zoom.0 = (zoom.0 - r.y.signum() * 100.0).clamp(1000.0, 1700.0);
    }
    // Detras del heroe en diagonal y por encima; el original resta 150 a la altura.
    let lado = zoom.0 * std::f32::consts::FRAC_1_SQRT_2;
    // Antes de entrar en el mundo, la camara mira la entrada del mapa de fondo.
    let centro = match (heroe.single(), terreno) {
        (Ok(h), _) => h.translation,
        (Err(_), Some(t)) => {
            let (x, y) = t.mapa.entrada().unwrap_or((128, 128));
            let c = crate::actores::centro((x, y));
            pos(c.x, c.y, t.mapa.altura(c.x, c.y))
        }
        (Err(_), None) => return,
    };
    camara.translation = centro + pos(lado, -lado, zoom.0 - 150.0);
    camara.rotation = Quat::from_rotation_y(45f32.to_radians()) * Quat::from_rotation_x((48.5f32 - 90.0).to_radians());
}
