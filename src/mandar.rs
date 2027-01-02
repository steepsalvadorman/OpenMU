//! Lo que se le pide a otro jugador (`CCommandWindow`, la tecla D): se elige en la ventana y se pulsa sobre el con el boton
//! derecho. Y las teclas que hacen algo con la bolsa abierta.

use crate::idioma::{con, txt};
use crate::{
    actores::{Actor, Heroe, Jugador},
    bolsa::{Almacen, Bolsa, EnSuelo, Recoger},
    charla::{Charla, caja::Caja},
    combate::Ficha,
    gremio::Gremio,
    mapas::Terreno,
    mundo::{Fase, Red},
    nombres::{Que, Senalado},
    pantallas::{Abierta, Suceso},
    puestos::Puestos,
    ventanas::{ConEscape, Cuadro, NATIVA, Tapa},
};
use bevy::{prelude::*, window::PrimaryWindow};
use mu_datos::mapa::CASILLA;
use mu_red::paquetes::envio;
use mu_rml::Valor;

/// Los botones, en el orden del original.
const BOTONES: [&str; 12] = ["Trade", "Buy1124", "Party", "Whisper", "Guild", "Alliance", "HostilityGuild", "SuspendHostilities", "AddFriend", "Follow", "Duel", "SpecialCommands"];
/// Los rangos del gremio y las relaciones entre dos.
const MAESTRO: u8 = 128;
const ALIANZA: u8 = 1;
const ENEMISTAD: u8 = 2;
const PONER: u8 = 1;
const QUITAR: u8 = 2;
/// Hasta cuantas casillas se le puede pedir algo a alguien.
const ALCANCE: i32 = 2;
/// Lo que se separa del raton el nombre de a quien se apunta.
const APARTE: f32 = 5.0;
/// Donde cae la ventana: pegada a la derecha.
const ANCHO: f32 = 190.0;
/// Hasta donde se recoge algo del suelo con su tecla, y a cuanto se sigue a alguien.
const A_MANO: f32 = 300.0;
const DETRAS: f32 = 2.0;

#[derive(Resource, Default)]
pub struct Mando {
    abierta: bool,
    /// Lo que se hara con el que se pulse.
    armado: Option<usize>,
    /// A quien se va siguiendo.
    sigue: Option<u16>,
}

#[derive(Component)]
struct Ventana;

pub struct MandarPlugin;

impl Plugin for MandarPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Mando>()
            .add_systems(OnExit(Fase::Mundo), |mut m: ResMut<Mando>| *m = Mando::default())
            .add_systems(Update, ((teclas, pulsar, mandar, pintar).chain(), de_la_bolsa, recoger, seguir).run_if(in_state(Fase::Mundo)).run_if(resource_exists::<Terreno>).run_if(resource_exists::<Red>));
    }
}

fn teclas(teclas: Res<ButtonInput<KeyCode>>, escribe: Query<(), With<Cuadro>>, mut m: ResMut<Mando>) {
    if escribe.is_empty() && teclas.just_pressed(KeyCode::KeyD) {
        (m.abierta, m.armado) = (!m.abierta, None);
    } else if m.abierta && teclas.just_pressed(KeyCode::Escape) {
        (m.abierta, m.armado) = (false, None);
    }
}

fn pulsar(mut sucesos: MessageReader<Suceso>, mut m: ResMut<Mando>) {
    for s in sucesos.read().filter(|s| s.pantalla == "command_window") {
        match s.nombre.as_str() {
            "command_press" => m.armado = s.argumentos.first().map(|a| a.numero() as usize).filter(|n| *n < BOTONES.len() - 1),
            "command_exit" => (m.abierta, m.armado) = (false, None),
            _ => {}
        }
    }
}

/// A quien se senala, si es otro jugador, y si esta cerca.
fn a_quien<'a>(senalado: &Senalado, otros: &'a Query<(&Actor, &Jugador), Without<Heroe>>, yo: &Query<&Actor, With<Heroe>>) -> Option<(&'a Actor, &'a str, bool)> {
    let (e, _) = senalado.0.filter(|s| s.1 == Que::Jugador)?;
    let (a, j) = otros.get(e).ok()?;
    let ((x, y), (hx, hy)) = (a.casilla(), yo.single().ok()?.casilla());
    Some((a, &j.nombre, (x - hx).abs() <= ALCANCE && (y - hy).abs() <= ALCANCE))
}

fn mandar(
    mut botones: ResMut<ButtonInput<MouseButton>>,
    mut m: ResMut<Mando>,
    senalado: Res<Senalado>,
    (otros, yo): (Query<(&Actor, &Jugador), Without<Heroe>>, Query<&Actor, With<Heroe>>),
    (red, ficha, gremio, puestos): (Res<Red>, Res<Ficha>, Res<Gremio>, Res<Puestos>),
    (mut charla, mut caja): (ResMut<Charla>, ResMut<Caja>),
) {
    let Some(que) = m.armado.filter(|_| botones.just_pressed(MouseButton::Right)) else { return };
    // Este clic no lanza tambien la habilidad.
    botones.clear_just_pressed(MouseButton::Right);
    botones.release(MouseButton::Right);
    m.armado = None;
    let Some((a, nombre, true)) = a_quien(&senalado, &otros, &yo) else { return };
    let (id, mio, suyo) = (a.id, gremio.rango(red.yo()), gremio.rango(a.id));
    let falla = match BOTONES.get(que).copied().unwrap_or_default() {
        "Trade" if ficha.nivel < 6 => Some(("YouCanUseTheTradeCommandAtCharacterLevel6", "system")),
        "Trade" if puestos.tiene(id) => Some(("YouCannotTradeRightNow", "error")),
        "Trade" => pedir(&red, envio::trade_request(id)),
        "Buy1124" => pedir(&red, envio::player_shop_item_list_request(id, nombre)),
        "Party" => pedir(&red, envio::party_invite_request(id)),
        "Whisper" => {
            caja.para(nombre);
            None
        }
        "Guild" if mio.is_some() => Some(("YouAreAlreadyInAGuild", "system")),
        "Guild" if suyo != Some(MAESTRO) => Some(("TheUserIsNotAGuildMaster", "system")),
        "Guild" => pedir(&red, envio::guild_join_request(id)),
        "Alliance" | "HostilityGuild" | "SuspendHostilities" if mio != Some(MAESTRO) => Some(("NotAGuildMaster", "system")),
        "Alliance" if suyo.is_none() => Some(("ThisDoesNotBelongToTheGuild", "system")),
        "Alliance" | "HostilityGuild" | "SuspendHostilities" if suyo != Some(MAESTRO) => Some(("TheUserIsNotAGuildMaster", "system")),
        "Alliance" => pedir(&red, envio::guild_relationship_change_request(ALIANZA, PONER, id)),
        "HostilityGuild" => pedir(&red, envio::guild_relationship_change_request(ENEMISTAD, PONER, id)),
        "SuspendHostilities" => pedir(&red, envio::guild_relationship_change_request(ENEMISTAD, QUITAR, id)),
        "AddFriend" => pedir(&red, envio::friend_add_request(nombre)),
        "Follow" => {
            m.sigue = Some(id);
            None
        }
        "Duel" if ficha.nivel < 30 => {
            charla.decir(con("OpenOnlyForLevelDOrHigher", &[&30]), "error");
            None
        }
        "Duel" => pedir(&red, envio::duel_start_request(id, nombre)),
        _ => None,
    };
    if let Some((frase, clase)) = falla {
        charla.decir(txt(frase), clase);
    }
}

fn pedir(red: &Red, m: Vec<u8>) -> Option<(&'static str, &'static str)> {
    red.enviar(m);
    None
}

/// Va detras de alguien hasta que el jugador se mueve por su cuenta o lo pierde de vista.
fn seguir(mut m: ResMut<Mando>, botones: Res<ButtonInput<MouseButton>>, red: Res<Red>, terreno: Res<Terreno>, otros: Query<&Actor, Without<Heroe>>, mut yo: Query<&mut Actor, With<Heroe>>, mut andar: MessageWriter<crate::actores::Andar>) {
    let Some(id) = m.sigue else { return };
    let quien = red.actor(id).and_then(|e| otros.get(e).ok());
    let (Some(a), Ok(mut h), false) = (quien, yo.single_mut(), botones.just_pressed(MouseButton::Left)) else {
        m.sigue = None;
        return;
    };
    if h.camino.is_empty() && h.pos.distance(a.pos) > DETRAS * CASILLA {
        // Se para a una casilla, no encima.
        let mut camino = terreno.mapa.camino(h.apoyo(), a.casilla());
        camino.pop();
        if let Some(meta) = camino.last().copied() {
            h.caminar_a(&terreno, meta);
            andar.write(crate::actores::Andar);
        }
    }
}

fn pintar(
    mut commands: Commands,
    m: Res<Mando>,
    senalado: Res<Senalado>,
    (otros, yo): (Query<(&Actor, &Jugador), Without<Heroe>>, Query<&Actor, With<Heroe>>),
    (ventana, escala): (Single<&Window, With<PrimaryWindow>>, Res<UiScale>),
    mut mias: Query<(Entity, &mut Abierta), With<Ventana>>,
) {
    if !m.abierta {
        mias.iter().for_each(|(e, _)| commands.entity(e).try_despawn());
        return;
    }
    let apunta = m.armado.and_then(|_| a_quien(&senalado, &otros, &yo)).zip(ventana.cursor_position());
    let (tx, ty) = apunta.map_or((0.0, 0.0), |(_, p)| (p.x / escala.0 - 640.0 + ANCHO + APARTE, p.y / escala.0 + APARTE));
    let botones = BOTONES.iter().enumerate().map(|(i, b)| Valor::mapa([("label", Valor::from(txt(b))), ("index", (i as f64).into()), ("selected", (m.armado == Some(i)).into()), ("label_text_px", NATIVA.into()), ("label_line_px", 29.0.into())]));
    let datos = Valor::mapa([
        ("title_text", Valor::from(txt("CommandWindow"))),
        ("title_text_px", NATIVA.into()),
        ("title_line_px", 9.5.into()),
        ("big_text_px", (NATIVA * 1.5).into()),
        ("exit_tooltip", con("CloseS", &[&"D"]).into()),
        ("buttons", botones.collect::<Vec<_>>().into()),
        ("target_visible", apunta.is_some().into()),
        ("target_in_range", apunta.is_some_and(|((_, _, cerca), _)| cerca).into()),
        ("target_name", apunta.map_or("", |((_, n, _), _)| n).into()),
        ("target_left", f64::from(tx.round()).into()),
        ("target_top", f64::from(ty.round()).into()),
    ]);
    if let Ok((_, mut a)) = mias.single_mut() {
        if a.datos != datos {
            a.datos = datos;
        }
        return;
    }
    commands.spawn((Ventana, ConEscape, DespawnOnExit(Fase::Mundo), Abierta { nombre: "command_window", datos }, crate::personaje::al_borde(), Tapa));
}

/// Con la bolsa abierta, L repara y S abre la tienda propia; en una tienda, L repara, y con Mayusculas, todo.
fn de_la_bolsa(teclas: Res<ButtonInput<KeyCode>>, escribe: Query<(), With<Cuadro>>, b: Res<Bolsa>, mut sucesos: MessageWriter<Suceso>, botones: Query<&crate::pantallas::Pieza>) {
    if !b.visible || !escribe.is_empty() {
        return;
    }
    let tienda = matches!(b.abierto, Some(Almacen::Tienda));
    let todo = teclas.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let que = if teclas.just_pressed(KeyCode::KeyL) {
        match (tienda, todo) {
            (true, true) => ("npc_shop", "npc_shop_repair_all_click", "btn_repair_all"),
            (true, false) => ("npc_shop", "npc_shop_repair_click", "btn_repair"),
            _ => ("my_inventory", "my_inventory_repair_click", "btn_repair"),
        }
    } else if teclas.just_pressed(KeyCode::KeyS) && !tienda {
        ("my_inventory", "my_inventory_myshop_click", "btn_myshop")
    } else {
        return;
    };
    // Si su boton no esta, es que no se puede.
    if botones.iter().any(|p| p.pantalla == que.0 && p.id == que.2) {
        sucesos.write(Suceso { pantalla: que.0, nombre: que.1.into(), argumentos: vec![] });
    }
}

/// Espacio recoge lo que haya cerca en el suelo.
fn recoger(teclas: Res<ButtonInput<KeyCode>>, escribe: Query<(), With<Cuadro>>, suelo: Query<&EnSuelo>, yo: Query<&Actor, With<Heroe>>, mut recoger: ResMut<Recoger>) {
    if !teclas.just_pressed(KeyCode::Space) || !escribe.is_empty() {
        return;
    }
    let Ok(h) = yo.single() else { return };
    let lejos = |s: &EnSuelo| crate::actores::centro(s.casilla).distance(h.pos);
    if let Some(s) = suelo.iter().filter(|s| lejos(s) < A_MANO).min_by(|a, b| lejos(a).total_cmp(&lejos(b))) {
        recoger.0 = Some(s.id);
    }
}
