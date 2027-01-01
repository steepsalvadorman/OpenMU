//! Sonidos, ruido de fondo y musica. Escucha lo que pasa en el juego; si falta un archivo, ese sonido no se oye y ya esta.

use crate::{
    actores::{Actor, Catalogos, Criatura, Heroe, Jugador},
    acciones::*,
    ajustes::Ajustes,
    figuras::Gesto,
    guion::{Orden, decir},
    mapas::Terreno,
    mundo::{Fase, Recibido},
    pantallas::Suceso,
};
use bevy::{audio::{PlaybackMode, Volume}, prelude::*};
use mu_datos::{mapa::ZONA_SEGURA, objetos::Arma, sonidos::{self, Momento, Sonidos}};
use mu_red::paquetes::juego;
use std::{collections::HashMap, path::PathBuf};

/// Hasta donde se oye un sonido del mapa, en casillas.
const ALCANCE: f32 = 14.0;

#[derive(Resource)]
struct Archivos {
    carpeta: PathBuf,
    tablas: Sonidos,
    /// Como se llama de verdad cada archivo, si esta, para buscarlo una sola vez.
    hay: HashMap<String, Option<String>>,
    /// Cambia en cada sonido, para elegir entre varios.
    cuenta: usize,
}

impl Archivos {
    fn real(&mut self, ruta: &str) -> Option<String> {
        if let Some(h) = self.hay.get(ruta) {
            return h.clone();
        }
        let h = mu_datos::hallar_en(&self.carpeta, ruta);
        self.hay.insert(ruta.to_owned(), h.clone());
        h
    }
}

/// Algo que tiene que sonar.
#[derive(Message, Clone)]
pub enum Suena {
    /// Un sonido de la tabla del original, sin lugar.
    Id(&'static str),
    /// El mismo, en un punto del mapa.
    En(&'static str, Vec2),
    Archivo(String, Vec2),
}

#[derive(Component)]
struct Sonando(String);

/// La musica y el ruido de fondo, que se repiten.
#[derive(Component, PartialEq, Clone, Copy, Debug)]
enum Continuo {
    Musica,
    Fondo,
}

pub struct SonidoPlugin;

impl Plugin for SonidoPlugin {
    fn build(&self, app: &mut App) {
        let carpeta = app.world().resource::<crate::Datos>().0.clone();
        let tablas = Sonidos::cargar(&carpeta).unwrap_or_else(|e| {
            error!("{e}");
            Sonidos::default()
        });
        if !carpeta.join("Sound").is_dir() {
            warn!("Sin sonidos: falta la carpeta {}", carpeta.join("Sound").display());
        }
        app.insert_resource(Archivos { carpeta, tablas, hay: HashMap::new(), cuenta: 0 })
            .add_message::<Suena>()
            .add_systems(Update, ((pulsar, escuchar, pisar, golpes, monstruos), tocar, continuos, volumen, ordenes).chain());
    }
}

fn pulsar(mut sucesos: MessageReader<Suceso>, mut suena: MessageWriter<Suena>) {
    if sucesos.read().last().is_some() {
        suena.write(Suena::Id("SOUND_CLICK01"));
    }
}

/// Lo que cuenta el servidor.
fn escuchar(mut recibidos: MessageReader<Recibido>, mut suena: MessageWriter<Suena>) {
    for Recibido(m) in recibidos.read() {
        let id = if juego::ItemAddedToInventory::leer(m).is_some_and(|a| a.inventory_slot() < 0xFD) || juego::ItemBought::leer(m).is_some() {
            "SOUND_GET_ITEM01"
        } else if juego::ItemDropResponse::leer(m).is_some_and(|r| r.success()) {
            "SOUND_DROP_ITEM01"
        } else if juego::MoneyDroppedExtended::leer(m).is_some() {
            "SOUND_DROP_GOLD01"
        } else if juego::CharacterLevelUpdateExtended::leer(m).is_some() {
            "SOUND_LEVEL_UP"
        } else if juego::ItemCraftingResult::leer(m).is_some() {
            "SOUND_MIX01"
        } else if juego::ItemMoved::leer(m).is_some() {
            "SOUND_GET_ITEM01"
        } else if juego::ChatMessage::leer(m).is_some() && m.get(2) == Some(&2) {
            "SOUND_WHISPER"
        } else if juego::NpcWindowResponse::leer(m).is_some() || juego::OpenNpcDialog::leer(m).is_some() || juego::TradeRequest::leer(m).is_some() || juego::PartyRequest::leer(m).is_some() {
            "SOUND_INTERFACE01"
        } else {
            continue;
        };
        suena.write(Suena::Id(id));
    }
}

/// El mapa, el suelo que pisa el heroe y si es zona segura.
fn lugar(t: &Terreno, a: &Actor) -> (u16, u8, bool) {
    let (x, y) = a.casilla();
    let suelo = match (usize::try_from(x), usize::try_from(y)) {
        (Ok(x), Ok(y)) => t.mapa.capa1(x, y),
        _ => 0,
    };
    (t.lugar.mapas.first().copied().unwrap_or_default().into(), suelo, t.mapa.atributo(x, y) & ZONA_SEGURA != 0)
}

/// Los pasos del heroe.
fn pisar(tiempo: Res<Time>, terreno: Option<Res<Terreno>>, heroe: Query<&Actor, With<Heroe>>, mut falta: Local<f32>, mut suena: MessageWriter<Suena>) {
    let (Some(t), Ok(a)) = (terreno, heroe.single()) else { return };
    if !a.estado.anda {
        *falta = 0.0;
        return;
    }
    *falta -= tiempo.delta_secs();
    if *falta <= 0.0 {
        *falta = if a.estado.corre { 0.3 } else { 0.38 };
        let (mapa, suelo, segura) = lugar(&t, a);
        suena.write(Suena::Id(sonidos::paso(mapa, suelo, segura)));
    }
}

/// El arma que corta el aire, segun cual es.
fn golpes(catalogos: Res<Catalogos>, jugadores: Query<(&Actor, &Jugador, &Gesto), Changed<Gesto>>, mut suena: MessageWriter<Suena>, mut cuenta: Local<usize>) {
    for (a, j, g) in &jugadores {
        let ataca = !g.repite && matches!(g.accion, ATTACK_FIST..=ATTACK_RIDE_CROSSBOW | FENRIR_ATTACK..=FENRIR_ATTACK_BOW | RAGE_UNI_ATTACK | RAGE_FENRIR_ATTACK_RIGHT);
        if !ataca {
            continue;
        }
        let [derecha, izquierda] = j.aspecto.armas;
        let tipo = |p: Option<mu_red::Puesto>| p.map_or(Arma::Otra, |p| catalogos.objetos.arma(p.grupo, p.numero));
        *cuenta += 1;
        let id = match (tipo(derecha), tipo(izquierda)) {
            (_, Arma::Bow) => "SOUND_BOW01",
            (Arma::Crossbow, _) => "SOUND_CROSSBOW01",
            (Arma::Spear, _) => "SOUND_BRANDISH_SWORD03",
            _ if cuenta.is_multiple_of(2) => "SOUND_BRANDISH_SWORD01",
            _ => "SOUND_BRANDISH_SWORD02",
        };
        suena.write(Suena::En(id, a.pos));
    }
}

/// Un monstruo ataca, muere o grune de vez en cuando.
fn monstruos(
    tiempo: Res<Time>,
    catalogos: Res<Catalogos>,
    mut archivos: ResMut<Archivos>,
    cambiados: Query<(&Actor, &Criatura, &Gesto), Changed<Gesto>>,
    todos: Query<(&Actor, &Criatura), Without<Heroe>>,
    mut falta: Local<f32>,
    mut suena: MessageWriter<Suena>,
) {
    let archivos = archivos.bypass_change_detection();
    let mut sonar = |a: &Actor, c: &Criatura, m: Momento| {
        let Some(conjunto) = catalogos.monstruos.de(c.numero).and_then(|m| m.sonidos.as_deref()) else { return };
        let l = archivos.tablas.monstruo(conjunto, m);
        archivos.cuenta += 1;
        if let Some(r) = l.get(archivos.cuenta % l.len().max(1)) {
            suena.write(Suena::Archivo(r.clone(), a.pos));
        }
    };
    for (a, c, g) in &cambiados {
        match g.accion {
            3 | 4 | 8 | 9 | 11 if !g.repite => sonar(a, c, Momento::Ataque),
            6 => sonar(a, c, Momento::Muerte),
            _ => {}
        }
    }
    *falta -= tiempo.delta_secs();
    if *falta <= 0.0 && !todos.is_empty() {
        // Uno de los que hay, cada pocos segundos.
        let n = (tiempo.elapsed_secs() * 997.0) as usize;
        *falta = 1.5 + (n % 40) as f32 / 10.0;
        if let Some((a, c)) = todos.iter().nth(n % todos.iter().len()) {
            sonar(a, c, Momento::Quieto);
        }
    }
}

fn tocar(
    mut commands: Commands,
    mut pedidos: MessageReader<Suena>,
    mut archivos: ResMut<Archivos>,
    ajustes: Res<Ajustes>,
    recursos: Res<AssetServer>,
    heroe: Query<&Actor, With<Heroe>>,
    sonando: Query<&Sonando>,
) {
    if ajustes.sonido == 0 {
        pedidos.clear();
        return;
    }
    let archivos = archivos.bypass_change_detection();
    for p in pedidos.read() {
        let (ruta, canales, punto) = match p {
            Suena::Archivo(r, punto) => (r.clone(), 2, Some(*punto)),
            Suena::Id(id) | Suena::En(id, _) => {
                let Some((a, n)) = archivos.tablas.archivo(id).map(|(a, n)| (a.to_owned(), n)) else { continue };
                (a, n, if let Suena::En(_, punto) = p { Some(*punto) } else { None })
            }
        };
        let lejos = punto.zip(heroe.single().ok()).map_or(0.0, |(p, h)| p.distance(h.pos) / mu_datos::mapa::CASILLA / ALCANCE);
        let fuerza = f32::from(ajustes.sonido) / 10.0 * (1.0 - lejos);
        // El mismo sonido no se amontona.
        let Some(ruta) = archivos.real(&ruta) else { continue };
        if fuerza <= 0.02 || sonando.iter().filter(|s| s.0 == ruta).count() >= usize::from(canales) {
            continue;
        }
        commands.spawn((AudioPlayer::new(recursos.load(&ruta)), PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(fuerza), ..default() }, Sonando(ruta)));
    }
}

/// La musica y el fondo del lugar donde esta el heroe.
fn continuos(
    mut commands: Commands,
    fase: Res<State<Fase>>,
    terreno: Option<Res<Terreno>>,
    heroe: Query<&Actor, With<Heroe>>,
    ajustes: Res<Ajustes>,
    mut archivos: ResMut<Archivos>,
    recursos: Res<AssetServer>,
    actuales: Query<(Entity, &Continuo, &Sonando)>,
    mut ultimo: Local<u16>,
) {
    let archivos = archivos.bypass_change_detection();
    let (musica, fondo) = match (fase.get(), terreno, heroe.single()) {
        (Fase::Mundo | Fase::SinConexion, Some(t), Ok(a)) => {
            let (mapa, suelo, segura) = lugar(&t, a);
            let musica = sonidos::musica(mapa, suelo, segura, a.casilla());
            // Al salir de la ciudad, la musica sigue; al cambiar de mapa, no.
            let sigue = musica.is_none() && *ultimo == mapa;
            *ultimo = mapa;
            let fondo = sonidos::ambiente(mapa, suelo).and_then(|id| archivos.tablas.archivo(id)).map(|a| a.0.to_owned());
            (if sigue { None } else { Some(musica) }, fondo)
        }
        (Fase::Entrada | Fase::Personajes, ..) => (Some(Some("login_theme.mp3")), None),
        _ => return,
    };
    let quiere = [(Continuo::Musica, musica.map(|m| m.map(|m| format!("Music/{m}"))), ajustes.musica), (Continuo::Fondo, Some(fondo), ajustes.sonido)];
    for (clase, pedido, volumen) in quiere {
        // `None` es no tocar lo que suena.
        let Some(pedido) = pedido else { continue };
        let pedido = pedido.filter(|_| volumen > 0).and_then(|r| archivos.real(&r));
        let actual = actuales.iter().find(|(_, c, _)| **c == clase);
        if actual.map(|(_, _, s)| s.0.as_str()) == pedido.as_deref() {
            continue;
        }
        if let Some((e, ..)) = actual {
            commands.entity(e).try_despawn();
        }
        if let Some(r) = pedido {
            commands.spawn((clase, AudioPlayer::new(recursos.load(&r)), PlaybackSettings { mode: PlaybackMode::Loop, volume: Volume::Linear(f32::from(volumen) / 10.0), ..default() }, Sonando(r)));
        }
    }
}

/// `sonidos`: lo que suena ahora y si ya salio por el altavoz.
fn ordenes(mut recibidas: MessageReader<Orden>, sonando: Query<(&Sonando, Has<AudioSink>)>, mut oidos: Local<std::collections::BTreeSet<String>>) {
    oidos.extend(sonando.iter().filter(|(_, s)| *s).map(|(s, _)| s.0.clone()));
    for _ in recibidas.read().filter(|o| o.nombre == "sonidos") {
        decir(&serde_json::json!({"ahora": sonando.iter().map(|(s, _)| &s.0).collect::<Vec<_>>(), "oidos": *oidos}));
    }
}

/// Un cambio en los ajustes se oye enseguida.
fn volumen(ajustes: Res<Ajustes>, mut continuos: Query<(&Continuo, &mut AudioSink)>) {
    if ajustes.is_changed() {
        for (c, mut s) in &mut continuos {
            let v = if *c == Continuo::Musica { ajustes.musica } else { ajustes.sonido };
            s.set_volume(Volume::Linear(f32::from(v) / 10.0));
        }
    }
}
