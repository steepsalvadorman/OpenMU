//! Las preguntas y los menus del centro de la pantalla, con las ventanas originales. Se atienden de uno en uno.

use crate::idioma::{di, txt};
use crate::{
    charla::{Entrada, Panel},
    ajustes::Ajustes,
    bolsa::Bolsa,
    iconos::Iconos,
    menus::Encargo,
    guion::Orden,
    mundo::{Fase, Red},
    pantallas::{Abierta, Pieza, Suceso},
    ventanas::Cuadro,
};
use bevy::{ecs::system::SystemParam, input_focus::{FocusCause, InputFocus}, prelude::*, text::EditableText};
use mu_red::{Objeto, paquetes::envio};
use mu_rml::Valor;
use std::collections::VecDeque;

/// Lo que pasa al elegir una respuesta.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Accion {
    #[default]
    Nada,
    Enviar(Vec<u8>),
    /// Varios mensajes, en orden.
    Varios(Vec<Vec<u8>>),
    /// Otra pregunta o un menu siguen a este.
    Preguntar(Box<Pregunta>),
    Menu(Box<Menu>),
    /// Lo hace quien pueda mirar la mochila.
    Encargo(Encargo),
    /// Avisa al servidor y cierra el juego.
    Salir,
    Ajustes,
}

/// Una pregunta: lo que dice y lo que hace cada respuesta.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Pregunta {
    pub lineas: Vec<String>,
    /// Cuantas lineas, desde la primera, van en negrita.
    pub gruesas: usize,
    /// El objeto del que trata, que se dibuja al lado.
    pub objeto: Option<Objeto>,
    pub si: Accion,
    pub no: Accion,
    /// Las palabras del boton de aceptar, si no son las de siempre, y otra respuesta.
    pub etiqueta: Option<&'static str>,
    pub otra: Option<(&'static str, Accion)>,
    /// Los colores de las lineas que no van en blanco.
    pub colores: Vec<&'static str>,
    /// Solo se puede aceptar.
    pub solo_si: bool,
    /// Es de un comercio, y se quita al acabar.
    pub de_trato: bool,
}

/// Una linea de un menu, con su color si no es el de siempre.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Linea {
    pub texto: String,
    pub gruesa: bool,
    pub color: &'static str,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct BotonMenu {
    pub etiqueta: String,
    pub accion: Accion,
    /// El pequeno de cerrar, uno algo mas corto, o dos en cada fila.
    pub compacto: bool,
    pub estrecho: bool,
    pub doble: bool,
    /// Lo que explica, encima o debajo.
    pub lineas: Vec<Linea>,
    pub debajo: bool,
}

/// Un menu de botones. `clase` es la ventana original a la que se parece.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Menu {
    pub id: &'static str,
    pub clase: &'static str,
    pub titulo: String,
    pub destaca: bool,
    pub lineas: Vec<Linea>,
    pub botones: Vec<BotonMenu>,
    /// Lo que pasa con Escape.
    pub cancelar: Accion,
}

/// Una lista de la que se elige una fila antes de aceptar.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Lista {
    pub titulo: &'static str,
    pub dice: &'static str,
    pub boton: &'static str,
    pub filas: Vec<(String, Accion)>,
    pub elegida: Option<usize>,
    pub cancelar: Accion,
}

/// Lo que pasa al aceptar lo escrito.
pub enum Respuesta {
    /// No vale: el cuadro sigue abierto, como en el original.
    Sigue,
    Hacer(Accion),
    /// Otro cuadro sigue a este.
    Otro(Dialogo),
}

impl From<Option<Vec<u8>>> for Respuesta {
    fn from(m: Option<Vec<u8>>) -> Self {
        m.map_or(Self::Sigue, |m| Self::Hacer(Accion::Enviar(m)))
    }
}

/// Como se escribe en un cuadro.
#[derive(Clone, Copy, PartialEq)]
pub enum Campo {
    Texto,
    /// Solo cifras: cuantas caben, y lo que pone el boton del maximo si lo hay.
    Cifras(usize, Option<u64>),
    /// Una clave, tapada con asteriscos.
    Secreto,
    /// Cuatro cifras que se marcan con el raton en botones barajados.
    Teclado,
}

type AlEscribir = Box<dyn Fn(&str) -> Respuesta + Send + Sync>;

pub struct Escrito {
    lineas: Vec<&'static str>,
    campo: Campo,
    mensaje: AlEscribir,
    /// Lo que ya esta escrito: lo marcado en los botones, o el maximo.
    escrito: String,
    /// La cifra de cada boton.
    botones: [u8; 10],
    de_trato: bool,
}

pub enum Dialogo {
    Pregunta(Pregunta),
    /// Solo se puede aceptar: su titulo, si tiene, y lo que dice.
    Aviso(Option<&'static str>, String),
    Menu(Menu),
    Lista(Lista),
    /// Cada boton cambia un ajuste y el menu sigue abierto.
    Ajustes,
    /// Pide que se escriba algo y envia el mensaje que sale de ello.
    Escribir(Escrito),
}

impl Dialogo {
    pub fn aviso(t: &str) -> Self {
        Self::Aviso(None, t.to_owned())
    }

    pub fn escribir<R: Into<Respuesta>>(lineas: &[&'static str], campo: Campo, mensaje: impl Fn(&str) -> R + Send + Sync + 'static) -> Self {
        Self::Escribir(Escrito { lineas: lineas.to_vec(), campo, mensaje: Box::new(move |t| mensaje(t).into()), escrito: String::new(), botones: barajar(), de_trato: false })
    }

    /// Un cuadro que se quita solo si acaba el comercio.
    pub fn de_trato<R: Into<Respuesta>>(lineas: &[&'static str], campo: Campo, mensaje: impl Fn(&str) -> R + Send + Sync + 'static) -> Self {
        match Self::escribir(lineas, campo, mensaje) {
            Self::Escribir(e) => Self::Escribir(Escrito { de_trato: true, ..e }),
            d => d,
        }
    }
}

/// Las diez cifras en un orden cualquiera.
fn barajar() -> [u8; 10] {
    let ahora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos());
    let mut azar = mu_datos::guiones::Azar::con(ahora);
    let mut b = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
    for i in (1..b.len()).rev() {
        b.swap(i, ((azar.unidad() * (i + 1) as f32) as usize).min(i));
    }
    b
}

#[derive(Resource, Default)]
pub struct Dialogos(VecDeque<Dialogo>);

/// La cantidad escrita, sin puntos ni letras.
pub fn cifras(t: &str) -> Option<u32> {
    t.chars().filter(char::is_ascii_digit).collect::<String>().parse().ok()
}

impl Dialogos {
    pub fn poner(&mut self, d: Dialogo) {
        // Nadie lee una cola larga: lo que sobra se descarta.
        if self.0.len() < 8 {
            self.0.push_back(d);
        }
    }

    pub fn preguntar(&mut self, lineas: Vec<String>, si: Accion, no: Accion) {
        self.poner(Dialogo::Pregunta(Pregunta { lineas, si, no, ..default() }));
    }

    /// Una pregunta con el objeto del que trata al lado.
    pub fn preguntar_por(&mut self, objeto: Objeto, lineas: Vec<String>, si: Accion) {
        self.poner(Dialogo::Pregunta(Pregunta { gruesas: lineas.len(), lineas, si, objeto: Some(objeto), ..default() }));
    }

    pub fn avisar(&mut self, t: &str) {
        self.poner(Dialogo::aviso(t));
    }

    pub fn pedir(&mut self, linea: &'static str, mensaje: impl Fn(&str) -> Option<Vec<u8>> + Send + Sync + 'static) {
        self.poner(Dialogo::escribir(&[linea], Campo::Texto, mensaje));
    }

    pub fn menu_del_juego(&mut self) {
        let boton = |t: &str, accion| BotonMenu { etiqueta: txt(t).into(), accion, ..default() };
        self.0.push_back(Dialogo::Menu(Menu {
            id: "system-menu",
            clase: "system-menu",
            botones: vec![
                boton("ExitGame", Accion::Salir),
                boton("SelectServer", Accion::Enviar(envio::log_out(2))),
                boton("SwitchCharacter", Accion::Enviar(envio::log_out(1))),
                boton("Option385", Accion::Ajustes),
                boton("Cancel", Accion::Nada),
            ],
            ..default()
        }));
    }

    pub fn olvidar_de_trato(&mut self) {
        self.0.retain(|d| !matches!(d, Dialogo::Escribir(Escrito { de_trato: true, .. }) | Dialogo::Pregunta(Pregunta { de_trato: true, .. })));
    }

    pub fn hay(&self) -> bool {
        !self.0.is_empty()
    }

    /// Quita el de delante sin contestarlo.
    pub fn cerrar(&mut self) {
        self.0.pop_front();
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
            .add_systems(Update, (atender, pintar.run_if(resource_changed::<Dialogos>), dibujar, enfocar).chain());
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

/// Lo que una respuesta hace fuera de aqui.
#[derive(SystemParam)]
struct Salidas<'w> {
    salir: MessageWriter<'w, AppExit>,
    encargos: MessageWriter<'w, Encargo>,
}

/// Lo que se ha pulsado en un cuadro.
#[derive(Clone, Copy, PartialEq)]
enum Pulsado {
    /// La respuesta numero tanto; 0 es aceptar.
    Opcion(usize),
    Cancelar,
    /// El segundo boton: otra respuesta, o poner el maximo.
    Segundo,
    Tecla(usize),
    Borrar,
    /// Una fila de una lista.
    Fila(usize),
}

fn atender(mut sucesos: MessageReader<Suceso>, mut ordenes: MessageReader<Orden>, mut dialogos: ResMut<Dialogos>, red: Option<Res<Red>>, mut salidas: Salidas, campos: Query<(Entity, &EditableText), With<Cuadro>>, padres: Query<&ChildOf>, ventanas: Query<(), With<Ventana>>, mut foco: ResMut<InputFocus>, mut ajustes: ResMut<Ajustes>) {
    let numero = |s: &Suceso| s.argumentos.first().map_or(0, |a| a.numero() as usize);
    let pulsados = sucesos.read().filter_map(|s| match s.nombre.as_str() {
        "gcd_primary_click" => Some(Pulsado::Opcion(0)),
        "gcd_secondary_click" => Some(Pulsado::Segundo),
        "gcd_cancel_click" => Some(Pulsado::Cancelar),
        "gcd_keypad_click" => Some(Pulsado::Tecla(numero(s))),
        "gcd_keypad_delete_click" => Some(Pulsado::Borrar),
        "message_box_list_row" => Some(Pulsado::Fila(numero(s))),
        // El primero es el de cerrar.
        "message_box_button" => Some(if numero(s) == 0 { Pulsado::Cancelar } else { Pulsado::Opcion(0) }),
        "gmd_button_click" => Some(Pulsado::Opcion(numero(s))),
        _ => None,
    });
    for p in pulsados.collect::<Vec<_>>() {
        contestar(p, None, &mut dialogos, red.as_deref(), &mut salidas, &campos, &padres, &ventanas, &mut foco, &mut ajustes);
    }
    // `responder n`: 0 es la primera respuesta; sin numero, cancelar. `responder = texto` escribe y acepta.
    for o in ordenes.read().filter(|o| o.nombre == "responder") {
        let r = o.resto.trim();
        let (p, t) = match r.strip_prefix('=') {
            Some(t) => (Pulsado::Opcion(0), Some(t.trim())),
            None => (r.parse().map_or(Pulsado::Cancelar, Pulsado::Opcion), None),
        };
        contestar(p, t, &mut dialogos, red.as_deref(), &mut salidas, &campos, &padres, &ventanas, &mut foco, &mut ajustes);
    }
}

#[expect(clippy::too_many_arguments, reason = "son los de su sistema")]
fn contestar(p: Pulsado, dado: Option<&str>, dialogos: &mut ResMut<Dialogos>, red: Option<&Red>, salidas: &mut Salidas, campos: &Query<(Entity, &EditableText), With<Cuadro>>, padres: &Query<&ChildOf>, ventanas: &Query<(), With<Ventana>>, foco: &mut InputFocus, ajustes: &mut ResMut<Ajustes>) {
    match (dialogos.bypass_change_detection().0.front_mut(), p) {
        (Some(Dialogo::Ajustes), Pulsado::Opcion(n @ 0..=4)) => {
            ajustes.girar(n);
            crate::idioma::poner(ajustes.idioma);
            dialogos.set_changed();
            return;
        }
        (Some(Dialogo::Escribir(e)), Pulsado::Segundo | Pulsado::Tecla(_) | Pulsado::Borrar) => {
            match (p, e.campo) {
                (Pulsado::Segundo, Campo::Cifras(_, Some(n))) => e.escrito = n.to_string(),
                (Pulsado::Tecla(i), Campo::Teclado) if e.escrito.len() < 4 => e.escrito.extend(e.botones.get(i).map(|n| char::from(b'0' + n))),
                (Pulsado::Borrar, Campo::Teclado) => _ = e.escrito.pop(),
                _ => return,
            }
            dialogos.set_changed();
            return;
        }
        (Some(Dialogo::Lista(l)), Pulsado::Fila(i)) => {
            l.elegida = (i < l.filas.len()).then_some(i);
            dialogos.set_changed();
            return;
        }
        // Sin elegir nada no se acepta.
        (Some(Dialogo::Lista(Lista { elegida: None, .. })), Pulsado::Opcion(_)) => return,
        (Some(Dialogo::Pregunta(Pregunta { otra: Some(_), .. })), Pulsado::Segundo) => {}
        (_, Pulsado::Segundo | Pulsado::Tecla(_) | Pulsado::Borrar | Pulsado::Fila(_)) | (None, _) => return,
        (Some(Dialogo::Escribir(e)), Pulsado::Opcion(0)) => {
            let campo = campos.iter().find(|(e, _)| padres.iter_ancestors(*e).any(|p| ventanas.contains(p)));
            let escrito = match (dado, e.campo) {
                (Some(t), _) => t.to_owned(),
                (None, Campo::Teclado) => e.escrito.clone(),
                (None, _) => campo.map(|(_, t)| t.value().into_iter().collect()).unwrap_or_default(),
            };
            let r = (e.mensaje)(escrito.trim());
            if matches!(r, Respuesta::Sigue) {
                return;
            }
            foco.clear();
            dialogos.0.pop_front();
            match r {
                Respuesta::Sigue => {}
                Respuesta::Hacer(a) => hacer(a, dialogos, red, salidas),
                Respuesta::Otro(d) => dialogos.0.push_front(d),
            }
            return;
        }
        _ => {}
    }
    let Some(d) = dialogos.0.pop_front() else { return };
    let accion = match (d, p) {
        (Dialogo::Escribir(_), _) => {
            foco.clear();
            Accion::Nada
        }
        (Dialogo::Pregunta(p), Pulsado::Opcion(0)) => p.si,
        (Dialogo::Pregunta(Pregunta { otra: Some((_, a)), .. }), Pulsado::Segundo | Pulsado::Opcion(1)) => a,
        (Dialogo::Pregunta(p), _) => p.no,
        (Dialogo::Menu(m), Pulsado::Opcion(n)) => m.botones.into_iter().nth(n).map_or(m.cancelar, |b| b.accion),
        (Dialogo::Menu(m), _) => m.cancelar,
        (Dialogo::Lista(l), Pulsado::Opcion(_)) => l.elegida.and_then(|i| l.filas.into_iter().nth(i)).map_or(Accion::Nada, |f| f.1),
        (Dialogo::Lista(l), _) => l.cancelar,
        (Dialogo::Ajustes | Dialogo::Aviso(..), _) => Accion::Nada,
    };
    hacer(accion, dialogos, red, salidas);
}

fn hacer(accion: Accion, dialogos: &mut Dialogos, red: Option<&Red>, salidas: &mut Salidas) {
    match accion {
        Accion::Nada => {}
        Accion::Ajustes => dialogos.0.push_front(Dialogo::Ajustes),
        Accion::Preguntar(p) => dialogos.0.push_front(Dialogo::Pregunta(*p)),
        Accion::Menu(m) => dialogos.0.push_front(Dialogo::Menu(*m)),
        Accion::Encargo(e) => _ = salidas.encargos.write(e),
        Accion::Enviar(m) => red.into_iter().for_each(|r| r.enviar(m.clone())),
        Accion::Varios(l) => l.into_iter().for_each(|m| red.into_iter().for_each(|r| r.enviar(m.clone()))),
        Accion::Salir => {
            red.into_iter().for_each(|r| r.enviar(envio::log_out(0)));
            salidas.salir.write(AppExit::Success);
        }
    }
}

/// El objeto de una pregunta, en el sitio que le guarda el cuadro.
fn dibujar(mut commands: Commands, dialogos: Res<Dialogos>, nuevas: Query<(Entity, &Pieza), Added<Pieza>>, mut iconos: Iconos) {
    for (e, _) in nuevas.iter().filter(|(_, p)| p.pantalla == "generic_confirm_dialog" && p.id == "gcd_item3d_slot") {
        if let Some(Dialogo::Pregunta(Pregunta { objeto: Some(o), .. })) = dialogos.0.front() {
            commands.spawn((iconos.de(crate::bolsa::lustre(o), false, (0.0, 0.0), (40.0, 40.0)), ChildOf(e)));
        }
    }
}

fn pintar(mut commands: Commands, ajustes: Res<Ajustes>, dialogos: Res<Dialogos>, viejas: Query<Entity, With<Ventana>>) {
    for v in &viejas {
        commands.entity(v).try_despawn();
    }
    let Some(d) = dialogos.0.front() else { return };
    let renglones = |l: &mut dyn Iterator<Item = &str>, gruesas: usize| -> Valor { l.enumerate().map(|(i, t)| Valor::mapa([("text", Valor::from(t)), ("bold", (i < gruesas).into()), ("color", "".into())])).collect::<Vec<_>>().into() };
    let coloreadas = |l: &[Linea]| -> Valor { l.iter().map(|l| Valor::mapa([("text", Valor::from(l.texto.as_str())), ("bold", l.gruesa.into()), ("color", l.color.into())])).collect::<Vec<_>>().into() };
    let (nombre, datos) = match d {
        Dialogo::Pregunta(p) => (
            "generic_confirm_dialog",
            Valor::mapa([
                ("lines", coloreadas(&p.lineas.iter().enumerate().map(|(i, t)| Linea { texto: t.clone(), gruesa: i < p.gruesas, color: p.colores.get(i).copied().unwrap_or_default() }).collect::<Vec<_>>())),
                ("has_item3d", p.objeto.is_some().into()),
                ("primary_label", p.etiqueta.unwrap_or_default().into()),
                ("primary_is_stock_ok", p.etiqueta.is_none().into()),
                ("has_secondary", p.otra.is_some().into()),
                ("secondary_label", p.otra.as_ref().map_or("", |o| o.0).into()),
                ("show_cancel", (!p.solo_si).into()),
                ("cancel_is_stock_cancel", true.into()),
                ("canvas_top", Valor::Numero(0.0)),
            ]),
        ),
        Dialogo::Aviso(titulo, t) => (
            "generic_confirm_dialog",
            Valor::mapa([
                ("has_title", titulo.is_some().into()),
                ("title", titulo.unwrap_or_default().into()),
                ("lines", renglones(&mut std::iter::once(t.as_str()), 0)),
                ("primary_is_stock_ok", true.into()),
                ("canvas_top", Valor::Numero(0.0)),
            ]),
        ),
        Dialogo::Escribir(e) => {
            let teclado = e.campo == Campo::Teclado;
            let maximo = matches!(e.campo, Campo::Cifras(_, Some(_)));
            let caben = match e.campo {
                Campo::Cifras(n, _) => n as f64,
                Campo::Secreto => 20.0,
                _ => 80.0,
            };
            let mut datos = vec![
                ("lines".to_owned(), renglones(&mut e.lineas.iter().copied(), 0)),
                ("has_input".into(), true.into()),
                ("has_tall_panel".into(), teclado.into()),
                ("input_is_keypad".into(), teclado.into()),
                // Siempre tapadas, como en el original.
                ("input_text".into(), "*".repeat(if teclado { e.escrito.len() } else { 0 }).into()),
                ("input_value".into(), e.escrito.as_str().into()),
                ("input_secret".into(), (e.campo == Campo::Secreto).into()),
                ("input_digits".into(), matches!(e.campo, Campo::Cifras(..)).into()),
                ("input_max".into(), Valor::Numero(caben)),
                ("has_secondary".into(), maximo.into()),
                ("secondary_is_stock_max".into(), maximo.into()),
                ("show_cancel".into(), true.into()),
                ("primary_is_stock_ok".into(), true.into()),
                ("cancel_is_stock_cancel".into(), true.into()),
                ("canvas_top".into(), Valor::Numero(0.0)),
            ];
            datos.extend(e.botones.iter().enumerate().map(|(i, n)| (format!("keypad_digit_{i}"), n.to_string().into())));
            ("generic_confirm_dialog", Valor::mapa(datos))
        }
        Dialogo::Menu(_) | Dialogo::Ajustes => {
            let ajuste = |t: String| BotonMenu { etiqueta: t, ..default() };
            let propio;
            let m = if let Dialogo::Menu(m) = d {
                m
            } else {
                propio = Menu { id: "system-menu", botones: ajustes.filas().into_iter().chain([di("Volver", "Back").to_owned()]).map(ajuste).collect(), ..default() };
                &propio
            };
            let botones = m.botones.iter().map(|b| {
                Valor::mapa([
                    ("label", Valor::from(b.etiqueta.as_str())),
                    ("enabled", true.into()),
                    ("compact", b.compacto.into()),
                    ("narrow", b.estrecho.into()),
                    ("cols2", b.doble.into()),
                    ("has_lines", (!b.lineas.is_empty()).into()),
                    ("lines_below", b.debajo.into()),
                    ("lines", coloreadas(&b.lineas)),
                    ("tooltip", "".into()),
                ])
            });
            (
                "generic_menu_dialog",
                Valor::mapa([
                    ("kind", m.clase.into()),
                    ("menu_id", m.id.into()),
                    ("is_system_menu", (m.id == "system-menu").into()),
                    ("has_title", (!m.titulo.is_empty()).into()),
                    ("title", m.titulo.as_str().into()),
                    ("highlight_title", m.destaca.into()),
                    ("canvas_top", Valor::Numero(0.0)),
                    ("lines", coloreadas(&m.lineas)),
                    ("buttons", botones.collect::<Vec<_>>().into()),
                ]),
            )
        }
        Dialogo::Lista(l) => {
            let celda = |t: &str, color: &str| Valor::mapa([("text", Valor::from(t)), ("bold", true.into()), ("color", color.into()), ("text_px", Valor::Numero(0.0))]);
            let renglon = |t: &str, color: &str| Valor::mapa([("role", Valor::from("line")), ("bold", true.into()), ("cells", vec![celda(t, color)].into())]);
            let boton = |i: f64, t: &str, vale: bool| Valor::mapa([("index", Valor::Numero(i)), ("label", t.into()), ("enabled", vale.into()), ("ok_art", false.into())]);
            (
                "message_box_view",
                Valor::mapa([
                    ("kind", "gem-disjoint".into()),
                    ("strips", vec![Valor::mapa([("kind", "middle")]); 10].into()),
                    ("text_px", Valor::Numero(crate::ventanas::NATIVA)),
                    ("bold_text_px", Valor::Numero(crate::ventanas::NATIVA)),
                    ("line_height", Valor::Numero(12.0)),
                    ("bold_line_height", Valor::Numero(12.0)),
                    ("lines", vec![renglon(l.titulo, "#ff8000"), renglon(" ", "#ff8000"), renglon(l.dice, "#ffff00")].into()),
                    ("buttons", vec![boton(0.0, txt("Close388"), true), boton(1.0, l.boton, l.elegida.is_some())].into()),
                    ("progress_shown", false.into()),
                    ("list_shown", true.into()),
                    ("list_rows", l.filas.iter().enumerate().map(|(i, f)| Valor::mapa([("index", Valor::Numero(i as f64)), ("text", f.0.as_str().into()), ("selected", (l.elegida == Some(i)).into())])).collect::<Vec<_>>().into()),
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
