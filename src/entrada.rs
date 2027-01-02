//! Las pantallas de antes del mundo, con sus ventanas originales: los servidores, la cuenta y los personajes.

mod creditos;
mod mensaje;
mod personajes;
mod retrato;

use crate::idioma::{codigo, txt};
use crate::{
    ajustes::{self, Ajustes},
    guion::Orden,
    iconos::Dibujo,
    mapas::Terreno,
    mundo::{Automatico, Conectando, Fase, Noticia, PedirEntrada, Servidor, motivo},
    pantallas::{Abierta, PIXEL, Suceso},
    ventanas::Cuadro,
    volver::Volver,
};
use bevy::{input_focus::{FocusCause, InputFocus}, prelude::*, text::EditableText};
use mensaje::{Botones, Contestado, MenuEscena, Mensaje, Uno, Vuelve};
use mu_datos::servidores::{Color as Tono, POR_GRUPO, Servidores, cabe};
use mu_rml::Valor;
use std::sync::{Mutex, mpsc::{Receiver, TryRecvError, channel}};

/// Los planos de las ventanas: los mensajes van sobre todo lo demas.
const PLANO_MENU: i32 = 20;
const PLANO_MENSAJE: i32 = 30;
/// Lo que tarda el logotipo en verse del todo: una centesima y media en cada fotograma del original.
const LOGO: f32 = 0.02 * 25.0;

pub struct EntradaPlugin;

impl Plugin for EntradaPlugin {
    fn build(&self, app: &mut App) {
        let datos = &app.world().resource::<crate::Datos>().0;
        let nombres = Servidores::cargar(datos).unwrap_or_else(|e| {
            warn!("{e}");
            Servidores::default()
        });
        app.insert_resource(Nombres(nombres))
            .init_resource::<Portal>()
            .add_plugins((mensaje::MensajePlugin, personajes::PersonajesPlugin, retrato::RetratoPlugin, creditos::CreditosPlugin))
            .add_systems(OnEnter(Fase::Entrada), empezar)
            .add_systems(OnExit(Fase::Entrada), |mut commands: Commands| commands.remove_resource::<Pregunta>())
            .add_systems(
                Update,
                (preguntar, leer_noticias, contestar, pulsar, ordenes, escribir, pintar, enfocar, encender_logo)
                    .chain()
                    .run_if(in_state(Fase::Entrada))
                    .run_if(not(resource_exists::<Volver>)),
            );
    }
}

/// Como se llaman los servidores.
#[derive(Resource)]
struct Nombres(Servidores);

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
enum Paso {
    #[default]
    Servidores,
    Cuenta,
    /// Esperando la respuesta del servidor.
    Entrando,
}

/// Lo que se lleva elegido y escrito en la entrada.
#[derive(Resource, Default)]
struct Portal {
    paso: Paso,
    /// Los servidores que hay y su ocupacion.
    lista: Vec<(u16, u8)>,
    grupo: Option<u16>,
    usuario: String,
    clave: String,
    recordar: bool,
    guardar: bool,
    /// En que cuadro se empieza a escribir.
    en_la_clave: bool,
}

/// La lista de servidores que se ha pedido.
#[derive(Resource)]
struct Pregunta(Mutex<Receiver<Option<Vec<(u16, u8)>>>>);

/// Las ventanas de la entrada, menos la que se elige en cada paso.
#[derive(Component)]
struct Fondo;

/// La lista de servidores o la cuenta.
#[derive(Component)]
struct DelPaso;

/// El logotipo y su resplandor, que aparecen poco a poco; lo que se retrasa cada uno.
#[derive(Component)]
struct Logo(f32);

/// Un nodo que ocupa toda la pantalla.
fn entera() -> Node {
    Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }
}

fn empezar(mut commands: Commands, mut portal: ResMut<Portal>, mut mensaje: ResMut<Mensaje>, ajustes: Res<Ajustes>, auto: Res<Automatico>) {
    let clave = ajustes.recordar.then(ajustes::leer_clave).flatten();
    *portal = Portal {
        paso: if auto.cuenta.is_some() { Paso::Entrando } else { Paso::Servidores },
        usuario: if ajustes.recordar { ajustes.cuenta.clone() } else { String::new() },
        recordar: ajustes.recordar,
        guardar: clave.is_some(),
        clave: clave.unwrap_or_default(),
        ..default()
    };
    // Un aviso del mundo, como el de un corte, se queda.
    if mensaje.0.as_ref().is_some_and(|m| m.vuelve != Vuelve::Corte) {
        mensaje.0 = None;
    }
    commands.remove_resource::<Pregunta>();
}

/// Pide la lista de servidores al entrar y cada vez que se elige un grupo.
fn preguntar(mut commands: Commands, mut portal: ResMut<Portal>, pregunta: Option<Res<Pregunta>>, servidor: Res<Servidor>, mut mensaje: ResMut<Mensaje>) {
    let Some(p) = pregunta else {
        if portal.paso == Paso::Servidores && portal.lista.is_empty() && mensaje.0.is_none() {
            pedir_lista(&mut commands, &servidor);
        }
        return;
    };
    let Ok(r) = p.0.lock().map(|p| p.try_recv()) else { return };
    match r {
        Err(TryRecvError::Empty) => return,
        Ok(Some(l)) => {
            if portal.lista != l {
                portal.lista = l;
            }
        }
        Ok(None) | Err(TryRecvError::Disconnected) => {
            // Con una lista ya en pantalla, que no responda esta vez no se cuenta.
            if portal.lista.is_empty() {
                mensaje.0 = Some(Uno::nuevo(txt("YouAreDisconnectedFromTheServer"), Botones::Otra, Vuelve::Servidores));
            }
        }
    }
    commands.remove_resource::<Pregunta>();
}

fn pedir_lista(commands: &mut Commands, servidor: &Servidor) {
    let (envia, recibe) = channel();
    let (direccion, puerto) = (servidor.direccion.clone(), servidor.puerto);
    // Espera a la red: va en su propio hilo.
    let hilo = std::thread::Builder::new().name("red: servidores".into()).spawn(move || {
        let _ = envia.send(mu_red::sesion::servidores(&direccion, puerto).inspect_err(|e| warn!("Sin lista de servidores: {e}")).ok());
    });
    if let Err(e) = hilo {
        warn!("Sin lista de servidores: {e}");
    }
    commands.insert_resource(Pregunta(Mutex::new(recibe)));
}

/// Lo que responde el servidor a la cuenta.
fn leer_noticias(mut noticias: MessageReader<Noticia>, mut portal: ResMut<Portal>, mut mensaje: ResMut<Mensaje>) {
    for n in noticias.read() {
        let (texto, vuelve) = match n {
            // Tras tres intentos el servidor corta: se vuelve a la lista.
            Noticia::Cuenta(8) => (motivo(8), Vuelve::Servidores),
            Noticia::Cuenta(0) => (motivo(0), Vuelve::Clave),
            Noticia::Cuenta(r) => (motivo(*r), Vuelve::Cuenta),
            Noticia::SinServidor => (txt("YouAreDisconnectedFromTheServer"), Vuelve::Servidores),
            Noticia::Corte => (txt("YouAreDisconnectedFromTheServer"), Vuelve::Corte),
            Noticia::Creado | Noticia::NoCreado | Noticia::Borrado(_) => continue,
        };
        portal.paso = if vuelve == Vuelve::Corte { Paso::Servidores } else { Paso::Entrando };
        mensaje.0 = Some(Uno::nuevo(texto, Botones::Vale, vuelve));
    }
}

/// Lo que sigue a cerrar un mensaje.
fn contestar(mut contestados: MessageReader<Contestado>, mut portal: ResMut<Portal>, mut salir: MessageWriter<AppExit>) {
    for c in contestados.read() {
        match c.vuelve {
            Vuelve::Servidores if !c.si => {
                salir.write(AppExit::Success);
            }
            Vuelve::Servidores | Vuelve::Corte => {
                portal.paso = Paso::Servidores;
                portal.lista.clear();
            }
            Vuelve::Cuenta | Vuelve::Clave => {
                portal.paso = Paso::Cuenta;
                portal.en_la_clave = c.vuelve == Vuelve::Clave;
            }
            _ => {}
        }
    }
}

fn pulsar(
    mut commands: Commands,
    teclas: Res<ButtonInput<KeyCode>>,
    mut sucesos: MessageReader<Suceso>,
    mut portal: ResMut<Portal>,
    mut mensaje: ResMut<Mensaje>,
    mut menu: ResMut<MenuEscena>,
    mut servidor: ResMut<Servidor>,
    (conectando, datos): (Option<Res<Conectando>>, Res<crate::Datos>),
    mut pedir: MessageWriter<PedirEntrada>,
    mut ajustes: ResMut<Ajustes>,
) {
    // El Enter que cierra un mensaje no es tambien el que envia la cuenta.
    let tapada = mensaje.0.is_some() || mensaje.is_changed() || menu.0;
    let mut envia = teclas.just_pressed(KeyCode::Enter) && !tapada && portal.paso == Paso::Cuenta;
    let numero = |s: &Suceso| s.argumentos.first().map(Valor::numero).unwrap_or(-1.0);
    for s in sucesos.read() {
        match (s.pantalla, s.nombre.as_str()) {
            ("login", "login_ok_click") => envia = true,
            ("login", "login_cancel_click") => {
                portal.paso = Paso::Servidores;
                portal.lista.clear();
            }
            ("login", "login_toggle_remember_me") => {
                portal.recordar = !portal.recordar;
                // Dejar de recordar olvida tambien lo que ya se habia guardado.
                portal.guardar &= portal.recordar;
            }
            ("login", "login_toggle_save_password") => {
                portal.guardar = !portal.guardar;
                portal.recordar |= portal.guardar;
            }
            ("login_main", "btn_menu") => menu.0 = true,
            ("login_main", "btn_credit") => creditos::abrir(&mut commands, &datos.0),
            ("server_select", "serversel_select_group") => {
                portal.grupo = Some(numero(s) as u16);
                pedir_lista(&mut commands, &servidor);
            }
            ("server_select", "serversel_select_server") => {
                let Some((n, ocupa)) = portal.lista.iter().find(|(n, _)| f64::from(*n) == numero(s)).copied() else { continue };
                if cabe(ocupa) {
                    servidor.numero = Some(n);
                    portal.paso = Paso::Cuenta;
                    portal.en_la_clave = !portal.usuario.is_empty();
                } else {
                    mensaje.0 = Some(Uno::nuevo(txt("TheServerIsFull"), Botones::Vale, Vuelve::Nada));
                }
            }
            _ => {}
        }
    }
    if !envia || conectando.is_some() {
        return;
    }
    let (usuario, clave) = (portal.usuario.trim().to_owned(), portal.clave.clone());
    let falta = if usuario.is_empty() { Some(("EnterYourAccount", Vuelve::Cuenta)) } else { clave.is_empty().then_some(("EnterYourPassword", Vuelve::Clave)) };
    portal.paso = Paso::Entrando;
    if let Some((que, vuelve)) = falta {
        mensaje.0 = Some(Uno::nuevo(txt(que), Botones::Vale, vuelve));
        return;
    }
    let cuenta = if portal.recordar { usuario.clone() } else { String::new() };
    if (ajustes.recordar, &ajustes.cuenta) != (portal.recordar, &cuenta) {
        (ajustes.recordar, ajustes.cuenta) = (portal.recordar, cuenta);
    }
    ajustes::guardar_clave(portal.guardar.then_some(clave.as_str()));
    pedir.write(PedirEntrada { usuario, clave });
}

/// `servidor n` elige el servidor de ese numero sin tocar la lista.
fn ordenes(mut recibidas: MessageReader<Orden>, mut servidor: ResMut<Servidor>, mut portal: ResMut<Portal>) {
    for o in recibidas.read().filter(|o| o.nombre == "servidor") {
        servidor.numero = o.resto.trim().parse().ok();
        portal.paso = Paso::Cuenta;
    }
}

/// Lo que se escribe se guarda aqui: las ventanas se montan de nuevo al cambiar.
fn escribir(campos: Query<(&Cuadro, &EditableText, &ChildOf), Changed<EditableText>>, padres: Query<&ChildOf>, ventanas: Query<&Abierta, With<DelPaso>>, mut portal: ResMut<Portal>) {
    for (c, t, p) in &campos {
        if !padres.iter_ancestors(p.parent()).chain([p.parent()]).any(|e| ventanas.get(e).is_ok_and(|v| v.nombre == "login")) {
            continue;
        }
        let v: String = t.value().into_iter().collect();
        let portal = portal.bypass_change_detection();
        *(if c.orden == 0 { &mut portal.usuario } else { &mut portal.clave }) = v;
    }
}

fn pintar(
    mut commands: Commands,
    (portal, nombres, servidor): (Res<Portal>, Res<Nombres>, Res<Servidor>),
    (terreno, servir): (Option<Res<Terreno>>, Res<AssetServer>),
    (fondo, del_paso): (Query<(), With<Fondo>>, Query<Entity, With<DelPaso>>),
    (mut dibujos, ajustes): (ResMut<Assets<Dibujo>>, Res<Ajustes>),
    mut antes: Local<bool>,
) {
    // Hasta que se ve el escenario no hay nada que tocar.
    let listo = terreno.is_some();
    if listo && fondo.is_empty() {
        pintar_fondo(&mut commands, &servir, &mut dibujos);
    }
    if !(portal.is_changed() || servidor.is_changed() || ajustes.is_changed() || *antes != listo) {
        return;
    }
    *antes = listo;
    for e in &del_paso {
        commands.entity(e).try_despawn();
    }
    if !listo {
        return;
    }
    match portal.paso {
        Paso::Servidores => {
            commands.spawn((DespawnOnExit(Fase::Entrada), DelPaso, Abierta { nombre: "server_select", datos: datos_servidores(&portal, &nombres.0) }, entera(), Pickable::IGNORE));
        }
        Paso::Cuenta => {
            // El panel original mide 329 por 245 pixeles; el juego lo baja a dos tercios del hueco.
            let (ancho, alto) = (329.0 * PIXEL, 245.0 * PIXEL);
            let nodo = Node { position_type: PositionType::Absolute, left: px((640.0 - ancho) / 2.0), top: px((480.0 - alto) * 2.0 / 3.0), width: px(ancho), height: px(alto), ..default() };
            commands.spawn((DespawnOnExit(Fase::Entrada), DelPaso, Abierta { nombre: "login", datos: datos_cuenta(&portal, &nombres.0, servidor.numero.unwrap_or_default()) }, nodo));
        }
        Paso::Entrando => {}
    }
}

/// El logotipo, las lineas de abajo y los botones del menu y de los creditos.
fn pintar_fondo(commands: &mut Commands, servir: &AssetServer, dibujos: &mut Assets<Dibujo>) {
    let lineas = Valor::mapa([
        ("logo_visible", Valor::from(false)),
        ("font_scale", 1.0.into()),
        ("text_px", 8.125.into()),
        ("line_height_px", 9.5.into()),
        ("copyright", txt("CCopyright2001Webzen").into()),
        ("rights", txt("AllRightsReserved").into()),
        ("version", crate::idioma::con("VerS", &[&env!("CARGO_PKG_VERSION")]).into()),
    ]);
    commands.spawn((DespawnOnExit(Fase::Entrada), Fondo, Abierta { nombre: "login_scene", datos: lineas }, entera(), Pickable::IGNORE));
    let sitio = || Node { position_type: PositionType::Absolute, left: percent(34), top: percent(5.2083), width: percent(32), height: percent(21.3333), ..default() };
    let luz = dibujos.add(Dibujo::luz(servir.load("Logo/MU-logo_g.jpg"), [0.0; 3]));
    commands.spawn((DespawnOnExit(Fase::Entrada), Fondo, Logo(0.3), MaterialNode(luz), sitio(), Pickable::IGNORE));
    commands.spawn((DespawnOnExit(Fase::Entrada), Fondo, Logo(0.0), ImageNode { color: Color::NONE, image_mode: NodeImageMode::Stretch, ..ImageNode::new(servir.load("Logo/MU-logo.png")) }, sitio(), Pickable::IGNORE));
    // A 30 pixeles de los lados, y 11 por encima de la linea de la barra.
    let margen = 30.0 * PIXEL;
    let nodo = Node { position_type: PositionType::Absolute, left: px(margen), right: px(margen), top: px(567.0 / 600.0 * 480.0 - 41.0 * PIXEL), height: px(30.0 * PIXEL), ..default() };
    commands.spawn((DespawnOnExit(Fase::Entrada), Fondo, Abierta { nombre: "login_main", datos: Valor::mapa([("llena", true)]) }, nodo, Pickable::IGNORE));
}

fn encender_logo(tiempo: Res<Time>, portada: Query<(), With<crate::carga::Lamina>>, mut logos: Query<(&Logo, Option<&mut ImageNode>, Option<&MaterialNode<Dibujo>>)>, mut dibujos: ResMut<Assets<Dibujo>>, mut luz: Local<f32>) {
    if logos.is_empty() {
        *luz = 0.0;
        return;
    }
    if *luz > 1.4 || !portada.is_empty() {
        return;
    }
    *luz += tiempo.delta_secs() * LOGO;
    for (l, imagen, dibujo) in &mut logos {
        let v = (*luz - l.0).clamp(0.0, 1.0);
        if let Some(mut i) = imagen {
            i.color = Color::srgba(v, v, v, v);
        }
        if let Some(mut d) = dibujo.and_then(|d| dibujos.get_mut(&d.0)) {
            d.iluminar([v; 3]);
        }
    }
}

fn datos_servidores(portal: &Portal, nombres: &Servidores) -> Valor {
    let mut grupos: Vec<u16> = portal.lista.iter().map(|(n, _)| n / POR_GRUPO).collect();
    grupos.dedup();
    let de_grupo = |g: &u16| Valor::mapa([("label", Valor::from(nombres.grupo(g * POR_GRUPO))), ("btn_pos", f64::from(*g).into()), ("checked", (portal.grupo == Some(*g)).into())]);
    let tono = |c: Tono| Valor::mapa([("gray", Valor::from(c == Tono::Gris)), ("orange", (c == Tono::Naranja).into()), ("silver", (c == Tono::Plata).into()), ("style", "".into())]);
    let suyos = || portal.lista.iter().filter(|(n, _)| Some(n / POR_GRUPO) == portal.grupo);
    let de_servidor = |(n, ocupa): &(u16, u8)| {
        let carga = nombres.carga(*ocupa, codigo());
        Valor::mapa([
            ("label", Valor::from(nombres.nombre(*n, codigo()))),
            ("index", f64::from(*n).into()),
            ("color", tono(nombres.color(*n))),
            ("load_text", carga.into()),
            ("load_bold", true.into()),
            ("load_color", Valor::mapa([("style", "#FF5A5A")])),
            ("segments", tramos(*ocupa)),
            // Los que quedan debajo de ese texto se apagan.
            ("text_from", if cabe(*ocupa) { 0.0 } else { 3.0 }.into()),
            ("text_to", if cabe(*ocupa) { 0.0 } else { 7.0 }.into()),
        ])
    };
    Valor::mapa([
        ("groups", Valor::from(grupos.iter().map(de_grupo).collect::<Vec<_>>())),
        ("servers", Valor::from(suyos().map(de_servidor).collect::<Vec<_>>())),
        ("server_list_visible", portal.grupo.is_some().into()),
    ])
}

/// La barra de ocupacion: diez tramos que van del verde al rojo.
fn tramos(ocupa: u8) -> Valor {
    let (vacio, lleno) = (Srgba::rgb_u8(0x00, 0xBD, 0x8B), Srgba::rgb_u8(0xE0, 0x48, 0x3E));
    let (a, b) = (Oklcha::from(vacio), Oklcha::from(lleno));
    (0..10u8)
        .map(|i| {
            let (c, parte) = if cabe(ocupa) { (Srgba::from(a.mix(&b, f32::from(i) / 10.0)), (f32::from(ocupa) / 10.0 - f32::from(i)).clamp(0.0, 1.0)) } else { (lleno, 1.0) };
            Valor::mapa([("lit", Valor::from(format!("{:.0}%", parte * 100.0))), ("color", c.to_hex().into())])
        })
        .collect::<Vec<_>>()
        .into()
}

fn datos_cuenta(portal: &Portal, nombres: &Servidores, numero: u16) -> Valor {
    Valor::mapa([
        ("server_name", Valor::from(nombres.titulo(numero, codigo()))),
        ("account_label", txt("Account").into()),
        ("password_label", txt("Password").into()),
        ("remember_me_label", txt("LoginRememberUsername").into()),
        ("save_password_label", txt("LoginRememberPassword").into()),
        ("trust_warning", txt("LoginTrustWarning").into()),
        ("remember_me_checked", portal.recordar.into()),
        ("save_password_checked", portal.guardar.into()),
        ("ok_label", txt("OK").into()),
        ("cancel_label", txt("Cancel").into()),
        ("username", portal.usuario.as_str().into()),
        ("password", portal.clave.as_str().into()),
        ("max_username", 10.0.into()),
        ("max_password", 20.0.into()),
    ])
}

/// Se empieza a escribir en el cuadro que falta.
fn enfocar(nuevos: Query<(Entity, &Cuadro), Added<Cuadro>>, portal: Res<Portal>, mut foco: ResMut<InputFocus>) {
    if let Some((e, _)) = nuevos.iter().find(|(_, c)| (c.orden == 1) == portal.en_la_clave) {
        foco.set(e, FocusCause::Navigated);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_barra_se_llena_por_tramos() {
        let l = if let Valor::Lista(l) = tramos(25) { l } else { vec![] };
        let luces: Vec<_> = l.iter().map(|t| t.campo("lit")).collect();
        assert_eq!(luces.get(..4), Some(["100%", "100%", "50%", "0%"].map(Valor::from).as_slice()));
        assert_eq!(l.first().map(|t| t.campo("color")), Some(Valor::from("#00BD8B")));
    }
}
