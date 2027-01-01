//! La barra inferior original, el nombre del mapa y los fotogramas por segundo.

use crate::{mapas::{Carga, Lugares, Terreno}, actores::{Actor, Heroe}, combate::Ficha};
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
            .add_systems(Update, (escalar, escribir, medir.run_if(resource_exists_and_changed::<Ficha>)));
    }
}

/// Uno de los cuatro valores de la barra.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cual {
    Vida,
    Escudo,
    Energia,
    Mana,
}

struct Sitio {
    cual: Cual,
    archivo: &'static str,
    x: f32,
    y: f32,
    ancho: f32,
    alto: f32,
}

const MEDIDORES: [Sitio; 4] = [
    Sitio { cual: Cual::Vida, archivo: "newui_menu_red.jpg", x: 158.0, y: 3.0, ancho: 45.0, alto: 39.0 },
    Sitio { cual: Cual::Escudo, archivo: "newui_menu_SD.jpg", x: 204.0, y: 2.0, ancho: 16.0, alto: 39.0 },
    Sitio { cual: Cual::Energia, archivo: "newui_menu_AG.jpg", x: 420.0, y: 2.0, ancho: 16.0, alto: 39.0 },
    Sitio { cual: Cual::Mana, archivo: "newui_menu_blue.jpg", x: 437.0, y: 3.0, ancho: 45.0, alto: 39.0 },
];

#[derive(Component)]
struct Medidor(Cual);

#[derive(Component)]
struct Numero(Cual);

#[derive(Component)]
struct Experiencia;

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
                for m in MEDIDORES {
                    // La imagen queda quieta y su ventana sube con el valor.
                    b.spawn((Medidor(m.cual), Node { overflow: Overflow::clip(), ..caja(m.x, m.y, m.ancho, m.alto) })).with_children(|v| {
                        v.spawn((
                            ImageNode::new(assets.load(format!("Interface/{}", m.archivo))),
                            Node { position_type: PositionType::Absolute, left: px(0), bottom: px(0), width: px(m.ancho), height: px(m.alto), ..default() },
                        ));
                    });
                    b.spawn((Numero(m.cual), texto(""), TextShadow::default(), caja(m.x - 6.0, m.y + m.alto - 10.0, m.ancho + 12.0, 11.0)));
                }
                b.spawn((Experiencia, BackgroundColor(Color::srgb(0.85, 0.65, 0.2)), caja(2.0, 47.0, 0.0, 3.0)));
                let mut imagen = |archivo: &str, n: Node, r: Option<Rect>| {
                    b.spawn((ImageNode { image: assets.load(format!("Interface/{archivo}")), rect: r, ..default() }, n));
                };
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

/// La experiencia total que pide cada nivel, como la calcula el original.
pub fn experiencia_de(nivel: u16) -> u64 {
    let n = u64::from(nivel);
    let extra = n.saturating_sub(255);
    (9 + n) * n * n * 10 + if extra > 0 { (9 + extra) * extra * extra * 1000 } else { 0 }
}

fn medir(
    f: Res<Ficha>,
    mut medidores: Query<(&Medidor, &mut Node), Without<Experiencia>>,
    mut numeros: Query<(&Numero, &mut Text)>,
    mut barra: Single<&mut Node, With<Experiencia>>,
) {
    let de = |c: Cual| match c {
        Cual::Vida => f.vida,
        Cual::Escudo => f.escudo,
        Cual::Energia => f.energia,
        Cual::Mana => f.mana,
    };
    for (m, mut n) in &mut medidores {
        let Some(s) = MEDIDORES.iter().find(|s| s.cual == m.0) else { continue };
        let (hay, tope) = de(m.0);
        // Sin servidor no hay valores y se ven llenos.
        let parte = if tope == 0 { 1.0 } else { (hay as f32 / tope as f32).clamp(0.0, 1.0) };
        (n.top, n.height) = (px(s.y + s.alto * (1.0 - parte)), px(s.alto * parte));
    }
    for (c, mut t) in &mut numeros {
        let (hay, tope) = de(c.0);
        t.0 = if tope == 0 { String::new() } else { hay.to_string() };
    }
    let base = experiencia_de(f.nivel.saturating_sub(1));
    let tramo = f.siguiente.saturating_sub(base).max(1);
    barra.width = px(636.0 * (f.experiencia.saturating_sub(base) as f32 / tramo as f32).clamp(0.0, 1.0));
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
