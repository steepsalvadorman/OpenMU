//! La camara fija del MU.

use crate::{ejes::*, mapas::{Llegada, Terreno}, actores::Heroe};
use bevy::{
    asset::{embedded_asset, io::embedded::EmbeddedAssetRegistry},
    camera::Hdr,
    core_pipeline::{
        fullscreen_material::{FullscreenMaterial, FullscreenMaterialPlugin},
        tonemapping::{DebandDither, Tonemapping},
    },
    input::mouse::MouseWheel,
    ecs::{schedule::ScheduleConfigs, system::BoxedSystem},
    prelude::*,
    render::{RenderApp, extract_component::ExtractComponent, render_resource::ShaderType},
    shader::ShaderRef,
};
use std::path::Path;

/// Distancia de la camara, en unidades del MU: de 1000 a 1700, como los niveles de zoom del original.
#[derive(Resource)]
pub struct Zoom(f32);

/// Una toma fija en vez de la que sigue al heroe: la de los escenarios de antes del mundo.
#[derive(Resource, Default)]
pub struct Toma(pub Option<Mirada>);

/// Lo que ve una camara, como lo dice el original: unidades del MU y grados.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mirada {
    pub ojo: [f32; 3],
    /// Con 0 mira al suelo y con 90 al frente.
    pub baja: f32,
    /// Con 0 mira hacia +y.
    pub gira: f32,
    /// Lo que abarca de lado a lado en una pantalla 4:3.
    pub ancho: f32,
    /// Donde empieza la niebla.
    pub lejos: f32,
}

/// Lo que se ve de lado a lado mirando al heroe, y hasta donde.
const ANCHO: f32 = 40.0;
const LEJOS: f32 = 4000.0;

fn lente(ancho: f32, lejos: f32) -> Projection {
    Projection::from(PerspectiveProjection {
        fov: 2.0 * ((ancho / 2.0).to_radians().tan() / (4.0 / 3.0)).atan(),
        near: 0.2,
        // El original dibuja hasta 1,4 veces lo que se ve sin niebla.
        far: lejos * 1.4 * U,
        ..default()
    })
}

fn niebla(lejos: f32) -> DistanceFog {
    DistanceFog { color: Color::BLACK, falloff: FogFalloff::Linear { start: lejos * U, end: lejos * 1.25 * U }, ..default() }
}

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

    /// La interfaz tambien se mezcla con los colores guardados: la correccion va detras de ella.
    fn schedule_configs(system: ScheduleConfigs<BoxedSystem>) -> ScheduleConfigs<BoxedSystem> {
        system.after(bevy::ui_render::ui_pass).before(bevy::core_pipeline::upscaling::upscaling)
    }
}

pub struct CamaraPlugin;

impl Plugin for CamaraPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "pantalla.wesl");
        // Los dibujos de la interfaz del motor, cambiados por los que dejan los colores como se guardan.
        let propios = app.world().resource::<EmbeddedAssetRegistry>();
        propios.insert_asset("src/motor/ui.wesl".into(), Path::new("bevy_ui_render/ui.wesl"), include_bytes!("motor/ui.wesl").as_slice());
        propios.insert_asset("src/motor/ui_texture_slice.wesl".into(), Path::new("bevy_ui_render/ui_texture_slice.wesl"), include_bytes!("motor/ui_texture_slice.wesl").as_slice());
        app.add_plugins(FullscreenMaterialPlugin::<SinCorregir>::default());
        app.init_resource::<Toma>()
            .insert_resource(Zoom(1300.0))
            .insert_resource(ClearColor(Color::BLACK))
            // El motor pide el suyo al arrancar: se vuelve a leer, ya cambiado.
            .add_systems(Startup, (crear, |motor: Res<AssetServer>| motor.reload("embedded://bevy_ui_render/ui.wesl")))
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
        lente(ANCHO, LEJOS),
        niebla(LEJOS),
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

pub fn seguir(
    mut rueda: MessageReader<MouseWheel>,
    tomada: Res<crate::pantallas::RuedaTomada>,
    mut zoom: ResMut<Zoom>,
    heroe: Query<&Transform, (With<Heroe>, Without<CamaraMapa>)>,
    terreno: Option<Res<Terreno>>,
    temblor: Res<crate::efectos::Temblor>,
    toma: Res<Toma>,
    camara: Single<(&mut Transform, &mut Projection, &mut DistanceFog), With<CamaraMapa>>,
) {
    let (mut camara, mut objetivo, mut bruma) = camara.into_inner();
    if toma.is_changed() {
        let (ancho, lejos) = toma.0.map_or((ANCHO, LEJOS), |t| (t.ancho, t.lejos));
        (*objetivo, *bruma) = (lente(ancho, lejos), niebla(lejos));
    }
    if let Some(t) = toma.0 {
        let [x, y, z] = t.ojo;
        camara.translation = pos(x, y, z);
        camara.rotation = Quat::from_rotation_y(-t.gira.to_radians()) * Quat::from_rotation_x((t.baja - temblor.0 - 90.0).to_radians());
        return;
    }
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
    camara.rotation = Quat::from_rotation_y(45f32.to_radians()) * Quat::from_rotation_x((48.5 - temblor.0 - 90.0).to_radians());
}
