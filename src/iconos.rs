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
    render::render_resource::{AsBindGroup, BlendState, Extent3d, RenderPipelineDescriptor, TextureDimension, TextureFormat, TextureUsages},
    shader::ShaderRef,
};
use std::collections::{HashMap, VecDeque};

/// Cada dibujo en marcha tiene su capa, para que su camara no vea los otros.
const CAPAS: std::ops::Range<usize> = 5..13;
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
    tinte: Vec4,
}

impl Dibujo {
    /// Una imagen que solo suma luz, de ese color.
    pub fn luz(imagen: Handle<Image>, color: [f32; 3]) -> Self {
        Self { imagen, tinte: Vec3::from(color).extend(0.0) }
    }

    /// Cambia el color de su luz.
    pub fn iluminar(&mut self, color: [f32; 3]) {
        self.tinte = Vec3::from(color).extend(self.tinte.w);
    }
}

impl UiMaterial for Dibujo {
    fn fragment_shader() -> ShaderRef {
        "embedded://mu_rust/icono.wesl".into()
    }

    /// Lo opaco tapa y lo que es solo luz se suma.
    fn specialize(descriptor: &mut RenderPipelineDescriptor, _: UiMaterialKey<Self>) {
        for t in descriptor.fragment.iter_mut().flat_map(|f| f.targets.iter_mut().flatten()) {
            t.blend = Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        }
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
    /// Los que se estan dibujando: su capa, sus entidades y los fotogramas que les quedan.
    ahora: Vec<(usize, [Entity; 2], u8)>,
    /// Lo dibujado mientras se preparaban los sombreadores puede salir vacio: se repasa dos veces, y cuando.
    repaso: VecDeque<(Cual, f32)>,
    veces: HashMap<Cual, u8>,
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
            let mut dibujo = |opacidad| self.dibujos.add(Dibujo { imagen: imagen.clone(), tinte: Vec4::splat(opacidad) });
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
        RenderLayers::from_layers(&CAPAS.collect::<Vec<_>>()),
    ));
}

fn dibujar(tiempo: Res<Time<Real>>, mut commands: Commands, mut iconos: ResMut<Hechos>, mut figuras: ResMut<Figuras>, catalogos: Res<Catalogos>) {
    let iconos = iconos.bypass_change_detection();
    let ahora = tiempo.elapsed_secs();
    while let Some(i) = iconos.repaso.iter().position(|(_, t)| *t < ahora) {
        iconos.cola.extend(iconos.repaso.remove(i).map(|r| r.0));
    }
    for (_, entidades, quedan) in &mut iconos.ahora {
        *quedan -= 1;
        if *quedan == 0 {
            for e in entidades {
                commands.entity(*e).try_despawn();
            }
        }
    }
    iconos.ahora.retain(|a| a.2 > 0);
    let mut libres = CAPAS.filter(|c| iconos.ahora.iter().all(|a| a.0 != *c)).collect::<Vec<_>>();
    // Los que esperan a que se lea su modelo no frenan a los demas.
    for _ in 0..iconos.cola.len() {
        // En este orden: sin capa libre, el que espera sigue en la cola.
        let Some(capa) = libres.pop() else { return };
        let Some(cual) = iconos.cola.pop_front() else { return };
        match empezar(&mut commands, iconos, &mut figuras, &catalogos, cual, capa) {
            Inicio::Hecho(e) => {
                iconos.ahora.push((capa, e, 6));
                let veces = iconos.veces.entry(cual).or_default();
                *veces += 1;
                match veces {
                    1 => iconos.repaso.push_back((cual, ahora + 0.4)),
                    2 => iconos.repaso.push_back((cual, ahora + 1.5)),
                    _ => {}
                }
                continue;
            }
            Inicio::Espera => iconos.cola.push_back(cual),
            Inicio::Nada => {}
        }
        libres.push(capa);
    }
}

enum Inicio {
    Hecho([Entity; 2]),
    /// Su modelo aun no se ha leido.
    Espera,
    /// No tiene dibujo.
    Nada,
}

/// Pone un objeto delante de su camara.
fn empezar(commands: &mut Commands, iconos: &Hechos, figuras: &mut ResMut<Figuras>, catalogos: &Catalogos, cual: Cual, capa: usize) -> Inicio {
    let (lustre, (ancho, alto)) = cual;
    let g = lustre.grupo;
    let modelo = catalogos.objetos.modelo_de(lustre, true);
    let Some(archivo) = modelo.and_then(|m| m.archivo()) else { return Inicio::Nada };
    // Con el modelo ya leido, el dibujo sale completo.
    let Some(lista) = figuras.bypass_change_detection().pedir(archivo) else { return Inicio::Espera };
    let (Some(_), Some(destino)) = (lista, iconos.hechos.get(&cual).map(|h| h.imagen.clone())) else { return Inicio::Nada };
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
                Figurante { esqueleto: JUGADOR.to_owned(), piezas: vec![archivo.to_owned()], lustres: vec![Some(lustre)], capa: Some(capa), ..default() }
            } else {
                Figurante { esqueleto: archivo.to_owned(), lustre: Some(lustre), capa: Some(capa), ..default() }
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
            RenderLayers::layer(capa),
        ))
        .id();
    Inicio::Hecho([figura, camara])
}
