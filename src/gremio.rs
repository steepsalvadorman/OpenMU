//! El gremio: crearlo con su escudo, pedir la entrada, ver a los miembros y salir.

use crate::idioma::{con, di, txt};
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
    de_quien: HashMap<u16, (u32, u8)>,
    miembros: Vec<Miembro>,
    puntos: u32,
    rival: String,
    pestana: usize,
    elegido: Option<usize>,
}

impl Gremio {
    /// El nombre de un gremio por su numero.
    pub fn nombre_de(&self, gremio: u32) -> Option<&str> {
        self.conocidos.get(&gremio)?.as_ref().map(|d| d.nombre.as_str())
    }

    /// Los colores de su escudo, fila a fila. Los transparentes no estan.
    pub fn dibujo(&self, gremio: u32) -> Option<impl Iterator<Item = (usize, Color)>> {
        let d = self.conocidos.get(&gremio)?.as_ref()?;
        Some(d.escudo.iter().enumerate().filter(|(_, n)| **n != 0).filter_map(|(i, n)| Some((i, crate::pantallas::color(color(*n))?))))
    }

    /// El rango de un jugador en su gremio, si tiene uno.
    pub fn rango(&self, jugador: u16) -> Option<u8> {
        self.de_quien.get(&jugador).map(|g| g.1)
    }

    pub fn de(&self, jugador: u16) -> Option<&str> {
        self.conocidos.get(&self.de_quien.get(&jugador)?.0)?.as_ref().map(|d| d.nombre.as_str())
    }

    /// Como se escribe sobre la cabeza de un jugador: su gremio y su rango.
    pub fn letrero(&self, jugador: u16) -> Option<String> {
        let rango = match self.de_quien.get(&jugador)?.1 {
            128 => "Master",
            64 => "AssistM",
            32 => "BattleM",
            _ => "Members",
        };
        Some(format!("[{}] {}", self.de(jugador)?, mu_datos::detalle::frase(rango, crate::idioma::codigo())))
    }

    /// Si es del mismo gremio, o si ninguno de los dos tiene.
    pub fn es_de_los_mios(&self, jugador: u16) -> bool {
        self.de_quien.get(&jugador).map(|g| g.0) == self.mio.map(|m| m.0)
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
                g.de_quien.insert(id, (gremio, x.role()));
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
                vec![quien, txt("YouHaveReceivedAnOfferToJoinAGuild").into()],
                Accion::Enviar(envio::guild_join_response(true, p.requester_id())),
                Accion::Enviar(envio::guild_join_response(false, p.requester_id())),
            );
        } else if let Some(r) = juego::GuildJoinResponse::leer(m) {
            charla.decir(match r.result() {
                0 => txt("GuildMasterHasRefusedYourRequestToJoinTheGuild"),
                1 => txt("YouHaveJustJoinedTheGuild"),
                2 => txt("TheGuildIsFull"),
                3 => txt("TheUserHasLeftTheGame"),
                4 => txt("TheUserIsNotAGuildMaster"),
                5 => txt("YouCannotJoinMoreThanOneGuild"),
                6 => txt("TheGuildMasterIsTooBusyToApproveYourRequestToJoinTheGuild"),
                7 => txt("ChractersOverLevel6CanJoinAGuild"),
                _ => txt("TheGuildMasterIsWithADifferentGens"),
            }, if r.result() == 1 { "guild" } else { "error" });
        } else if let Some(r) = juego::GuildKickResponse::leer(m) {
            charla.decir(match r.result() {
                0 => txt("ThePasswordYouHaveEnteredIsIncorrect"),
                1 => txt("YouHaveLeftTheGuild"),
                2 => txt("OnlyAGuildMasterCanDisbandAGuild"),
                4 => txt("TheGuildHasBeenDissolved"),
                5 => txt("GuildMemberHasBeenWithdrawn"),
                _ => txt("YouHaveFailedFromTheGuild"),
            }, "error");
            if matches!(r.result(), 1 | 4) {
                g.mio = None;
                g.miembros.clear();
            } else if r.result() == 5 {
                red.enviar(envio::guild_list_request());
            }
        } else if juego::ShowGuildMasterDialog::leer(m).is_some() {
            commands.insert_resource(Creando { pagina: 0, color: 0, escudo: [0; 64], nombre: String::new() });
        } else if juego::ShowGuildCreationDialog::leer(m).is_some() {
            // Ya se paso a dibujar el escudo al contestar.
        } else if let Some(r) = juego::GuildCreationResult::leer(m) {
            // Si sale bien se ve sin decirlo.
            if !r.success() {
                charla.decir(match m.get(3) {
                    Some(2) => txt("GuildNameMustBeAtLeast4Characters"),
                    Some(3) => txt("YouAreAlreadyInAGuild518"),
                    Some(4) => txt("NoSpaceAllowedInGuildNames"),
                    Some(5) => txt("NoSymbolsAllowedInGuildNames"),
                    Some(6) => txt("ReservedName"),
                    _ => txt("TheGuildNameAlreadyExists"),
                }, "error");
            }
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
                let pregunta = if manda { txt("PleaseEnterYourWEBZENCOMPassword") } else { txt("PleaseEnterYourWEBZENCOMPassword") };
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
                    dialogos.preguntar(vec![quien.clone(), txt("WouldYouLikeToRelease").into()], Accion::Enviar(envio::guild_role_assign_request(3, 0, &quien)), Accion::Nada);
                }
            }
            ("guild_info_button", 3) if manda => {
                if let Some(quien) = elegido {
                    dialogos.pedir(txt("PleaseEnterYourWEBZENCOMPassword"), move |clave| (!clave.is_empty()).then(|| envio::guild_kick_player_request(&quien, clave)));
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
            128 => txt("Master"),
            64 => txt("AssistM"),
            32 => txt("BattleM"),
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
    let sin_alianza = [
        txt("ToMakeTheAlliance"),
        txt("FaceTheGuildMaster"),
        txt("OfDesiredGuildForGuildAlliance"),
        txt("EnterAllianceOrGuildAlliance"),
        txt("ButtonInCommandWindow"),
        txt("IfTheOppositeIsNotAGuild"),
        txt("AllianceOppositeAllianceShould"),
        txt("BeTheMainAllianceForCreating"),
        txt("GuildAllianceRequestThe"),
        txt("RegistrationToOppositeAlliance"),
        txt("IfTheOppositeIsGuildAlliance"),
    ];
    Valor::mapa([
        ("text_px", Valor::Numero(crate::ventanas::NATIVA)),
        ("label_line_px", Valor::Numero(10.0)),
        ("no_guild", g.mio.is_none().into()),
        ("tab", Valor::Numero(g.pestana as f64)),
        ("hint_title", linea(txt("Guild"))),
        ("hint_line1", linea(txt("TypeGuildInFrontOf"))),
        ("hint_line2", linea(txt("TheGuildMasterYouWantToJoin"))),
        ("hint_line3", linea(txt("AndYouCanJoinTheGuild"))),
        ("title", linea(txt("Guild"))),
        ("guild_name", linea(gremio.map_or("", |d| &d.nombre))),
        ("tab_info", linea(txt("Guild"))),
        ("tab_members", linea(txt("Members"))),
        ("tab_union", linea(txt("Alliance"))),
        ("mark_cells", gremio.map_or(Valor::Nulo, |d| celdas(&d.escudo))),
        ("notice_label", linea(txt("GuildAnnouncement"))),
        ("created", linea(&format!("{} :", txt("GuildCreationDate")))),
        ("score", linea(&con("GuildScoreD", &[&g.puntos]))),
        ("member_count", linea(&con("GuildMemberD", &[&g.miembros.len()]))),
        ("rival", linea(&format!("{} : {}", txt("HostilityGuild"), if g.rival.is_empty() { txt("None") } else { &g.rival }))),
        ("notice_rows", vec![].into()),
        ("guild_out_button", boton(if manda { txt("Disband") } else { txt("Leave") }, true)),
        ("header_name", linea(txt("Name"))),
        ("header_position", linea(txt("Position"))),
        ("header_server", linea(txt("Server"))),
        ("member_rows", filas.collect::<Vec<_>>().into()),
        ("get_position_button", boton(txt("Position"), manda)),
        ("free_position_button", boton(txt("Release"), manda)),
        ("get_out_button", boton(txt("Dissolve"), manda)),
        ("union_shown", (!alianza.is_empty()).into()),
        ("header_union_name", linea(txt("Name"))),
        ("header_union_members", linea(txt("Members"))),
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
    (botones, mut dialogos): (Res<ButtonInput<MouseButton>>, ResMut<Dialogos>),
    red: Res<Red>,
) {
    // Al volver a montar la ventana se pierde lo escrito: se guarda mientras se escribe.
    if let Some((_, t)) = campos.iter().find(|(e, _)| padres.iter_ancestors(*e).any(|p| ventanas.contains(p))) {
        let escrito: String = t.value().into_iter().collect::<String>().chars().take(8).collect();
        if c.pagina == 1 && c.nombre != escrito {
            c.bypass_change_detection().nombre = escrito;
        }
    }
    let mut boton = (teclas.just_pressed(KeyCode::Escape) && !dialogos.hay()).then_some(3);
    for s in sucesos.read().filter(|s| s.pantalla == "guild_make") {
        let n = s.argumentos.first().map_or(0, |a| a.numero() as usize);
        match s.nombre.as_str() {
            "guild_mark_paint" => {
                // El boton derecho borra.
                let color = if botones.pressed(MouseButton::Right) { 0 } else { c.color };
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
            let fallo = if !c.nombre.chars().all(|c| c.is_ascii_alphanumeric()) {
                Some(txt("CannotUseSymbols"))
            } else if c.nombre.chars().count() < 4 {
                Some(txt("TypeMoreThan4Letters"))
            } else if c.escudo.iter().all(|x| *x == 0) {
                Some(txt("PleaseDrawYourGuildEmblem"))
            } else {
                None
            };
            match fallo {
                Some(f) => dialogos.avisar(f),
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
    // Lo vacio es negro con un aspa.
    let celda = |n: u8| Valor::mapa([("color", Valor::from(if n == 0 { "#000000" } else { color(n) })), ("empty", (n == 0).into())]);
    let datos = Valor::mapa([
        ("text_px", Valor::Numero(crate::ventanas::NATIVA)),
        ("title_px", Valor::Numero(crate::ventanas::NATIVA)),
        ("info_px", Valor::Numero(crate::ventanas::NATIVA)),
        ("result_px", Valor::Numero(crate::ventanas::NATIVA)),
        ("exit_tooltip", txt("Close388").into()),
        ("label_line_px", Valor::Numero(10.0)),
        ("page", Valor::Numero(c.pagina as f64)),
        ("title_text", txt("Guild").into()),
        ("info_text", txt("DoYouWishToBeTheGuildMaster").into()),
        ("make_text", txt("CreateGuild").into()),
        ("back_text", txt("Back").into()),
        ("next_text", txt("Next").into()),
        ("name_text", txt("NAME").into()),
        ("palette_hint_1", txt("AfterSelectingAColorWith").into()),
        ("palette_hint_2", txt("TheMousePleaseDraw").into()),
        ("guild_name", c.nombre.as_str().into()),
        ("result_text", format!("{} : {}", txt("NAME"), c.nombre).into()),
        ("selected", celda(c.color)),
        ("cells", c.escudo.iter().map(|n| celda(*n)).collect::<Vec<_>>().into()),
        ("palette", (0..16).map(celda).collect::<Vec<_>>().into()),
        ("mark_cells", celdas(&c.escudo)),
    ]);
    if let Ok(mut a) = ventana.single_mut() {
        a.datos = datos;
        return;
    }
    commands.spawn((Ventana, ConEscape, DespawnOnExit(Fase::Mundo), Abierta { nombre: "guild_make", datos }, crate::personaje::al_borde(), Tapa));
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
