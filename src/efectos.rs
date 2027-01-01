//! Fuegos, humo y la luz que dan, con particulas calculadas en la tarjeta grafica.

use bevy::{image::ImageLoaderSettings, prelude::*};
use bevy_hanabi::prelude::*;

/// Como cambia una luz de un instante a otro: sus dos extremos, al azar o en una onda lenta.
#[derive(Clone, Copy)]
enum Temblor {
    Azar(f32, f32),
    Onda,
}

/// Una llama con su luz, que tiembla.
#[derive(Component)]
pub struct Fuego {
    llama: bool,
    luz: Vec3,
    /// En casillas.
    radio: i32,
    temblor: Temblor,
}

impl Default for Fuego {
    /// La de `CreateFire`.
    fn default() -> Self {
        Self { llama: true, luz: Vec3::new(1.0, 0.6, 0.4), radio: 4, temblor: Temblor::Azar(0.6, 1.1) }
    }
}

impl Fuego {
    /// Farolas y velas: el modelo ya lleva la llama pintada.
    pub fn solo_luz(luz: Vec3, radio: f32) -> Self {
        let temblor = match luz.x {
            1.0 => Temblor::Onda,
            0.5 => Temblor::Azar(0.6, 1.2),
            _ => Temblor::Azar(0.85, 1.0),
        };
        Self { llama: false, luz, radio: radio as i32, temblor }
    }
}

/// La luz que se suma al suelo durante este fotograma: lugar en casillas, color y radio. Se vacia al usarla.
#[derive(Resource, Default)]
pub struct LucesVivas(pub Vec<(Vec2, Vec3, i32)>);

/// Hasta donde cuenta una luz desde el heroe, en casillas.
const LEJOS: f32 = 30.0;

/// Las luces vivas se suman a la luz pintada en el suelo (`AddTerrainLight`): iluminan el mapa, los objetos y a quien pasa.
fn iluminar_suelo(
    tiempo: Res<Time>,
    luz: Option<Res<crate::mapas::LuzSuelo>>,
    mut vivas: ResMut<LucesVivas>,
    fuegos: Query<(Entity, &Fuego, &GlobalTransform)>,
    heroe: Query<&Transform, With<crate::actores::Heroe>>,
    mut imagenes: ResMut<Assets<Image>>,
    mut encendido: Local<bool>,
) {
    let Some(luz) = luz else { return };
    let casilla = |p: Vec3| Vec2::new(p.x, -p.z);
    let aqui = heroe.iter().next().map(|t| casilla(t.translation));
    let t = tiempo.elapsed_secs();
    let mut todas = std::mem::take(&mut vivas.0);
    for (e, f, g) in &fuegos {
        let p = casilla(g.translation());
        if aqui.is_some_and(|a| a.distance_squared(p) > LEJOS * LEJOS) {
            continue;
        }
        let fuerza = match f.temblor {
            Temblor::Onda => (t * 2.0).sin() * 0.35 + 0.65,
            // Un numero al azar cada 25 milesimas, distinto en cada llama.
            Temblor::Azar(a, b) => a + (b - a) * ((e.index_u32() as f32 * 12.9898 + (t * 40.0).floor() * 78.233).sin() * 43_758.547).fract().abs(),
        };
        todas.push((p, f.luz * fuerza, f.radio));
    }
    if todas.is_empty() && !*encendido {
        return;
    }
    *encendido = !todas.is_empty();
    let Some(mut imagen) = imagenes.get_mut(&luz.imagen) else { return };
    let mut datos = luz.base.to_vec();
    for (p, color, radio) in todas {
        let (x0, y0) = (p.x as i32, p.y as i32);
        for y in y0 - radio..=y0 + radio {
            for x in x0 - radio..=x0 + radio {
                let cuanto = 1.0 - p.distance(Vec2::new(x as f32, y as f32)) / radio as f32;
                let (Ok(ux), Ok(uy)) = (u8::try_from(x), u8::try_from(y)) else { continue };
                let i = (usize::from(uy) * 256 + usize::from(ux)) * 4;
                if cuanto > 0.0 && let Some(c) = datos.get_mut(i..i + 3) {
                    for (c, v) in c.iter_mut().zip(color.to_array()) {
                        *c = (f32::from(*c) + v * cuanto * 255.0).clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
    }
    imagen.data = Some(datos);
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
            .init_resource::<LucesVivas>()
            .add_systems(Update, (encender, humear))
            .add_systems(PostUpdate, iluminar_suelo);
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
