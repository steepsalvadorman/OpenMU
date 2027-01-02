//! El personaje de medio cuerpo que se mueve en la ventana de crear uno: los modelos `Logo/NewFace`.

use super::personajes::Creando;
use crate::{
    ejes::{U, pos, rot},
    figuras::{Figurante, Gesto, Huesos, MaterialCuerpo, Sombra},
    pantallas::Pieza,
};
use bevy::{
    asset::RenderAssetUsages,
    camera::{RenderTarget, visibility::RenderLayers},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    mesh::MeshTag,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages},
};

/// Una capa que no usan ni el mapa ni los iconos.
const CAPA: usize = 14;
/// El hueco de la ventana, y cuantos puntos de la imagen hay por cada uno.
const HUECO: (u32, u32) = (410, 335);
const DETALLE: u32 = 2;
/// Toda la luz.
const LUZ: u32 = 0x00FF_FFFF;

/// Como se coloca cada clase, en el orden del original: hacia donde mira, cuanto mide y cuanto se aparta la camara a un
/// lado y hacia arriba.
const POSES: [([f32; 3], f32, [f32; 2]); 7] = [
    ([0.0, 0.0, -40.0], 5.9, [0.0, 0.0]),
    ([0.0, 0.0, -12.0], 6.05, [0.0, 0.0]),
    ([8.0, 0.0, 5.0], 9.1, [4.8, 0.0]),
    ([8.0, 0.0, -13.0], 6.0, [0.0, 1.8]),
    ([8.0, 0.0, -18.0], 6.0, [0.0, 0.0]),
    ([2.0, 0.0, 2.0], 9.1, [4.8, 4.0]),
    ([0.0, 0.0, 0.0], 6.0, [9.8, -7.5]),
];
const INVOCADORA: usize = 5;

#[derive(Component)]
struct Retratado(usize);

#[derive(Component)]
struct CamaraRetrato;

#[derive(Resource)]
struct Lienzo(Handle<Image>);

pub struct RetratoPlugin;

impl Plugin for RetratoPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, preparar).add_systems(Update, (posar.run_if(resource_changed::<Creando>), colgar, mover, alumbrar));
    }
}

fn preparar(mut commands: Commands, mut imagenes: ResMut<Assets<Image>>) {
    let tamano = Extent3d { width: HUECO.0 * DETALLE, height: HUECO.1 * DETALLE, depth_or_array_layers: 1 };
    let mut i = Image::new_fill(tamano, TextureDimension::D2, &[0; 4], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::all());
    i.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
    commands.insert_resource(Lienzo(imagenes.add(i)));
}

fn posar(mut commands: Commands, creando: Res<Creando>, lienzo: Res<Lienzo>, ya: Query<(Entity, &Retratado)>, camaras: Query<Entity, With<CamaraRetrato>>) {
    if ya.single().ok().map(|(_, r)| r.0) == creando.clase {
        return;
    }
    for e in ya.iter().map(|r| r.0).chain(&camaras) {
        commands.entity(e).try_despawn();
    }
    let Some((clase, &(giro, escala, [lado, alto]))) = creando.clase.and_then(|c| Some((c, POSES.get(c)?))) else { return };
    commands.spawn((
        Retratado(clase),
        Figurante { esqueleto: format!("Logo/NewFace{:02}.glb", clase + 1), sombra: Sombra::Ninguna, capa: Some(CAPA), ..default() },
        // Primero hace su gesto, y despues se queda respirando.
        Gesto { accion: 1, velocidad: rapidez(clase, 1), repite: false },
        Transform { rotation: rot(giro), scale: Vec3::splat(escala * U), ..default() },
        Visibility::default(),
    ));
    commands.spawn((
        CamaraRetrato,
        Camera3d::default(),
        Camera { order: -2, clear_color: ClearColorConfig::Custom(Color::NONE), ..default() },
        RenderTarget::from(lienzo.0.clone()),
        Projection::from(PerspectiveProjection { fov: 10_f32.to_radians(), near: 0.2, far: 50.0, ..default() }),
        Tonemapping::None,
        DebandDither::Disabled,
        bevy::camera::Hdr,
        crate::camara::SinCorregir::default(),
        Transform::from_translation(pos(10.0 - lado, -500.0, 48.0 - alto)),
        RenderLayers::layer(CAPA),
    ));
}

fn rapidez(clase: usize, accion: usize) -> f32 {
    25.0 * if clase == INVOCADORA && accion == 0 { 0.25 } else { 0.3 }
}

/// La ventana se monta de nuevo al cambiar de clase: se le vuelve a poner la imagen.
fn colgar(mut commands: Commands, nuevas: Query<(Entity, &Pieza), Added<Pieza>>, lienzo: Res<Lienzo>) {
    for (e, _) in nuevas.iter().filter(|(_, p)| p.pantalla == "char_make" && p.id == "preview") {
        commands.entity(e).insert(ImageNode { image_mode: NodeImageMode::Stretch, ..ImageNode::new(lienzo.0.clone()) });
    }
}

fn mover(mut retratados: Query<(&Retratado, &mut Gesto, &Huesos)>) {
    for (r, mut g, h) in &mut retratados {
        if g.accion == 1 && h.termino() {
            *g = Gesto { accion: 0, velocidad: rapidez(r.0, 0), repite: true };
        }
    }
}

fn alumbrar(mut commands: Commands, retratados: Query<Entity, With<Retratado>>, hijos: Query<&Children>, mallas: Query<Option<&MeshTag>, With<MeshMaterial3d<MaterialCuerpo>>>) {
    for h in retratados.iter().flat_map(|e| hijos.iter_descendants(e)) {
        if mallas.get(h).is_ok_and(|m| m.map_or(0, |m| m.value) != LUZ) {
            commands.entity(h).try_insert(MeshTag::new(LUZ));
        }
    }
}
