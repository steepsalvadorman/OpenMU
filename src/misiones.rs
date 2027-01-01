//! Hablar con los personajes del servidor y las misiones: aceptar, ver lo que piden, entregarlas y dejarlas.

use crate::idioma::{codigo, di, frase};
use crate::{
    actores::Catalogos,
    bolsa,
    charla::{Charla, Panel, Saberes},
    dialogos::{Accion, Dialogos},
    guion::{Orden, decir},
    mundo::{Fase, Recibido, Red},
    pantallas::{Abierta, Suceso},
    ventanas::{ConEscape, Tapa},
};
use bevy::prelude::*;
use mu_datos::misiones::Misiones;
use mu_red::{Objeto, paquetes::{envio, juego}};
use mu_rml::Valor;
use std::collections::HashMap;

/// Letras que caben en una linea de estas ventanas, y lineas por pagina.
const ANCHO: usize = 32;
const LINEAS: usize = 7;
const RESPUESTAS: usize = 8;

/// Una mision: su grupo y su numero.
type Mision = (u16, u16);

#[derive(Resource)]
pub struct Textos(Misiones);

impl Textos {
    pub fn cargar(datos: &std::path::Path) -> Self {
        Self(Misiones::cargar(datos, codigo()).unwrap_or_else(|e| {
            error!("{e}");
            Misiones::default()
        }))
    }
}

/// Una linea de lo que pide o da una mision, con su clase en la pantalla original.
#[derive(Clone, Debug)]
struct Fila(String, &'static str);

#[derive(Clone, Debug, Default, PartialEq)]
enum Ventana {
    #[default]
    Ninguna,
    Hablar { situacion: u16 },
    Lista(Vec<Mision>),
    Paso(Mision),
}

#[derive(Resource, Default)]
pub struct Encargos {
    npc: u16,
    ventana: Ventana,
    /// Paginas de lo que dice el personaje y de las respuestas.
    pagina: usize,
    pagina_respuestas: usize,
    /// Ya se leyo todo y toca contestar.
    contesta: bool,
    activas: Vec<Mision>,
    /// Lo que pide y da cada mision, y si ya se puede entregar.
    piden: HashMap<Mision, (Vec<Fila>, bool)>,
    elegida: Option<Mision>,
    pestana: usize,
}

impl Encargos {
    fn abrir(&mut self, v: Ventana) {
        (self.ventana, self.pagina, self.pagina_respuestas, self.contesta) = (v, 0, 0, false);
    }
}

#[derive(Component)]
struct Marco;

pub struct MisionesPlugin;

impl Plugin for MisionesPlugin {
    fn build(&self, app: &mut App) {
        let textos = Textos::cargar(&app.world().resource::<crate::Datos>().0);
        app.insert_resource(textos)
            .init_resource::<Encargos>()
            .add_systems(OnEnter(Fase::Mundo), |red: Option<Res<Red>>| {
                if let Some(r) = red {
                    r.enviar(envio::active_quest_list_request());
                }
            })
            .add_systems(OnExit(Fase::Mundo), |mut e: ResMut<Encargos>| *e = Encargos::default())
            .add_systems(Update, (recibir, atender, ordenes, pintar.run_if(resource_changed::<Encargos>)).chain().run_if(resource_exists::<Red>));
    }
}

/// Corta un texto en lineas; un `;` empieza otra.
fn partir(t: &str, ancho: usize) -> Vec<String> {
    let mut l: Vec<String> = vec![];
    for parrafo in t.split([';', '\n']) {
        let mut linea = String::new();
        for p in parrafo.split_whitespace() {
            if !linea.is_empty() && linea.chars().count() + 1 + p.chars().count() > ancho {
                l.push(std::mem::take(&mut linea));
            }
            if !linea.is_empty() {
                linea.push(' ');
            }
            linea.push_str(p);
        }
        if !linea.is_empty() {
            l.push(linea);
        }
    }
    l
}

/// Un objeto por sus bytes, con su nombre.
fn objeto(b: &[u8], c: &Catalogos) -> String {
    Objeto::leer(b).map_or_else(|| di("Un objeto", "An item").to_owned(), |(o, _)| bolsa::nombre(&o, c))
}

/// Las filas de lo que pide y da una mision. Dice tambien si esta cumplida.
fn filas(piden: impl Iterator<Item = (u8, u16, u32, u32, String)>, dan: impl Iterator<Item = (u8, u16, u32, String)>, c: &Catalogos, s: &Saberes) -> (Vec<Fila>, bool) {
    let mut l = vec![Fila(di("Requisitos", "Requirements").into(), "heading")];
    let mut cumplida = true;
    let monstruo = |n: u16| c.monstruos.de(n).map_or_else(|| frase!("Monstruo {n}", "Monster {n}"), |m| m.nombre(codigo()).to_owned());
    for (tipo, id, hacen, llevas, cosa) in piden {
        let t = match tipo {
            0 => di("Ninguno", "None").to_owned(),
            1 => format!("{}: {llevas}/{hacen}", monstruo(id)),
            2 => frase!("Habilidad: {}", "Skill: {}", s.0.de(id).map_or("", |h| h.nombre(codigo()))),
            3 => format!("{cosa}: {llevas}/{hacen}"),
            4 => frase!("Nivel: {hacen}", "Level: {hacen}"),
            5 => di("Sigue las indicaciones", "Follow the instructions").to_owned(),
            6 => di("Recibe la bendición", "Receive the blessing").to_owned(),
            7 => frase!("Jugadores derrotados: {llevas}/{hacen}", "Players defeated: {llevas}/{hacen}"),
            8 | 9 => frase!("Derrotas en el evento: {llevas}/{hacen}", "Kills in the event: {llevas}/{hacen}"),
            10 => frase!("Completar el Castillo de Sangre: {llevas}/{hacen}", "Complete Blood Castle: {llevas}/{hacen}"),
            11 => frase!("Completar el Castillo del Caos: {llevas}/{hacen}", "Complete Chaos Castle: {llevas}/{hacen}"),
            12 => frase!("Completar la Plaza del Diablo: {llevas}/{hacen}", "Complete Devil Square: {llevas}/{hacen}"),
            13 => frase!("Completar el Templo Ilusorio: {llevas}/{hacen}", "Complete Illusion Temple: {llevas}/{hacen}"),
            14 => frase!("Puntos en la Plaza del Diablo: {llevas}/{hacen}", "Points in Devil Square: {llevas}/{hacen}"),
            15 => format!("Zen: {hacen}"),
            17 => frase!("Hablar con {}", "Talk to {}", monstruo(id)),
            _ => format!("{llevas}/{hacen}"),
        };
        let falta = tipo != 0 && llevas < hacen;
        cumplida &= !falta;
        l.push(Fila(t, if falta { "requirement-unmet" } else { "requirement" }));
    }
    l.push(Fila(di("Recompensa", "Reward").into(), "heading"));
    for (tipo, id, cuanto, cosa) in dan {
        let azar = tipo & 0x20 != 0;
        let t = match tipo & 0x1F {
            1 => frase!("Experiencia: {cuanto}", "Experience: {cuanto}"),
            2 => format!("Zen: {cuanto}"),
            4 => if cuanto > 1 { format!("{cosa} x{cuanto}") } else { cosa },
            8 => frase!("Bendición {id}", "Blessing {id}"),
            16 => frase!("Contribución: {cuanto}", "Contribution: {cuanto}"),
            _ => di("Ninguna", "None").to_owned(),
        };
        l.push(Fila(t, if azar { "random-reward" } else { "reward" }));
    }
    (l, cumplida)
}

fn recibir(mut recibidos: MessageReader<Recibido>, mut e: ResMut<Encargos>, mut charla: ResMut<Charla>, catalogos: Res<Catalogos>, saberes: Res<Saberes>, red: Res<Red>) {
    for Recibido(m) in recibidos.read() {
        if let Some(d) = juego::OpenNpcDialog::leer(m) {
            e.npc = d.npc_number();
            e.abrir(Ventana::Hablar { situacion: 0 });
        } else if let Some(l) = juego::AvailableQuests::leer(m) {
            e.npc = l.quest_npc_number();
            let lista = l.quests().map(|q| (q.group(), q.number())).collect();
            e.abrir(Ventana::Lista(lista));
        } else if let Some(p) = juego::QuestStepInfo::leer(m) {
            avanzar(&mut e, &mut charla, (p.quest_group(), p.quest_step_number()));
        } else if let Some(p) = juego::QuestProgressExtended::leer(m) {
            let id = (p.quest_group(), p.quest_number());
            let piden = p.conditions().map(|x| (x.type_(), x.requirement_id(), x.required_count(), x.current_count(), objeto(x.required_item_data(), &catalogos)));
            let dan = p.rewards().map(|x| (x.type_(), x.reward_id(), x.reward_count(), objeto(x.rewarded_item_data(), &catalogos)));
            e.piden.insert(id, filas(piden, dan, &catalogos, &saberes));
            avanzar(&mut e, &mut charla, id);
        } else if let Some(p) = juego::QuestStateExtended::leer(m) {
            let id = (p.quest_group(), p.quest_number());
            let piden = p.conditions().map(|x| (x.type_(), x.requirement_id(), x.required_count(), x.current_count(), objeto(x.required_item_data(), &catalogos)));
            let dan = p.rewards().map(|x| (x.type_(), x.reward_id(), x.reward_count(), objeto(x.rewarded_item_data(), &catalogos)));
            e.piden.insert(id, filas(piden, dan, &catalogos, &saberes));
        } else if let Some(r) = juego::QuestCompletionResponse::leer(m) {
            match r.result() {
                1 => {
                    let id = (r.quest_group(), r.quest_number());
                    e.activas.retain(|q| *q != id);
                    e.piden.remove(&id);
                    e.abrir(Ventana::Ninguna);
                    charla.decir(di("Misión cumplida", "Quest completed"), "system");
                }
                2 => charla.decir(di("Ya no puedes llevar más zen", "You cannot carry more zen"), "error"),
                3 => charla.decir(di("No hay sitio en la mochila para la recompensa", "No room in the inventory for the reward"), "error"),
                _ => charla.decir(di("Aún no cumples lo que pide la misión", "You do not meet the quest requirements yet"), "error"),
            }
        } else if let Some(c) = juego::QuestCancelled::leer(m) {
            let id = (c.quest_group(), c.quest_number());
            e.activas.retain(|q| *q != id);
            e.elegida.take_if(|q| *q == id);
            charla.decir(di("Dejaste la misión", "You abandoned the quest"), "system");
        } else if let Some(l) = juego::QuestStateList::leer(m) {
            e.activas = l.quests().map(|q| (q.group(), q.number())).filter(|q| q.1 != 0xFF).collect();
        } else if juego::ActiveQuestListReady::leer(m).is_some() {
            red.enviar(envio::active_quest_list_request());
        }
    }
}

/// El servidor pasa a otro paso de una mision; el 255 es el final.
fn avanzar(e: &mut Encargos, charla: &mut Charla, id: Mision) {
    e.activas.retain(|q| q.0 != id.0);
    if id.1 == 0xFF {
        e.abrir(Ventana::Ninguna);
        charla.decir(di("Misión cumplida", "Quest completed"), "system");
        return;
    }
    e.activas.push(id);
    e.abrir(Ventana::Paso(id));
}

/// Lo que dice el personaje ahora, las respuestas y si toca ensenar requisitos.
struct Escena {
    dice: Vec<String>,
    respuestas: Vec<String>,
}

fn escena(e: &Encargos, t: &Misiones) -> Escena {
    let (dice, respuestas) = match &e.ventana {
        Ventana::Ninguna => ("", vec![]),
        Ventana::Hablar { situacion } => t.dialogo(e.npc, *situacion).map_or(("", vec![]), |(d, r)| (d, r.into_iter().map(|(t, _)| t.to_owned()).collect())),
        Ventana::Lista(l) => (t.texto(if l.is_empty() { 1502 } else { 1501 }), l.iter().map(|q| t.titulo(q.0, q.1).to_owned()).chain([di("Volver", "Back").to_owned()]).collect()),
        Ventana::Paso(q) => t.charla(q.0, q.1).map_or(("", vec![]), |(d, _, r)| (d, r.into_iter().map(str::to_owned).collect())),
    };
    Escena { dice: partir(dice, ANCHO), respuestas }
}

fn atender(mut sucesos: MessageReader<Suceso>, teclas: Res<ButtonInput<KeyCode>>, mut e: ResMut<Encargos>, textos: Res<Textos>, red: Res<Red>, mut panel: ResMut<Panel>, mut dialogos: ResMut<Dialogos>) {
    let t = &textos.0;
    if e.ventana != Ventana::Ninguna && teclas.just_pressed(KeyCode::Escape) {
        e.abrir(Ventana::Ninguna);
        red.enviar(envio::close_npc_request());
    }
    for s in sucesos.read() {
        let n = s.argumentos.first().map_or(0, |a| a.numero() as usize);
        let paginas = || escena(&e, t).dice.len().div_ceil(LINEAS);
        match s.nombre.as_str() {
            "npcdialogue_click_close" | "questprogress_click_close" => {
                e.abrir(Ventana::Ninguna);
                red.enviar(envio::close_npc_request());
            }
            "npcdialogue_npc_prev_page" | "questprogress_prev_page" => e.pagina = e.pagina.saturating_sub(1),
            "npcdialogue_npc_next_page" | "questprogress_next_page" => {
                if e.pagina + 1 < paginas() {
                    e.pagina += 1;
                } else {
                    e.contesta = true;
                }
            }
            "npcdialogue_ans_prev_page" => e.pagina_respuestas = e.pagina_respuestas.saturating_sub(1),
            "npcdialogue_ans_next_page" => e.pagina_respuestas += 1,
            "npcdialogue_select_answer" => match e.ventana.clone() {
                Ventana::Lista(l) => match l.get(n) {
                    Some(q) => red.enviar(envio::quest_select_request(q.1, q.0, n as u8 + 1)),
                    None => e.abrir(Ventana::Hablar { situacion: 0 }),
                },
                Ventana::Hablar { situacion } => match t.dialogo(e.npc, situacion).and_then(|(_, r)| r.get(n).map(|r| r.1)) {
                    Some(r @ 0..=900) => e.abrir(Ventana::Hablar { situacion: r as u16 }),
                    Some(901) => red.enviar(envio::available_quests_request()),
                    Some(902) => {
                        red.enviar(envio::npc_buff_request());
                        e.abrir(Ventana::Ninguna);
                    }
                    Some(903) => red.enviar(envio::gens_join_request(1)),
                    Some(904) => red.enviar(envio::gens_join_request(2)),
                    Some(905) => red.enviar(envio::gens_leave_request()),
                    Some(906) => red.enviar(envio::gens_reward_request(1)),
                    Some(907) => red.enviar(envio::gens_reward_request(2)),
                    Some(_) => e.abrir(Ventana::Hablar { situacion: 999 }),
                    None => {}
                },
                _ => {}
            },
            "questprogress_select_answer" => {
                if let Ventana::Paso(q) = e.ventana {
                    red.enviar(envio::quest_proceed_request(q.1, q.0, n as u8 + 1));
                }
            }
            "questprogress_complete" => {
                if let Ventana::Paso(q) = e.ventana {
                    red.enviar(envio::quest_completion_request(q.1, q.0));
                }
            }
            "myquest_select_tab" => e.pestana = n,
            "myquest_select_quest" => {
                if let Some(q) = e.activas.get(n).copied() {
                    e.elegida = Some(q);
                    red.enviar(envio::quest_state_request(q.1, q.0));
                }
            }
            "myquest_click_open" => {
                if let Some(q) = e.elegida {
                    *panel = Panel::Ninguno;
                    e.abrir(Ventana::Paso(q));
                }
            }
            "myquest_click_giveup" => {
                if let Some(q) = e.elegida {
                    dialogos.preguntar(vec![di("¿Dejar esta misión?", "Abandon this quest?").into(), t.titulo(q.0, q.1).to_owned()], Accion::Enviar(envio::quest_cancel_request(q.1, q.0)), Accion::Nada);
                }
            }
            "myquest_click_exit" => *panel = Panel::Ninguno,
            _ => {}
        }
    }
}

fn lineas(l: &[String]) -> Valor {
    l.iter().map(|t| Valor::mapa([("text", t.as_str())])).collect::<Vec<_>>().into()
}

fn pintar(mut commands: Commands, e: Res<Encargos>, textos: Res<Textos>, catalogos: Res<Catalogos>, red: Res<Red>, viejas: Query<Entity, With<Marco>>) {
    for v in &viejas {
        commands.entity(v).try_despawn();
    }
    if e.ventana == Ventana::Ninguna {
        return;
    }
    let t = &textos.0;
    let s = escena(&e, t);
    let paginas = s.dice.len().div_ceil(LINEAS).max(1);
    let dice: Vec<String> = s.dice.iter().skip(e.pagina * LINEAS).take(LINEAS).cloned().collect();
    let npc = catalogos.monstruos.de(e.npc).map_or("", |m| m.nombre(codigo()));
    // Con una sola pagina, las respuestas salen enseguida.
    let contesta = e.contesta || paginas == 1;
    let respuestas: Vec<Valor> = s
        .respuestas
        .iter()
        .enumerate()
        .skip(e.pagina_respuestas * RESPUESTAS)
        .take(RESPUESTAS)
        .map(|(i, r)| Valor::mapa([("index", Valor::from(i as u32)), ("text", partir(&format!("{}. {r}", i + 1), ANCHO).join("\n").into())]))
        .collect();
    let mut datos = vec![("text_px", Valor::Numero(crate::ventanas::NATIVA)), ("npc_name", npc.into()), ("npc_lines", lineas(&dice)), ("answers", respuestas.into())];
    let nombre = if let Ventana::Paso(q) = &e.ventana {
        let (_, yo, _) = t.charla(q.0, q.1).unwrap_or_default();
        let vista = match (s.respuestas.is_empty(), contesta) {
            (true, _) => 2,
            (false, true) => 1,
            (false, false) => 0,
        };
        let (filas, cumplida) = e.piden.get(q).cloned().unwrap_or_default();
        let filas = filas.iter().enumerate().map(|(i, f)| Valor::mapa([("index", Valor::from(i as u32)), ("text", f.0.as_str().into()), ("style", f.1.into()), ("clickable", false.into())]));
        datos.extend([
            ("subject", Valor::from(t.titulo(q.0, q.1))),
            ("player_name", red.elegido().map_or("", |y| y.nombre.as_str()).into()),
            ("player_words_text", partir(yo, ANCHO).join("\n").into()),
            ("prev_enabled", (e.pagina > 0).into()),
            ("next_enabled", (e.pagina + 1 < paginas || vista == 0).into()),
            ("active_view", Valor::from(vista)),
            ("reward_rows", filas.collect::<Vec<_>>().into()),
            ("request_complete", cumplida.into()),
            ("ok_label", di("Entregar", "Deliver").into()),
        ]);
        "quest_progress"
    } else {
        datos.extend([
            ("show_answers", contesta.into()),
            ("show_contribute", false.into()),
            ("npc_prev_enabled", (e.pagina > 0).into()),
            ("npc_next_enabled", (e.pagina + 1 < paginas || !contesta).into()),
            ("ans_prev_enabled", (e.pagina_respuestas > 0).into()),
            ("ans_next_enabled", ((e.pagina_respuestas + 1) * RESPUESTAS < s.respuestas.len()).into()),
        ]);
        "npc_dialogue"
    };
    commands.spawn((Marco, ConEscape, DespawnOnExit(Fase::Mundo), Abierta { nombre, datos: Valor::mapa(datos) }, Node { position_type: PositionType::Absolute, right: px(0), top: px(0), width: px(190), height: px(429), ..default() }, Tapa));
}

/// Los datos de la ventana de misiones en curso.
pub fn ventana(e: &Encargos, textos: &Textos) -> Valor {
    let t = &textos.0;
    let lista = e.activas.iter().enumerate().map(|(i, q)| {
        let titulo = t.titulo(q.0, q.1);
        Valor::mapa([("index", Valor::from(i as u32)), ("text", if titulo.is_empty() { frase!("Misión {}-{}", "Quest {}-{}", q.0, q.1).into() } else { titulo.into() }), ("selected", (e.elegida == Some(*q)).into())])
    });
    let mut contenido = vec![];
    if let Some(q) = e.elegida {
        contenido.push(Fila(t.titulo(q.0, q.1).to_owned(), "subject"));
        contenido.extend(partir(t.resumen(q.0, q.1), ANCHO).into_iter().map(|l| Fila(l, "summary")));
        contenido.extend(e.piden.get(&q).map(|p| p.0.clone()).unwrap_or_default());
    }
    let contenido = contenido.iter().enumerate().map(|(i, f)| Valor::mapa([("index", Valor::from(i as u32)), ("text", f.0.as_str().into()), ("style", f.1.into()), ("clickable", false.into())]));
    Valor::mapa([
        ("text_px", Valor::Numero(crate::ventanas::NATIVA)),
        ("active_tab", Valor::Numero(e.pestana as f64)),
        ("tab_quest_label", di("Misiones", "Quests").into()),
        ("tab_jobchange_label", di("Clase", "Class").into()),
        ("tab_castletemple_label", di("Eventos", "Events").into()),
        ("quest_list_empty", e.activas.is_empty().into()),
        ("empty_quest_lines", lineas(&[di("No tienes misiones en curso.", "You have no active quests.").into(), di("Habla con los personajes", "Talk to the characters").into(), di("de la ciudad para conseguir una.", "in town to get one.").into()])),
        ("quests", lista.collect::<Vec<_>>().into()),
        ("contents", contenido.collect::<Vec<_>>().into()),
        ("open_enabled", e.elegida.is_some().into()),
        ("giveup_enabled", e.elegida.is_some().into()),
        ("open_tooltip", di("Abrir", "Open").into()),
        ("giveup_tooltip", di("Dejar la misión", "Abandon quest").into()),
        ("jobchange_title", di("Cambio de clase", "Class change").into()),
        ("castle_title", di("Castillo de Sangre", "Blood Castle").into()),
        ("temple_title", di("Templo Ilusorio", "Illusion Temple").into()),
    ])
}

/// `mision`: lo que se ve en la ventana abierta; `contestar n` elige una respuesta; `pagina` pasa la pagina.
fn ordenes(mut recibidas: MessageReader<Orden>, e: Res<Encargos>, textos: Res<Textos>, mut sucesos: MessageWriter<Suceso>) {
    for o in recibidas.read() {
        match o.nombre.as_str() {
            "mision" => {
                let s = escena(&e, &textos.0);
                decir(&serde_json::json!({
                    "npc": e.npc, "ventana": format!("{:?}", e.ventana), "dice": s.dice.join(" "), "respuestas": s.respuestas, "activas": e.activas,
                    "piden": if let Ventana::Paso(q) = e.ventana { e.piden.get(&q).map(|p| (p.0.iter().map(|f| f.0.clone()).collect::<Vec<_>>(), p.1)) } else { None },
                }));
            }
            "contestar" => {
                let nombre = if matches!(e.ventana, Ventana::Paso(_)) { "questprogress_select_answer" } else { "npcdialogue_select_answer" };
                sucesos.write(Suceso { pantalla: "", nombre: nombre.into(), argumentos: vec![Valor::Numero(o.resto.trim().parse().unwrap_or_default())] });
            }
            "entregar" => {
                sucesos.write(Suceso { pantalla: "", nombre: "questprogress_complete".into(), argumentos: vec![] });
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn parte_los_textos_en_lineas() {
        assert_eq!(partir("uno dos tres;cuatro", 8), ["uno dos", "tres", "cuatro"]);
        assert_eq!(partir("larguisima", 4), ["larguisima"]);
        assert!(partir("", 4).is_empty());
    }
}
