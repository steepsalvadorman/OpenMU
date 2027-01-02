//! Lo que se lee sobre el mundo: el nombre y lo que dice cada uno, el del monstruo que se senala y el de lo que hay en el suelo.

use crate::{
    actores::{Actor, Catalogos, Criatura, Heroe, Jugador, RatonEnVentana, casilla_del_raton},
    bolsa::EnSuelo,
    combate::{Ficha, Muerto, bajo_el_raton},
    detalle::Contador,
    ejes::U,
    gremio::Gremio,
    mapas::Terreno,
    mundo::{Fase, Recibido},
    ventanas::{NATIVA, fuente},
};
use bevy::{ecs::system::SystemParam, prelude::*, text::LineHeight, window::PrimaryWindow};
use mu_datos::{detalle::ancho, monstruos::Clase};
use mu_red::paquetes::juego;
use std::collections::HashMap;

/// Los fotogramas del original en un segundo.
const RITMO: f32 = 25.0;
const LINEA: f32 = 10.0;
/// La caja del cuerpo de un jugador, y lo que se separa de ella el texto, en unidades del MU.
const CAJA: f32 = 120.0;
const APARTE: f32 = 60.0;

/// Si es heroe o asesino, de 0 a 6.
#[derive(Component, Clone, Copy)]
pub struct Fama(pub u8);

/// Que hay bajo el raton.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Que {
    Objeto,
    Npc,
    Jugador,
    Monstruo,
}

#[derive(Resource, Default)]
pub struct Senalado(pub Option<(Entity, Que)>);

#[derive(Component)]
struct Cartel(Entity, f32);

/// El nombre del monstruo, arriba en el centro, y el de los objetos del suelo.
#[derive(Component)]
struct Suelto;

#[derive(Default)]
struct Dicho {
    /// Lo que queda de ver su nombre, y cada una de las dos lineas que dijo.
    nombre: f32,
    textos: [(String, f32); 2],
}

impl Dicho {
    /// Lo nuevo va debajo. Una frase larga ocupa las dos lineas.
    fn decir(&mut self, t: &str) {
        let largo = t.chars().count();
        let vida = largo as f32 * 2.0 + 160.0;
        let [nueva, vieja] = &mut self.textos;
        if nueva.1 > 0.0 {
            *vieja = std::mem::take(nueva);
        }
        if largo < 20 {
            *nueva = (t.to_owned(), vida);
            return;
        }
        let medio = t.char_indices().nth(largo / 2).map_or(0, |c| c.0);
        let corte = t.get(..=medio).and_then(|a| a.rfind(' ')).or_else(|| t.find(' '));
        let (a, b) = corte.and_then(|c| t.split_at_checked(c)).unwrap_or((t, ""));
        *vieja = (a.to_owned(), vida);
        *nueva = (b.trim_start().to_owned(), vida);
    }
}

#[derive(Resource, Default)]
struct Dichos(HashMap<Entity, Dicho>);

pub struct NombresPlugin;

impl Plugin for NombresPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Senalado>()
            .init_resource::<Dichos>()
            .add_systems(Update, (senalar, oir, escribir, sueltos).chain().run_if(in_state(Fase::Mundo)).run_if(resource_exists::<Terreno>))
            .add_systems(OnExit(Fase::Mundo), |mut d: ResMut<Dichos>, mut s: ResMut<Senalado>| (d.0.clear(), s.0 = None).0)
            .add_systems(PostUpdate, seguir.after(TransformSystems::Propagate).before(bevy::ui::UiSystems::Layout).run_if(in_state(Fase::Mundo)));
    }
}

#[derive(SystemParam)]
struct Mundo<'w, 's> {
    camara: Query<'w, 's, (&'static Camera, &'static GlobalTransform), With<crate::camara::CamaraMapa>>,
    terreno: Res<'w, Terreno>,
    catalogos: Res<'w, Catalogos>,
    criaturas: Query<'w, 's, (Entity, &'static Actor, &'static GlobalTransform, &'static Criatura), Without<Muerto>>,
    jugadores: Query<'w, 's, (Entity, &'static Actor, &'static GlobalTransform), (With<Jugador>, Without<Heroe>)>,
    suelo: Query<'w, 's, (Entity, &'static EnSuelo)>,
}

fn senalar(encima: Res<RatonEnVentana>, ventana: Single<&Window, With<PrimaryWindow>>, m: Mundo, mut s: ResMut<Senalado>) {
    let buscar = || {
        let c = m.camara.single().ok().filter(|_| !encima.0)?;
        if let Some(casilla) = casilla_del_raton(&ventana, c, &m.terreno)
            && let Some((e, _)) = m.suelo.iter().find(|(_, s)| s.casilla == casilla)
        {
            return Some((e, Que::Objeto));
        }
        let id = bajo_el_raton(&ventana, c, m.criaturas.iter().map(|(_, a, t, _)| (a, t)).chain(m.jugadores.iter().map(|(_, a, t)| (a, t))))?;
        if let Some((e, _, _, cr)) = m.criaturas.iter().find(|c| c.1.id == id) {
            let npc = m.catalogos.monstruos.de(cr.numero).is_some_and(|x| x.clase == Clase::Npc);
            return Some((e, if npc { Que::Npc } else { Que::Monstruo }));
        }
        m.jugadores.iter().find(|j| j.1.id == id).map(|j| (j.0, Que::Jugador))
    };
    let nuevo = buscar();
    if s.0 != nuevo {
        s.0 = nuevo;
    }
}

/// Lo que dicen los jugadores cerca y los personajes del juego.
fn oir(
    mut commands: Commands,
    tiempo: Res<Time>,
    mut recibidos: MessageReader<Recibido>,
    senalado: Res<Senalado>,
    todos: Query<(Entity, &Actor, Option<&Jugador>)>,
    heroe: Query<(), With<Heroe>>,
    mut dichos: ResMut<Dichos>,
    mut ficha: ResMut<Ficha>,
) {
    let paso = tiempo.delta_secs() * RITMO;
    dichos.0.retain(|e, d| {
        d.nombre -= paso;
        d.textos.iter_mut().for_each(|t| t.1 -= paso);
        todos.contains(*e) && (d.nombre > 0.0 || d.textos.iter().any(|t| t.1 > 0.0))
    });
    for Recibido(m) in recibidos.read() {
        if let Some(c) = juego::ChatMessage::leer(m).filter(|_| m.get(2) == Some(&0)) {
            let quien = c.sender();
            // Lo del party y el gremio no se dice en alto.
            if let Some((e, ..)) = todos.iter().find(|t| t.2.is_some_and(|j| j.nombre == quien)) {
                let que = c.message();
                if let ("chat" | "gm", que) = crate::charla::caja::canal(&que) {
                    dichos.0.entry(e).or_default().decir(que);
                }
            }
        } else if let Some(h) = juego::HeroStateChanged::leer(m) {
            if let Some((e, ..)) = todos.iter().find(|t| t.1.id == h.player_id() & 0x7FFF) {
                commands.entity(e).try_insert(Fama(h.new_state()));
                if heroe.contains(e) {
                    ficha.estado = h.new_state();
                }
            }
        } else if let Some(o) = juego::ObjectMessage::leer(m).filter(|_| m.get(2) == Some(&1))
            && let Some((e, ..)) = todos.iter().find(|t| t.1.id == o.object_id() & 0x7FFF)
        {
            dichos.0.entry(e).or_default().decir(&o.message());
        }
    }
    if let Some((e, Que::Npc | Que::Jugador)) = senalado.0 {
        let d = dichos.0.entry(e).or_default();
        d.nombre = d.nombre.max(10.0);
    }
}

/// Una linea del cartel: texto, color y fondo.
type Renglon = (String, Color, Color);

fn escribir(
    mut commands: Commands,
    dichos: Res<Dichos>,
    gremio: Res<Gremio>,
    ficha: Res<Ficha>,
    catalogos: Res<Catalogos>,
    actores: Query<(&Actor, Option<&Jugador>, Option<&Criatura>, Option<&Fama>, Has<Heroe>)>,
    mut puestos: Local<HashMap<Entity, (Entity, Vec<Renglon>)>>,
) {
    puestos.retain(|e, (cartel, _)| {
        let sigue = dichos.0.contains_key(e);
        if !sigue {
            commands.entity(*cartel).try_despawn();
        }
        sigue
    });
    for (e, d) in &dichos.0 {
        let Ok((a, jugador, criatura, fama, yo)) = actores.get(*e) else { continue };
        let mut invocado = None;
        let nombre = match (jugador, criatura) {
            (Some(j), _) => j.nombre.as_str(),
            (_, Some(c)) => invocado.insert(c.nombre(&catalogos)).as_str(),
            _ => continue,
        };
        let alto = APARTE + criatura.and_then(|c| catalogos.monstruos.de(c.numero)).map_or(CAJA, |m| m.caja);
        // Propio, del mismo gremio (o los dos sin el) y los demas.
        let (claro, fondo) = match () {
            () if yo => (Color::srgb_u8(200, 255, 0), Color::srgba_u8(60, 100, 0, 150)),
            () if gremio.es_de_los_mios(a.id) => (Color::srgb_u8(200, 255, 0), Color::srgba_u8(20, 50, 80, 150)),
            () => (Color::srgb_u8(230, 230, 255), Color::srgba_u8(10, 30, 50, 150)),
        };
        let fama = if criatura.is_some() { 0 } else if yo { ficha.estado } else { fama.map_or(3, |f| f.0) };
        let color = match fama {
            0 => Color::srgb_u8(150, 255, 240),
            1 => Color::srgb_u8(100, 120, 255),
            2 => Color::srgb_u8(140, 180, 255),
            3 => Color::srgb_u8(200, 220, 255),
            4 => Color::srgb_u8(255, 150, 60),
            5 => Color::srgb_u8(255, 80, 30),
            _ => Color::srgb_u8(255, 0, 0),
        };
        let mut l: Vec<Renglon> = gremio.letrero(a.id).map(|g| (g, claro, fondo)).into_iter().collect();
        l.push((nombre.to_owned(), color, fondo));
        let [nueva, vieja] = &d.textos;
        for (t, vida) in [vieja, nueva].into_iter().filter(|t| t.1 > 0.0) {
            l.push((t.clone(), Color::srgba_u8(230, 220, 200, if *vida < 10.0 { 128 } else { 255 }), Color::srgba_u8(10, 30, 50, 150)));
        }
        if puestos.get(e).is_some_and(|p| p.1 == l) {
            continue;
        }
        if let Some((viejo, _)) = puestos.remove(e) {
            commands.entity(viejo).try_despawn();
        }
        let largo = l.iter().map(|t| ancho(&t.0)).fold(ancho(nombre) + 3.0, f32::max);
        let cartel = commands.spawn((Cartel(*e, alto), DespawnOnExit(Fase::Mundo), caja(largo, l.len()), Visibility::Hidden, GlobalZIndex(-4), Pickable::IGNORE)).with_children(|p| l.iter().for_each(|r| renglon(p, r, false))).id();
        puestos.insert(*e, (cartel, l));
    }
}

fn caja(largo: f32, lineas: usize) -> Node {
    Node { position_type: PositionType::Absolute, width: px(largo), height: px(LINEA * lineas as f32), flex_direction: FlexDirection::Column, ..default() }
}

fn renglon(p: &mut ChildSpawnerCommands, (t, color, fondo): &Renglon, gruesa: bool) {
    p.spawn((Node { height: px(LINEA), flex_shrink: 0.0, ..default() }, BackgroundColor(*fondo), Pickable::IGNORE)).with_child((
        Text::new(t.as_str()),
        fuente(NATIVA as f32, gruesa),
        LineHeight::Px(LINEA),
        TextLayout::linebreak(LineBreak::NoWrap),
        TextColor(*color),
        Pickable::IGNORE,
    ));
}

/// Cada cartel, centrado sobre su dueno y sin salirse de la pantalla.
fn seguir(
    camara: Query<(&Camera, &GlobalTransform), With<crate::camara::CamaraMapa>>,
    ventana: Single<&Window, With<PrimaryWindow>>,
    escala: Res<UiScale>,
    lugares: Query<&GlobalTransform>,
    mut carteles: Query<(&Cartel, &mut Node, &mut Visibility)>,
) {
    let Ok((c, g)) = camara.single() else { return };
    let pantalla = ventana.size() / escala.0;
    for (cartel, mut n, mut v) in &mut carteles {
        let lugar = lugares.get(cartel.0).ok().and_then(|t| c.world_to_viewport(g, t.translation() + Vec3::Y * cartel.1 * U).ok());
        let (Some(p), Val::Px(w), Val::Px(h)) = (lugar, n.width, n.height) else {
            v.set_if_neq(Visibility::Hidden);
            continue;
        };
        let p = p / escala.0;
        (n.left, n.top) = (px((p.x - w / 2.0).clamp(0.0, (pantalla.x - w).max(0.0))), px((p.y - h).clamp(0.0, (pantalla.y - h).max(0.0))));
        v.set_if_neq(Visibility::Inherited);
    }
}

/// El nombre del monstruo senalado va arriba; el de un objeto, junto al raton, y con Alt se ven todos.
fn sueltos(
    mut commands: Commands,
    teclas: Res<ButtonInput<KeyCode>>,
    senalado: Res<Senalado>,
    ventana: Single<&Window, With<PrimaryWindow>>,
    escala: Res<UiScale>,
    contador: Contador,
    m: Mundo,
    lugares: Query<&GlobalTransform>,
    viejos: Query<Entity, With<Suelto>>,
    mut antes: Local<Vec<(Renglon, bool, Vec2)>>,
) {
    let mut l: Vec<(Renglon, bool, Vec2)> = vec![];
    if let Some((e, Que::Monstruo)) = senalado.0
        && let Ok(x) = m.criaturas.get(e)
    {
        l.push(((x.3.nombre(&m.catalogos), Color::srgb_u8(255, 230, 200), Color::srgb_u8(100, 0, 0)), false, Vec2::new(ventana.width() / escala.0 / 2.0, 2.0)));
    }
    let todos = teclas.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    for (e, s) in &m.suelo {
        let aqui = senalado.0 == Some((e, Que::Objeto));
        if !(aqui || todos) {
            continue;
        }
        let punto = if aqui {
            ventana.cursor_position()
        } else {
            m.camara.single().ok().zip(lugares.get(e).ok()).and_then(|((c, g), t)| c.world_to_viewport(g, t.translation()).ok())
        };
        if let (Some(p), Some(x)) = (punto, contador.etiqueta(s)) {
            let color = |c: &str| crate::pantallas::color(c).unwrap_or(Color::WHITE);
            l.push(((x.texto.clone(), color(&x.color), color(&x.fondo)), x.gruesa, p / escala.0 - Vec2::Y * 15.0));
        }
    }
    if *antes == l {
        return;
    }
    for e in &viejos {
        commands.entity(e).try_despawn();
    }
    for (r, gruesa, p) in &l {
        // Un nodo sin ancho centrado en su punto.
        commands.spawn((Suelto, DespawnOnExit(Fase::Mundo), Node { position_type: PositionType::Absolute, left: px(p.x), top: px(p.y), width: px(0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() }, GlobalZIndex(-2), Pickable::IGNORE)).with_children(|c| renglon(c, r, *gruesa));
    }
    *antes = l;
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_que_se_dice_sube_y_lo_largo_se_parte() {
        let mut d = Dicho::default();
        d.decir("hola");
        d.decir("que tal");
        assert_eq!(d.textos.each_ref().map(|t| t.0.as_str()), ["que tal", "hola"]);
        d.decir("una frase bastante mas larga que las otras");
        assert_eq!(d.textos.each_ref().map(|t| t.0.as_str()), ["mas larga que las otras", "una frase bastante"]);
    }
}
