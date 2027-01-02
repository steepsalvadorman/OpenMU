//! El cuadro de escribir (`CChatInputBox`) y el registro de lo que se dice (`CChatLogWindow`).

use super::{Charla, Entrada};
use crate::idioma::txt;
use crate::{
    letra::partir,
    mundo::{Fase, Recibido, Red},
    pantallas::{Abierta, Bajar, Pieza, Suceso},
    ventanas::{Cuadro, NATIVA},
};
use bevy::{input_focus::{FocusCause, InputFocus}, prelude::*, text::{EditableText, TextEdit}, window::PrimaryWindow};
use mu_red::paquetes::{envio, juego};
use mu_rml::Valor;

/// Las que se guardan, las que se ven al empezar y las que se pueden ver, de tres en tres.
const CABEN: usize = 200;
const AL_EMPEZAR: usize = 6;
const PASO: usize = 3;
const MAS: usize = 15;
/// Lo alto de un renglon, y lo que puede medir de largo.
const RENGLON: f32 = 15.0;
const ANCHO: f32 = 237.0;
/// Lo que mide una linea de texto dentro de el.
const TEXTO: f64 = 9.6;
/// Del lado de abajo de la pantalla al registro.
const SOBRE_EL_CUADRO: f32 = 97.0;
/// A quien dice algo se le separa asi de lo que dice.
const DICE: &str = " : ";
const RECUERDA: usize = 20;

/// Un renglon del registro.
pub struct Linea {
    texto: String,
    clase: &'static str,
    /// Quien lo dice, para poder susurrarle.
    quien: Option<String>,
}

/// Como esta puesto el chat. Se queda asi al cambiar de mapa.
#[derive(Resource)]
pub struct Caja {
    /// Para quien se escribe: todos, el grupo, el gremio o los Gens.
    canal: usize,
    sin_susurros: bool,
    sin_avisos: bool,
    sin_registro: bool,
    marco: bool,
    /// Si lo del cuadro de la izquierda cuenta.
    susurra: bool,
    renglones: usize,
    fondo: f32,
    solo_susurros: bool,
    /// Lo ultimo que se dijo y a quienes se susurro, y por donde se va al repasarlo.
    dichos: (Vec<String>, usize),
    amigos: (Vec<String>, usize),
    /// Para quien sera el siguiente susurro.
    quien: String,
}

impl Default for Caja {
    fn default() -> Self {
        Self { canal: 0, sin_susurros: false, sin_avisos: false, sin_registro: false, marco: false, susurra: true, renglones: AL_EMPEZAR, fondo: 0.6, solo_susurros: false, dichos: default(), amigos: default(), quien: String::new() }
    }
}

impl Caja {
    /// El siguiente susurro sera para el.
    pub fn para(&mut self, quien: &str) {
        quien.clone_into(&mut self.quien);
    }

    pub fn avisos(&self) -> bool {
        !self.sin_avisos
    }
}

#[derive(Component)]
struct Registro;

pub struct CajaPlugin;

impl Plugin for CajaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Caja>()
            .init_resource::<Senalada>()
            .add_systems(OnEnter(Fase::Mundo), crear)
            .add_systems(Update, (oir.run_if(resource_exists::<Red>), (teclas, pulsar, escribir, repasar, senalar, mostrar).chain().run_if(in_state(Fase::Mundo)).run_if(resource_exists::<Red>)).chain());
    }
}

fn entera() -> Node {
    Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: percent(100), height: percent(100), ..default() }
}

fn crear(mut commands: Commands, viejos: Query<(), With<Registro>>) {
    if viejos.is_empty() {
        commands.spawn((DespawnOnExit(Fase::Mundo), Registro, Abierta { nombre: "chat_log", datos: Valor::Nulo }, entera(), Pickable::IGNORE));
    }
}

impl Charla {
    /// Lo que dice alguien, o nadie, partido en los renglones que haga falta.
    pub fn dice(&mut self, quien: Option<&str>, texto: &str, clase: &'static str) {
        let entero = quien.map_or_else(|| texto.to_owned(), |q| format!("{q}{DICE}{texto}"));
        for (i, texto) in partir(&entero, ANCHO, NATIVA as f32).into_iter().enumerate() {
            self.lineas.push_back(Linea { texto, clase, quien: quien.filter(|_| i == 0).map(str::to_owned) });
        }
        while self.lineas.len() > CABEN {
            self.lineas.pop_front();
        }
    }

    pub fn ultimas(&self) -> impl DoubleEndedIterator<Item = &String> {
        self.lineas.iter().map(|l| &l.texto)
    }
}

/// Para quienes es un mensaje, segun como empieza, y lo que queda de el. Lo de `#` lo dicen los maestros del juego.
pub fn canal(t: &str) -> (&'static str, &str) {
    [("~", "party"), ("@@", "union"), ("@", "guild"), ("$", "gens"), ("#", "gm")].into_iter().find_map(|(p, c)| Some((c, t.strip_prefix(p)?))).unwrap_or(("chat", t))
}

fn oir(mut recibidos: MessageReader<Recibido>, mut charla: ResMut<Charla>, caja: Res<Caja>) {
    for Recibido(m) in recibidos.read() {
        let Some(c) = juego::ChatMessage::leer(m).filter(|_| matches!(m.get(2), Some(0 | 2))) else { continue };
        let (quien, que) = (c.sender(), c.message());
        if m.get(2) == Some(&2) {
            if !caja.sin_susurros {
                charla.dice(Some(&quien), &que, "whisper");
            }
            continue;
        }
        let (clase, que) = canal(&que);
        charla.dice(Some(&quien), que, clase);
    }
}

fn teclas(teclas: Res<ButtonInput<KeyCode>>, mut caja: ResMut<Caja>, mut bajar: MessageWriter<Bajar>, entradas: Query<(), With<Entrada>>) {
    if teclas.just_pressed(KeyCode::F2) {
        caja.solo_susurros = !caja.solo_susurros;
    }
    if teclas.just_pressed(KeyCode::F3) {
        caja.susurra = !caja.susurra;
    }
    if teclas.just_pressed(KeyCode::F5) && !entradas.is_empty() {
        caja.marco = !caja.marco;
    }
    if !caja.marco {
        return;
    }
    if teclas.just_pressed(KeyCode::F4) {
        caja.renglones = siguiente(caja.renglones);
    }
    let pagina = caja.renglones as f32 * RENGLON;
    for (t, cuanto) in [(KeyCode::PageUp, -pagina), (KeyCode::PageDown, pagina)] {
        if teclas.just_pressed(t) {
            bajar.write(Bajar("chat_log", cuanto));
        }
    }
}

fn siguiente(renglones: usize) -> usize {
    if renglones + PASO > MAS { PASO } else { renglones + PASO }
}

fn pulsar(mut sucesos: MessageReader<Suceso>, mut caja: ResMut<Caja>, ventana: Single<&Window, With<PrimaryWindow>>, escala: Res<UiScale>) {
    for s in sucesos.read().filter(|s| matches!(s.pantalla, "chat_input" | "chat_log")) {
        match s.nombre.as_str() {
            "chat_set_type" => caja.canal = s.argumentos.first().map_or(0, |a| a.numero() as usize),
            "chat_toggle_whisper_block" => caja.sin_susurros = !caja.sin_susurros,
            "chat_toggle_system" => caja.sin_avisos = !caja.sin_avisos,
            "chat_toggle_chatlog" => caja.sin_registro = !caja.sin_registro,
            "chat_toggle_frame" => caja.marco = !caja.marco,
            "chat_size_step" => caja.renglones = siguiente(caja.renglones),
            "chat_alpha_step" => caja.fondo = if caja.fondo + 0.2 > 0.9 { 0.2 } else { caja.fondo + 0.2 },
            // El borde de arriba sigue al raton, de tres en tres renglones.
            "chat_resize_drag" => {
                let Some(raton) = ventana.cursor_position() else { continue };
                let alto = ventana.height() / escala.0 - SOBRE_EL_CUADRO - raton.y / escala.0;
                let n = ((alto / RENGLON / PASO as f32).round() as usize).clamp(1, MAS / PASO) * PASO;
                if caja.renglones != n {
                    caja.renglones = n;
                }
            }
            _ => {}
        }
    }
}

/// Enter abre el cuadro, y envia.
fn escribir(
    mut commands: Commands,
    teclas: Res<ButtonInput<KeyCode>>,
    mut entradas: Query<(Entity, &mut Abierta), With<Entrada>>,
    campos: Query<(Entity, &Cuadro, &EditableText)>,
    nuevos: Query<(Entity, &Cuadro), Added<Cuadro>>,
    padres: Query<&ChildOf>,
    red: Res<Red>,
    (mut foco, mut caja, mut charla): (ResMut<InputFocus>, ResMut<Caja>, ResMut<Charla>),
    mut invitar: MessageWriter<crate::comunidad::Invitar>,
) {
    let Ok((e, mut abierta)) = entradas.single_mut() else {
        // Enter no abre el chat cuando se esta escribiendo en otra ventana.
        if teclas.just_pressed(KeyCode::Enter) && campos.is_empty() {
            commands.spawn((DespawnOnExit(Fase::Mundo), Entrada, Abierta { nombre: "chat_input", datos: datos_entrada(&caja, "") }, entera(), Pickable::IGNORE));
        }
        return;
    };
    let suyo = |x: Entity| padres.iter_ancestors(x).any(|p| p == e);
    let de = |n: u8| campos.iter().find(|(x, c, _)| c.orden == n && suyo(*x)).map(|(_, _, t)| t.value().into_iter().collect::<String>()).unwrap_or_default();
    if let Some((x, _)) = nuevos.iter().find(|(x, c)| c.orden == 1 && suyo(*x)) {
        foco.set(x, FocusCause::Navigated);
    }
    if teclas.just_pressed(KeyCode::Enter) {
        let (quien, que) = (de(0), de(1));
        let quien = if caja.susurra { quien.trim().to_owned() } else { String::new() };
        caja.quien.clone_from(&quien);
        decir(&que, &quien, &red, &mut caja, &mut charla, &mut commands, &mut invitar);
    }
    if teclas.just_pressed(KeyCode::Enter) || teclas.just_pressed(KeyCode::Escape) {
        commands.entity(e).despawn();
        foco.clear();
        return;
    }
    if caja.is_changed() {
        // Lo que ya se habia escrito se queda.
        let (quien, que) = (de(0), de(1));
        if !quien.is_empty() && caja.quien != quien {
            caja.bypass_change_detection().quien = quien;
        }
        let datos = datos_entrada(&caja, &que);
        if abierta.datos != datos {
            abierta.datos = datos;
        }
    }
}

fn datos_entrada(c: &Caja, escrito: &str) -> Valor {
    const AYUDAS: [&str; 10] = ["RegularChat", "PartyChat", "GuiltChat", "GensChatOnOff", "WhisperBlockOnOff", "SystemMessagePopUp", "ChatDisplayOnOffF2", "ChatWindowBackgroundOnOffF5", "SizeAdjustmentF4", "TransparencyAdjustment"];
    let mut d: Vec<(String, Valor)> = AYUDAS.iter().enumerate().map(|(i, a)| (format!("hint_{i}"), txt(a).into())).collect();
    d.extend([
        ("input_msg_type".to_owned(), (c.canal as f64).into()),
        ("block_whisper".into(), c.sin_susurros.into()),
        ("show_system".into(), (!c.sin_avisos).into()),
        ("show_chat_log".into(), (!c.sin_registro).into()),
        ("show_frame".into(), c.marco.into()),
        ("whisper_send".into(), c.susurra.into()),
        ("whisper_id".into(), c.quien.as_str().into()),
        ("max_whisper_id".into(), 10.0.into()),
        ("chat_text".into(), escrito.into()),
    ]);
    Valor::mapa(d)
}

/// Envia lo escrito a quien toque.
fn decir(que: &str, quien: &str, red: &Red, caja: &mut Caja, charla: &mut Charla, commands: &mut Commands, invitar: &mut MessageWriter<crate::comunidad::Invitar>) {
    let que = que.trim();
    if que.is_empty() {
        return;
    }
    if let Some(i) = crate::comunidad::Invitar::de(que) {
        invitar.write(i);
        return;
    }
    let yo = red.elegido().map_or("", |e| e.nombre.as_str());
    if !quien.is_empty() {
        red.enviar(envio::whisper_message(quien, que));
        charla.dice(Some(yo), que, "whisper");
        recordar(&mut caja.amigos, quien);
        return;
    }
    // Las ordenes que empiezan por una barra van siempre tal cual.
    let marca = if que.starts_with('/') { "" } else { ["", "~", "@", "$"].get(caja.canal).copied().unwrap_or_default() };
    commands.write_message(crate::saludos::Dicho(que.to_owned()));
    let entero = format!("{marca}{que}");
    red.enviar(envio::public_chat_message(yo, &entero));
    recordar(&mut caja.dichos, &entero);
}

fn recordar((l, i): &mut (Vec<String>, usize), que: &str) {
    l.retain(|x| x != que);
    l.push(que.to_owned());
    if l.len() > RECUERDA {
        l.remove(0);
    }
    *i = l.len();
}

/// Las flechas repasan lo que se dijo, o a quienes se susurro.
fn repasar(teclas: Res<ButtonInput<KeyCode>>, foco: Res<InputFocus>, mut campos: Query<(Entity, &Cuadro, &mut EditableText)>, padres: Query<&ChildOf>, entradas: Query<(), With<Entrada>>, mut caja: ResMut<Caja>) {
    let paso = match (teclas.just_pressed(KeyCode::ArrowUp), teclas.just_pressed(KeyCode::ArrowDown)) {
        (true, false) => -1,
        (false, true) => 1,
        _ => return,
    };
    let Some((_, c, mut t)) = foco.get().and_then(|f| campos.get_mut(f).ok()).filter(|(e, ..)| padres.iter_ancestors(*e).any(|p| entradas.contains(p))) else { return };
    let caja = caja.bypass_change_detection();
    let (l, i) = if c.orden == 0 { &mut caja.amigos } else { &mut caja.dichos };
    if l.is_empty() {
        return;
    }
    // Despues del ultimo viene el primero. El que acaba de decir algo empieza por lo ultimo.
    *i = (*i as isize + paso).rem_euclid(l.len() as isize + isize::from(paso < 0 && *i == l.len())) as usize;
    let Some(nuevo) = l.get(*i) else { return };
    t.queue_edit(TextEdit::SelectAll);
    t.queue_edit(TextEdit::Insert(nuevo.as_str().into()));
}

/// El renglon que hay bajo el raton, si lo dice alguien: con el boton derecho se le susurra.
fn senalar(
    botones: Res<ButtonInput<MouseButton>>,
    ventana: Single<&Window, With<PrimaryWindow>>,
    piezas: Query<(&Pieza, &ComputedNode, &UiGlobalTransform, &InheritedVisibility)>,
    charla: Res<Charla>,
    mut caja: ResMut<Caja>,
    mut senalada: ResMut<Senalada>,
) {
    let raton = ventana.physical_cursor_position();
    let dentro = |n: &ComputedNode, t: &UiGlobalTransform| raton.and_then(|r| Some(t.try_inverse()?.transform_point2(r).abs())).is_some_and(|p| p.x <= n.size.x / 2.0 && p.y <= n.size.y / 2.0);
    let de = |id: &'static str| piezas.iter().filter(move |p| p.0.pantalla == "chat_log" && p.0.id == id && p.3.get());
    let en_la_lista = de("lines").any(|(_, n, t, _)| dentro(n, t));
    let visibles: Vec<&Linea> = charla.lineas.iter().filter(|l| !caja.solo_susurros || l.clase == "whisper").collect();
    let cual = de("linea").filter(|_| en_la_lista).find(|(_, n, t, _)| dentro(n, t)).map(|p| p.0.numero).filter(|i| visibles.get(*i).is_some_and(|l| l.quien.is_some()));
    if senalada.0 != cual {
        senalada.0 = cual;
    }
    if botones.just_pressed(MouseButton::Right) && let Some(q) = cual.and_then(|i| visibles.get(i)).and_then(|l| l.quien.as_ref()) {
        caja.quien.clone_from(q);
    }
}

#[derive(Resource, Default)]
struct Senalada(Option<usize>);

fn mostrar(charla: Res<Charla>, caja: Res<Caja>, senalada: Res<Senalada>, mut registro: Query<(&mut Abierta, &mut Visibility), With<Registro>>) {
    let Ok((mut r, mut v)) = registro.single_mut() else { return };
    v.set_if_neq(if caja.sin_registro { Visibility::Hidden } else { Visibility::Inherited });
    if !(charla.is_changed() || caja.is_changed() || senalada.is_changed() || r.is_added()) {
        return;
    }
    let lineas = charla.lineas.iter().filter(|l| !caja.solo_susurros || l.clase == "whisper").map(|l| Valor::mapa([("text", Valor::from(l.texto.as_str())), ("kind", l.clase.into()), ("has_id", l.quien.is_some().into())]));
    let alto = f64::from(RENGLON) * caja.renglones as f64;
    let datos = Valor::mapa([
        ("lines", lineas.collect::<Vec<_>>().into()),
        ("text_px", Valor::Numero(NATIVA)),
        ("line_px", TEXTO.into()),
        ("row_px", f64::from(RENGLON).into()),
        ("panel_height", (alto + 10.0).into()),
        ("client_height", alto.into()),
        ("show_frame", caja.marco.into()),
        ("back_alpha", f64::from(caja.fondo).into()),
        ("pointed_index", senalada.0.map_or(-1.0, |i| i as f64).into()),
    ]);
    if r.datos != datos {
        r.datos = datos;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_marca_es_de_un_canal() {
        assert_eq!(["hola", "~hola", "@hola", "@@hola", "$hola", "#hola"].map(|t| canal(t).0), ["chat", "party", "guild", "union", "gens", "gm"]);
        assert_eq!(canal("@@hola").1, "hola");
    }

    #[test]
    fn el_tamano_da_la_vuelta() {
        assert_eq!([3, 6, 9, 12, 15].map(siguiente), [6, 9, 12, 15, 3]);
    }

    #[test]
    fn se_recuerda_una_vez_cada_cosa() {
        let mut m = (vec![], 0);
        ["a", "b", "a"].iter().for_each(|x| recordar(&mut m, x));
        assert_eq!(m, (vec!["b".to_owned(), "a".to_owned()], 2));
    }
}
