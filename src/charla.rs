//! El chat, los avisos del servidor, la ventana del personaje, las habilidades y los viajes.

use crate::idioma::{di, frase};
use crate::{
    acciones::*,
    actores::{Actor, Catalogos, Heroe, Jugador, RatonEnVentana, Una, casilla_del_raton},
    combate::{Ficha, Objetivo, bajo_el_raton},
    figuras::{Gesto, Huesos},
    guion::{Orden, decir},
    mapas::Terreno,
    mundo::{Fase, Recibido, Red},
    ventanas::{Cuadro, ORO, Tapa, letra},
    vestuario::{CUADROS, nombre_clase},
};
use bevy::{input_focus::{FocusCause, InputFocus}, prelude::*, text::EditableText, window::PrimaryWindow};
use mu_datos::habilidades::{Habilidades, Uso};
use crate::pantallas::{Abierta, Suceso};
use mu_red::paquetes::{envio, juego};
use mu_rml::Valor;
use std::collections::VecDeque;

const LINEAS: usize = 9;

#[derive(Resource)]
pub struct Saberes(pub Habilidades);

#[derive(Resource, Default)]
pub struct Charla {
    /// Texto, clase de la linea en la pantalla original y su edad.
    lineas: VecDeque<(String, &'static str, f32)>,
    pub avisos: VecDeque<(String, &'static str)>,
    /// El aviso dorado del centro.
    centro: Option<(String, f32)>,
}

impl Charla {
    pub fn decir(&mut self, t: impl Into<String>, clase: &'static str) {
        // Los avisos del sistema tienen su sitio, lejos de lo que dicen los jugadores.
        if matches!(clase, "system" | "error") {
            self.avisos.push_back((t.into(), clase));
            while self.avisos.len() > 12 {
                self.avisos.pop_front();
            }
            return;
        }
        self.lineas.push_back((t.into(), clase, 0.0));
        while self.lineas.len() > 60 {
            self.lineas.pop_front();
        }
    }
}

/// Lo que sabe hacer el personaje: el hueco de cada habilidad y su numero.
#[derive(Resource, Default)]
pub struct MisHabilidades {
    pub lista: Vec<(u8, u16)>,
    pub elegida: Option<u16>,
    /// La lista entera esta abierta sobre la barra.
    pub abierta: bool,
    espera: f32,
}

#[derive(Clone, Debug)]
pub struct Viaje {
    pub indice: u16,
    pub nombre: String,
    pub nivel: u16,
    pub zen: u32,
}

#[derive(Resource, Default)]
pub struct Viajes(pub Vec<Viaje>);

#[derive(Resource, Default, PartialEq, Clone, Copy)]
pub enum Panel {
    #[default]
    Ninguno,
    Personaje,
    Viajar,
    Party,
    Gremio,
    Misiones,
    /// El menu corto que abre el ultimo boton de la barra.
    Menu,
    /// El mapa grande y la lista de amigos, que se abren y se olvidan.
    Mapa,
    Amigos,
}

#[derive(Component)]
struct Registro;
#[derive(Component)]
struct Centro;
#[derive(Component)]
pub struct Entrada;
#[derive(Component)]
struct VentanaPanel;

pub struct CharlaPlugin;

impl Plugin for CharlaPlugin {
    fn build(&self, app: &mut App) {
        let datos = &app.world().resource::<crate::Datos>().0;
        let saberes = Habilidades::cargar(datos).unwrap_or_else(|e| {
            error!("{e}");
            Habilidades::default()
        });
        app.insert_resource(Saberes(saberes))
            .init_resource::<Charla>()
            .init_resource::<MisHabilidades>()
            .init_resource::<Viajes>()
            .init_resource::<Panel>()
            .add_systems(OnEnter(Fase::Mundo), crear)
            .add_systems(OnExit(Fase::Mundo), |mut p: ResMut<Panel>, mut h: ResMut<MisHabilidades>| {
                *p = Panel::Ninguno;
                *h = MisHabilidades::default();
            })
            .add_systems(Update, recibir.run_if(resource_exists::<Red>))
            .add_systems(
                Update,
                (
                    escribir,
                    teclas,
                    mostrar,
                    pintar_panel.run_if(resource_changed::<Panel>.or_else(resource_changed::<Ficha>).or_else(resource_changed::<crate::comunidad::Grupo>).or_else(resource_changed::<crate::gremio::Gremio>).or_else(resource_changed::<crate::misiones::Encargos>)),
                    elegir,
                    lanzar,
                    atender_pantallas,
                    ordenes,
                )
                    .run_if(in_state(Fase::Mundo))
                    .run_if(resource_exists::<Terreno>)
                    .run_if(resource_exists::<Red>),
            );
    }
}

fn crear(mut commands: Commands, viejos: Query<(), With<Registro>>) {
    if !viejos.is_empty() {
        return;
    }
    commands.spawn((
        DespawnOnExit(Fase::Mundo),
        Registro,
        Abierta { nombre: "chat_log", datos: Valor::Nulo },
        // Con el cuadro de escribir cerrado, el registro baja hasta la barra.
        Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: percent(100), height: percent(100), ..default() },
        Pickable::IGNORE,
    ));
    commands.spawn((DespawnOnExit(Fase::Mundo), Centro, letra("", 11.0, ORO), TextShadow::default(), Node { position_type: PositionType::Absolute, top: px(90), justify_self: JustifySelf::Center, ..default() }, Pickable::IGNORE));
}

fn recibir(
    mut recibidos: MessageReader<Recibido>,
    mut charla: ResMut<Charla>,
    mut mias: ResMut<MisHabilidades>,
    mut viajes: ResMut<Viajes>,
    mut commands: Commands,
    red: Res<Red>,
    mut actores: Query<(&Jugador, &mut Gesto, Option<&mut Huesos>)>,
) {
    for Recibido(m) in recibidos.read() {
        if let Some(c) = juego::ChatMessage::leer(m).filter(|_| matches!(m.get(2), Some(0 | 2))) {
            charla.decir(format!("{}: {}", c.sender(), c.message()), if m.get(2) == Some(&2) { "whisper" } else { "chat" });
        } else if let Some(s) = juego::ServerMessage::leer(m) {
            // Algunos avisos empiezan con nueve ceros, que el original tampoco muestra.
            let t = s.message();
            let t = t.strip_prefix("000000000").unwrap_or(&t).to_owned();
            match s.type_() {
                0 => charla.centro = Some((t, 0.0)),
                2 => charla.decir(t, "guild"),
                _ => charla.decir(t, "system"),
            }
        } else if let Some(s) = juego::SkillAdded::leer(m).filter(|s| s.flag() == 0xFE) {
            mias.lista.retain(|(i, _)| *i != s.skill_index());
            mias.lista.push((s.skill_index(), s.skill_number()));
        } else if let Some(s) = juego::SkillRemoved::leer(m).filter(|s| s.flag() == 0xFF) {
            mias.lista.retain(|(i, _)| *i != s.skill_index());
        } else if let Some(s) = juego::SkillListUpdate::leer(m).filter(|s| s.count() < 0xFE) {
            mias.lista = s.skills().map(|k| (k.skill_index(), k.skill_number())).collect();
        } else if let Some(l) = juego::WarpListExtended::leer(m) {
            viajes.0 = l.warps().map(|w| Viaje { indice: w.index(), nombre: w.name(), nivel: w.level_requirement(), zen: w.costs() }).collect();
        } else if let Some((quien, habilidad)) = juego::SkillAnimation::leer(m)
            .map(|s| (s.player_id(), s.skill_id()))
            .or_else(|| juego::AreaSkillAnimation::leer(m).map(|s| (s.player_id(), s.skill_id())))
        {
            let id = quien & 0x7FFF;
            if id != red.yo()
                && let Some(e) = red.actor(id)
                && let Ok((j, mut g, h)) = actores.get_mut(e)
            {
                gesticular(&mut commands, e, j, &mut g, h, habilidad, 40);
            }
        }
    }
}

/// El movimiento de cada habilidad.
fn gesto_de(habilidad: u16, j: &Jugador) -> (usize, f32) {
    let baston = j.aspecto.armas.iter().flatten().any(|a| a.grupo == 5);
    match habilidad {
        19 => (ATTACK_SKILL_SWORD1, 0.3),
        20 => (ATTACK_SKILL_SWORD2, 0.3),
        21 => (ATTACK_SKILL_SWORD3, 0.27),
        22 | 56 => (ATTACK_SKILL_SWORD4, 0.3),
        23 => (ATTACK_SKILL_SWORD5, 0.24),
        41 | 49 => (ATTACK_SKILL_WHEEL, 0.24),
        42 => (ATTACK_SKILL_FURY_STRIKE, 0.38),
        43 => (ATTACK_DEATHSTAB, 0.25),
        47 => (ATTACK_SKILL_SPEAR, 0.3),
        48 => (SKILL_VITALITY, 0.4),
        24 | 51 | 52 | 235 => (if j.aspecto.armas.first().is_some_and(Option::is_some) && !matches!(j.aspecto.armas, [Some(a), _] if a.numero == 15) { ATTACK_CROSSBOW } else { ATTACK_BOW }, 0.3),
        26..=28 | 30..=36 => (SKILL_ELF1, 0.25),
        10 => (SKILL_HELL_BEGIN, 0.5),
        61 | 64..=66 | 78 => (ATTACK_STRIKE, 0.25),
        _ if baston => (SKILL_WEAPON1, 0.29),
        _ => (SKILL_HAND1, 0.29),
    }
}

fn gesticular(commands: &mut Commands, e: Entity, j: &Jugador, g: &mut Gesto, h: Option<Mut<Huesos>>, habilidad: u16, velocidad: u16) -> f32 {
    let (accion, base) = gesto_de(habilidad, j);
    let v = (base + f32::from(velocidad) * 0.004) * CUADROS;
    let claves = h.as_ref().map_or(6.0, |h| h.claves(accion));
    if let Some(mut h) = h.filter(|_| g.accion == accion) {
        h.reiniciar();
    }
    *g = Gesto { accion, velocidad: v, repite: false };
    commands.entity(e).try_insert(Una);
    claves / v
}

/// Enter abre el cuadro y envia. El hueco de la izquierda es a quien se susurra; tambien vale `@nombre texto`.
fn escribir(
    mut commands: Commands,
    teclas: Res<ButtonInput<KeyCode>>,
    entradas: Query<Entity, With<Entrada>>,
    campos: Query<(Entity, &Cuadro, &EditableText)>,
    nuevos: Query<(Entity, &Cuadro), Added<Cuadro>>,
    red: Res<Red>,
    mut foco: ResMut<InputFocus>,
    mut invitar: MessageWriter<crate::comunidad::Invitar>,
) {
    let Ok(abierta) = entradas.single() else {
        if teclas.just_pressed(KeyCode::Enter) {
            let datos = Valor::mapa([("whisper_send", true), ("show_chat_log", true), ("show_system", true)]);
            commands.spawn((
                DespawnOnExit(Fase::Mundo),
                Entrada,
                Abierta { nombre: "chat_input", datos },
                Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: percent(100), height: percent(100), ..default() },
                Pickable::IGNORE,
            ));
        }
        return;
    };
    if let Some((e, _)) = nuevos.iter().find(|(_, c)| c.orden == 1) {
        foco.set(e, FocusCause::Navigated);
    }
    let envia = teclas.just_pressed(KeyCode::Enter);
    if envia {
        let de = |n: u8| campos.iter().find(|(_, c, _)| c.orden == n).map(|(_, _, t)| t.value().into_iter().collect::<String>()).unwrap_or_default();
        let (quien, que) = (de(0), de(1));
        if let Some(i) = crate::comunidad::Invitar::de(&que) {
            invitar.write(i);
        } else {
            hablar(&red, &if quien.trim().is_empty() || que.trim().is_empty() { que } else { format!("@{} {que}", quien.trim()) });
        }
    }
    if envia || teclas.just_pressed(KeyCode::Escape) {
        commands.entity(abierta).despawn();
        foco.clear();
    }
}

fn hablar(red: &Red, t: &str) {
    let t = t.trim();
    if t.is_empty() {
        return;
    }
    match t.strip_prefix('@').and_then(|r| r.split_once(' ')) {
        Some((quien, que)) => red.enviar(envio::whisper_message(quien, que)),
        None => red.enviar(envio::public_chat_message(red.elegido().map_or("", |e| &e.nombre), t)),
    }
}

fn teclas(teclas: Res<ButtonInput<KeyCode>>, escribe: Query<(), With<crate::ventanas::Cuadro>>, mut p: ResMut<Panel>, red: Res<Red>) {
    // Mientras se escribe, las letras son letras.
    if !escribe.is_empty() {
        return;
    }
    // La vida y el lugar de cada miembro llegan al pedir la lista.
    if teclas.just_pressed(KeyCode::KeyP) {
        red.enviar(envio::party_list_request());
    }
    if teclas.just_pressed(KeyCode::KeyG) {
        red.enviar(envio::guild_list_request());
    }
    let pedido = [(KeyCode::KeyC, Panel::Personaje), (KeyCode::KeyM, Panel::Viajar), (KeyCode::KeyP, Panel::Party), (KeyCode::KeyG, Panel::Gremio), (KeyCode::KeyT, Panel::Misiones), (KeyCode::KeyU, Panel::Menu)].into_iter().find(|(t, _)| teclas.just_pressed(*t)).map(|t| t.1);
    if teclas.just_pressed(KeyCode::Escape) && *p != Panel::Ninguno {
        *p = Panel::Ninguno;
    } else if let Some(n) = pedido {
        *p = if *p == n { Panel::Ninguno } else { n };
    }
}

fn mostrar(
    tiempo: Res<Time>,
    mut charla: ResMut<Charla>,
    mut registro: Query<&mut Abierta, With<Registro>>,
    mut centro: Query<&mut Text, With<Centro>>,
) {
    let dt = tiempo.delta_secs();
    let c = charla.bypass_change_detection();
    for l in &mut c.lineas {
        l.2 += dt;
    }
    if let Some((_, edad)) = &mut c.centro {
        *edad += dt;
    }
    c.centro.take_if(|c| c.1 > 6.0);
    for mut t in &mut centro {
        let nuevo = c.centro.as_ref().map_or("", |c| &c.0);
        if t.0 != nuevo {
            nuevo.clone_into(&mut t.0);
        }
    }
    let vivas: Vec<_> = c.lineas.iter().filter(|l| l.2 < 25.0).collect();
    let ultimas = vivas.get(vivas.len().saturating_sub(LINEAS)..).unwrap_or_default();
    let lineas = ultimas.iter().map(|(t, clase, _)| Valor::mapa([("text", Valor::from(t.as_str())), ("kind", (*clase).into()), ("has_id", false.into())]));
    let alto = 15.0 * ultimas.len() as f64;
    let datos = Valor::mapa([
        ("lines", lineas.collect::<Vec<_>>().into()),
        ("text_px", Valor::Numero(crate::ventanas::NATIVA)),
        ("panel_height", (alto + 10.0).into()),
        ("client_height", alto.into()),
        ("pointed_index", Valor::Numero(-1.0)),
    ]);
    for mut r in &mut registro {
        if r.datos != datos {
            r.datos = datos.clone();
        }
    }
}

/// Los datos que pide la pantalla original del personaje.
fn ficha_rml(f: &Ficha, yo: Option<&crate::mundo::Ficha>) -> Valor {
    let clase = yo.map_or(0, |e| e.aspecto.clase);
    let linea = |t: String| Valor::mapa([("text", Valor::from(t)), ("source", "".into()), ("hint", Valor::Numero(-1.0))]);
    let nombres = [("str", di("Fuerza", "Strength")), ("agi", di("Agilidad", "Agility")), ("vit", di("Vitalidad", "Vitality")), ("ene", di("Energía", "Energy")), ("cmd", di("Mando", "Command"))];
    let mut m: Vec<(String, Valor)> = vec![
        ("name_text".into(), yo.map_or("", |e| &e.nombre).into()),
        ("classname_text".into(), format!("({})", nombre_clase(clase)).into()),
        ("classname_opacity".into(), 1.0.into()),
        ("servername_opacity".into(), 0.0.into()),
        ("text_px".into(), 9.0.into()),
        ("level_text".into(), frase!("Nivel: {}   Resets: {}", "Level: {}   Resets: {}", f.nivel, f.resets).into()),
        ("exp_text".into(), format!("Exp: {}/{}", f.experiencia, f.siguiente).into()),
        ("levelup_point_text".into(), frase!("Puntos: {}", "Points: {}", f.puntos).into()),
        ("can_level_up".into(), (f.puntos > 0).into()),
        ("show_charisma".into(), (crate::vestuario::clase(clase).0 == crate::vestuario::Clase::Senor).into()),
        ("master_level_enabled".into(), false.into()),
        ("vit_lines".into(), vec![linea(frase!("Vida: {}/{}", "HP: {}/{}", f.vida.0, f.vida.1)), linea(format!("SD: {}/{}", f.escudo.0, f.escudo.1))].into()),
        ("ene_lines".into(), vec![linea(frase!("Maná: {}/{}", "Mana: {}/{}", f.mana.0, f.mana.1)), linea(format!("AG: {}/{}", f.energia.0, f.energia.1))].into()),
        ("agi_lines".into(), vec![linea(frase!("Velocidad de ataque: {}", "Attack speed: {}", f.velocidad))].into()),
        ("str_lines".into(), vec![].into()),
    ];
    for ((k, n), v) in nombres.into_iter().zip(f.atributos) {
        m.push((format!("{k}_label"), n.into()));
        m.push((format!("{k}_value_text"), v.to_string().into()));
    }
    Valor::mapa(m)
}

/// Las filas del menu corto: las que aun no existen en este cliente no salen.
fn menu() -> [(&'static str, Option<Panel>); 7] {
    [(di("Sistema (Esc)", "System (Esc)"), None), (di("Gremio (G)", "Guild (G)"), Some(Panel::Gremio)), ("Party (P)", Some(Panel::Party)), (di("Viajar (M)", "Warp (M)"), Some(Panel::Viajar)), (di("Mapa (Tab)", "Map (Tab)"), Some(Panel::Mapa)), (di("Misiones (T)", "Quests (T)"), Some(Panel::Misiones)), (di("Amigos (F)", "Friends (F)"), Some(Panel::Amigos))]
}

/// Lo que pulsa el jugador en la pantalla del personaje.
fn atender_pantallas(mut sucesos: MessageReader<Suceso>, mut p: ResMut<Panel>, red: Res<Red>, mut dialogos: ResMut<crate::dialogos::Dialogos>) {
    for s in sucesos.read().filter(|s| matches!(s.pantalla, "character_info" | "move_command" | "window_menu")) {
        match s.nombre.as_str() {
            "movecommand_warp" => {
                red.enviar(envio::warp_command_request(0, s.argumentos.first().map_or(0, |a| a.numero() as u16)));
                *p = Panel::Ninguno;
            }
            "movecommand_close" => *p = Panel::Ninguno,
            "chainfo_increase_stat" => red.enviar(envio::increase_character_stat_point(s.argumentos.first().map_or(0, |a| a.numero() as u8))),
            "windowmenu_select" => match s.argumentos.first().map(|a| a.numero() as usize).and_then(|i| menu().get(i).copied()) {
                Some((_, Some(n))) => *p = n,
                _ => {
                    *p = Panel::Ninguno;
                    dialogos.menu_del_juego();
                }
            },
            "window_close" => *p = Panel::Ninguno,
            _ => {}
        }
    }
}

fn pintar_panel(
    mut commands: Commands,
    p: Res<Panel>,
    f: Res<Ficha>,
    viajes: Res<Viajes>,
    grupo: Res<crate::comunidad::Grupo>,
    gremio: Res<crate::gremio::Gremio>,
    (encargos, textos): (Res<crate::misiones::Encargos>, Res<crate::misiones::Textos>),
    lugares: Res<crate::mapas::Lugares>,
    red: Res<Red>,
    viejos: Query<Entity, With<VentanaPanel>>,
) {
    for v in &viejos {
        commands.entity(v).try_despawn();
    }
    match *p {
        Panel::Ninguno | Panel::Mapa | Panel::Amigos => {}
        Panel::Personaje => {
            let datos = ficha_rml(&f, red.elegido());
            commands.spawn((VentanaPanel, DespawnOnExit(Fase::Mundo), Abierta { nombre: "character_info", datos }, Node { position_type: PositionType::Absolute, right: px(0), top: px(0), width: px(190), height: px(429), ..default() }, Tapa));
        }
        Panel::Party => {
            let datos = crate::comunidad::ventana(&grupo, &lugares, red.elegido().map_or("", |e| &e.nombre));
            commands.spawn((VentanaPanel, DespawnOnExit(Fase::Mundo), Abierta { nombre: "party_info", datos }, Node { position_type: PositionType::Absolute, right: px(0), top: px(0), width: px(190), height: px(429), ..default() }, Tapa));
        }
        Panel::Gremio => {
            let datos = crate::gremio::ventana(&gremio);
            commands.spawn((VentanaPanel, DespawnOnExit(Fase::Mundo), Abierta { nombre: "guild_info", datos }, Node { position_type: PositionType::Absolute, right: px(0), top: px(0), width: px(190), height: px(429), ..default() }, Tapa));
        }
        Panel::Misiones => {
            let datos = crate::misiones::ventana(&encargos, &textos);
            commands.spawn((VentanaPanel, DespawnOnExit(Fase::Mundo), Abierta { nombre: "my_quest_info", datos }, Node { position_type: PositionType::Absolute, right: px(0), top: px(0), width: px(190), height: px(429), ..default() }, Tapa));
        }
        Panel::Menu => {
            let filas = menu().into_iter().enumerate().map(|(i, (t, _))| Valor::mapa([("index", Valor::from(i as u32)), ("label", t.into())]));
            let datos = Valor::mapa([("text_px", Valor::Numero(crate::ventanas::NATIVA)), ("rows", filas.collect::<Vec<_>>().into())]);
            commands.spawn((VentanaPanel, DespawnOnExit(Fase::Mundo), Abierta { nombre: "window_menu", datos }, Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: percent(100), height: percent(100), ..default() }, Pickable::IGNORE));
        }
        Panel::Viajar => {
            let filas = viajes.0.iter().map(|w| {
                let (nivel, zen) = (f.nivel < w.nivel, f.zen < w.zen);
                Valor::mapa([
                    ("index", Valor::from(u32::from(w.indice))),
                    ("map_name", w.nombre.clone().into()),
                    ("req_level", w.nivel.to_string().into()),
                    ("req_zen", w.zen.to_string().into()),
                    ("req_ml_resets", "".into()),
                    ("can_move", (!nivel && !zen).into()),
                    ("level_unmet", nivel.into()),
                    ("zen_unmet", zen.into()),
                ])
            });
            let datos = Valor::mapa([
                ("text_px", Valor::Numero(crate::ventanas::NATIVA)),
                ("title_text", di("Viajar", "Warp").into()),
                ("head_map", di("Mapa", "Map").into()),
                ("head_level", di("Nivel", "Level").into()),
                ("head_zen", "Zen".into()),
                ("close_text", di("Cerrar", "Close").into()),
                ("rows", filas.collect::<Vec<_>>().into()),
            ]);
            commands.spawn((VentanaPanel, DespawnOnExit(Fase::Mundo), Abierta { nombre: "move_command", datos }, Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: px(200), height: px(400), ..default() }));
        }
    }
}

/// El recorte del icono de una habilidad en las hojas del original (`ResolveSkillIcon`).
pub fn icono(n: u16, se_puede: bool) -> String {
    let (hoja, columna, fila) = match n {
        76 => ("command", 4, 0),
        214..=217 => ("skill2", (n - 214) % 8, 3),
        219 | 220 => ("skill2", (n - 219 + 4) % 8, 3),
        218 => ("skill2", 10, 3),
        221 | 222 => ("skill2", n - 221 + 8, 3),
        223 | 224 => ("skill2", (n - 223 + 6) % 8, 3),
        225 => ("skill2", 11, 3),
        230 => ("skill2", 2, 3),
        232 => ("skill2", 7, 2),
        233 => ("skill2", 8, 2),
        234 => ("skill2", 9, 2),
        235..=238 => ("skill2", n - 235, 8),
        260.. => ("skill3", (n - 260) % 12, (n - 260) / 12),
        57.. => ("skill2", (n - 57) % 8, (n - 57) / 8),
        _ => ("skill1", n.saturating_sub(1) % 8, n.saturating_sub(1) / 8),
    };
    let tono = if se_puede { "lit" } else { "grey" };
    format!("image(skill-icon-{hoja}-{tono}-{columna}-{fila})")
}

/// Las habilidades que se lanzan, en el orden de las teclas.
pub fn lanzables<'a>(mias: &'a MisHabilidades, saberes: &'a Saberes) -> impl Iterator<Item = u16> + 'a {
    mias.lista.iter().map(|l| l.1).filter(|n| saberes.0.de(*n).is_some_and(|h| h.uso != Some(Uso::Pasiva)))
}

/// Los huecos de la barra y la lista que se abre sobre ella.
fn elegir(mut sucesos: MessageReader<Suceso>, saberes: Res<Saberes>, mut mias: ResMut<MisHabilidades>) {
    for s in sucesos.read().filter(|s| s.pantalla == "main_frame") {
        let n = s.argumentos.first().map_or(0, |a| a.numero() as usize);
        match s.nombre.as_str() {
            "skill_grid_click" => {
                let cual = lanzables(&mias, &saberes).nth(n);
                mias.elegida = cual.or(mias.elegida);
                mias.abierta = false;
            }
            "skill_current_click" => mias.abierta = !mias.abierta,
            _ => {}
        }
    }
}

/// El boton derecho lanza la habilidad elegida sobre lo que hay bajo el raton.
fn lanzar(
    mut commands: Commands,
    tiempo: Res<Time>,
    botones: Res<ButtonInput<MouseButton>>,
    encima: Res<RatonEnVentana>,
    ventana: Single<&Window, With<PrimaryWindow>>,
    camara: Single<(&Camera, &GlobalTransform), With<crate::camara::CamaraMapa>>,
    terreno: Res<Terreno>,
    saberes: Res<Saberes>,
    ficha: Res<Ficha>,
    mut mias: ResMut<MisHabilidades>,
    red: Res<Red>,
    otros: Query<(&Actor, &GlobalTransform), (Without<Heroe>, Without<crate::combate::Muerto>)>,
    mut heroe: Query<(Entity, &mut Actor, &Jugador, &mut Gesto, Option<&mut Huesos>), With<Heroe>>,
) {
    mias.bypass_change_detection().espera -= tiempo.delta_secs();
    if !botones.pressed(MouseButton::Right) || encima.0 || mias.espera > 0.0 {
        return;
    }
    let Some(n) = mias.elegida.or_else(|| mias.lista.iter().map(|l| l.1).find(|n| saberes.0.de(*n).is_some_and(|h| h.uso != Some(Uso::Pasiva)))) else { return };
    let Ok((e, mut yo, j, mut g, h)) = heroe.single_mut() else { return };
    let objetivo = bajo_el_raton(&ventana, *camara, otros.iter());
    let lugar = casilla_del_raton(&ventana, *camara, &terreno);
    if let Some(t) = usar(&mut commands, n, objetivo, lugar, &saberes, &ficha, &red, (e, &mut yo, j, &mut g, h), &otros.iter().map(|o| o.0).collect::<Vec<_>>()) {
        mias.bypass_change_detection().espera = t;
    }
}

type Yo<'a> = (Entity, &'a mut Actor, &'a Jugador, &'a mut Gesto, Option<Mut<'a, Huesos>>);

/// Lanza una habilidad y dice cuanto hay que esperar para la siguiente.
fn usar(
    commands: &mut Commands,
    n: u16,
    objetivo: Option<u16>,
    lugar: Option<(i32, i32)>,
    saberes: &Saberes,
    ficha: &Ficha,
    red: &Red,
    (e, yo, j, g, h): Yo,
    otros: &[&Actor],
) -> Option<f32> {
    let s = saberes.0.de(n)?;
    let uso = s.uso.unwrap_or(Uso::Objetivo);
    if yo.estado.segura || ficha.mana.0 < s.mana || ficha.energia.0 < s.ability_gauge || uso == Uso::Pasiva {
        return None;
    }
    let otro = objetivo.and_then(|id| otros.iter().find(|a| a.id == id));
    let hacia = otro.map(|a| a.pos).or_else(|| lugar.map(crate::actores::centro)).unwrap_or(yo.pos);
    let d = hacia - yo.pos;
    let alcance = (s.distance.max(2) as f32 + 0.8) * mu_datos::mapa::CASILLA;
    if uso == Uso::Objetivo && (otro.is_none() || d.length() > alcance) {
        return None;
    }
    if d.length() > 1.0 {
        yo.giro = d.x.atan2(-d.y).to_degrees();
    }
    let (x, y) = yo.casilla();
    match uso {
        Uso::Objetivo => red.enviar(envio::targeted_skill(n, objetivo?)),
        Uso::Propio => red.enviar(envio::targeted_skill(n, red.yo())),
        Uso::Lugar => {
            let (tx, ty) = otro.map(|a| a.casilla()).or(lugar).unwrap_or((x, y));
            let giro = (yo.giro.rem_euclid(360.0) / 360.0 * 255.0) as u8;
            red.enviar(envio::area_skill(n, tx.clamp(0, 255) as u8, ty.clamp(0, 255) as u8, giro, objetivo.unwrap_or(0xFFFF), 0));
        }
        Uso::Pasiva => return None,
    }
    commands.write_message(crate::hechizos::Hechizo { habilidad: n, de: yo.pos, a: if uso == Uso::Propio { yo.pos } else { hacia }, giro: yo.giro });
    yo.camino.clear();
    Some(gesticular(commands, e, j, g, h, n, ficha.velocidad).clamp(0.15, 1.5))
}

/// Las ordenes de prueba de este modulo. `cazar` pelea sola: busca monstruos y reparte los puntos.
fn ordenes(
    mut commands: Commands,
    tiempo: Res<Time>,
    mut recibidas: MessageReader<Orden>,
    red: Res<Red>,
    (charla, viajes, saberes): (Res<Charla>, Res<Viajes>, Res<Saberes>),
    ficha: Res<Ficha>,
    catalogos: Res<Catalogos>,
    mut mias: ResMut<MisHabilidades>,
    mut objetivo: ResMut<Objetivo>,
    otros: Query<(&Actor, &crate::actores::Criatura), (Without<Heroe>, Without<crate::combate::Muerto>)>,
    mut heroe: Query<(Entity, &mut Actor, &Jugador, &mut Gesto, Option<&mut Huesos>), With<Heroe>>,
    mut caza: Local<Caza>,
    terreno: Res<Terreno>,
    bolsa: Res<crate::bolsa::Bolsa>,
    mut andar: MessageWriter<crate::actores::Andar>,
    (suelo, mut recoger): (Query<&crate::bolsa::EnSuelo>, ResMut<crate::bolsa::Recoger>),
) {
    for o in recibidas.read() {
        match o.nombre.as_str() {
            "decir" => hablar(&red, &o.resto),
            "charla" => decir(&serde_json::json!(charla.avisos.iter().map(|l| &l.0).chain(charla.lineas.iter().map(|l| &l.0)).rev().take(8).collect::<Vec<_>>())),
            "habilidades" => decir(&serde_json::json!(mias.lista.iter().map(|(i, n)| (i, n, saberes.0.de(*n).map(|h| (h.nombre("es"), format!("{:?}", h.uso))))).collect::<Vec<_>>())),
            "elegir" => mias.elegida = o.resto.trim().parse().ok(),
            "viajes" => decir(&serde_json::json!(viajes.0.iter().map(|v| (v.indice, &v.nombre, v.nivel, v.zen)).collect::<Vec<_>>())),
            "viajar" => red.enviar(envio::warp_command_request(0, o.resto.trim().parse().unwrap_or_default())),
            "sumar" => {
                if let Some((a, n)) = o.resto.split_once(' ').and_then(|(a, n)| Some((a.parse::<u8>().ok()?, n.trim().parse::<u16>().ok()?))) {
                    (0..n).for_each(|_| red.enviar(envio::increase_character_stat_point(a)));
                }
            }
            "lanzar" => {
                if let (Ok(n), Ok((e, mut yo, j, mut g, h))) = (o.resto.trim().parse(), heroe.single_mut()) {
                    usar(&mut commands, n, None, None, &saberes, &ficha, &red, (e, &mut yo, j, &mut g, h), &[]);
                }
            }
            "cazar" | "subir" => {
                caza.segundos = o.resto.trim().parse().unwrap_or(10.0);
                caza.viaja = o.nombre == "subir";
            }
            _ => {}
        }
    }
    if caza.segundos <= 0.0 {
        return;
    }
    let dt = tiempo.delta_secs();
    caza.segundos -= dt;
    caza.espera -= dt;
    caza.cuidado -= dt;
    caza.sin_ver += dt;
    if caza.cuidado <= 0.0 {
        caza.cuidado = 0.5;
        cuidarse(&red, &ficha, &bolsa);
        // Cada tramo de niveles tiene su sitio: el primero que admite el servidor y tiene monstruos de su talla.
        let meta = [(260, 34), (150, 21), (90, 13), (60, 17), (30, 8), (12, 4)].into_iter().find(|(n, i)| ficha.nivel >= *n && viajes.0.iter().any(|v| v.indice == *i && ficha.zen >= v.zen && ficha.nivel >= v.nivel));
        if let Some((_, indice)) = meta.filter(|m| caza.viaja && caza.lugar != m.1) {
            caza.lugar = indice;
            red.enviar(envio::warp_command_request(0, indice));
            return;
        }
    }
    let Ok((e, mut yo, j, mut g, h)) = heroe.single_mut() else { return };
    let cerca = otros
        .iter()
        .filter(|(_, c)| catalogos.monstruos.de(c.numero).is_some_and(|m| m.clase == mu_datos::monstruos::Clase::Monster))
        .filter(|(a, _)| !a.estado.segura)
        .min_by(|a, b| a.0.pos.distance(yo.pos).total_cmp(&b.0.pos.distance(yo.pos)));
    // El zen paga los viajes: lo recoge entre un monstruo y otro.
    if objetivo.0.is_none() && ficha.zen < 1_000_000 {
        let zen = suelo.iter().find(|s| s.nombre.ends_with("Zen") && crate::actores::centro(s.casilla).distance(yo.pos) < 600.0);
        if let Some(z) = zen {
            recoger.0 = recoger.0.or(Some(z.id));
            return;
        }
    }
    // Sin nada que cazar, o atascado con lo que ve, se va a otra parte.
    if objetivo.0.is_none() && (cerca.is_none() || yo.estado.segura || caza.sin_ver > 12.0) {
        if yo.camino.is_empty() {
            let (x, y) = yo.casilla();
            let azar = |k: f32| ((tiempo.elapsed_secs() * k).sin() * 43_758.55).fract();
            let lejos = if yo.estado.segura { 50.0 } else { 18.0 };
            let mut d = (x + (azar(12.9) * lejos) as i32, y + (azar(78.2) * lejos) as i32);
            // En Lorencia los primeros monstruos estan al sur del puente.
            if caza.sin_ver < 30.0 && terreno.lugar.mapas.first() == Some(&0) && (x - 136).abs() + (y - 84).abs() > 12 {
                d = (136, 84);
            }
            if terreno.mapa.atributo(d.0, d.1) & mu_datos::mapa::ZONA_SEGURA == 0 {
                let camino = terreno.mapa.camino((x, y), d);
                if !camino.is_empty() {
                    yo.caminar_a(&terreno, d);
                    andar.write(crate::actores::Andar);
                    caza.sin_ver = 0.0;
                }
            }
        }
        return;
    }
    let Some((otro, _)) = cerca else { return };
    if ficha.experiencia != caza.experiencia {
        (caza.experiencia, caza.sin_ver) = (ficha.experiencia, 0.0);
    }
    if caza.sin_ver > 12.0 {
        objetivo.0 = None;
        return;
    }
    let habilidad = mias.elegida.filter(|n| saberes.0.de(*n).is_some_and(|s| ficha.mana.0 >= s.mana && ficha.energia.0 >= s.ability_gauge));
    if let Some(n) = habilidad {
        if caza.espera > 0.0 {
            return;
        }
        let (id, lugar) = (otro.id, otro.casilla());
        if let Some(t) = usar(&mut commands, n, Some(id), Some(lugar), &saberes, &ficha, &red, (e, &mut yo, j, &mut g, h), &[otro]) {
            caza.espera = t;
            return;
        }
    }
    if objetivo.0.is_none() {
        objetivo.0 = Some(otro.id);
    }
}

/// Lo que recuerda el jugador automatico.
#[derive(Default)]
struct Caza {
    segundos: f32,
    espera: f32,
    cuidado: f32,
    sin_ver: f32,
    experiencia: u64,
    viaja: bool,
    lugar: u16,
}

/// Bebe si le queda poca vida y reparte los puntos.
fn cuidarse(red: &Red, f: &Ficha, b: &crate::bolsa::Bolsa) {
    if f.vida.0 * 2 < f.vida.1
        && let Some((h, _)) = b.mochila.iter().filter(|(h, _)| **h >= crate::bolsa::PUESTOS).filter(|(_, o)| o.grupo == 14 && o.numero <= 3).max_by_key(|(_, o)| o.numero)
    {
        red.enviar(envio::consume_item_request(*h, 0, 0));
    }
    // Lo mas bajo, con la fuerza por delante.
    for _ in 0..f.puntos.min(20) {
        let [fuerza, agilidad, vitalidad, ..] = f.atributos;
        let a = if fuerza * 2 <= agilidad * 3 { 0 } else if vitalidad * 2 <= agilidad { 2 } else { 1 };
        red.enviar(envio::increase_character_stat_point(a));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_habilidad_tiene_su_icono_en_las_hojas() {
        let datos = std::env::var_os("MU_DATA").map_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../MuMain/src/bin/Data").into(), std::path::PathBuf::from);
        let p = mu_rml::Pantalla::cargar(&datos.join("Interface/RmlUi"), "main_frame", "legacy");
        let recortes = p.map(|p| p.hoja.recortes).unwrap_or_default();
        let saberes = Habilidades::cargar(&datos).unwrap_or_default();
        // Las de eventos y monstruos tampoco tienen dibujo en el original.
        let normales = || saberes.todas().filter(|h| h.number < 300);
        let sin: std::collections::BTreeSet<u16> = normales().map(|h| h.number).filter(|n| !recortes.contains_key(icono(*n, true).trim_start_matches("image(").trim_end_matches(')'))).collect();
        assert_eq!(sin, [200, 201, 202, 203, 204, 210, 211, 212, 213, 239].into());
        assert!(normales().count() > 100);
    }
}
