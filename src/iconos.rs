//! Los iconos de los objetos: cada modelo se dibuja una vez en una imagen propia, como lo coloca el original.

use mu_datos::brillo::Lustre;
use crate::{actores::Catalogos, ejes::rot_mu, figuras::{Figurante, Figuras, Gesto}};
use crate::vestuario::JUGADOR;
use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    camera::{RenderTarget, ScalingMode, visibility::RenderLayers},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    ecs::system::SystemParam,
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat, TextureUsages},
    shader::ShaderRef,
};
use std::collections::{HashMap, HashSet, VecDeque};

const CAPA: usize = 5;
/// Lo que se sale un objeto de su hueco por cada lado: las espadas y las alas no caben, y el original no las corta.
const MARGEN: f32 = 20.0;
/// Pixeles de la imagen por cada punto de la interfaz.
const DETALLE: f32 = 3.0;
/// Puntos de la pantalla de 480 por cada unidad: el original mira a 200 de distancia con un angulo de un grado.
const PUNTOS: f32 = 137.506;
/// Donde va y como se ve un objeto que no dice otra cosa.
const SITIO: [f32; 2] = [0.5, 0.6];
const GIRO: [f32; 3] = [270.0, -10.0, 0.0];
const ESCALA: f32 = 0.0025;

/// Un objeto en un hueco de este tamano, en puntos.
type Cual = (Lustre, (u16, u16));

/// Dibuja la imagen de un objeto en la interfaz, tambien lo que solo suma luz.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct Dibujo {
    #[texture(0)]
    #[sampler(1)]
    imagen: Handle<Image>,
    #[uniform(2)]
    opacidad: f32,
}

impl UiMaterial for Dibujo {
    fn fragment_shader() -> ShaderRef {
        "embedded://mu_rust/icono.wesl".into()
    }
}

struct Hecho {
    imagen: Handle<Image>,
    entero: Handle<Dibujo>,
    sombra: Handle<Dibujo>,
}

#[derive(Resource, Default)]
struct Hechos {
    hechos: HashMap<Cual, Hecho>,
    cola: VecDeque<Cual>,
    /// El que se esta dibujando: sus entidades y los fotogramas que le quedan.
    ahora: Option<(Vec<Entity>, u8)>,
    /// Lo dibujado mientras se preparaban los sombreadores puede salir vacio: se repasa una vez.
    repaso: VecDeque<(Cual, f32)>,
    repetidos: HashSet<Cual>,
}

/// Para pedir dibujos de objetos.
#[derive(SystemParam)]
pub struct Iconos<'w> {
    hechos: ResMut<'w, Hechos>,
    imagenes: ResMut<'w, Assets<Image>>,
    dibujos: ResMut<'w, Assets<Dibujo>>,
}

impl Iconos<'_> {
    /// El dibujo de un objeto para un hueco de ese tamano, colocado encima; aparece vacio y se rellena en unos fotogramas.
    pub fn de(&mut self, lustre: Lustre, sombra: bool, (x, y): (f32, f32), (ancho, alto): (f32, f32)) -> impl Bundle + use<> {
        let Hechos { hechos, cola, .. } = &mut *self.hechos;
        let cual = (lustre, (ancho.round() as u16, alto.round() as u16));
        let (w, h) = (ancho + 2.0 * MARGEN, alto + 2.0 * MARGEN);
        let hecho = hechos.entry(cual).or_insert_with(|| {
            cola.push_back(cual);
            let tamano = Extent3d { width: (w * DETALLE) as u32, height: (h * DETALLE) as u32, depth_or_array_layers: 1 };
            let mut i = Image::new_fill(tamano, TextureDimension::D2, &[0; 4], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::all());
            i.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
            let imagen = self.imagenes.add(i);
            let mut dibujo = |opacidad| self.dibujos.add(Dibujo { imagen: imagen.clone(), opacidad });
            Hecho { entero: dibujo(1.0), sombra: dibujo(0.35), imagen }
        });
        (
            MaterialNode(if sombra { hecho.sombra.clone() } else { hecho.entero.clone() }),
            Node { position_type: PositionType::Absolute, left: px(x - MARGEN), top: px(y - MARGEN), width: px(w), height: px(h), ..default() },
            Pickable::IGNORE,
        )
    }
}

pub struct IconosPlugin;

impl Plugin for IconosPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "icono.wesl");
        app.init_resource::<Hechos>().add_plugins(UiMaterialPlugin::<Dibujo>::default()).add_systems(Startup, encender).add_systems(Update, dibujar);
    }
}

fn encender(mut commands: Commands) {
    commands.spawn((
        DirectionalLight { illuminance: 6000.0, shadow_maps_enabled: false, ..default() },
        Transform::from_xyz(0.4, 0.6, 1.0).looking_at(Vec3::ZERO, Vec3::Y),
        RenderLayers::layer(CAPA),
    ));
}

fn dibujar(tiempo: Res<Time<Real>>, mut commands: Commands, mut iconos: ResMut<Hechos>, mut figuras: ResMut<Figuras>, catalogos: Res<Catalogos>) {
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
    let Some(&cual) = iconos.cola.front() else { return };
    let (lustre, (ancho, alto)) = cual;
    let (g, n) = (lustre.grupo, lustre.numero);
    let modelo = catalogos.objetos.modelo(g, n);
    let Some(archivo) = modelo.and_then(|m| m.archivo()) else {
        iconos.cola.pop_front();
        return;
    };
    // Con el modelo ya leido, el dibujo sale completo.
    let Some(lista) = figuras.bypass_change_detection().pedir(archivo) else { return };
    iconos.cola.pop_front();
    let (Some(_), Some(destino)) = (lista, iconos.hechos.get(&cual).map(|h| h.imagen.clone())) else { return };
    let c = modelo.map(|m| m.inventory.clone()).unwrap_or_default();
    // En el inventario el original mira los ejes del MU de frente: x a la derecha, y hacia arriba.
    let giro = rot_mu(c.rotation.unwrap_or(GIRO)) * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let escala = c.scale.unwrap_or(ESCALA) * PUNTOS;
    let [ax, ay] = c.anchor.unwrap_or(SITIO);
    let (ancho, alto) = (f32::from(ancho), f32::from(alto));
    let d = |i: usize| c.offset.get(i).copied().unwrap_or_default() * PUNTOS;
    let lugar = Vec3::new(ancho * (ax - 0.5) + d(0), alto * (0.5 - ay) + d(1), d(2)) + giro * Vec3::Y * c.body_height * escala;
    let figura = commands
        .spawn((
            // La ropa se dibuja puesta en el cuerpo, en su primera postura.
            if (7..=11).contains(&g) {
                Figurante { esqueleto: JUGADOR.to_owned(), piezas: vec![archivo.to_owned()], lustres: vec![Some(lustre)], capa: Some(CAPA), ..default() }
            } else {
                Figurante { esqueleto: archivo.to_owned(), lustre: Some(lustre), capa: Some(CAPA), ..default() }
            },
            Gesto { velocidad: 0.0, ..default() },
            Transform { translation: lugar, rotation: giro, scale: Vec3::splat(escala) },
            Visibility::default(),
        ))
        .id();
    let camara = commands
        .spawn((
            Camera3d::default(),
            Camera { order: -1, clear_color: ClearColorConfig::Custom(Color::NONE), ..default() },
            RenderTarget::from(destino),
            Projection::from(OrthographicProjection {
                scaling_mode: ScalingMode::Fixed { width: ancho + 2.0 * MARGEN, height: alto + 2.0 * MARGEN },
                near: -5000.0,
                far: 5000.0,
                ..OrthographicProjection::default_3d()
            }),
            Tonemapping::None,
            DebandDither::Disabled,
            bevy::camera::Hdr,
            crate::camara::SinCorregir::default(),
            Transform::IDENTITY,
            RenderLayers::layer(CAPA),
        ))
        .id();
    iconos.ahora = Some((vec![figura, camara], 6));
    if !iconos.repetidos.contains(&cual) {
        iconos.repaso.push_back((cual, ahora + 1.5));
    }
}
