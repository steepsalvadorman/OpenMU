//! Los mensajes con su boton (`CMsgWin`) y el menu de Esc (`CSysMenuWin`) de las pantallas de antes del mundo.

use super::{PLANO_MENSAJE, PLANO_MENU, entera};
use crate::idioma::txt;
use crate::{
    mundo::{Fase, Red},
    pantallas::{Abierta, Suceso},
    ventanas::Cuadro,
};
use bevy::{input_focus::{FocusCause, InputFocus}, prelude::*, text::EditableText};
use mu_red::paquetes::envio;
use mu_rml::Valor;

/// Las letras que caben en un renglon.
const RENGLON: usize = 51;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Botones {
    /// Se quita solo cuando llega la respuesta.
    Ninguno,
    Vale,
    Ambos,
    /// Volver a conectar o salir.
    Otra,
    /// Con un cuadro para una clave.
    Clave,
}

/// Lo que hace el juego cuando se cierra.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Vuelve {
    Nada,
    Servidores,
    Cuenta,
    Clave,
    Corte,
    /// Ha dicho si quiere borrar al personaje, y despues su clave.
    Borrar,
    BorrarConClave,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Uno {
    texto: String,
    botones: Botones,
    pub vuelve: Vuelve,
}

impl Uno {
    pub fn nuevo(texto: impl Into<String>, botones: Botones, vuelve: Vuelve) -> Self {
        Self { texto: texto.into(), botones, vuelve }
    }
}

/// El mensaje que hay en pantalla.
#[derive(Resource, Default)]
pub struct Mensaje(pub Option<Uno>);

/// Si esta abierto el menu de Esc.
#[derive(Resource, Default)]
pub struct MenuEscena(pub bool);

/// Ya no lo permite ninguna otra ventana: la de crear un personaje se cierra con Esc.
#[derive(Resource, Default)]
pub struct SinMenu(pub bool);

/// Se ha cerrado un mensaje.
#[derive(Message, Debug)]
pub struct Contestado {
    pub vuelve: Vuelve,
    pub si: bool,
    pub texto: String,
}

#[derive(Component)]
struct VentanaMensaje;

#[derive(Component)]
struct VentanaMenu;

pub struct MensajePlugin;

impl Plugin for MensajePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Mensaje>()
            .init_resource::<MenuEscena>()
            .init_resource::<SinMenu>()
            .add_message::<Contestado>()
            .add_systems(Update, ((menu, contestar).chain(), pintar_mensaje, pintar_menu, enfocar).chain().run_if(|f: Res<State<Fase>>| matches!(f.get(), Fase::Entrada | Fase::Personajes)))
            .add_systems(OnEnter(Fase::Mundo), |mut m: ResMut<Mensaje>, mut n: ResMut<MenuEscena>, mut commands: Commands, v: Query<Entity, Or<(With<VentanaMensaje>, With<VentanaMenu>)>>| {
                (m.0, n.0) = (None, false);
                v.iter().for_each(|e| commands.entity(e).try_despawn());
            });
    }
}

/// Parte un texto en dos renglones, como mucho, por sus espacios.
pub fn renglones(t: &str, caben: usize) -> [String; 2] {
    let mut r = [String::new(), String::new()];
    let [uno, dos] = &mut r;
    for p in t.split_whitespace() {
        let largo = |l: &String| l.chars().count() + 1 + p.chars().count();
        let en = if dos.is_empty() && (uno.is_empty() || largo(uno) <= caben) { &mut *uno } else if dos.is_empty() || largo(dos) <= caben { &mut *dos } else { break };
        if !en.is_empty() {
            en.push(' ');
        }
        en.push_str(p);
    }
    r
}

fn contestar(
    teclas: Res<ButtonInput<KeyCode>>,
    mut sucesos: MessageReader<Suceso>,
    mut mensaje: ResMut<Mensaje>,
    menu: Res<MenuEscena>,
    campos: Query<(&EditableText, &ChildOf), With<Cuadro>>,
    padres: Query<&ChildOf>,
    ventanas: Query<(), With<VentanaMensaje>>,
    mut contestados: MessageWriter<Contestado>,
    mut recien: Local<bool>,
) {
    // La tecla que lo ha abierto no lo cierra.
    let nuevo = std::mem::replace(&mut *recien, mensaje.is_changed());
    let Some(m) = mensaje.0.as_ref().map(|m| (m.botones, m.vuelve)) else { return };
    let mut si = None;
    for s in sucesos.read().filter(|s| s.pantalla == "msg_win") {
        match s.nombre.as_str() {
            "msgwin_ok_click" => si = Some(true),
            "msgwin_cancel_click" => si = Some(false),
            _ => {}
        }
    }
    if m.0 != Botones::Ninguno && !nuevo && !mensaje.is_changed() && !menu.0 {
        if teclas.just_pressed(KeyCode::Enter) {
            si = Some(true);
        } else if teclas.just_pressed(KeyCode::Escape) {
            si = Some(m.0 == Botones::Vale);
        }
    }
    let Some(si) = si else { return };
    let texto = campos.iter().find(|(_, p)| padres.iter_ancestors(p.parent()).any(|e| ventanas.contains(e))).map(|(t, _)| t.value().into_iter().collect()).unwrap_or_default();
    mensaje.0 = None;
    contestados.write(Contestado { vuelve: m.1, si, texto });
}

fn pintar_mensaje(mut commands: Commands, mensaje: Res<Mensaje>, viejos: Query<Entity, With<VentanaMensaje>>) {
    if !mensaje.is_changed() {
        return;
    }
    for e in &viejos {
        commands.entity(e).try_despawn();
    }
    let Some(m) = &mensaje.0 else { return };
    let [uno, dos] = renglones(&m.texto, RENGLON);
    let otra = m.botones == Botones::Otra;
    let datos = Valor::mapa([
        ("line2_hidden", Valor::from(dos.is_empty())),
        ("line1", uno.into()),
        ("line2", dos.into()),
        ("no_buttons", (m.botones == Botones::Ninguno).into()),
        ("mode_ok_only", (m.botones == Botones::Vale).into()),
        ("mode_both", (otra || m.botones == Botones::Ambos).into()),
        ("mode_input", (m.botones == Botones::Clave).into()),
        ("own_captions", otra.into()),
        ("ok_label", txt(if otra { "Reconnect" } else { "OK" }).into()),
        ("cancel_label", txt(if otra { "Exit" } else { "Cancel" }).into()),
        ("max_password_input", 20.0.into()),
    ]);
    // Tapa lo de debajo: mientras este, no se pulsa otra cosa.
    commands.spawn((VentanaMensaje, GlobalZIndex(PLANO_MENSAJE), Abierta { nombre: "msg_win", datos }, crate::ventanas::Tapa, entera()));
}

fn enfocar(nuevos: Query<Entity, Added<Cuadro>>, padres: Query<&ChildOf>, ventanas: Query<(), With<VentanaMensaje>>, mut foco: ResMut<InputFocus>) {
    if let Some(e) = nuevos.iter().find(|e| padres.iter_ancestors(*e).any(|p| ventanas.contains(p))) {
        foco.set(e, FocusCause::Navigated);
    }
}

/// Esc lo abre y lo cierra.
fn menu(
    teclas: Res<ButtonInput<KeyCode>>,
    mut sucesos: MessageReader<Suceso>,
    (mensaje, sin_menu): (Res<Mensaje>, Res<SinMenu>),
    (red, creditos): (Option<Res<Red>>, Option<Res<super::creditos::Creditos>>),
    mut abierto: ResMut<MenuEscena>,
    mut opciones: ResMut<crate::opciones::Opciones>,
    mut salir: MessageWriter<AppExit>,
) {
    if teclas.just_pressed(KeyCode::Escape) && creditos.is_none() {
        // El de cerrar las opciones no llega hasta aqui.
        if abierto.0 || (mensaje.0.is_none() && !sin_menu.0) {
            abierto.0 = !abierto.0;
        }
    }
    for s in sucesos.read().filter(|s| s.pantalla == "sys_menu") {
        abierto.0 = false;
        match s.nombre.as_str() {
            "sysmenu_exit_game_click" => {
                salir.write(AppExit::Success);
            }
            "sysmenu_select_server_click" => {
                if let Some(r) = &red {
                    r.enviar(envio::log_out(2));
                }
            }
            "sysmenu_option_click" => opciones.abrir(),
            _ => {}
        }
    }
}

fn pintar_menu(mut commands: Commands, abierto: Res<MenuEscena>, fase: Res<State<Fase>>, viejos: Query<Entity, With<VentanaMenu>>) {
    if !abierto.is_changed() || abierto.0 != viejos.is_empty() {
        return;
    }
    for e in &viejos {
        commands.entity(e).try_despawn();
    }
    if !abierto.0 {
        return;
    }
    let datos = Valor::mapa([
        // En la entrada aun no hay servidor que cambiar.
        ("select_server_hidden", Valor::from(*fase.get() == Fase::Entrada)),
        ("system_menu_label", txt("SystemMenu").into()),
        ("exit_game_label", txt("ExitGame").into()),
        ("select_server_label", txt("SelectServer").into()),
        ("option_label", txt("Option385").into()),
        ("close_label", txt("Close388").into()),
    ]);
    commands.spawn((VentanaMenu, GlobalZIndex(PLANO_MENU), Abierta { nombre: "sys_menu", datos }, crate::ventanas::Tapa, entera()));
}

#[cfg(test)]
mod pruebas {
    use super::renglones;

    #[test]
    fn parte_los_textos_por_los_espacios() {
        assert_eq!(renglones("uno dos tres", 7), ["uno dos", "tres"]);
        assert_eq!(renglones("uno", 7), ["uno", ""]);
        // Lo que no cabe en dos no se ve.
        assert_eq!(renglones("aaaa bbbb cccc", 4), ["aaaa", "bbbb"]);
    }
}
