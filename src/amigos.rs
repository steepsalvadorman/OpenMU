//! La lista de amigos y las cartas.

use crate::{
    charla::{Charla, Panel},
    dialogos::{Accion, Dialogos},
    guion::{Orden, decir},
    idioma::{di, frase},
    mundo::{Fase, Recibido, Red},
    pantallas::{Abierta, Suceso},
    ventanas::{ConEscape, Cuadro, Tapa},
};
use bevy::{prelude::*, text::EditableText};
use mu_red::paquetes::{envio, juego};
use mu_rml::Valor;
use std::collections::BTreeMap;

/// Lo que se puede escribir en una carta.
const LARGO: usize = 900;

#[derive(Clone, Debug)]
struct Carta {
    de: String,
    fecha: String,
    asunto: String,
    leida: bool,
    marcada: bool,
    texto: Option<String>,
}

/// La carta que se escribe.
#[derive(Clone, Debug, Default, PartialEq)]
struct Borrador {
    /// Para quien, el asunto y el texto.
    campos: [String; 3],
    enviando: bool,
}

#[derive(Resource, Default)]
pub struct Amigos {
    /// Cada amigo y el servidor en el que esta.
    lista: BTreeMap<String, u8>,
    cartas: BTreeMap<u16, Carta>,
    abierta: bool,
    pestana: u8,
    elegido: Option<String>,
    carta: Option<u16>,
    leyendo: Option<u16>,
    escribe: Option<Borrador>,
    /// No aparecer conectado ante los amigos.
    oculto: bool,
    /// El ultimo clic en una fila, para reconocer el doble.
    clic: Option<(String, f32)>,
}

#[derive(Component)]
struct Ventana;

pub struct AmigosPlugin;

impl Plugin for AmigosPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Amigos>()
            .add_systems(OnExit(Fase::Mundo), |mut a: ResMut<Amigos>| *a = Amigos::default())
            // Las cartas llegan antes que el mapa: se escucha desde que hay conexion.
            .add_systems(Update, recibir.run_if(resource_exists::<Red>))
            .add_systems(Update, (abrir, escribir, atender, ordenes, pintar.run_if(resource_changed::<Amigos>)).chain().run_if(in_state(Fase::Mundo)).run_if(resource_exists::<Red>));
    }
}

fn lugar(servidor: u8) -> String {
    match servidor {
        0xFE | 0xFF => di("desconectado", "offline").to_owned(),
        n => frase!("Servidor {}", "Server {}", u16::from(n) + 1),
    }
}

fn recibir(mut recibidos: MessageReader<Recibido>, mut a: ResMut<Amigos>, mut charla: ResMut<Charla>, mut dialogos: ResMut<Dialogos>) {
    for Recibido(m) in recibidos.read() {
        if let Some(l) = juego::MessengerInitialization::leer(m) {
            a.lista = l.friends().map(|f| (f.name(), f.server_id())).collect();
        } else if let Some(f) = juego::FriendAdded::leer(m) {
            charla.decir(frase!("{} ya está en tu lista de amigos", "{} is now in your friend list", f.friend_name()), "system");
            a.lista.insert(f.friend_name(), f.server_id());
        } else if let Some(f) = juego::FriendRequest::leer(m) {
            let quien = f.requester();
            dialogos.preguntar(
                vec![quien.clone(), di("quiere ser tu amigo", "wants to be your friend").into()],
                Accion::Enviar(envio::friend_add_response(true, &quien)),
                Accion::Enviar(envio::friend_add_response(false, &quien)),
            );
        } else if let Some(f) = juego::FriendInvitationResult::leer(m) {
            if f.success() {
                charla.decir(di("Petición de amistad enviada", "Friend request sent"), "system");
            } else {
                charla.decir(di("No se pudo pedir la amistad", "The friend request could not be sent"), "error");
            }
        } else if let Some(f) = juego::FriendDeleted::leer(m) {
            a.lista.remove(&f.friend_name());
        } else if let Some(f) = juego::FriendOnlineStateUpdate::leer(m) {
            if let Some(s) = a.lista.get_mut(&f.friend_name()) {
                *s = f.server_id();
            }
        } else if let Some(c) = juego::AddLetter::leer(m) {
            if c.state() == 2 {
                charla.decir(frase!("Carta nueva de {}", "New letter from {}", c.sender_name()), "system");
            }
            let carta = Carta { de: c.sender_name(), fecha: c.timestamp(), asunto: c.subject(), leida: c.state() == 0, marcada: false, texto: None };
            a.cartas.insert(c.letter_index(), carta);
        } else if let Some(c) = juego::OpenLetterExtended::leer(m) {
            if let Some(x) = a.cartas.get_mut(&c.letter_index()) {
                (x.texto, x.leida) = (Some(c.message()), true);
                a.leyendo = Some(c.letter_index());
            }
        } else if let Some(c) = juego::RemoveLetter::leer(m) {
            if c.request_successful() {
                let n = c.letter_index();
                // El numero es su puesto en la lista del servidor: las de detras bajan uno.
                let baja = |k: u16| if k > n { k - 1 } else { k };
                a.cartas.remove(&n);
                a.cartas = std::mem::take(&mut a.cartas).into_iter().map(|(k, c)| (baja(k), c)).collect();
                a.leyendo = a.leyendo.filter(|l| *l != n).map(baja);
                a.carta = a.carta.filter(|l| *l != n).map(baja);
            }
        } else if let Some(r) = juego::LetterSendResponse::leer(m) {
            if r.result() == 1 {
                a.escribe = None;
                charla.decir(di("Carta enviada", "Letter sent"), "system");
            } else {
                if let Some(b) = &mut a.escribe {
                    b.enviando = false;
                }
                charla.decir(match r.result() {
                    2 => di("El buzón de ese jugador está lleno", "That player's mailbox is full"),
                    3 => di("No existe ningún jugador con ese nombre", "There is no player with that name"),
                    4 => di("No puedes escribirte a ti mismo", "You cannot write to yourself"),
                    7 => di("No tienes zen para enviar la carta", "You do not have the zen to send the letter"),
                    _ => di("No se pudo enviar. Prueba otra vez", "It could not be sent. Try again"),
                }, "error");
            }
        }
    }
}

fn abrir(mut teclas: ResMut<ButtonInput<KeyCode>>, mut panel: ResMut<Panel>, foco: Res<bevy::input_focus::InputFocus>, cuadros: Query<(), With<Cuadro>>, mut a: ResMut<Amigos>) {
    let pedido = *panel == Panel::Amigos;
    if pedido {
        *panel = Panel::Ninguno;
    }
    let escribiendo = foco.get().is_some_and(|f| cuadros.contains(f));
    if pedido || (teclas.just_pressed(KeyCode::KeyF) && !escribiendo) {
        a.abierta = !a.abierta;
    }
    // Escape cierra de una en una, empezando por la de encima.
    if (a.abierta || a.leyendo.is_some() || a.escribe.is_some()) && teclas.just_pressed(KeyCode::Escape) {
        teclas.clear_just_pressed(KeyCode::Escape);
        if a.escribe.is_some() {
            a.escribe = None;
        } else if a.leyendo.is_some() {
            a.leyendo = None;
        } else {
            a.abierta = false;
        }
    }
}

/// Guarda lo que se escribe, porque al volver a montar la ventana se perderia.
fn escribir(campos: Query<(Entity, &Cuadro, &EditableText), Changed<EditableText>>, padres: Query<&ChildOf>, ventanas: Query<&Abierta, With<Ventana>>, mut a: ResMut<Amigos>) {
    for (e, c, t) in &campos {
        if padres.iter_ancestors(e).any(|p| ventanas.get(p).is_ok_and(|a| a.nombre == "letter_write"))
            && let Some(x) = a.bypass_change_detection().escribe.as_mut().and_then(|b| b.campos.get_mut(usize::from(c.orden)))
        {
            *x = t.value().into_iter().collect();
        }
    }
}

fn atender(mut sucesos: MessageReader<Suceso>, tiempo: Res<Time>, mut a: ResMut<Amigos>, mut dialogos: ResMut<Dialogos>, mut charla: ResMut<Charla>, red: Res<Red>) {
    for s in sucesos.read().filter(|s| matches!(s.pantalla, "friend_shell" | "letter_read" | "letter_write")) {
        let que = s.argumentos.first().map(ToString::to_string).unwrap_or_default();
        let valor = s.argumentos.get(1);
        let n = valor.map_or(0, |v| v.numero() as u16);
        let texto = valor.map(ToString::to_string).unwrap_or_default();
        let elegido = a.elegido.clone();
        let sin_amigo = di("Elige antes a un amigo de la lista", "Choose a friend from the list first");
        let sin_carta = di("Elige antes una carta", "Choose a letter first");
        // Un segundo clic en la misma fila la abre.
        let mut doble = |a: &mut Amigos, fila: String| {
            let ahora = tiempo.elapsed_secs();
            let si = a.clic.take().is_some_and(|(f, t)| f == fila && ahora - t < 0.45);
            a.clic = (!si).then_some((fila, ahora));
            si
        };
        match (s.pantalla, que.as_str()) {
            ("friend_shell", "close" | "minimize") => a.abierta = false,
            ("friend_shell", "tab") => a.pestana = n.min(2) as u8,
            ("friend_shell", "reject") => {
                a.oculto = !a.oculto;
                red.enviar(envio::set_friend_online_state(!a.oculto));
            }
            ("friend_shell", "friend_select") => {
                let si = doble(&mut a, texto.clone());
                a.elegido = Some(texto.clone());
                if si {
                    susurrar(&mut dialogos, texto);
                }
            }
            ("friend_shell", "add") => dialogos.pedir(di("Nombre de tu amigo:", "Your friend's name:"), |t| (!t.is_empty()).then(|| envio::friend_add_request(t))),
            ("friend_shell", "delete_friend" | "chat" | "write_friend") => match (elegido, que.as_str()) {
                (None, _) => charla.decir(sin_amigo, "error"),
                (Some(q), "delete_friend") => dialogos.preguntar(vec![q.clone(), di("¿Quitarlo de tus amigos?", "Remove from your friends?").into()], Accion::Enviar(envio::friend_delete(&q)), Accion::Nada),
                (Some(q), "chat") => susurrar(&mut dialogos, q),
                (Some(q), _) => a.escribe = Some(Borrador { campos: [q, String::new(), String::new()], ..default() }),
            },
            ("friend_shell", "letter_select") => {
                let si = doble(&mut a, n.to_string());
                a.carta = Some(n);
                if si {
                    leer(&mut a, n, &red);
                }
            }
            ("friend_shell", "check") => {
                if let Some(c) = a.cartas.get_mut(&n) {
                    c.marcada = !c.marcada;
                }
            }
            ("friend_shell", "check_all") => {
                let todas = a.cartas.values().all(|c| c.marcada);
                a.cartas.values_mut().for_each(|c| c.marcada = !todas);
            }
            ("friend_shell", "write") => a.escribe = Some(Borrador::default()),
            ("friend_shell", "read") => match a.carta {
                Some(n) => leer(&mut a, n, &red),
                None => charla.decir(sin_carta, "error"),
            },
            ("friend_shell" | "letter_read", "reply") => {
                let cual = if s.pantalla == "letter_read" { a.leyendo } else { a.carta };
                match cual.and_then(|n| a.cartas.get(&n)).map(|c| (c.de.clone(), c.asunto.clone())) {
                    Some((de, asunto)) => {
                        let asunto = if asunto.starts_with("RE: ") { asunto } else { format!("RE: {asunto}") };
                        a.escribe = Some(Borrador { campos: [de, asunto.chars().take(28).collect(), String::new()], ..default() });
                    }
                    None => charla.decir(sin_carta, "error"),
                }
            }
            ("friend_shell", "delete_mail") => {
                let mut quitar: Vec<u16> = a.cartas.iter().filter(|(_, c)| c.marcada).map(|(n, _)| *n).collect();
                if quitar.is_empty() {
                    quitar.extend(a.carta);
                }
                if quitar.is_empty() {
                    charla.decir(sin_carta, "error");
                }
                // De atras hacia delante, porque al borrar una cambia el numero de las siguientes.
                for n in quitar.into_iter().rev() {
                    red.enviar(envio::letter_delete_request(n));
                }
            }
            ("letter_read", "close" | "minimize") => a.leyendo = None,
            ("letter_read", "delete") => {
                if let Some(n) = a.leyendo {
                    red.enviar(envio::letter_delete_request(n));
                }
            }
            ("letter_read", "prev" | "next") => {
                let Some(n) = a.leyendo else { continue };
                let otra = if que == "next" { a.cartas.range(n.saturating_add(1)..).next() } else { a.cartas.range(..n).next_back() };
                if let Some(n) = otra.map(|c| *c.0) {
                    a.carta = Some(n);
                    leer(&mut a, n, &red);
                }
            }
            ("letter_write", "close" | "minimize") => a.escribe = None,
            ("letter_write", "send") => {
                let Some(b) = a.escribe.as_mut().filter(|b| !b.enviando) else { continue };
                let [para, asunto, texto] = &b.campos;
                let (para, asunto) = (para.trim(), asunto.trim());
                if para.is_empty() || asunto.is_empty() || texto.trim().is_empty() {
                    charla.decir(di("Escribe el nombre, el asunto y el texto", "Write the name, the subject and the text"), "error");
                } else {
                    let texto: String = texto.chars().take(LARGO).collect();
                    red.enviar(envio::letter_send_request(1, para, asunto, 0, 0, texto.len() as u16, &texto));
                    b.enviando = true;
                }
            }
            _ => {}
        }
    }
}

/// Hablar con un amigo es susurrarle: le llega aunque este en otro servidor.
fn susurrar(dialogos: &mut Dialogos, quien: String) {
    dialogos.pedir(di("Mensaje para tu amigo:", "Message for your friend:"), move |t| (!t.is_empty()).then(|| envio::whisper_message(&quien, t)));
}

fn leer(a: &mut Amigos, n: u16, red: &Red) {
    match a.cartas.get(&n).map(|c| c.texto.is_some()) {
        Some(true) => a.leyendo = Some(n),
        Some(false) => red.enviar(envio::letter_read_request(n)),
        None => {}
    }
}

fn pintar(mut commands: Commands, a: Res<Amigos>, viejas: Query<(Entity, &Abierta), With<Ventana>>) {
    let mut quiero: Vec<(&'static str, Valor)> = vec![];
    if a.abierta {
        let amigos = a.lista.iter().map(|(n, s)| Valor::mapa([("name", Valor::from(n.as_str())), ("server_label", lugar(*s).into())]));
        // Las ultimas, primero.
        let cartas = a.cartas.iter().rev().map(|(n, c)| {
            Valor::mapa([
                ("id", Valor::from(u32::from(*n))),
                ("sender", c.de.as_str().into()),
                ("date", c.fecha.split_whitespace().next().unwrap_or_default().into()),
                ("title", c.asunto.as_str().into()),
                ("read", c.leida.into()),
                ("checked", c.marcada.into()),
            ])
        });
        quiero.push(("friend_shell", Valor::mapa([
            ("has_title", Valor::from(true)),
            ("positioned", true.into()),
            ("root_x", 0.0.into()),
            ("root_y", 0.0.into()),
            ("title", di("Amigos", "Friends").into()),
            ("active_tab", u32::from(a.pestana).into()),
            ("friends_label", di("Amigos", "Friends").into()),
            ("mail_label", di("Cartas", "Mail").into()),
            ("windows_label", "".into()),
            ("reject_label", di("Oculto", "Hidden").into()),
            ("reject_chat", a.oculto.into()),
            ("name_label", di("Nombre", "Name").into()),
            ("server_label", di("Lugar", "Place").into()),
            ("friends", amigos.collect::<Vec<_>>().into()),
            ("selected_friend", a.elegido.as_deref().unwrap_or_default().into()),
            ("add_label", di("Añadir", "Add").into()),
            ("delete_friend_label", di("Quitar", "Remove").into()),
            ("chat_label", di("Hablar", "Talk").into()),
            ("write_label", di("Escribir", "Write").into()),
            ("sender_label", di("De", "From").into()),
            ("date_label", di("Fecha", "Date").into()),
            ("title_label", di("Asunto", "Subject").into()),
            ("read_label", di("Leer", "Read").into()),
            ("reply_label", di("Responder", "Reply").into()),
            ("delete_label", di("Borrar", "Delete").into()),
            ("letters", cartas.collect::<Vec<_>>().into()),
            ("selected_letter", a.carta.map_or(Valor::Nulo, |n| u32::from(n).into())),
            ("check_all", (!a.cartas.is_empty() && a.cartas.values().all(|c| c.marcada)).into()),
            ("windows", vec![].into()),
        ])));
    }
    if let Some(c) = a.leyendo.and_then(|n| a.cartas.get(&n)) {
        let lineas = c.texto.iter().flat_map(|t| t.lines()).map(|l| Valor::mapa([("text", if l.is_empty() { "\u{a0}" } else { l })]));
        quiero.push(("letter_read", Valor::mapa([
            ("has_title", Valor::from(true)),
            ("positioned", true.into()),
            ("root_x", 0.0.into()),
            ("root_y", 0.0.into()),
            ("title", c.asunto.as_str().into()),
            ("header", frase!("De {}, {}", "From {}, {}", c.de, c.fecha).into()),
            ("lines", lineas.collect::<Vec<_>>().into()),
            ("reply_label", di("Responder", "Reply").into()),
            ("delete_label", di("Borrar", "Delete").into()),
            ("prev_label", di("Anterior", "Previous").into()),
            ("next_label", di("Siguiente", "Next").into()),
            ("close_label", di("Cerrar", "Close").into()),
        ])));
    }
    if let Some(b) = &a.escribe {
        let [para, asunto, texto] = &b.campos;
        quiero.push(("letter_write", Valor::mapa([
            ("has_title", Valor::from(true)),
            ("positioned", true.into()),
            ("root_x", 0.0.into()),
            ("root_y", 0.0.into()),
            ("title", di("Escribir una carta", "Write a letter").into()),
            ("receiver_label", di("Para", "To").into()),
            ("subject_label", di("Asunto", "Subject").into()),
            ("mailto", para.as_str().into()),
            ("subject", asunto.as_str().into()),
            ("body", texto.as_str().into()),
            ("sending", b.enviando.into()),
            ("send_label", di("Enviar", "Send").into()),
            ("close_label", di("Cerrar", "Close").into()),
        ])));
    }
    // Una ventana que no cambia se queda como esta: asi no se pierde el cursor de lo que se escribe.
    for (e, v) in &viejas {
        match quiero.iter().position(|q| q.0 == v.nombre && q.1 == v.datos) {
            Some(i) => _ = quiero.remove(i),
            None => commands.entity(e).try_despawn(),
        }
    }
    for (nombre, datos) in quiero {
        // El hueco mide lo que la ventana, para que un clic en ella no llegue al mundo.
        let (z, [x, y, w, h]) = match nombre {
            "friend_shell" => (5, [170.0, 90.0, 300.0, 212.0]),
            "letter_read" => (6, [135.0, 70.0, 370.0, 250.0]),
            _ => (7, [135.0, 70.0, 370.0, 272.0]),
        };
        commands.spawn((
            Ventana,
            ConEscape,
            DespawnOnExit(Fase::Mundo),
            Abierta { nombre, datos },
            Node { position_type: PositionType::Absolute, left: px(x), top: px(y), width: px(w), height: px(h), ..default() },
            GlobalZIndex(z),
            Tapa,
        ));
    }
}

/// `amigos` cuenta lo que se sabe; `carta nombre,asunto,texto` prepara una.
fn ordenes(mut recibidas: MessageReader<Orden>, mut a: ResMut<Amigos>, red: Res<Red>) {
    for o in recibidas.read() {
        match o.nombre.as_str() {
            "amigos" => decir(&serde_json::json!({"amigos": a.lista, "cartas": a.cartas.iter().map(|(n, c)| format!("{n}: {c:?}")).collect::<Vec<_>>()})),
            "amistad" => red.enviar(envio::friend_add_request(o.resto.trim())),
            "carta" => {
                let mut p = o.resto.splitn(3, ',').map(|t| t.trim().to_owned());
                let campos = std::array::from_fn(|_| p.next().unwrap_or_default());
                a.escribe = Some(Borrador { campos, enviando: false });
            }
            _ => {}
        }
    }
}
