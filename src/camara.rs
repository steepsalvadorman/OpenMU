//! La camara fija del MU.

use crate::{ejes::*, mapas::{Llegada, Terreno}, actores::Heroe};
use bevy::{
    asset::embedded_asset,
    camera::Hdr,
    core_pipeline::{
        fullscreen_material::{FullscreenMaterial, FullscreenMaterialPlugin},
        tonemapping::{DebandDither, Tonemapping},
    },
    input::mouse::MouseWheel,
    prelude::*,
    render::{RenderApp, extract_component::ExtractComponent, render_resource::ShaderType},
    shader::ShaderRef,
};

/// Distancia de la camara, en unidades del MU: de 1000 a 1700, como los niveles de zoom del original.
#[derive(Resource)]
struct Zoom(f32);

/// La camara que mira el mapa; hay otra para los iconos.
#[derive(Component)]
pub struct CamaraMapa;

/// Una camara que dibuja con los colores tal como se guardan. Necesita tambien `Hdr`, para que el motor no los corrija al mezclar.
#[derive(Component, ExtractComponent, Clone, Copy, ShaderType, Default)]
#[extract_app(RenderApp)]
pub struct SinCorregir {
    relleno: Vec4,
}

impl FullscreenMaterial for SinCorregir {
    fn fragment_shader() -> ShaderRef {
        "embedded://mu_rust/pantalla.wesl".into()
    }
}

pub struct CamaraPlugin;

impl Plugin for CamaraPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "pantalla.wesl");
        app.add_plugins(FullscreenMaterialPlugin::<SinCorregir>::default());
        app.insert_resource(Zoom(1300.0))
            .insert_resource(ClearColor(Color::BLACK))
            .add_systems(Startup, crear)
            .add_systems(Update, ambientar.run_if(resource_exists::<Terreno>))
            .add_systems(PostUpdate, seguir.before(TransformSystems::Propagate));
    }
}

/// Hacia donde mira la camara del mapa, que nunca gira: del suelo a ella.
pub const MIRA: Vec3 = Vec3::new(0.5, std::f32::consts::FRAC_1_SQRT_2, 0.5);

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
        Hdr,
        SinCorregir::default(),
    ));
}

/// El color de fondo de cada mapa.
fn ambientar(mut llegadas: MessageReader<Llegada>, terreno: Res<Terreno>, mut fondo: ResMut<ClearColor>) {
    if llegadas.read().last().is_none() {
        return;
    }
    let (r, g, b): (u8, u8, u8) = match terreno.lugar.carpeta {
        1 => (10, 20, 14),
        3 => (0, 0, 10),
        11 => (3, 25, 44),
        25 | 37 => (30, 40, 40),
        47 => (9, 8, 33),
        52 => (178, 178, 178),
        66 => (148, 179, 223),
        _ => (0, 0, 0),
    };
    fondo.0 = Color::linear_rgb(f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0);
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
