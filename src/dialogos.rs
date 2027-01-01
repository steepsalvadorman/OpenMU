//! Las preguntas y los menus del centro de la pantalla, con las ventanas originales. Se atienden de uno en uno.

use crate::idioma::di;
use crate::{
    charla::{Entrada, Panel},
    ajustes::Ajustes,
    bolsa::Bolsa,
    guion::Orden,
    mundo::{Fase, Red},
    pantallas::{Abierta, Suceso},
    ventanas::Cuadro,
};
use bevy::{input_focus::{FocusCause, InputFocus}, prelude::*, text::EditableText};
use mu_red::paquetes::envio;
use mu_rml::Valor;
use std::collections::VecDeque;

/// Lo que pasa al elegir una respuesta.
#[derive(Clone, Debug, PartialEq)]
pub enum Accion {
    Nada,
    Enviar(Vec<u8>),
    /// Avisa al servidor y cierra el juego.
    Salir,
    Ajustes,
}

/// Hace un mensaje con lo escrito; `None` si no vale.
type AlEscribir = Box<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>;

enum Dialogo {
    Pregunta { lineas: Vec<String>, si: Accion, no: Accion },
    Menu(Vec<(&'static str, Accion)>),
    /// Cada boton cambia un ajuste y el menu sigue abierto.
    Ajustes,
    /// Pide que se escriba algo y envia el mensaje que sale de ello.
    Escribir { linea: &'static str, mensaje: AlEscribir },
}

#[derive(Resource, Default)]
pub struct Dialogos(VecDeque<Dialogo>);

/// La cantidad escrita, sin puntos ni letras.
pub fn cifras(t: &str) -> Option<u32> {
    t.chars().filter(char::is_ascii_digit).collect::<String>().parse().ok()
}

impl Dialogos {
    pub fn preguntar(&mut self, lineas: Vec<String>, si: Accion, no: Accion) {
        // Nadie lee una cola larga: lo que sobra se descarta.
        if self.0.len() < 8 {
            self.0.push_back(Dialogo::Pregunta { lineas, si, no });
        }
    }

    pub fn pedir(&mut self, linea: &'static str, mensaje: impl Fn(&str) -> Option<Vec<u8>> + Send + Sync + 'static) {
        self.0.push_back(Dialogo::Escribir { linea, mensaje: Box::new(mensaje) });
    }

    pub fn pedir_cantidad(&mut self, linea: &'static str, mensaje: fn(u32) -> Vec<u8>) {
        self.pedir(linea, move |t| cifras(t).map(mensaje));
    }

    pub fn menu_del_juego(&mut self) {
        self.0.push_back(Dialogo::Menu(vec![
            (di("Salir del juego", "Exit game"), Accion::Salir),
            (di("Elegir servidor", "Select server"), Accion::Enviar(envio::log_out(2))),
            (di("Cambiar de personaje", "Switch character"), Accion::Enviar(envio::log_out(1))),
            (di("Opciones", "Options"), Accion::Ajustes),
            (di("Cancelar", "Cancel"), Accion::Nada),
        ]));
    }

    pub fn hay(&self) -> bool {
        !self.0.is_empty()
    }
}

#[derive(Component)]
struct Ventana;

pub struct DialogosPlugin;

impl Plugin for DialogosPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Dialogos>()
            // Antes que las demas ventanas, que tambien se cierran con Escape en este fotograma.
            .add_systems(PreUpdate, escape.after(bevy::input::InputSystems).run_if(in_state(Fase::Mundo)))
            .add_systems(OnExit(Fase::Mundo), |mut d: ResMut<Dialogos>| d.0.clear())
            .add_systems(Update, (atender.run_if(resource_exists::<Red>), pintar.run_if(resource_changed::<Dialogos>), enfocar).chain());
    }
}

fn escape(mut teclas: ResMut<ButtonInput<KeyCode>>, mut dialogos: ResMut<Dialogos>, panel: Res<Panel>, bolsa: Res<Bolsa>, escribe: Query<(), Or<(With<Entrada>, With<crate::ventanas::ConEscape>)>>, mut respuestas: MessageWriter<Suceso>) {
    if dialogos.hay() && teclas.just_pressed(KeyCode::Enter) {
        teclas.clear_just_pressed(KeyCode::Enter);
        respuestas.write(Suceso { pantalla: "generic_confirm_dialog", nombre: "gcd_primary_click".into(), argumentos: vec![] });
    }
    if !teclas.just_pressed(KeyCode::Escape) {
        return;
    }
    if dialogos.hay() {
        // Esta pulsacion es del dialogo y de nadie mas.
        teclas.clear_just_pressed(KeyCode::Escape);
        respuestas.write(Suceso { pantalla: "generic_confirm_dialog", nombre: "gcd_cancel_click".into(), argumentos: vec![] });
    } else if *panel == Panel::Ninguno && !bolsa.visible && escribe.is_empty() {
        dialogos.menu_del_juego();
    }
}

/// El cuadro de la cantidad recibe las teclas nada mas abrirse.
fn enfocar(nuevos: Query<Entity, Added<Cuadro>>, padres: Query<&ChildOf>, ventanas: Query<(), With<Ventana>>, mut foco: ResMut<InputFocus>) {
    for e in &nuevos {
        if padres.iter_ancestors(e).any(|p| ventanas.contains(p)) {
            foco.set(e, FocusCause::Navigated);
        }
    }
}

fn atender(mut sucesos: MessageReader<Suceso>, mut ordenes: MessageReader<Orden>, mut dialogos: ResMut<Dialogos>, red: Res<Red>, mut salir: MessageWriter<AppExit>, campos: Query<(Entity, &EditableText), With<Cuadro>>, padres: Query<&ChildOf>, ventanas: Query<(), With<Ventana>>, mut foco: ResMut<InputFocus>, mut ajustes: ResMut<Ajustes>) {
    let pulsados = sucesos.read().filter_map(|s| match s.nombre.as_str() {
        "gcd_primary_click" => Some(Some(0)),
        "gcd_cancel_click" => Some(None),
        "gmd_button_click" => Some(s.argumentos.first().map(|a| a.numero() as usize)),
        _ => None,
    });
    // `responder n`: 0 es la primera respuesta; sin numero, cancelar.
    let escritos = ordenes.read().filter(|o| o.nombre == "responder").map(|o| o.resto.trim().parse().ok());
    for cual in pulsados.chain(escritos) {
        if let (Some(Dialogo::Ajustes), Some(n @ 0..=4)) = (dialogos.0.front(), cual) {
            ajustes.girar(n);
            crate::idioma::poner(ajustes.idioma);
            dialogos.set_changed();
            continue;
        }
        let Some(d) = dialogos.0.pop_front() else { return };
        let accion = match (d, cual) {
            (Dialogo::Escribir { mensaje, .. }, Some(0)) => {
                let campo = campos.iter().find(|(e, _)| padres.iter_ancestors(*e).any(|p| ventanas.contains(p)));
                let escrito: String = campo.map(|(_, t)| t.value().into_iter().collect()).unwrap_or_default();
                foco.clear();
                mensaje(escrito.trim()).map_or(Accion::Nada, Accion::Enviar)
            }
            (Dialogo::Escribir { .. }, _) => {
                foco.clear();
                Accion::Nada
            }
            (Dialogo::Pregunta { si, .. }, Some(0)) => si,
            (Dialogo::Pregunta { no, .. }, _) => no,
            (Dialogo::Menu(b), Some(n)) => b.into_iter().nth(n).map_or(Accion::Nada, |(_, a)| a),
            (Dialogo::Menu(_), None) | (Dialogo::Ajustes, _) => Accion::Nada,
        };
        match accion {
            Accion::Nada => {}
            Accion::Ajustes => dialogos.0.push_front(Dialogo::Ajustes),
            Accion::Enviar(m) => red.enviar(m),
            Accion::Salir => {
                red.enviar(envio::log_out(0));
                salir.write(AppExit::Success);
            }
        }
    }
}

fn pintar(mut commands: Commands, ajustes: Res<Ajustes>, dialogos: Res<Dialogos>, viejas: Query<Entity, With<Ventana>>) {
    for v in &viejas {
        commands.entity(v).try_despawn();
    }
    let Some(d) = dialogos.0.front() else { return };
    let linea = |t: &str| Valor::mapa([("text", Valor::from(t)), ("bold", false.into()), ("color", "".into())]);
    let (nombre, datos) = match d {
        Dialogo::Pregunta { lineas, .. } => (
            "generic_confirm_dialog",
            Valor::mapa([
                ("lines", lineas.iter().map(|l| linea(l)).collect::<Vec<_>>().into()),
                ("show_cancel", true.into()),
                ("primary_is_stock_ok", true.into()),
                ("cancel_is_stock_cancel", true.into()),
                ("canvas_top", Valor::Numero(0.0)),
            ]),
        ),
        Dialogo::Escribir { linea: t, .. } => (
            "generic_confirm_dialog",
            Valor::mapa([
                ("lines", vec![linea(t)].into()),
                ("has_input", true.into()),
                ("show_cancel", true.into()),
                ("primary_is_stock_ok", true.into()),
                ("cancel_is_stock_cancel", true.into()),
                ("canvas_top", Valor::Numero(0.0)),
            ]),
        ),
        Dialogo::Menu(_) | Dialogo::Ajustes => {
            let textos: Vec<String> = match d {
                Dialogo::Menu(b) => b.iter().map(|(t, _)| (*t).to_owned()).collect(),
                _ => ajustes.filas().into_iter().chain([di("Volver", "Back").to_owned()]).collect(),
            };
            let botones = textos.iter().map(|t| Valor::mapa([("label", Valor::from(t.as_str())), ("enabled", true.into()), ("lines", vec![].into()), ("tooltip", "".into())]));
            (
                "generic_menu_dialog",
                Valor::mapa([
                    ("kind", if matches!(d, Dialogo::Menu(_)) { "system-menu" } else { "" }.into()),
                    ("menu_id", "system-menu".into()),
                    ("is_system_menu", true.into()),
                    ("canvas_top", Valor::Numero(0.0)),
                    ("lines", vec![].into()),
                    ("buttons", botones.collect::<Vec<_>>().into()),
                ]),
            )
        }
    };
    commands.spawn((
        Ventana,
        DespawnOnExit(Fase::Mundo),
        Abierta { nombre, datos },
        Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: percent(100), height: percent(100), ..default() },
        GlobalZIndex(30),
        Pickable::IGNORE,
    ));
}
