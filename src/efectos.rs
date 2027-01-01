//! Fuegos, humo y la luz que dan, con particulas calculadas en la tarjeta grafica.

use bevy::{image::ImageLoaderSettings, prelude::*};
use bevy_hanabi::prelude::*;

/// Una llama con su luz, que tiembla.
#[derive(Component)]
pub struct Fuego {
    llama: bool,
    color: Color,
    /// En metros.
    radio: f32,
}

impl Default for Fuego {
    fn default() -> Self {
        Self { llama: true, color: Color::srgb(1.0, 0.68, 0.38), radio: 7.0 }
    }
}

impl Fuego {
    /// Farolas y velas: el modelo ya lleva la llama pintada.
    pub fn solo_luz(color: Color, radio: f32) -> Self {
        Self { llama: false, color, radio }
    }
}

#[derive(Component)]
pub struct Humo;

#[derive(Resource)]
struct Efectos {
    fuego: Handle<EffectAsset>,
    humo: Handle<EffectAsset>,
    texturas: Vec<Handle<Image>>,
}

pub struct EfectosPlugin;

impl Plugin for EfectosPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(HanabiPlugin)
            .add_systems(PreStartup, preparar)
            .add_systems(Update, (encender, humear, temblar));
    }
}

fn columna(nombre: &str, ritmo: f32, vida: f32, subida: f32, tamano: [f32; 2], color: Vec4, cuadros: u32, ranura: u32) -> EffectAsset {
    let w = ExprWriter::new();
    let azar = |a: f32, b: f32| w.lit(a) + w.rand(ScalarType::Float) * w.lit(b - a);
    let edad = SetAttributeModifier::new(Attribute::AGE, w.lit(0.0).expr());
    let duracion = SetAttributeModifier::new(Attribute::LIFETIME, azar(vida * 0.7, vida * 1.3).expr());
    let lugar = SetPositionSphereModifier {
        center: w.lit(Vec3::ZERO).expr(),
        radius: w.lit(0.09).expr(),
        dimension: ShapeDimension::Volume,
    };
    let velocidad = SetAttributeModifier::new(
        Attribute::VELOCITY,
        (w.lit(Vec3::Y * subida) + (w.rand(VectorType::VEC3F) - w.lit(Vec3::splat(0.5))) * w.lit(0.35)).expr(),
    );
    // La tira va de la llama viva a la brasa: cada particula la recorre una vez mientras vive.
    let avance = w.attr(Attribute::AGE) / w.attr(Attribute::LIFETIME) * w.lit(cuadros as f32 - 0.01);
    let cuadro = SetAttributeModifier::new(Attribute::SPRITE_INDEX, avance.cast(ScalarType::Int).expr());
    let giro = SetAttributeModifier::new(
        Attribute::F32_0,
        (w.rand(ScalarType::Float) * w.lit(std::f32::consts::TAU)).expr(),
    );
    let giro_actual = w.attr(Attribute::F32_0).expr();
    let mut modulo = w.finish();
    // Hanabi 0.20 dibuja con las imagenes de uno todos los efectos que tienen las mismas ranuras: por eso cada efecto
    // recibe la lista completa y elige la suya.
    modulo.add_texture_slot("fuego", SlotDimension::D2);
    modulo.add_texture_slot("humo", SlotDimension::D2);

    let mut tinte = bevy_hanabi::Gradient::new();
    tinte.add_key(0.0, color);
    tinte.add_key(1.0, Vec4::ZERO);
    let mut talla = bevy_hanabi::Gradient::new();
    talla.add_key(0.0, Vec3::splat(tamano[0]));
    talla.add_key(1.0, Vec3::splat(tamano[1]));

    EffectAsset::new(64, SpawnerSettings::rate(ritmo.into()), modulo)
        .with_name(nombre)
        .with_alpha_mode(bevy_hanabi::AlphaMode::Add)
        .init(edad)
        .init(duracion)
        .init(lugar)
        .init(velocidad)
        .init(giro)
        .update(cuadro)
        .render(ParticleTextureModifier { texture_slot: ranura, sample_mapping: ImageSampleMapping::Modulate })
        .render(FlipbookModifier { sprite_grid_size: UVec2::new(cuadros, 1) })
        .render(ColorOverLifetimeModifier::new(tinte))
        .render(SizeOverLifetimeModifier { gradient: talla, screen_space_size: false })
        .render(OrientModifier { mode: OrientMode::FaceCameraPosition, rotation: Some(giro_actual) })
}

fn preparar(mut commands: Commands, mut efectos: ResMut<Assets<EffectAsset>>, assets: Res<AssetServer>, datos: Res<crate::Datos>) {
    // Como todo lo del mundo, con los colores sin corregir.
    let crudo = |s: &mut ImageLoaderSettings| s.is_srgb = false;
    let textura = |n: &str| assets.load_builder().with_settings(crudo).load(mu_datos::hallar_en(&datos.0, n).unwrap_or_else(|| n.to_owned()));
    commands.insert_resource(Efectos {
        fuego: efectos.add(columna("fuego", 14.0, 0.96, 0.55, [1.15, 0.6], Vec4::new(3.2, 2.1, 1.4, 1.0), 4, 0)),
        humo: efectos.add(columna("humo", 6.0, 2.2, 0.7, [0.3, 1.1], Vec4::new(0.3, 0.3, 0.32, 1.0), 1, 1)),
        texturas: vec![textura("Effect/Fire01.jpg"), textura("Effect/smoke01.jpg")],
    });
}

fn encender(mut commands: Commands, nuevos: Query<(Entity, &Fuego), Added<Fuego>>, efectos: Res<Efectos>) {
    for (e, f) in &nuevos {
        commands.entity(e).insert(PointLight {
            color: f.color,
            intensity: 30_000.0,
            range: f.radio,
            ..default()
        });
        if f.llama {
            // En una entidad propia: la luz y las particulas usan cada una su forma de decidir si se ven.
            commands.entity(e).insert(Visibility::default()).with_child((
                ParticleEffect::new(efectos.fuego.clone()),
                EffectMaterial { images: efectos.texturas.clone() },
            ));
        }
    }
}

fn humear(mut commands: Commands, nuevos: Query<Entity, Added<Humo>>, efectos: Res<Efectos>) {
    for e in &nuevos {
        commands.entity(e).insert((
            ParticleEffect::new(efectos.humo.clone()),
            EffectMaterial { images: efectos.texturas.clone() },
        ));
    }
}

fn temblar(tiempo: Res<Time>, mut luces: Query<(Entity, &mut PointLight), With<Fuego>>) {
    let t = tiempo.elapsed_secs();
    for (e, mut luz) in &mut luces {
        let fase = e.index_u32() as f32 * 1.7;
        luz.intensity = 30_000.0 * (1.0 + 0.16 * (t * 9.0 + fase).sin() + 0.1 * (t * 23.0 + fase * 2.0).sin());
    }
}
