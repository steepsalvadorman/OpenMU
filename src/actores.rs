//! Todo lo que camina por el mapa: el heroe, otros jugadores, monstruos y NPC.

use crate::{
    ejes::*,
    figuras::{Colgante, Figurante, Figuras, Gesto, Huesos},
    mapas::{Llegada, Terreno},
    vestuario::{self, CUADROS, Estado},
};
use bevy::{picking::hover::HoverMap, prelude::*, window::PrimaryWindow};
use mu_datos::{Monstruos, Objetos, mapa::{CASILLA, ZONA_SEGURA}};
use mu_red::{Aspecto, Puesto};
use std::collections::{BTreeSet, VecDeque};

/// Los catalogos del juego, leidos al empezar.
#[derive(Resource)]
pub struct Catalogos {
    pub objetos: Objetos,
    pub monstruos: Monstruos,
}

#[derive(Component)]
pub struct Actor {
    /// Su numero en el servidor.
    pub id: u16,
    /// Posicion en unidades del MU.
    pub pos: Vec2,
    pub camino: VecDeque<(i32, i32)>,
    /// Grados; con 0 mira hacia -y.
    pub giro: f32,
    /// Segundos que lleva andando fuera de la ciudad.
    andando: f32,
    /// Espera en el escenario de elegir personaje: siempre a la misma altura, y su montura es mas grande.
    pub posa: bool,
    pub estado: Estado,
}

impl Actor {
    pub fn en(id: u16, x: u8, y: u8, direccion: u8) -> Self {
        Self {
            id,
            pos: centro((x.into(), y.into())),
            camino: VecDeque::new(),
            giro: giro_de(direccion),
            andando: 0.0,
            estado: Estado::default(),
            posa: false,
        }
    }

    pub fn casilla(&self) -> (i32, i32) {
        ((self.pos.x / CASILLA).floor() as i32, (self.pos.y / CASILLA).floor() as i32)
    }

    /// La casilla desde la que puede cambiar de camino: la siguiente si esta a medio paso.
    pub fn apoyo(&self) -> (i32, i32) {
        self.camino.front().copied().unwrap_or_else(|| self.casilla())
    }

    pub fn llevar_a(&mut self, x: u8, y: u8) {
        self.pos = centro((x.into(), y.into()));
        self.camino.clear();
    }

    /// Camina por el mapa hasta una casilla; si no hay camino, va en linea recta.
    pub fn caminar_a(&mut self, terreno: &Terreno, destino: (i32, i32)) {
        let apoyo = self.apoyo();
        let camino = if apoyo == destino { vec![] } else { terreno.mapa.camino(apoyo, destino) };
        let medio = self.camino.front().copied();
        self.camino.clear();
        self.camino.extend(medio);
        if camino.is_empty() && apoyo != destino {
            self.camino.push_back(destino);
        }
        self.camino.extend(camino);
    }
}

pub fn centro((x, y): (i32, i32)) -> Vec2 {
    (Vec2::new(x as f32, y as f32) + 0.5) * CASILLA
}

/// Los grados de una de las ocho direcciones del servidor.
pub fn giro_de(direccion: u8) -> f32 {
    (f32::from(direccion & 7) - 1.0) * 45.0
}

#[derive(Component)]
pub struct Heroe;

#[derive(Component, Clone, PartialEq)]
pub struct Jugador {
    pub nombre: String,
    pub aspecto: Aspecto,
}

#[derive(Component)]
pub struct Criatura {
    pub numero: u16,
    /// Quien la ha invocado.
    pub dueno: Option<String>,
}

impl Criatura {
    /// Su nombre en pantalla; el de una invocacion dice tambien de quien es.
    pub fn nombre(&self, catalogos: &Catalogos) -> String {
        let suyo = catalogos.monstruos.de(self.numero).map_or("", |m| m.nombre(crate::idioma::codigo()));
        match &self.dueno {
            Some(d) => crate::idioma::frase!("{} De {}", "{} of {}", suyo, d),
            None => suyo.to_owned(),
        }
    }
}

/// Las mejoras y los males de cualquiera que este a la vista, por su numero.
#[derive(Component, Default, Clone, PartialEq, Eq, Debug)]
pub struct Estados(pub BTreeSet<u8>);

/// Acaba de nacer: no estaba ahi antes de que se le viera.
#[derive(Component)]
pub struct Nuevo;

/// El heroe quiere ir andando a algun sitio: la red se lo cuenta al servidor.
#[derive(Message)]
pub struct Andar;

/// Lo que cae bajo el raton no es el mapa, sino una ventana.
#[derive(Resource, Default)]
pub struct RatonEnVentana(pub bool);

pub struct ActoresPlugin;

impl Plugin for ActoresPlugin {
    fn build(&self, app: &mut App) {
        let datos = &app.world().resource::<crate::Datos>().0;
        // Sin las tablas se ve el mapa, pero no la ropa ni los monstruos.
        let objetos = Objetos::cargar(datos).unwrap_or_else(|e| {
            error!("{e}");
            Objetos::default()
        });
        let monstruos = Monstruos::cargar(datos).unwrap_or_else(|e| {
            error!("{e}");
            Monstruos::default()
        });
        app.insert_resource(Catalogos { objetos, monstruos })
            .init_resource::<RatonEnVentana>()
            .add_message::<Andar>()
            .add_systems(Update, (mirar_ventanas, aparecer, elegir_destino, caminar, vestir, gestos, empunar, cabalgar).chain().run_if(resource_exists::<Terreno>))
            .add_systems(Update, |mut l: MessageReader<Llegada>, mut f: ResMut<Figuras>| {
                if l.read().last().is_some() {
                    f.limpiar();
                }
            });
    }
}

/// El caballero del modo sin conexion.
pub fn de_muestra() -> Jugador {
    let p = |grupo, numero| Some(Puesto { grupo, numero, brillo: 7, excelente: true, antiguo: false });
    Jugador {
        nombre: "Caballero".into(),
        aspecto: Aspecto {
            clase: 7,
            armas: [p(0, 26), p(0, 26)],
            ropa: [p(7, 45), p(8, 45), p(9, 45), p(10, 45), p(11, 45)],
            alas: p(12, 36),
            ..Aspecto::default()
        },
    }
}

fn mirar_ventanas(sobre: Res<HoverMap>, nodos: Query<(), With<crate::ventanas::Tapa>>, mut raton: ResMut<RatonEnVentana>) {
    raton.0 = sobre.values().flat_map(|m| m.keys()).any(|e| nodos.contains(*e));
}

/// Sin conexion, coloca al heroe al llegar a un mapa.
fn aparecer(
    mut llegadas: MessageReader<Llegada>,
    terreno: Res<Terreno>,
    red: Option<Res<crate::mundo::Red>>,
    mut opciones: ResMut<crate::Opciones>,
    mut heroe: Query<&mut Actor, With<Heroe>>,
) {
    if llegadas.read().last().is_none() || red.is_some() {
        return;
    }
    let Ok(mut h) = heroe.single_mut() else { return };
    // La casilla y el destino de la linea de ordenes solo valen para el primer mapa.
    let (x, y) = opciones.casilla.take().or_else(|| terreno.mapa.entrada()).unwrap_or((128, 128));
    h.pos = centro((x, y));
    h.camino = opciones.destino.take().map(|d| terreno.mapa.camino((x, y), d)).unwrap_or_default().into();
}

/// La casilla que hay bajo el raton.
pub fn casilla_del_raton(ventana: &Window, camara: (&Camera, &GlobalTransform), terreno: &Terreno) -> Option<(i32, i32)> {
    let rayo = camara.0.viewport_to_world(camara.1, ventana.cursor_position()?).ok()?;
    let p = (0..600).map(|i| rayo.get_point(i as f32 * 0.1)).find(|p| p.y <= terreno.mapa.altura(p.x / U, -p.z / U) * U)?;
    Some((p.x.floor() as i32, (-p.z).floor() as i32))
}

/// Clic o boton mantenido: camina hasta la casilla que hay bajo el raton.
pub fn elegir_destino(
    botones: Res<ButtonInput<MouseButton>>,
    encima: Res<RatonEnVentana>,
    ventana: Single<&Window, With<PrimaryWindow>>,
    camara: Single<(&Camera, &GlobalTransform), With<crate::camara::CamaraMapa>>,
    terreno: Res<Terreno>,
    mut heroe: Query<&mut Actor, With<Heroe>>,
    mut ultimo: Local<Option<(i32, i32)>>,
    mut andar: MessageWriter<Andar>,
    objetivo: Option<Res<crate::combate::Objetivo>>,
) {
    // El combate lleva al heroe hasta su objetivo.
    if objetivo.is_some_and(|o| o.0.is_some()) {
        return;
    }
    if !botones.pressed(MouseButton::Left) || (encima.0 && ultimo.is_none()) {
        *ultimo = None;
        return;
    }
    let Ok(mut heroe) = heroe.single_mut() else { return };
    let Some(destino) = casilla_del_raton(&ventana, *camara, &terreno) else { return };
    if *ultimo == Some(destino) {
        return;
    }
    *ultimo = Some(destino);
    let apoyo = heroe.apoyo();
    let camino = terreno.mapa.camino(apoyo, destino);
    if !camino.is_empty() {
        let medio = heroe.camino.front().copied();
        heroe.camino.clear();
        heroe.camino.extend(medio);
        heroe.camino.extend(camino);
        andar.write(Andar);
    }
}

fn caminar(
    tiempo: Res<Time>,
    terreno: Res<Terreno>,
    catalogos: Res<Catalogos>,
    mut actores: Query<(&mut Actor, &mut Transform, Option<&Jugador>, Option<&Criatura>)>,
) {
    let dt = tiempo.delta_secs();
    let mapa = &terreno.mapa;
    let nada = terreno.lugar.mapas.iter().any(|m| matches!(m, 7 | 24..=29 | 36 | 67));
    for (mut a, mut t, jugador, criatura) in &mut actores {
        let (x, y) = a.casilla();
        let segura = !a.posa && mapa.atributo(x, y) & ZONA_SEGURA != 0;
        let anda = !a.camino.is_empty();
        a.andando = if anda && !segura { a.andando + dt } else if segura { 0.0 } else { a.andando };
        let corre = jugador.is_some_and(|j| {
            // El original cuenta 40 fotogramas, o 20 montando un Fenrir.
            let espera = if j.aspecto.mascota.is_some_and(|m| (m.grupo, m.numero) == (13, 37)) { 20.0 } else { 40.0 };
            a.andando * CUADROS >= espera && vestuario::puede_correr(&j.aspecto, nada)
        });
        let estado = Estado { segura, anda, corre, nada };
        if a.estado != estado {
            a.estado = estado;
        }
        let mut resto = dt * jugador.map_or(10.0 * CUADROS, |j| vestuario::rapidez(&j.aspecto, estado));
        // Si se quedo muy atras, por ejemplo con la ventana minimizada, alcanza el sitio.
        if a.camino.len() > 24 && jugador.is_none() {
            resto *= 2.0;
        }
        while let Some(&meta) = a.camino.front() {
            let meta = centro(meta);
            let falta = meta - a.pos;
            let d = falta.length();
            if d > 0.01 {
                a.giro = falta.x.atan2(-falta.y).to_degrees();
            }
            if d > resto {
                a.pos += falta / d * resto;
                break;
            }
            resto -= d;
            a.pos = meta;
            a.camino.pop_front();
        }
        let monstruo = criatura.and_then(|c| catalogos.monstruos.de(c.numero));
        let mut lugar = pos(a.pos.x, a.pos.y, if a.posa { crate::escenas::PISO } else { mapa.altura(a.pos.x, a.pos.y) + monstruo.map_or(0.0, |m| m.altura) });
        if jugador.is_some_and(|j| vestuario::vuela(&j.aspecto, estado)) {
            lugar.y += 0.3;
        }
        t.translation = lugar;
        let giro = Quat::from_rotation_y(monstruo.and_then(|m| m.mira).unwrap_or(a.giro).to_radians());
        t.rotation = t.rotation.slerp(giro, (dt * 12.0).min(1.0));
    }
}

/// Monta el aspecto de quien aparece, se cambia de ropa o entra y sale de la ciudad.
fn vestir(
    mut commands: Commands,
    catalogos: Res<Catalogos>,
    jugadores: Query<(Entity, &Actor, &Jugador, Option<&Figurante>), Or<(Changed<Jugador>, Changed<Actor>)>>,
    criaturas: Query<(Entity, &Criatura), Added<Criatura>>,
) {
    for (e, a, j, antes) in &jugadores {
        let f = vestuario::jugador(&j.aspecto, a.estado, &catalogos.objetos);
        if antes != Some(&f) {
            commands.entity(e).try_insert(f);
        }
    }
    for (e, c) in &criaturas {
        if let Some(f) = catalogos.monstruos.de(c.numero).and_then(|m| vestuario::monstruo(c.numero, m, &catalogos.objetos)) {
            commands.entity(e).try_insert(f);
        }
    }
}

/// El animal que lleva a un jugador; cuelga de el.
#[derive(Component)]
pub struct Bestia;

type Jinete<'a> = (Entity, &'a Actor, &'a Jugador, &'a Gesto, Option<&'a Children>);

/// Saca, guarda y mueve las monturas al ritmo de sus jinetes.
fn cabalgar(
    mut commands: Commands,
    terreno: Option<Res<Terreno>>,
    jinetes: Query<Jinete, (Or<(Changed<Gesto>, Changed<Actor>, Changed<Jugador>)>, Without<Bestia>)>,
    mut bestias: Query<(&Figurante, &mut Gesto), With<Bestia>>,
) {
    // En Tarkan e Icarus el Dinorant vuela.
    let cielo = terreno.is_some_and(|t| t.lugar.mapas.iter().any(|m| matches!(m, 8 | 10)));
    for (e, a, j, g, hijos) in &jinetes {
        let quiere = (!a.estado.segura).then(|| vestuario::montura(&j.aspecto, g.accion, cielo)).flatten();
        let suya = hijos.into_iter().flatten().copied().find(|h| bestias.contains(*h));
        if let (Some(s), Some(m)) = (suya, quiere)
            && let Ok((f, mut g)) = bestias.get_mut(s)
            && f.esqueleto == m.archivo
        {
            g.set_if_neq(m.gesto);
            continue;
        }
        if let Some(s) = suya {
            commands.entity(s).try_despawn();
        }
        if let Some(m) = quiere {
            // El jinete tiene la escala de su clase, que aqui no cuenta.
            let clase = if a.posa { vestuario::escala_en_fila(vestuario::clase(j.aspecto.clase).0) } else { vestuario::escala(vestuario::clase(j.aspecto.clase).0) };
            let suya = if a.posa { 1.2 } else { m.escala };
            commands.spawn((
                Bestia,
                Figurante { esqueleto: m.archivo.to_owned(), ..default() },
                m.gesto,
                Transform { translation: Vec3::NEG_Y * m.baja / clase, scale: Vec3::splat(suya / clase), ..default() },
                Visibility::default(),
                ChildOf(e),
            ));
        }
    }
}

/// Un gesto que se hace una vez, como un golpe, y despues vuelve la postura normal.
#[derive(Component)]
pub struct Una;

/// Como se mueve un arma en la mano (`PrepareHeldWeapons`): casi todas estan quietas; las espadas y unas pocas mas tienen
/// su animacion, y los arcos se tensan al ritmo de quien dispara.
fn empunar(duenos: Query<&Gesto, With<Actor>>, mut armas: Query<(&Colgante, &mut Gesto, &mut Huesos), Without<Actor>>) {
    use crate::acciones::*;
    // La respiracion de un hombre parado.
    const CALMA: f32 = 0.28 * CUADROS;
    for (c, mut g, mut h) in &mut armas {
        let (Some(_), Ok(d)) = (c.mano, duenos.get(c.dueno)) else { continue };
        let n = c.tipo - mu_datos::guiones::guiones().tipos.objeto;
        let (grupo, numero) = (n / 512, n % 512);
        let dispara = matches!(d.accion, ATTACK_BOW | ATTACK_CROSSBOW | ATTACK_FLY_BOW | ATTACK_FLY_CROSSBOW | ATTACK_RIDE_BOW | ATTACK_RIDE_CROSSBOW | FENRIR_ATTACK_BOW | FENRIR_ATTACK_CROSSBOW | ATTACK_BOW_UP..=ATTACK_RIDE_CROSSBOW_UP);
        let (accion, velocidad) = match (grupo, numero) {
            (4, 23) if dispara => (1, d.velocidad),
            _ if dispara => (0, d.velocidad),
            (2, 2) if matches!(d.accion, ATTACK_SWORD_RIGHT1 | ATTACK_SWORD_RIGHT2) => (2, d.velocidad),
            (2, 2) => (1, CALMA),
            (2, 5) => (0, CALMA * 2.0),
            (5, 6) => (0, CALMA * 15.0),
            (0, _) | (4, 23) | (2, 16 | 17) | (5, 34) => (0, CALMA),
            _ => (0, 0.0),
        };
        if velocidad == 0.0 && h.cuadro() != 0.0 {
            h.reiniciar();
        }
        g.set_if_neq(Gesto { accion, velocidad, repite: true });
    }
}

fn gestos(
    mut commands: Commands,
    catalogos: Res<Catalogos>,
    mut actores: Query<(Entity, &Actor, &mut Gesto, Option<&Jugador>, Option<&Criatura>, Option<(&Una, &Huesos)>)>,
) {
    for (e, a, mut g, jugador, criatura, una) in &mut actores {
        if let Some((_, h)) = una {
            // Quien carga el Nova se queda en el ultimo fotograma hasta soltarlo.
            if (!h.termino() || g.accion == crate::acciones::SKILL_HELL_BEGIN) && !a.estado.anda {
                continue;
            }
            commands.entity(e).try_remove::<Una>();
        }
        let nuevo = if let Some(j) = jugador {
            vestuario::postura(&j.aspecto, a.estado, &catalogos.objetos)
        } else if let Some(m) = criatura.and_then(|c| catalogos.monstruos.de(c.numero)) {
            // Un cuerpo de jugador usa sus acciones; los demas, parado y andando.
            let accion = match (&m.cuerpo, a.estado.anda) {
                (mu_datos::monstruos::Cuerpo::Jugador, true) => crate::acciones::WALK_MALE,
                (mu_datos::monstruos::Cuerpo::Jugador, false) => crate::acciones::STOP_MALE,
                (_, anda) => if anda { 2 } else { 0 },
            };
            Gesto { accion, velocidad: m.velocidad(if a.estado.anda { 2 } else { 0 }) * CUADROS, repite: true }
        } else {
            continue;
        };
        g.set_if_neq(nuevo);
    }
}
