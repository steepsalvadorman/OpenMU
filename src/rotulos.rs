//! El cursor del juego, el rotulo de consejos que corre por arriba y los avisos del centro.

use crate::idioma::{codigo, con};
use crate::{
    Datos,
    actores::{Actor, Heroe},
    bolsa::Bolsa,
    combate::Ficha,
    figuras::Figuras,
    mapas::Terreno,
    mundo::Fase,
    nombres::{Que, Senalado},
    ventanas::{NATIVA, fuente},
};
use bevy::{prelude::*, text::LineHeight, window::{CursorOptions, PrimaryWindow}};
use mu_datos::detalle::ancho;
use std::collections::VecDeque;

/// Los fotogramas del original en un segundo: sus cuentas van por ellos.
const RITMO: f32 = 25.0;
const CURSOR: f32 = 24.0;
const ANCHO: f32 = 640.0;

#[derive(Component)]
struct Cursor;

#[derive(Component)]
struct Banda;

#[derive(Component)]
struct Corre;

#[derive(Component)]
struct Tablon;

/// Un nivel tope y los consejos que se dan hasta el.
type Consejos = (u16, Vec<String>);

/// Los consejos de `Local/*/slide_*.bmd`, y el que esta pasando.
#[derive(Resource, Default)]
struct Rotulo {
    idioma: &'static str,
    espera: f32,
    velocidad: f32,
    consejos: Vec<Consejos>,
    texto: String,
    x: f32,
    va: f32,
    alfa: f32,
    /// Lo que falta para el siguiente.
    falta: f32,
    cuenta: u32,
}

/// Los seis avisos del centro: cada uno con su texto, y si es del gremio.
#[derive(Resource, Default)]
pub struct Avisos {
    lineas: VecDeque<(String, bool)>,
    edad: f32,
}

impl Avisos {
    const CABEN: usize = 6;
    /// Cada cuanto sube una linea, en fotogramas.
    const VIDA: f32 = 300.0;

    fn sumar(&mut self, t: String, gremio: bool) {
        while self.lineas.len() >= Self::CABEN {
            self.lineas.pop_front();
        }
        self.lineas.push_back((t, gremio));
    }

    /// Una linea larga se parte en dos por el centro.
    pub fn decir(&mut self, t: &str, gremio: bool) {
        let t = if gremio { con("NoticeForGuildMembersS", &[&t]) } else { t.to_owned() };
        self.edad = 0.0;
        if ancho(&t) * 1.6 < 256.0 {
            self.sumar(t, gremio);
            return;
        }
        let medio = t.char_indices().nth(t.chars().count() / 2).map_or(0, |c| c.0);
        let corte = t.get(..=medio).and_then(|a| a.rfind(' ')).or_else(|| t.find(' '));
        match corte.and_then(|c| t.split_at_checked(c)) {
            Some((a, b)) => {
                self.sumar(a.to_owned(), gremio);
                self.sumar(b.trim_start().to_owned(), gremio);
            }
            None => self.sumar(t, gremio),
        }
    }
}

pub struct RotulosPlugin;

impl Plugin for RotulosPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Rotulo>()
            .init_resource::<Avisos>()
            .add_systems(Startup, crear)
            .add_systems(OnEnter(Fase::Mundo), colgar)
            .add_systems(Update, (correr, avisar).run_if(in_state(Fase::Mundo)))
            .add_systems(PostUpdate, mover_cursor.before(bevy::ui::UiSystems::Layout));
    }
}

fn crear(mut commands: Commands, mut raton: Query<&mut CursorOptions, With<PrimaryWindow>>) {
    for mut c in &mut raton {
        c.visible = false;
    }
    commands.spawn((
        Cursor,
        ImageNode::default(),
        Node { position_type: PositionType::Absolute, width: px(CURSOR), height: px(CURSOR), ..default() },
        UiTransform::default(),
        Visibility::Hidden,
        GlobalZIndex(i32::MAX),
        Pickable::IGNORE,
    ));
}

/// La imagen que toca segun lo que hay bajo el raton en el mapa.
fn imagen(s: &Senalado, terreno: Option<&Terreno>, heroe: &Query<&Actor, With<Heroe>>) -> Option<&'static str> {
    Some(match s.0?.1 {
        Que::Objeto => "CursorGet",
        Que::Npc => "CursorTalk",
        Que::Jugador => return None,
        Que::Monstruo => {
            let (x, y) = heroe.single().ok()?.casilla();
            // En la zona segura no se ataca.
            (terreno?.mapa.atributo(x, y) & 1 == 0).then_some("CursorAttack")?
        }
    })
}

fn mover_cursor(
    tiempo: Res<Time<Real>>,
    botones: Res<ButtonInput<MouseButton>>,
    ventana: Single<&Window, With<PrimaryWindow>>,
    escala: Res<UiScale>,
    bolsa: Res<Bolsa>,
    datos: Res<Datos>,
    (senalado, terreno): (Res<Senalado>, Option<Res<Terreno>>),
    heroe: Query<&Actor, With<Heroe>>,
    mut figuras: ResMut<Figuras>,
    mut imagenes: ResMut<Assets<Image>>,
    cursor: Single<(&mut ImageNode, &mut Node, &mut Visibility, &mut UiTransform), With<Cursor>>,
) {
    let (mut dibujo, mut n, mut v, mut giro) = cursor.into_inner();
    let Some(p) = ventana.cursor_position() else {
        v.set_if_neq(Visibility::Hidden);
        return;
    };
    let aprieta = botones.pressed(MouseButton::Left);
    let martillo = bolsa.repara.is_some();
    let nombre = imagen(&senalado, terreno.as_deref(), &heroe).unwrap_or(match (martillo, aprieta) {
        (true, _) => "CursorRepair",
        (_, true) => "CursorPush",
        _ => "Cursor",
    });
    let golpea = nombre == "CursorRepair" && aprieta;
    let textura = mu_datos::hallar(&datos.0.join(format!("Interface/{nombre}.png"))).and_then(|r| figuras.bypass_change_detection().textura(&r, &mut imagenes));
    let Some(textura) = textura else { return };
    if dibujo.image != textura {
        dibujo.image = textura;
    }
    // El de hablar tiene cuatro dibujos en la misma imagen.
    let cuadro = (nombre == "CursorTalk").then(|| {
        let paso = (tiempo.elapsed_secs() * 10.0) as u32 % 6;
        let lugar = Vec2::new(if paso % 2 == 1 { 32.0 } else { 0.0 }, if matches!(paso, 2..=4) { 32.0 } else { 0.0 });
        Rect::from_corners(lugar, lugar + 32.0)
    });
    if dibujo.rect != cuadro {
        dibujo.rect = cuadro;
    }
    // Apretado, el martillo gira alrededor de su centro.
    let hueco = if golpea { Vec2::new(5.0, 18.0) - CURSOR / 2.0 } else { Vec2::splat(-2.0) };
    giro.set_if_neq(UiTransform { rotation: Rot2::degrees(if golpea { -45.0 } else { 0.0 }), ..default() });
    let p = p / escala.0 + hueco;
    (n.left, n.top) = (px(p.x), px(p.y));
    v.set_if_neq(Visibility::Inherited);
}

/// Lee los consejos de un idioma: la espera, la velocidad y cinco tramos de niveles con hasta 32 textos.
fn leer(datos: &std::path::Path, idioma: &str) -> Option<(f32, f32, Vec<Consejos>)> {
    const TEXTO: usize = 256;
    const TRAMO: usize = 8 + 32 * TEXTO;
    let (carpeta, fin) = if idioma == "es" { ("Spn", "spn") } else { ("Eng", "eng") };
    let b = std::fs::read(mu_datos::hallar(&datos.join(format!("Local/{carpeta}/slide_{fin}.bmd")))?).ok()?;
    let b: Vec<u8> = b.iter().zip([0xFC_u8, 0xCF, 0xAB].iter().cycle()).map(|(a, c)| a ^ c).collect();
    let cuatro = |en: usize| b.get(en..en + 4).and_then(|t| <[u8; 4]>::try_from(t).ok());
    let entero = |en: usize| cuatro(en).map(i32::from_le_bytes);
    let tramos = (0..5).filter_map(|i| {
        let en = 8 + i * TRAMO;
        let cuantos = usize::try_from(entero(en + 4)?).ok()?.min(32);
        let textos = (0..cuantos).filter_map(|k| b.get(en + 8 + k * TEXTO..en + 8 + (k + 1) * TEXTO)).map(|t| {
            // El ingles viene en UTF-8 y el espanol en la codificacion antigua de Windows.
            let t = t.split(|c| *c == 0).next().unwrap_or_default();
            std::str::from_utf8(t).map_or_else(|_| t.iter().map(|b| char::from(*b)).collect(), str::to_owned)
        });
        Some((u16::try_from(entero(en)?).ok()?, textos.collect()))
    });
    Some((entero(0)? as f32, f32::from_le_bytes(cuatro(4)?), tramos.collect()))
}

fn colgar(mut commands: Commands, mut r: ResMut<Rotulo>, mut avisos: ResMut<Avisos>) {
    *r = Rotulo::default();
    *avisos = Avisos::default();
    commands.spawn((
        Banda,
        DespawnOnExit(Fase::Mundo),
        Node { position_type: PositionType::Absolute, left: px(0), top: px(-3), width: percent(100), height: px(16), ..default() },
        BackgroundColor(Color::NONE),
        GlobalZIndex(-3),
        Pickable::IGNORE,
    ));
    commands.spawn((
        Corre,
        DespawnOnExit(Fase::Mundo),
        Text::default(),
        fuente(NATIVA as f32, false),
        LineHeight::Px(10.0),
        TextLayout::linebreak(LineBreak::NoWrap),
        Node { position_type: PositionType::Absolute, top: px(0), ..default() },
        GlobalZIndex(-3),
        Pickable::IGNORE,
    ));
    commands.spawn((
        Tablon,
        DespawnOnExit(Fase::Mundo),
        Node { position_type: PositionType::Absolute, left: px(0), top: px(300), width: percent(100), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() },
        GlobalZIndex(20),
        Pickable::IGNORE,
    ));
}

fn correr(
    tiempo: Res<Time>,
    (datos, ajustes): (Res<Datos>, Res<crate::ajustes::Ajustes>),
    ficha: Res<Ficha>,
    ventana: Single<&Window, With<PrimaryWindow>>,
    escala: Res<UiScale>,
    mut r: ResMut<Rotulo>,
    mut banda: Single<&mut BackgroundColor, With<Banda>>,
    texto: Single<(&mut Text, &mut Node, &mut TextColor), With<Corre>>,
) {
    let (mut t, mut n, mut color) = texto.into_inner();
    let r = &mut *r;
    if r.idioma != codigo() {
        r.idioma = codigo();
        (r.espera, r.velocidad, r.consejos) = leer(&datos.0, r.idioma).unwrap_or((60.0, 2.5, vec![]));
    }
    let paso = tiempo.delta_secs() * RITMO;
    r.falta -= tiempo.delta_secs();
    if r.falta <= 0.0 && ficha.nivel > 0 {
        r.falta = r.espera.max(1.0);
        if r.alfa <= 0.0 && let Some((_, l)) = r.consejos.iter().find(|c| ficha.nivel <= c.0) {
            // El siguiente sale salteado, sin repetir el que acaba de pasar.
            r.cuenta = r.cuenta.wrapping_mul(31).wrapping_add((tiempo.elapsed_secs() * 1000.0) as u32 + 7);
            r.texto = l.get(r.cuenta as usize % l.len().max(1)).cloned().unwrap_or_default();
            (r.x, r.va) = (ANCHO, 0.0);
        }
    }
    if ajustes.sin_consejos {
        r.texto.clear();
    }
    let hay = !r.texto.is_empty();
    r.alfa = if hay { (r.alfa + 30.0 * paso).min(205.0) } else { 0.0 };
    banda.0 = Color::BLACK.with_alpha(r.alfa / 255.0);
    if !hay {
        if !t.0.is_empty() {
            t.0.clear();
        }
        return;
    }
    if t.0 != r.texto {
        t.0.clone_from(&r.texto);
    }
    // Con el raton encima se frena. Se va en cuanto salen sus cuatro primeras letras, como en el original.
    let encima = ventana.cursor_position().is_some_and(|p| p.y / escala.0 < 13.0);
    r.va = (r.va + if encima { -paso } else { paso }).clamp(0.0, r.velocidad);
    r.x -= r.va * paso;
    if r.x < -ancho(&r.texto.chars().take(4).collect::<String>()) {
        r.texto.clear();
    }
    let izquierda = px(r.x * ventana.width() / escala.0 / ANCHO);
    if n.left != izquierda {
        n.left = izquierda;
    }
    let alfa = ((if r.alfa > 180.0 { r.alfa } else { (r.alfa - 25.0).max(0.0) }) + 50.0) / 255.0;
    color.0 = Color::srgba_u8(230, 220, 200, 255).with_alpha(alfa.min(1.0));
}

fn avisar(mut commands: Commands, tiempo: Res<Time>, mut a: ResMut<Avisos>, tablon: Single<Entity, With<Tablon>>, mut antes: Local<(Vec<(String, bool)>, bool)>) {
    let a = a.bypass_change_detection();
    a.edad += tiempo.delta_secs() * RITMO;
    if a.edad >= Avisos::VIDA {
        a.edad = 0.0;
        a.sumar(String::new(), false);
    }
    // El dorado parpadea cada cinco fotogramas.
    let apagado = (tiempo.elapsed_secs() * RITMO) as u32 % 10 < 5;
    let hasta = a.lineas.iter().rposition(|l| !l.0.is_empty()).map_or(0, |i| i + 1);
    let ahora = (a.lineas.iter().take(hasta).cloned().collect::<Vec<_>>(), apagado);
    if *antes == ahora || (ahora.0.is_empty() && antes.0.is_empty()) {
        return;
    }
    commands.entity(*tablon).despawn_related::<Children>().with_children(|p| {
        for (t, gremio) in &ahora.0 {
            let mut fila = p.spawn((Node { height: px(13), ..default() }, Pickable::IGNORE));
            if t.is_empty() {
                continue;
            }
            let color = match (gremio, apagado) {
                (true, _) => Color::srgb_u8(100, 255, 200),
                (false, true) => Color::srgba_u8(255, 200, 80, 128),
                (false, false) => Color::srgb_u8(255, 200, 80),
            };
            fila.with_child((
                Text::new(t.as_str()),
                fuente(NATIVA as f32, true),
                LineHeight::Px(10.0),
                TextLayout::linebreak(LineBreak::NoWrap),
                TextColor(color),
                BackgroundColor(Color::srgba_u8(0, 0, 0, 128)),
                Node { height: px(10), ..default() },
                Pickable::IGNORE,
            ));
        }
    });
    *antes = ahora;
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_aviso_largo_se_parte_por_el_centro_y_caben_seis() {
        let mut a = Avisos::default();
        a.decir("Chaos Castle entrance is open and closes in 4 minute(s).", false);
        assert_eq!(a.lineas.iter().map(|l| l.0.as_str()).collect::<Vec<_>>(), ["Chaos Castle entrance is", "open and closes in 4 minute(s)."]);
        for _ in 0..9 {
            a.decir("corto", false);
        }
        assert_eq!(a.lineas.len(), Avisos::CABEN);
    }
}
