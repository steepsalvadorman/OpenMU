//! Los iconos de los objetos: cada modelo se dibuja una vez en una imagen propia, como lo coloca el original.

use crate::{actores::Catalogos, ejes::rot_mu, figuras::{Figurante, Figuras, Gesto}};
use bevy::{
    asset::RenderAssetUsages,
    camera::{RenderTarget, ScalingMode, visibility::RenderLayers},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages},
};
use std::collections::{HashMap, HashSet, VecDeque};

const CAPA: usize = 5;
const LADO: u32 = 96;

#[derive(Resource, Default)]
pub struct Iconos {
    hechos: HashMap<(u8, u16), Handle<Image>>,
    cola: VecDeque<(u8, u16)>,
    /// El que se esta dibujando: sus entidades y los fotogramas que le quedan.
    ahora: Option<(Vec<Entity>, u8)>,
    /// Lo dibujado mientras se preparaban los sombreadores puede salir vacio: se repasa una vez.
    repaso: VecDeque<((u8, u16), f32)>,
    repetidos: HashSet<(u8, u16)>,
}

impl Iconos {
    /// La imagen del objeto; aparece vacia y se rellena en unos fotogramas.
    pub fn de(&mut self, grupo: u8, numero: u16, imagenes: &mut Assets<Image>) -> Handle<Image> {
        self.hechos
            .entry((grupo, numero))
            .or_insert_with(|| {
                self.cola.push_back((grupo, numero));
                let tamano = Extent3d { width: LADO, height: LADO, depth_or_array_layers: 1 };
                let mut i = Image::new_fill(tamano, TextureDimension::D2, &[0; 4], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::all());
                i.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
                imagenes.add(i)
            })
            .clone()
    }
}

pub struct IconosPlugin;

impl Plugin for IconosPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Iconos>().add_systems(Startup, encender).add_systems(Update, dibujar);
    }
}

fn encender(mut commands: Commands) {
    commands.spawn((
        DirectionalLight { illuminance: 6000.0, shadow_maps_enabled: false, ..default() },
        Transform::from_xyz(0.4, 0.6, 1.0).looking_at(Vec3::ZERO, Vec3::Y),
        RenderLayers::layer(CAPA),
    ));
}

fn dibujar(tiempo: Res<Time<Real>>, mut commands: Commands, mut iconos: ResMut<Iconos>, mut figuras: ResMut<Figuras>, catalogos: Res<Catalogos>) {
    let iconos = iconos.bypass_change_detection();
    let ahora = tiempo.elapsed_secs();
    if iconos.cola.is_empty() && iconos.repaso.front().is_some_and(|(_, t)| *t < ahora) {
        let (repetido, _) = iconos.repaso.pop_front().unwrap_or_default();
        iconos.cola.push_back(repetido);
        iconos.repetidos.insert(repetido);
    }
    if let Some((entidades, quedan)) = &mut iconos.ahora {
        *quedan -= 1;
        if *quedan == 0 {
            for e in entidades.drain(..) {
                commands.entity(e).try_despawn();
            }
            iconos.ahora = None;
        }
        return;
    }
    let Some(&(g, n)) = iconos.cola.front() else { return };
    let modelo = catalogos.objetos.modelo(g, n);
    let Some(archivo) = modelo.and_then(|m| m.archivo()) else {
        iconos.cola.pop_front();
        return;
    };
    // Con el modelo ya leido, el dibujo sale completo.
    let Some(lista) = figuras.bypass_change_detection().pedir(archivo) else { return };
    iconos.cola.pop_front();
    let (Some(l), Some(destino)) = (lista, iconos.hechos.get(&(g, n)).cloned()) else { return };
    let giro = modelo.and_then(|m| m.inventory.rotation).unwrap_or([270.0, 0.0, 0.0]);
    // En el inventario el original mira los ejes del MU de frente: x a la derecha, y hacia arriba.
    let giro = rot_mu(giro) * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let (a, b) = l.limites;
    let esquinas = (0..8).map(|i| giro * Vec3::new(if i & 1 == 0 { a.x } else { b.x }, if i & 2 == 0 { a.y } else { b.y }, if i & 4 == 0 { a.z } else { b.z }));
    let (minimo, maximo) = esquinas.fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
    let centro = (minimo + maximo) / 2.0;
    // El hueco tiene la forma del objeto: se ajusta a los dos lados.
    let o = catalogos.objetos.objeto(g, n);
    let (w, h) = o.map_or((1.0, 1.0), |o| (f32::from(o.width.max(1)), f32::from(o.height.max(1))));
    let tamano = maximo - minimo;
    let alto = (tamano.y.max(tamano.x * h / w) * 1.1).max(0.01);
    let figura = commands
        .spawn((
            Figurante { esqueleto: archivo.to_owned(), capa: Some(CAPA), ..default() },
            Gesto { velocidad: 0.0, ..default() },
            Transform { translation: -centro, rotation: giro, ..default() },
            Visibility::default(),
        ))
        .id();
    let camara = commands
        .spawn((
            Camera3d::default(),
            Camera { order: -1, clear_color: ClearColorConfig::Custom(Color::NONE), ..default() },
            RenderTarget::from(destino),
            Projection::from(OrthographicProjection {
                scaling_mode: ScalingMode::Fixed { width: alto * w / h, height: alto },
                near: -5000.0,
                far: 5000.0,
                ..OrthographicProjection::default_3d()
            }),
            Tonemapping::None,
            DebandDither::Disabled,
            Transform::IDENTITY,
            RenderLayers::layer(CAPA),
        ))
        .id();
    iconos.ahora = Some((vec![figura, camara], 6));
    if !iconos.repetidos.contains(&(g, n)) {
        iconos.repaso.push_back(((g, n), ahora + 1.5));
    }
}
