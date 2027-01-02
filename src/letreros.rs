//! Lo que se lee sobre el mundo: el cartel con el lugar y la casilla, la vida de la mascota, lo que se esta rompiendo, los avisos
//! del sistema y el nombre del mapa al llegar.

use crate::{
    Datos,
    actores::{Actor, Catalogos, Heroe, Jugador},
    bolsa::{Almacen, Bolsa, PUESTOS},
    charla::{Charla, Panel},
    comunidad::Grupo,
    detalle::maxima,
    figuras::Figuras,
    idioma::{codigo, con, txt},
    mapas::{Llegada, Terreno},
    mundo::{Fase, Recibido},
    pantallas::Abierta,
    vestuario::Clase,
};
use bevy::{asset::uuid_handle, prelude::*, text::LineHeight, window::PrimaryWindow};
use mu_datos::objetos::Arma;
use mu_red::paquetes::juego;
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
        app.insert_resource(adornos).init_resource::<Invocada>()
            .add_systems(OnEnter(Fase::Mundo), crear)
            .add_systems(Update, (lugar, invocada, desgaste, avisos, anunciar, aclarar).run_if(in_state(Fase::Mundo)).run_if(resource_exists::<Terreno>));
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
            ("config_hint", txt("OfficialMUHelperSetting").into()),
            ("start_hint", txt("StartOfficialMUHelper").into()),
        ]),
    );
}

/// Una barra de vida con su nombre.
fn vida(nombre: String, queda: f64) -> Valor {
    Valor::mapa([("name", Valor::from(nombre)), ("bar_width", (queda * 49.0).into())])
}

/// Lo que le queda a la criatura que ha invocado la elfa, en centesimas.
#[derive(Resource, Default)]
struct Invocada(u8);

fn invocada(mut recibidos: MessageReader<Recibido>, mut llegadas: MessageReader<Llegada>, mut i: ResMut<Invocada>) {
    for Recibido(m) in recibidos.read() {
        if let Some(s) = juego::SummonHealthUpdate::leer(m) {
            i.0 = s.health_percent();
        }
    }
    if llegadas.read().last().is_some() {
        i.0 = 0;
    }
}

/// La vida de las mascotas, las flechas y lo que esta a medio romper, con su nombre bajo el raton.
fn desgaste(
    (b, c, grupo, panel, invocada): (Res<Bolsa>, Res<Catalogos>, Res<Grupo>, Res<Panel>, Res<Invocada>),
    (ventana, escala): (Single<&Window, With<PrimaryWindow>>, Res<UiScale>),
    yo: Query<&Jugador, With<Heroe>>,
    mut letreros: Query<(&Letrero, &mut Abierta)>,
) {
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
            (13, 0) => txt("GuardianAngel").to_owned(),
            (13, 2) => txt("Uniria").to_owned(),
            (13, 3) => txt("Dinorant").to_owned(),
            (13, 4) => txt("DarkHorse").to_owned(),
            (13, 37) => txt("Fenrir").to_owned(),
            _ => t.nombre(codigo()).to_owned(),
        };
        Some(vida(nombre, f64::from(o.durabilidad) / 255.0))
    });
    let clase = yo.single().map_or(Clase::Mago, |j| crate::vestuario::clase(j.aspecto.clase).0);
    let cuervo = b.mochila.get(&1).filter(|o| clase == Clase::Senor && (o.grupo, o.numero) == (13, 5)).map(|o| vida(txt("DarkRaven").into(), f64::from(o.durabilidad) / 255.0));
    let elfa = clase == Clase::Elfa;
    let criatura = (elfa && invocada.0 > 0).then(|| vida(txt("SummonedMonsterHP").into(), f64::from(invocada.0) / 100.0));
    // Las flechas que van puestas, y los montones que quedan en la mochila.
    let municion = |arma: Arma, mano: u8, numero: u16, frase: &str| {
        let lleva = [0, 1].iter().filter_map(|h| b.mochila.get(h)).any(|o| c.objetos.objeto(o.grupo, o.numero).is_some_and(|t| t.arma == arma && !t.es("ammunition")));
        let es = |o: &&mu_red::Objeto| (o.grupo, o.numero) == (4, numero);
        let puestas = b.mochila.get(&mano).filter(es).map(|o| o.durabilidad);
        let montones = b.mochila.range(PUESTOS..).filter(|(_, o)| es(o)).count();
        (elfa && lleva && (puestas.is_some() || montones > 0)).then(|| con(frase, &[&puestas.unwrap_or(0), &montones]))
    };
    let flechas = municion(Arma::Bow, 0, 15, "ArrowsDD").or_else(|| municion(Arma::Crossbow, 1, 7, "BoltsDD")).unwrap_or_default();
    // Los iconos quedan a la izquierda de las ventanas abiertas.
    let abiertas = [b.visible, b.abierto.is_some(), matches!(*panel, Panel::Party | Panel::Personaje | Panel::Gremio | Panel::Misiones)].into_iter().filter(|a| *a).count();
    let borde = ventana.width() / escala.0 - 190.0 * abiertas as f32;
    let raton = ventana.cursor_position().map(|p| p / escala.0);
    let arriba = ventana.height() / escala.0 - 343.0;
    let mut ficha: Option<(String, &str)> = None;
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
        // El raton sobre su dibujo, o sobre su mitad, dice cual es y lo que le queda.
        let esquina = Vec2::new(borde - 25.0 - 25.0 * (celda / 2) as f32, arriba + 25.0 * (celda % 2) as f32);
        let (desde, ancho) = match h { 10 => (0.0, 11.0), 11 => (11.0, 11.0), _ => (0.0, 23.0) };
        if raton.is_some_and(|p| Rect::from_corners(esquina + Vec2::new(desde, 0.0), esquina + Vec2::new(desde + ancho, 23.0)).contains(p)) {
            ficha = Some((format!("{} ({}/{})", t.nombre(codigo()), o.durabilidad, tope), tono));
        }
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
            ("--world-right", format!("{borde}px").into()),
            ("arrows", flechas.into()),
            ("in_party", (!grupo.0.is_empty()).into()),
            ("pets", mascota.into_iter().chain(cuervo).chain(criatura).collect::<Vec<_>>().into()),
            ("icons", iconos.into()),
            ("bold_text_px", Valor::Numero(crate::ventanas::NATIVA)),
            ("bold_line_height_px", Valor::Numero(10.0)),
            ("tooltip_band", ficha.as_ref().map_or("", |f| f.1).into()),
            ("tooltip_centre_x", Valor::Numero(ficha.as_ref().zip(raton).map_or(0.0, |(f, p)| f64::from(p.x.min(ventana.width() / escala.0 - f.0.chars().count() as f32 * 2.6))))),
            ("tooltip_top", Valor::Numero(ficha.as_ref().zip(raton).map_or(0.0, |(_, p)| f64::from(p.y - 10.0)))),
            ("tooltip", ficha.map_or(String::new(), |f| f.0).into()),
        ]),
    );
}

/// Los avisos del sistema van aparte del chat, arriba a la izquierda, y no se borran.
fn avisos(charla: Res<Charla>, caja: Res<crate::charla::caja::Caja>, mut letreros: Query<(&Letrero, &mut Abierta)>) {
    let lineas = charla.avisos.iter().rev().take(if caja.avisos() { AVISOS } else { 0 }).rev().map(|(t, clase)| Valor::mapa([("text", Valor::from(t.as_str())), ("kind", (*clase).into())]));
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
    charla.bienvenida(con("WelcomeTo", &[&nombre]));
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
