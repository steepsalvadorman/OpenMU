//! La barra inferior original, el nombre del mapa y los fotogramas por segundo.

use crate::{mapas::{Carga, Lugares, Terreno}, actores::{Actor, Heroe}};
use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    window::PrimaryWindow,
};

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        // La fuente de Bevy no tiene tildes ni enes.
        let fuente = Font::from_bytes(include_bytes!("../recursos/DejaVuSans.ttf").to_vec());
        if let Err(e) = app.world_mut().resource_mut::<Assets<Font>>().insert(AssetId::default(), fuente) {
            error!("No se pudo cargar la fuente: {e}");
        }
        app.add_plugins(FrameTimeDiagnosticsPlugin::default())
            .add_systems(Startup, crear)
            .add_systems(Update, (escalar, escribir));
    }
}

#[derive(Component)]
struct Lugar;

#[derive(Component)]
struct Fps;

fn caja(x: f32, y: f32, ancho: f32, alto: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(x),
        top: px(y),
        width: px(ancho),
        height: px(alto),
        ..default()
    }
}

fn crear(mut commands: Commands, assets: Res<AssetServer>) {
    let texto = |t: &str| (Text::new(t), TextFont::from_font_size(FontSize::Px(9.0)));
    commands
        .spawn(Node { width: percent(100), height: percent(100), justify_content: JustifyContent::Center, align_items: AlignItems::End, ..default() })
        .with_children(|raiz| {
            // Las medidas son las del original sobre una pantalla de 640x480.
            raiz.spawn(Node { width: px(640), height: px(51), ..default() }).with_children(|b| {
                let mut imagen = |archivo: &str, n: Node, r: Option<Rect>| {
                    b.spawn((ImageNode { image: assets.load(format!("Interface/{archivo}")), rect: r, ..default() }, n));
                };
                imagen("newui_menu01.jpg", caja(0.0, 0.0, 256.0, 51.0), None);
                imagen("newui_menu02.jpg", caja(256.0, 0.0, 128.0, 51.0), None);
                imagen("newui_menu03.jpg", caja(384.0, 0.0, 256.0, 51.0), None);
                imagen("newui_menu_red.jpg", caja(158.0, 3.0, 45.0, 39.0), None);
                imagen("newui_menu_SD.jpg", caja(204.0, 2.0, 16.0, 39.0), None);
                imagen("newui_menu_AG.jpg", caja(420.0, 2.0, 16.0, 39.0), None);
                imagen("newui_menu_blue.jpg", caja(437.0, 3.0, 45.0, 39.0), None);
                for (i, n) in ["05", "01", "02", "03", "04"].iter().enumerate() {
                    imagen(
                        &format!("partCharge1/newui_menu_Bt{n}.jpg"),
                        caja(489.0 + 30.0 * i as f32, 0.0, 30.0, 41.0),
                        Some(Rect::new(0.0, 0.0, 30.0, 41.0)),
                    );
                }
            });
        });
    let fondo = BackgroundColor(Color::BLACK.with_alpha(0.55));
    commands.spawn((Lugar, texto(""), Node { position_type: PositionType::Absolute, left: px(8), top: px(6), padding: UiRect::axes(px(6), px(2)), ..default() }, fondo));
    commands.spawn((Fps, texto(""), Node { position_type: PositionType::Absolute, right: px(8), top: px(6), padding: UiRect::axes(px(6), px(2)), ..default() }, fondo));
}

fn escalar(ventana: Single<&Window, With<PrimaryWindow>>, mut escala: ResMut<UiScale>) {
    let e = ventana.height() / 480.0;
    if e > 0.0 && (escala.0 - e).abs() > 0.001 {
        escala.0 = e;
    }
}

fn escribir(
    heroe: Query<&Actor, With<Heroe>>,
    terreno: Option<Res<Terreno>>,
    lugares: Res<Lugares>,
    carga: Res<Carga>,
    diagnosticos: Res<DiagnosticsStore>,
    mut lugar: Single<&mut Text, (With<Lugar>, Without<Fps>)>,
    mut fps: Single<&mut Text, With<Fps>>,
) {
    let nuevo = match (terreno, &carga.error) {
        (Some(t), _) => {
            let donde = heroe.single().map_or(String::new(), |h| format!(" {:?}", h.casilla()));
            format!("{}{donde}", t.lugar.nombre)
        }
        (None, Some(e)) => e.clone(),
        (None, None) => format!("Cargando {}...", lugares.todos.get(lugares.elegido).map_or("", |l| &l.nombre)),
    };
    if lugar.0 != nuevo {
        lugar.0 = nuevo;
    }
    if let Some(f) = diagnosticos.get(&FrameTimeDiagnosticsPlugin::FPS).and_then(|d| d.smoothed()) {
        let nuevo = format!("{f:.0} FPS");
        if fps.0 != nuevo {
            fps.0 = nuevo;
        }
    }
}
