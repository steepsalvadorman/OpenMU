//! El gremio: crearlo con su escudo, pedir la entrada, ver a los miembros y salir.

use crate::idioma::{di, frase};
use crate::{
    actores::{Actor, Heroe, Jugador},
    charla::{Charla, Panel},
    dialogos::{Accion, Dialogos},
    guion::{Orden, decir},
    mundo::{Fase, Recibido, Red},
    pantallas::{Abierta, Suceso},
    ventanas::{ConEscape, Cuadro, Tapa},
};
use bevy::{prelude::*, text::EditableText};
use mu_red::paquetes::{envio, juego};
use mu_rml::Valor;
use std::collections::HashMap;

/// Los colores de un escudo; el primero es transparente.
const COLORES: [&str; 16] = [
    "transparent", "#000000", "#808080", "#ffffff", "#ff0000", "#ff8000", "#ffff00", "#80ff00", "#00ff00", "#00ff80", "#00ffff", "#0080ff", "#0000ff", "#8000ff",
    "#ff00ff", "#ff0080",
];
const MAESTRO: u8 = 128;

/// Lo que se sabe de un gremio por haber visto a uno de los suyos.
#[derive(Clone, Debug)]
struct Datos {
    nombre: String,
    alianza: String,
    escudo: [u8; 64],
}

struct Miembro {
    nombre: String,
    servidor: u8,
    rango: u8,
}

#[derive(Resource, Default)]
pub struct Gremio {
    /// El propio: su numero y el rango en el.
    mio: Option<(u32, u8)>,
    conocidos: HashMap<u32, Option<Datos>>,
    /// De que gremio es cada jugador a la vista.
    de_quien: HashMap<u16, u32>,
    miembros: Vec<Miembro>,
    puntos: u32,
    rival: String,
    pestana: usize,
    elegido: Option<usize>,
}

impl Gremio {
    pub fn de(&self, jugador: u16) -> Option<&str> {
        self.conocidos.get(self.de_quien.get(&jugador)?)?.as_ref().map(|d| d.nombre.as_str())
    }

    fn propio(&self) -> Option<&Datos> {
        self.conocidos.get(&self.mio?.0)?.as_ref()
    }
}

/// La ventana de crear un gremio, mientras esta abierta.
#[derive(Resource)]
struct Creando {
    pagina: usize,
    color: u8,
    escudo: [u8; 64],
    nombre: String,
}

#[derive(Component)]
struct Ventana;

pub struct GremioPlugin;

impl Plugin for GremioPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Gremio>()
            .add_systems(OnExit(Fase::Mundo), |mut g: ResMut<Gremio>, mut c: Commands| {
                *g = Gremio::default();
                c.remove_resource::<Creando>();
            })
            .add_systems(
                Update,
                (
                    recibir,
                    atender,
                    crear.run_if(resource_exists::<Creando>),
                    pintar.run_if(resource_exists_and_changed::<Creando>),
                    cerrar.run_if(resource_removed::<Creando>),
                    ordenes,
                )
                    .chain()
                    .run_if(resource_exists::<Red>),
            );
    }
}

fn desplegar(b: &[u8]) -> [u8; 64] {
    std::array::from_fn(|i| b.get(i / 2).map_or(0, |x| if i % 2 == 0 { x >> 4 } else { x & 15 }))
}

fn plegar(m: &[u8; 64]) -> [u8; 32] {
    let (pares, _) = m.as_chunks::<2>();
    std::array::from_fn(|i| pares.get(i).map_or(0, |[a, b]| a << 4 | b & 15))
}

fn color(n: u8) -> &'static str {
    COLORES.get(usize::from(n)).copied().unwrap_or("transparent")
}

fn celdas(m: &[u8; 64]) -> Valor {
    m.iter().map(|n| Valor::from(color(*n))).collect::<Vec<_>>().into()
}

fn recibir(mut recibidos: MessageReader<Recibido>, mut g: ResMut<Gremio>, mut charla: ResMut<Charla>, mut dialogos: ResMut<Dialogos>, mut commands: Commands, red: Res<Red>, jugadores: Query<&Jugador>) {
    for Recibido(m) in recibidos.read() {
        if let Some(l) = juego::AssignCharacterToGuild::leer(m) {
            for x in l.members() {
                let (id, gremio) = (x.player_id() & 0x7FFF, x.guild_id());
                if id == red.yo() {
                    g.mio = Some((gremio, x.role()));
                }
                g.de_quien.insert(id, gremio);
                if let std::collections::hash_map::Entry::Vacant(v) = g.conocidos.entry(gremio) {
                    v.insert(None);
                    red.enviar(envio::guild_info_request(gremio));
                }
            }
        } else if let Some(i) = juego::GuildInformation::leer(m) {
            g.conocidos.insert(i.guild_id(), Some(Datos { nombre: i.guild_name(), alianza: i.alliance_guild_name(), escudo: desplegar(i.logo()) }));
        } else if let Some(l) = juego::GuildList::leer(m) {
            g.miembros = l.members().map(|x| Miembro { nombre: x.name(), servidor: x.server_id(), rango: x.role() }).collect();
            (g.puntos, g.rival, g.elegido) = (l.total_score(), l.rival_guild_name(), None);
            if !l.is_in_guild() {
                g.mio = None;
            }
        } else if let Some(s) = juego::GuildMemberLeftGuild::leer(m) {
            let id = s.player_id() & 0x7FFF;
            g.de_quien.remove(&id);
            if id == red.yo() {
                g.mio = None;
                g.miembros.clear();
            }
        } else if let Some(p) = juego::GuildJoinRequest::leer(m) {
            let quien = red.actor(p.requester_id() & 0x7FFF).and_then(|e| jugadores.get(e).ok()).map_or_else(|| di("Un jugador", "A player").to_owned(), |j| j.nombre.clone());
            dialogos.preguntar(
                vec![quien, di("quiere entrar en tu gremio", "wants to join your guild").into()],
                Accion::Enviar(envio::guild_join_response(true, p.requester_id())),
                Accion::Enviar(envio::guild_join_response(false, p.requester_id())),
            );
        } else if let Some(r) = juego::GuildJoinResponse::leer(m) {
            charla.decir(match r.result() {
                0 => di("El maestro del gremio rechazó tu petición", "The guild master refused your request"),
                1 => di("Ya eres del gremio", "You joined the guild"),
                2 => di("El gremio está lleno", "The guild is full"),
                3 => di("Ese jugador ya no está en el juego", "That player is no longer in the game"),
                4 => di("Ese jugador no es maestro de un gremio", "That player is not a guild master"),
                5 => di("Ya eres de un gremio", "You already belong to a guild"),
                6 => di("El maestro del gremio está ocupado", "The guild master is busy"),
                7 => di("Hace falta nivel 6 para entrar en un gremio", "You need level 6 to join a guild"),
                _ => di("El maestro del gremio es de otra facción", "The guild master belongs to another faction"),
            }, if r.result() == 1 { "guild" } else { "error" });
        } else if let Some(r) = juego::GuildKickResponse::leer(m) {
            charla.decir(match r.result() {
                0 => di("La clave no es correcta", "The password is not correct"),
                1 => di("Saliste del gremio", "You left the guild"),
                2 => di("Solo el maestro puede disolver el gremio", "Only the master can disband the guild"),
                4 => di("El gremio se disolvió", "The guild was disbanded"),
                5 => di("El miembro salió del gremio", "The member left the guild"),
                _ => di("No se pudo salir del gremio", "You could not leave the guild"),
            }, "error");
            if matches!(r.result(), 1 | 4) {
                g.mio = None;
                g.miembros.clear();
            } else if r.result() == 5 {
                red.enviar(envio::guild_list_request());
            }
        } else if juego::ShowGuildMasterDialog::leer(m).is_some() {
            commands.insert_resource(Creando { pagina: 0, color: 4, escudo: [0; 64], nombre: String::new() });
        } else if juego::ShowGuildCreationDialog::leer(m).is_some() {
            // Ya se paso a dibujar el escudo al contestar.
        } else if let Some(r) = juego::GuildCreationResult::leer(m) {
            charla.decir(if r.success() { di("Gremio creado", "Guild created") } else { di("No se pudo crear: el nombre ya existe o no es válido", "It could not be created: the name is taken or not valid") }, if r.success() { "guild" } else { "error" });
        }
    }
}

/// Los botones de la ventana del gremio.
fn atender(mut sucesos: MessageReader<Suceso>, mut g: ResMut<Gremio>, mut panel: ResMut<Panel>, mut dialogos: ResMut<Dialogos>, red: Res<Red>) {
    for s in sucesos.read().filter(|s| s.pantalla == "guild_info") {
        let n = s.argumentos.first().map_or(0, |a| a.numero() as usize);
        let manda = g.mio.is_some_and(|(_, r)| r == MAESTRO);
        let elegido = g.elegido.and_then(|i| g.miembros.get(i)).filter(|m| m.rango != MAESTRO).map(|m| m.nombre.clone());
        match (s.nombre.as_str(), n) {
            ("guild_info_tab", 0..=2) => g.pestana = n,
            ("guild_info_select_member", _) => g.elegido = Some(n),
            ("guild_info_button", 0) => {
                let yo = red.elegido().map_or(String::new(), |e| e.nombre.clone());
                let pregunta = if manda { di("Tu clave, para disolver el gremio:", "Your password, to disband the guild:") } else { di("Tu clave, para salir del gremio:", "Your password, to leave the guild:") };
                dialogos.pedir(pregunta, move |clave| (!clave.is_empty()).then(|| envio::guild_kick_player_request(&yo, clave)));
            }
            ("guild_info_button", 1) if manda => {
                if let Some(quien) = elegido {
                    // 1 da un rango: 64 es el ayudante.
                    dialogos.preguntar(vec![quien.clone(), di("¿Nombrarlo ayudante del maestro?", "Make them assistant master?").into()], Accion::Enviar(envio::guild_role_assign_request(1, 64, &quien)), Accion::Nada);
                }
            }
            ("guild_info_button", 2) if manda => {
                if let Some(quien) = elegido {
                    dialogos.preguntar(vec![quien.clone(), di("¿Quitarle el rango?", "Remove their rank?").into()], Accion::Enviar(envio::guild_role_assign_request(3, 0, &quien)), Accion::Nada);
                }
            }
            ("guild_info_button", 3) if manda => {
                if let Some(quien) = elegido {
                    dialogos.pedir(di("Tu clave, para expulsarlo:", "Your password, to expel them:"), move |clave| (!clave.is_empty()).then(|| envio::guild_kick_player_request(&quien, clave)));
                }
            }
            ("guild_info_button", 6) => *panel = Panel::Ninguno,
            _ => {}
        }
    }
}

/// Los datos de la ventana del gremio.
pub fn ventana(g: &Gremio) -> Valor {
    let linea = |t: &str| Valor::mapa([("text", Valor::from(t)), ("text_px", Valor::Numero(crate::ventanas::NATIVA))]);
    let boton = |t: &str, hay: bool| Valor::mapa([("label", Valor::from(t)), ("shown", hay.into())]);
    let (gremio, rango) = (g.propio(), g.mio.map_or(0, |m| m.1));
    let manda = rango == MAESTRO;
    let filas = g.miembros.iter().enumerate().map(|(i, m)| {
        let rango = match m.rango {
            128 => di("Maestro", "Master"),
            64 => di("Ayudante", "Assistant"),
            32 => di("Batalla", "Battle"),
            _ => "",
        };
        Valor::mapa([
            ("name", Valor::from(m.nombre.as_str())),
            ("role", rango.into()),
            ("role_text_px", Valor::Numero(8.0)),
            ("server", if m.servidor == 255 { String::new() } else { (u32::from(m.servidor) + 1).to_string() }.into()),
            ("selected", (g.elegido == Some(i)).into()),
            ("officer", (m.rango > 0).into()),
        ])
    });
    let alianza = gremio.map_or("", |d| d.alianza.as_str());
    let sin_alianza = [di("Para aliarte, ponte frente al", "To ally, stand in front of"), di("maestro del otro gremio y usa", "the other guild master and use"), di("la ventana de órdenes.", "the command window.")];
    Valor::mapa([
        ("text_px", Valor::Numero(crate::ventanas::NATIVA)),
        ("label_line_px", Valor::Numero(10.0)),
        ("no_guild", g.mio.is_none().into()),
        ("tab", Valor::Numero(g.pestana as f64)),
        ("hint_title", linea(di("Gremio", "Guild"))),
        ("hint_line1", linea(di("Escribe /guild con el ratón", "Type /guild with the mouse"))),
        ("hint_line2", linea(di("sobre el maestro del gremio", "over the master of the guild"))),
        ("hint_line3", linea(di("en el que quieras entrar.", "you want to join."))),
        ("title", linea(di("Gremio", "Guild"))),
        ("guild_name", linea(gremio.map_or("", |d| &d.nombre))),
        ("tab_info", linea(di("Gremio", "Guild"))),
        ("tab_members", linea(di("Miembros", "Members"))),
        ("tab_union", linea(di("Alianza", "Alliance"))),
        ("mark_cells", gremio.map_or(Valor::Nulo, |d| celdas(&d.escudo))),
        ("notice_label", linea(di("Avisos", "Notices"))),
        ("created", linea("")),
        ("score", linea(&frase!("Puntos: {}", "Points: {}", g.puntos))),
        ("member_count", linea(&frase!("Miembros: {}", "Members: {}", g.miembros.len()))),
        ("rival", linea(&frase!("Gremio enemigo: {}", "Enemy guild: {}", if g.rival.is_empty() { di("ninguno", "none") } else { &g.rival }))),
        ("notice_rows", vec![].into()),
        ("guild_out_button", boton(if manda { di("Disolver", "Disband") } else { di("Salir", "Leave") }, true)),
        ("header_name", linea(di("Nombre", "Name"))),
        ("header_position", linea(di("Rango", "Rank"))),
        ("header_server", linea(di("Servidor", "Server"))),
        ("member_rows", filas.collect::<Vec<_>>().into()),
        ("get_position_button", boton(di("Rango", "Rank"), manda)),
        ("free_position_button", boton(di("Quitar", "Remove"), manda)),
        ("get_out_button", boton(di("Expulsar", "Expel"), manda)),
        ("union_shown", (!alianza.is_empty()).into()),
        ("header_union_name", linea(di("Nombre", "Name"))),
        ("header_union_members", linea(di("Miembros", "Members"))),
        ("union_rows", vec![Valor::mapa([("name", alianza)])].into()),
        ("union_create_button", boton("", false)),
        ("union_out_button", boton("", false)),
        ("alliance_lines", sin_alianza.map(linea).to_vec().into()),
    ])
}

/// Los botones y el dibujo de la ventana de crear.
fn crear(
    mut commands: Commands,
    mut sucesos: MessageReader<Suceso>,
    teclas: Res<ButtonInput<KeyCode>>,
    mut c: ResMut<Creando>,
    campos: Query<(Entity, &EditableText), (With<Cuadro>, Changed<EditableText>)>,
    padres: Query<&ChildOf>,
    ventanas: Query<(), With<Ventana>>,
    mut charla: ResMut<Charla>,
    red: Res<Red>,
) {
    // Al volver a montar la ventana se pierde lo escrito: se guarda mientras se escribe.
    if let Some((_, t)) = campos.iter().find(|(e, _)| padres.iter_ancestors(*e).any(|p| ventanas.contains(p))) {
        let escrito: String = t.value().into_iter().collect::<String>().chars().take(8).collect();
        if c.pagina == 1 && c.nombre != escrito {
            c.bypass_change_detection().nombre = escrito;
        }
    }
    let mut boton = teclas.just_pressed(KeyCode::Escape).then_some(3);
    for s in sucesos.read().filter(|s| s.pantalla == "guild_make") {
        let n = s.argumentos.first().map_or(0, |a| a.numero() as usize);
        match s.nombre.as_str() {
            "guild_mark_paint" => {
                let color = c.color;
                if c.escudo.get(n).is_some_and(|x| *x != color)
                    && let Some(x) = c.escudo.get_mut(n)
                {
                    *x = color;
                }
            }
            "guild_mark_color" => c.color = n.min(15) as u8,
            "guild_make_button" => boton = Some(n),
            _ => {}
        }
    }
    match (boton, c.pagina) {
        (Some(0), 0) => {
            red.enviar(envio::guild_master_answer(true));
            c.pagina = 1;
        }
        (Some(1), p) => c.pagina = p.saturating_sub(1),
        (Some(2), 1) => {
            let fallo = if c.nombre.chars().count() < 4 {
                Some(di("El nombre necesita al menos 4 letras", "The name needs at least 4 letters"))
            } else if !c.nombre.chars().all(char::is_alphanumeric) {
                Some(di("El nombre no admite símbolos ni espacios", "The name cannot have symbols or spaces"))
            } else if c.escudo.iter().all(|x| *x == 0) {
                Some(di("Dibuja el escudo del gremio", "Draw the guild mark"))
            } else {
                None
            };
            match fallo {
                Some(f) => charla.decir(f, "error"),
                None => c.pagina = 2,
            }
        }
        (Some(2), 2) => {
            red.enviar(envio::guild_create_request(&c.nombre, &plegar(&c.escudo)));
            commands.remove_resource::<Creando>();
        }
        (Some(3), p) => {
            red.enviar(if p == 0 { envio::guild_master_answer(false) } else { envio::cancel_guild_creation() });
            commands.remove_resource::<Creando>();
        }
        _ => {}
    }
}

fn pintar(mut commands: Commands, c: Res<Creando>, mut ventana: Query<&mut Abierta, With<Ventana>>) {
    let celda = |n: u8| Valor::mapa([("color", Valor::from(color(n))), ("empty", (n == 0).into())]);
    let datos = Valor::mapa([
        ("text_px", Valor::Numero(crate::ventanas::NATIVA)),
        ("title_px", Valor::Numero(9.0)),
        ("info_px", Valor::Numero(8.0)),
        ("result_px", Valor::Numero(8.0)),
        ("label_line_px", Valor::Numero(10.0)),
        ("page", Valor::Numero(c.pagina as f64)),
        ("title_text", di("Gremio", "Guild").into()),
        ("info_text", di("¿Quieres ser maestro de un gremio?", "Do you want to be a guild master?").into()),
        ("make_text", di("Crear gremio", "Create guild").into()),
        ("back_text", di("Atrás", "Back").into()),
        ("next_text", di("Seguir", "Next").into()),
        ("name_text", di("Nombre", "Name").into()),
        ("palette_hint_1", di("Elige un color y dibuja", "Choose a color and draw").into()),
        ("palette_hint_2", di("el escudo con el ratón.", "the mark with the mouse.").into()),
        ("guild_name", c.nombre.as_str().into()),
        ("result_text", frase!("Nombre: {}", "Name: {}", c.nombre).into()),
        ("selected", celda(c.color)),
        ("cells", c.escudo.iter().map(|n| celda(*n)).collect::<Vec<_>>().into()),
        ("palette", (0..16).map(celda).collect::<Vec<_>>().into()),
        ("mark_cells", celdas(&c.escudo)),
    ]);
    if let Ok(mut a) = ventana.single_mut() {
        a.datos = datos;
        return;
    }
    commands.spawn((Ventana, ConEscape, DespawnOnExit(Fase::Mundo), Abierta { nombre: "guild_make", datos }, Node { position_type: PositionType::Absolute, right: px(0), top: px(0), width: px(190), height: px(429), ..default() }, Tapa));
}

fn cerrar(mut commands: Commands, viejas: Query<Entity, With<Ventana>>) {
    for v in &viejas {
        commands.entity(v).try_despawn();
    }
}

/// `escudo nombre` llena la ventana de crear; `gremio` cuenta lo que se sabe.
fn ordenes(mut recibidas: MessageReader<Orden>, g: Res<Gremio>, c: Option<ResMut<Creando>>, cerca: Query<(&Actor, &Jugador), Without<Heroe>>) {
    let mut c = c;
    for o in recibidas.read() {
        match o.nombre.as_str() {
            "escudo" => {
                if let Some(c) = &mut c {
                    c.nombre = o.resto.trim().to_owned();
                    c.escudo = std::array::from_fn(|i| ((i % 8 + i / 8) % 16) as u8);
                }
            }
            "gremio" => decir(&serde_json::json!({
                "mio": g.propio().map(|d| &d.nombre), "rango": g.mio.map(|m| m.1), "miembros": g.miembros.iter().map(|m| format!("{} {}", m.nombre, m.rango)).collect::<Vec<_>>(),
                "cerca": cerca.iter().map(|(a, j)| (j.nombre.clone(), g.de(a.id).map(str::to_owned))).collect::<Vec<_>>(),
            })),
            _ => {}
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_escudo_se_pliega_como_el_original() {
        let m: [u8; 64] = std::array::from_fn(|i| (i % 16) as u8);
        let p = plegar(&m);
        assert_eq!(p[..3], [0x01, 0x23, 0x45]);
        assert_eq!(desplegar(&p), m);
        assert_eq!(desplegar(&[]), [0; 64]);
    }
}
