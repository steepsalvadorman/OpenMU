//! El party: invitar, aceptar, ver a los demas y salir.

use crate::idioma::di;
use crate::{
    actores::{Actor, Jugador},
    charla::{Charla, Panel},
    combate::bajo_el_raton,
    dialogos::{Accion, Dialogos},
    guion::{Orden, decir},
    mapas::Lugares,
    mundo::{Fase, Recibido, Red},
    pantallas::{Abierta, Suceso},
};
use bevy::{prelude::*, window::PrimaryWindow};
use mu_red::paquetes::{envio, juego};
use mu_rml::Valor;

/// Largo de la barra de vida de cada tarjeta, en la medida del original.
const BARRA: f64 = 69.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Miembro {
    pub nombre: String,
    indice: u8,
    mapa: u8,
    casilla: (u8, u8),
    vida: (u32, u32),
    /// La vida en decimas, que llega mas a menudo.
    paso: u8,
}

/// Los miembros del party; el primero manda. Vacio si no hay.
#[derive(Resource, Default)]
pub struct Grupo(pub Vec<Miembro>);

/// `/party` y `/trade`: se dirigen a quien este bajo el raton.
#[derive(Message, Clone, Copy)]
pub enum Invitar {
    Party,
    Comercio,
    Gremio,
}

impl Invitar {
    /// La invitacion que pide una linea del chat.
    pub fn de(linea: &str) -> Option<Self> {
        match linea.trim().to_lowercase().as_str() {
            "/party" => Some(Self::Party),
            "/trade" => Some(Self::Comercio),
            "/guild" => Some(Self::Gremio),
            _ => None,
        }
    }

    fn mensaje(self, id: u16) -> Vec<u8> {
        match self {
            Self::Party => envio::party_invite_request(id),
            Self::Comercio => envio::trade_request(id),
            Self::Gremio => envio::guild_join_request(id),
        }
    }
}

#[derive(Component)]
struct Tarjetas;

pub struct ComunidadPlugin;

impl Plugin for ComunidadPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Grupo>()
            .add_message::<Invitar>()
            // El servidor guarda el party de quien se reconecta, pero solo lo cuenta si se le pregunta.
            .add_systems(OnEnter(Fase::Mundo), |red: Option<Res<Red>>| {
                if let Some(r) = red {
                    r.enviar(envio::party_list_request());
                }
            })
            .add_systems(OnExit(Fase::Mundo), |mut g: ResMut<Grupo>| g.0.clear())
            .add_systems(Update, (recibir, invitar, atender, tarjetas, ordenes).chain().run_if(resource_exists::<Red>).run_if(in_state(Fase::Mundo)));
    }
}

fn motivo(r: u8) -> &'static str {
    match r {
        1 => di("Rechazaron tu invitación", "Your invitation was refused"),
        2 => di("El party está lleno", "The party is full"),
        3 => di("Ese jugador ya no está en el juego", "That player is no longer in the game"),
        4 => di("Ese jugador ya está en otro party", "That player is already in another party"),
        5 => di("Saliste del party", "You left the party"),
        6 => di("No puedes hacer party con la otra facción", "You cannot party with the other faction"),
        7 | 8 => di("Aquí no se puede hacer party", "You cannot party here"),
        _ => di("No se pudo crear el party", "The party could not be created"),
    }
}

fn recibir(mut recibidos: MessageReader<Recibido>, mut grupo: ResMut<Grupo>, mut charla: ResMut<Charla>, mut dialogos: ResMut<Dialogos>, red: Res<Red>, jugadores: Query<&Jugador>) {
    for Recibido(m) in recibidos.read() {
        if let Some(p) = juego::PartyRequest::leer(m) {
            let id = p.requester_id() & 0x7FFF;
            let quien = red.actor(id).and_then(|e| jugadores.get(e).ok()).map_or_else(|| di("Un jugador", "A player").to_owned(), |j| j.nombre.clone());
            dialogos.preguntar(
                vec![quien, di("te invita a su party", "invites you to a party").into()],
                Accion::Enviar(envio::party_invite_response(true, p.requester_id())),
                Accion::Enviar(envio::party_invite_response(false, p.requester_id())),
            );
        } else if let Some(r) = juego::PartyRequestResult::leer(m) {
            charla.decir(motivo(r.result()), "error");
        } else if let Some(l) = juego::PartyList::leer(m) {
            let paso = |vida: u32, tope: u32| (u64::from(vida) * 10).div_ceil(u64::from(tope.max(1))).min(10) as u8;
            let nuevos: Vec<_> = l
                .members()
                .map(|x| Miembro {
                    nombre: x.name(),
                    indice: x.index(),
                    mapa: x.map_id(),
                    casilla: (x.position_x(), x.position_y()),
                    vida: (x.current_health(), x.maximum_health()),
                    paso: paso(x.current_health(), x.maximum_health()),
                })
                .collect();
            if grupo.0 != nuevos {
                grupo.0 = nuevos;
            }
        } else if juego::RemovePartyMember::leer(m).is_some() {
            grupo.0.clear();
            charla.decir(motivo(5), "error");
        } else if let Some(h) = juego::PartyHealthUpdate::leer(m) {
            for (i, x) in h.members().enumerate() {
                if grupo.0.get(i).is_some_and(|g| g.paso != x.value().min(10))
                    && let Some(g) = grupo.0.get_mut(i)
                {
                    g.paso = x.value().min(10);
                }
            }
        }
    }
}

fn invitar(
    mut pedidos: MessageReader<Invitar>,
    ventana: Single<&Window, With<PrimaryWindow>>,
    camara: Single<(&Camera, &GlobalTransform), With<crate::camara::CamaraMapa>>,
    jugadores: Query<(&Actor, &GlobalTransform), With<Jugador>>,
    mut charla: ResMut<Charla>,
    red: Res<Red>,
) {
    let Some(pedido) = pedidos.read().last() else { return };
    let otros = jugadores.iter().filter(|(a, _)| a.id != red.yo());
    match bajo_el_raton(&ventana, *camara, otros) {
        Some(id) => red.enviar(pedido.mensaje(id)),
        None => charla.decir(di("Pon el ratón sobre un jugador", "Place the mouse over a player"), "error"),
    }
}

fn atender(mut sucesos: MessageReader<Suceso>, mut panel: ResMut<Panel>, red: Res<Red>, grupo: Res<Grupo>) {
    for s in sucesos.read() {
        match (s.pantalla, s.nombre.as_str()) {
            ("party_info", "window_close") => *panel = Panel::Ninguno,
            ("party_info", "party_kick_member") | ("party_list", "party_leave") => {
                if let Some(m) = s.argumentos.first().and_then(|a| grupo.0.get(a.numero() as usize)) {
                    red.enviar(envio::party_player_kick_request(m.indice));
                }
            }
            _ => {}
        }
    }
}

/// Las tarjetas de los miembros, arriba a la derecha.
fn tarjetas(mut commands: Commands, grupo: Res<Grupo>, red: Res<Red>, jugadores: Query<&Jugador>, mut hay: Query<(Entity, &mut Abierta), With<Tarjetas>>, panel: Res<Panel>, bolsa: Res<crate::bolsa::Bolsa>, ventana: Single<&Window, With<PrimaryWindow>>, escala: Res<UiScale>) {
    if grupo.0.is_empty() {
        for (e, _) in &hay {
            commands.entity(e).try_despawn();
        }
        return;
    }
    let yo = red.elegido().map_or("", |e| e.nombre.as_str());
    let cartas = grupo.0.iter().enumerate().map(|(i, m)| {
        let cerca = m.nombre == yo || jugadores.iter().any(|j| j.nombre == m.nombre);
        Valor::mapa([
            ("index", Valor::from(i as u32)),
            ("name", m.nombre.as_str().into()),
            ("name_text_px", Valor::Numero(8.0)),
            ("leader", (i == 0).into()),
            ("absent", (!cerca).into()),
            ("defense_buff", false.into()),
            ("selected", false.into()),
            ("show_leave", (m.nombre == yo || grupo.0.first().is_some_and(|l| l.nombre == yo)).into()),
            ("health_length", (f64::from(m.paso) / 10.0 * BARRA).into()),
        ])
    });
    // Quedan a la izquierda de las ventanas abiertas.
    let abiertas = [bolsa.visible, bolsa.abierto.is_some(), matches!(*panel, Panel::Party | Panel::Personaje | Panel::Gremio | Panel::Misiones)].into_iter().filter(|a| *a).count();
    let derecha = ventana.width() / escala.0 - 190.0 * abiertas as f32;
    let datos = Valor::mapa([
        ("cards", Valor::from(cartas.collect::<Vec<_>>())),
        ("--world-right", format!("{derecha}px").into()),
        ("--workspace-top", "0px".into()),
        ("--workspace-bottom", "430px".into()),
    ]);
    if let Ok((_, mut a)) = hay.single_mut() {
        if a.datos != datos {
            a.datos = datos;
        }
        return;
    }
    commands.spawn((
        Tarjetas,
        DespawnOnExit(Fase::Mundo),
        Abierta { nombre: "party_list", datos },
        Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: percent(100), height: percent(100), ..default() },
        Pickable::IGNORE,
    ));
}

/// Los datos de la ventana del party.
pub fn ventana(g: &Grupo, lugares: &Lugares, yo: &str) -> Valor {
    let ayuda = [di("Escribe /party con el ratón", "Type /party with the mouse"), di("sobre el jugador con quien", "over the player you want"), di("quieras hacer party.", "to party with."), di("Con un party se reparte la", "A party shares experience"), di("experiencia según el nivel", "according to the level"), di("de cada miembro.", "of each member.")];
    let filas = g.0.iter().enumerate().map(|(i, m)| {
        let (hay, tope) = m.vida;
        let lugar = lugares.todos.iter().find(|l| l.mapas.contains(&m.mapa)).map_or("", |l| l.nombre.as_str());
        Valor::mapa([
            ("index", Valor::from(i as u32)),
            ("name", m.nombre.as_str().into()),
            ("map_text", lugar.into()),
            ("coord_text", format!("({}, {})", m.casilla.0, m.casilla.1).into()),
            ("hp_percent", (f64::from(hay) * 100.0 / f64::from(tope.max(1))).into()),
            ("hp_text", format!("{hay} / {tope}").into()),
            ("is_leader", (i == 0).into()),
            ("show_kick", (m.nombre == yo || g.0.first().is_some_and(|l| l.nombre == yo)).into()),
        ])
    });
    Valor::mapa([
        ("text_px", Valor::Numero(crate::ventanas::NATIVA)),
        ("window_title", "Party".into()),
        ("exit_tooltip", di("Cerrar (P)", "Close (P)").into()),
        ("has_party", (!g.0.is_empty()).into()),
        ("empty_state_lines", ayuda.map(|t| Valor::mapa([("text", t)])).to_vec().into()),
        ("members", filas.collect::<Vec<_>>().into()),
    ])
}

/// `invitar nombre`, `expulsar indice` y `party`, para las pruebas.
fn ordenes(mut recibidas: MessageReader<Orden>, red: Res<Red>, grupo: Res<Grupo>, jugadores: Query<(&Actor, &Jugador)>) {
    for o in recibidas.read() {
        match o.nombre.as_str() {
            "invitar" | "comerciar" | "ingresar" => match jugadores.iter().find(|(_, j)| j.nombre == o.resto.trim()) {
                Some((a, _)) => {
                    let que = match o.nombre.as_str() {
                        "invitar" => Invitar::Party,
                        "comerciar" => Invitar::Comercio,
                        _ => Invitar::Gremio,
                    };
                    red.enviar(que.mensaje(a.id));
                }
                None => warn!("No se ve a {}", o.resto),
            },
            "expulsar" => red.enviar(envio::party_player_kick_request(o.resto.trim().parse().unwrap_or_default())),
            "party" => decir(&serde_json::json!({"party": grupo.0.iter().map(|m| format!("{} {}/{} {}", m.nombre, m.vida.0, m.vida.1, m.paso)).collect::<Vec<_>>()})),
            _ => {}
        }
    }
}
