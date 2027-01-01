//! Lo que se lee sobre el mundo: el cartel con el lugar y la casilla, la vida de la mascota, lo que se esta rompiendo, los avisos
//! del sistema y el nombre del mapa al llegar.

use crate::{
    Datos,
    actores::{Actor, Catalogos, Heroe},
    bolsa::{Almacen, Bolsa},
    charla::Charla,
    detalle::maxima,
    figuras::Figuras,
    idioma::{codigo, di, frase},
    mapas::{Llegada, Terreno},
    mundo::Fase,
    pantallas::Abierta,
};
use bevy::{asset::uuid_handle, prelude::*, text::LineHeight};
use mu_rml::Valor;
use serde::Deserialize;
use std::{collections::HashMap, path::Path};

/// La letra de los nombres de mapa. No va en el programa: viene con el cliente original.
const LETRA_MAPA: Handle<Font> = uuid_handle!("b1c8e0a5-7f32-4d0e-8a6b-3c9d2e4f6071");
/// Lo que se ve el nombre entero, y lo que cambia en cada fotograma del original, que va a 25 por segundo.
const ENTERO: f32 = 5.0;
const PASO: f32 = 0.015 * 25.0;
/// Los avisos del sistema que se ven a la vez.
const AVISOS: usize = 6;

#[derive(Component, Clone, Copy, PartialEq)]
enum Letrero {
    Lugar,
    Desgaste,
    Avisos,
}

/// El nombre del mapa: lo que lleva en pantalla.
#[derive(Component)]
struct Cartel(f32);

/// Lo que se aclara y se oscurece con el cartel.
#[derive(Component)]
struct Tinta(Color);

#[derive(Deserialize, Clone, Copy)]
struct Caja {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

#[derive(Resource, Default)]
struct Adornos {
    remates: HashMap<String, Caja>,
    iconos: HashMap<String, Caja>,
    de_mapa: HashMap<u8, String>,
}

impl Adornos {
    fn cargar(datos: &Path) -> Option<Self> {
        #[derive(Deserialize)]
        struct Sitios {
            swirls: HashMap<String, Caja>,
            icons: HashMap<String, Caja>,
        }
        #[derive(Deserialize)]
        struct Mapa {
            map: u8,
            icon: String,
        }
        #[derive(Deserialize)]
        struct Mapas {
            maps: Vec<Mapa>,
        }
        let d = datos.join("Interface/MapNameOrnament");
        let leer = |n: &str| std::fs::read(mu_datos::hallar(&d.join(n))?).ok();
        let s: Sitios = serde_json::from_slice(&leer("Layout.json")?).ok()?;
        let m: Mapas = serde_json::from_slice(&leer("MapIcons.json")?).ok()?;
        Some(Self { remates: s.swirls, iconos: s.icons, de_mapa: m.maps.into_iter().map(|m| (m.map, m.icon)).collect() })
    }
}

pub struct LetrerosPlugin;

impl Plugin for LetrerosPlugin {
    fn build(&self, app: &mut App) {
        let datos = app.world().resource::<Datos>().0.clone();
        let adornos = Adornos::cargar(&datos).unwrap_or_else(|| {
            warn!("Sin los adornos del nombre de los mapas");
            Adornos::default()
        });
        let letra = datos.parent().and_then(|d| mu_datos::hallar(&d.join("fonts/MuMapName-Italic.otf"))).and_then(|p| std::fs::read(p).ok());
        let letra = letra.unwrap_or_else(|| include_bytes!("../recursos/DejaVuSans.ttf").to_vec());
        if let Err(e) = app.world_mut().resource_mut::<Assets<Font>>().insert(&LETRA_MAPA, Font::from_bytes(letra)) {
            error!("No se pudo cargar la letra de los mapas: {e}");
        }
        app.insert_resource(adornos)
            .add_systems(OnEnter(Fase::Mundo), crear)
            .add_systems(Update, (lugar, desgaste, avisos, anunciar, aclarar).run_if(in_state(Fase::Mundo)).run_if(resource_exists::<Terreno>));
    }
}

fn crear(mut commands: Commands) {
    for (l, nombre) in [(Letrero::Lugar, "mu_helper_bar"), (Letrero::Desgaste, "item_endurance"), (Letrero::Avisos, "system_log")] {
        commands.spawn((
            DespawnOnExit(Fase::Mundo),
            l,
            Abierta { nombre, datos: Valor::Nulo },
            Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: percent(100), height: percent(100), ..default() },
            GlobalZIndex(-2),
            Pickable::IGNORE,
        ));
    }
}

fn poner(letreros: &mut Query<(&Letrero, &mut Abierta)>, cual: Letrero, datos: Valor) {
    for (l, mut a) in letreros {
        if *l == cual && a.datos != datos {
            a.datos = datos.clone();
        }
    }
}

fn lugar(heroe: Query<&Actor, With<Heroe>>, terreno: Res<Terreno>, mut letreros: Query<(&Letrero, &mut Abierta)>) {
    let Ok((x, y)) = heroe.single().map(Actor::casilla) else { return };
    poner(
        &mut letreros,
        Letrero::Lugar,
        Valor::mapa([
            ("position_text", Valor::from(format!("{} ({x} , {y})", terreno.lugar.nombre))),
            ("mu_helper_active", false.into()),
            ("config_hint", di("Configuración del ayudante oficial de MU", "Official MU Helper Setting").into()),
            ("start_hint", di("Empezar", "Start").into()),
        ]),
    );
}

/// La vida de la mascota y lo que esta a medio romper.
fn desgaste(b: Res<Bolsa>, c: Res<Catalogos>, mut letreros: Query<(&Letrero, &mut Abierta)>) {
    // Las casillas del cuerpo en el orden del original, con su dibujo.
    const PUESTO: [(u8, &str); 11] = [
        (0, "weapon"),
        (1, "shield"),
        (2, "cap"),
        (3, "upper"),
        (4, "lower"),
        (5, "gloves"),
        (6, "boots"),
        (7, "wing"),
        (9, "necklace"),
        (10, "ring"),
        (11, "ring"),
    ];
    let mascota = b.mochila.get(&8).and_then(|o| {
        let t = c.objetos.objeto(o.grupo, o.numero)?;
        let nombre = match (o.grupo, o.numero) {
            (13, 0) => di("Ángel de la guarda", "Guardian Angel").to_owned(),
            (13, 2) => "Uniria".to_owned(),
            (13, 3) => "Dinorant".to_owned(),
            (13, 4) => di("caballo oscuro", "Dark horse").to_owned(),
            (13, 37) => "Fenrir".to_owned(),
            _ => t.nombre(codigo()).to_owned(),
        };
        Some(Valor::mapa([("name", Valor::from(nombre)), ("bar_width", (f64::from(o.durabilidad) / 255.0 * 49.0).into())]))
    });
    let mut iconos = vec![];
    let (mut celda, mut hubo_anillo) = (0_u32, false);
    for (h, dibujo) in PUESTO.into_iter().filter(|_| b.abierto != Some(Almacen::Trato)) {
        let Some(o) = b.mochila.get(&h).filter(|o| !o.caduca || o.caducado) else { continue };
        let Some(t) = c.objetos.objeto(o.grupo, o.numero).filter(|t| !t.es("ammunition")) else { continue };
        let (hay, tope) = (f32::from(o.durabilidad), maxima(o, &c.objetos));
        if hay > tope * 0.5 {
            continue;
        }
        let tono = if hay <= 0.0 { "zero" } else if hay <= tope * 0.2 { "fifth" } else if hay <= tope * 0.3 { "third" } else { "half" };
        // Los dos anillos comparten un dibujo, y cada uno tine su mitad.
        let compartido = h == 11 && hubo_anillo;
        let arco = h == 1 && t.slot != "offHand" && o.grupo == 4;
        iconos.push(Valor::mapa([
            ("cell", Valor::from(celda)),
            ("image", if compartido { "" } else if arco || (h == 1 && o.grupo != 6) { "weapon" } else { dibujo }.into()),
            ("band", tono.into()),
            ("tint_half", match h { 10 => "left", 11 => "right", _ => "" }.into()),
        ]));
        hubo_anillo = h == 10;
        if !hubo_anillo {
            celda += 1;
        }
    }
    poner(
        &mut letreros,
        Letrero::Desgaste,
        Valor::mapa([
            ("text_px", Valor::Numero(crate::ventanas::NATIVA)),
            ("line_height_px", Valor::Numero(10.0)),
            ("arrows", "".into()),
            ("in_party", false.into()),
            ("pets", mascota.into_iter().collect::<Vec<_>>().into()),
            ("icons", iconos.into()),
            ("tooltip", "".into()),
        ]),
    );
}

/// Los avisos del sistema van aparte del chat, arriba a la izquierda, y no se borran.
fn avisos(charla: Res<Charla>, mut letreros: Query<(&Letrero, &mut Abierta)>) {
    let lineas = charla.avisos.iter().rev().take(AVISOS).rev().map(|(t, clase)| Valor::mapa([("text", Valor::from(t.as_str())), ("kind", (*clase).into())]));
    let datos = Valor::mapa([
        ("lines", lineas.collect::<Vec<_>>().into()),
        ("back_alpha", Valor::Numero(0.6)),
        ("text_px", Valor::Numero(crate::ventanas::NATIVA)),
        ("line_px", Valor::Numero(10.0)),
        ("row_px", Valor::Numero(12.0)),
    ]);
    poner(&mut letreros, Letrero::Avisos, datos);
}

/// Al llegar a un mapa, su nombre en grande y la bienvenida.
fn anunciar(
    mut commands: Commands,
    mut llegadas: MessageReader<Llegada>,
    terreno: Res<Terreno>,
    adornos: Res<Adornos>,
    datos: Res<Datos>,
    mut charla: ResMut<Charla>,
    mut figuras: ResMut<Figuras>,
    mut imagenes: ResMut<Assets<Image>>,
    viejos: Query<Entity, With<Cartel>>,
) {
    if llegadas.read().last().is_none() {
        return;
    }
    let nombre = &terreno.lugar.nombre;
    charla.decir(frase!("Bienvenido a {nombre}", "Welcome to {nombre}"), "system");
    for e in &viejos {
        commands.entity(e).try_despawn();
    }
    let icono = terreno.lugar.mapas.iter().find_map(|m| adornos.de_mapa.get(m));
    let dibujos = adornos.remates.iter().chain(icono.and_then(|i| adornos.iconos.get_key_value(i)));
    let dibujos: Vec<_> = dibujos
        .filter_map(|(n, c)| {
            let ruta = mu_datos::hallar(&datos.0.join(format!("Interface/MapNameOrnament/{n}.png")))?;
            Some((figuras.bypass_change_detection().textura(&ruta, &mut imagenes)?, *c))
        })
        .collect();
    // Un nombre largo se escribe mas pequeno para que quepa.
    let letra = (50.0 * 384.0 / (nombre.chars().count() as f32 * 21.0)).min(50.0);
    commands
        .spawn((
            DespawnOnExit(Fase::Mundo),
            Cartel(0.0),
            Node { position_type: PositionType::Absolute, left: px(0), right: px(0), top: percent(45.8333), height: px(90), justify_content: JustifyContent::Center, ..default() },
            GlobalZIndex(-2),
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            p.spawn((Node { position_type: PositionType::Absolute, top: px(-2), height: px(50), align_items: AlignItems::FlexEnd, ..default() }, Pickable::IGNORE)).with_child((
                Text::new(nombre.clone()),
                TextFont { font: LETRA_MAPA.into(), ..TextFont::from_font_size(FontSize::Px(letra)) },
                LineHeight::RelativeToFont(1.0),
                TextLayout::linebreak(LineBreak::NoWrap),
                TextColor(Color::NONE),
                TextShadow { offset: Vec2::splat(1.0), color: Color::NONE },
                Tinta(Color::srgb_u8(0xC4, 0xC2, 0xBF)),
                Pickable::IGNORE,
            ));
            p.spawn((Node { width: px(166), height: px(90), ..default() }, Pickable::IGNORE)).with_children(|p| {
                for (h, c) in dibujos {
                    p.spawn((
                        ImageNode { color: Color::NONE, ..ImageNode::new(h) },
                        Node { position_type: PositionType::Absolute, left: px(c.x), top: px(c.y), width: px(c.width), height: px(c.height), ..default() },
                        Tinta(Color::WHITE),
                        Pickable::IGNORE,
                    ));
                }
            });
        });
}

fn aclarar(
    mut commands: Commands,
    tiempo: Res<Time>,
    mut cartel: Query<(Entity, &mut Cartel)>,
    mut tintas: Query<(&Tinta, Option<&mut ImageNode>, Option<&mut TextColor>, Option<&mut TextShadow>)>,
) {
    let Ok((e, mut c)) = cartel.single_mut() else { return };
    c.0 += tiempo.delta_secs();
    let subida = (1.0 - 0.2) / PASO;
    let a = if c.0 < subida { 0.2 + c.0 * PASO } else if c.0 < subida + ENTERO { 1.0 } else { 1.0 - (c.0 - subida - ENTERO) * PASO };
    if a <= 0.0 {
        commands.entity(e).despawn();
        return;
    }
    for (t, imagen, texto, sombra) in &mut tintas {
        let color = t.0.with_alpha(a);
        if let Some(mut i) = imagen {
            i.color = color;
        }
        if let Some(mut x) = texto {
            x.0 = color;
        }
        if let Some(mut s) = sombra {
            s.color = Color::srgba_u8(0x10, 0x0F, 0x0E, (a * 255.0) as u8);
        }
    }
}
