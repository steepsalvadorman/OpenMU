//! La conversacion con el servidor: entrar, elegir personaje y mantener el mapa al dia.

use crate::idioma::{di, frase, txt};
use crate::{
    actores::{Actor, Andar, Criatura, Estados, Heroe, Jugador, Nuevo},
    mapas::{Llegada, Lugares, Terreno, Viajar},
    vestuario,
};
use bevy::{prelude::*, tasks::{AsyncComputeTaskPool, Task, block_on, poll_once}};
use mu_red::{Aspecto, Conexion, paquetes::{envio, juego}, sesion::{self, Bienvenida}};
use std::collections::HashMap;

/// Donde esta el jugador.
#[derive(States, Default, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Fase {
    /// Mirando mapas sin servidor.
    #[default]
    SinConexion,
    Entrada,
    Personajes,
    Mundo,
}

/// La sesion abierta.
#[derive(Resource)]
pub struct Red {
    conexion: std::sync::Mutex<Conexion>,
    yo: u16,
    /// El numero del servidor de juego en la lista.
    pub servidor: u16,
    actores: HashMap<u16, Entity>,
    /// Lo que se sabe del personaje elegido.
    elegido: Option<Ficha>,
    /// Ultima casilla enviada de cada paseo.
    enviado: Option<(i32, i32)>,
    latido: Timer,
    /// La cuenta con la que se entro, para volver si se corta.
    acceso: (String, String),
    /// El jugador pidio salir: el corte que sigue no es un fallo.
    despedida: std::sync::atomic::AtomicBool,
    velocidad: (u16, u16),
}

impl Red {
    pub fn yo(&self) -> u16 {
        self.yo
    }

    pub fn elegido(&self) -> Option<&Ficha> {
        self.elegido.as_ref()
    }

    pub fn actor(&self, id: u16) -> Option<Entity> {
        self.actores.get(&id).copied()
    }

    /// Quita a un actor, si su numero no es ya de otro.
    pub fn olvidar(&mut self, id: u16, e: Entity) {
        if self.actores.get(&id) == Some(&e) {
            self.actores.remove(&id);
        }
    }

    pub fn enviar(&self, p: Vec<u8>) {
        if matches!(p.as_slice(), [0xC1 | 0xC3, _, 0xF1, 0x02, ..]) {
            self.despedida.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        // Un fallo aqui llega despues como conexion cerrada.
        if let Ok(c) = self.conexion.lock()
            && let Err(e) = c.enviar(p)
        {
            warn!("No se pudo enviar: {e}");
        }
    }

    fn recibir(&self) -> Option<Result<Vec<u8>, mu_red::Error>> {
        self.conexion.lock().ok()?.recibir()
    }
}

#[derive(Clone, Debug)]
pub struct Ficha {
    /// Su sitio entre los de la cuenta.
    pub puesto: u8,
    pub nombre: String,
    pub nivel: u16,
    pub aspecto: Aspecto,
    /// Su rango en el gremio (`G_NONE` si no tiene).
    pub rango: u8,
    /// Si el servidor lo tiene bloqueado, y si tiene bloqueados los objetos.
    pub bloqueado: bool,
    pub sin_objetos: bool,
}

/// Sin gremio.
pub const SIN_GREMIO: u8 = 255;

/// Los personajes de la cuenta.
#[derive(Resource, Default)]
pub struct Personajes(pub Vec<Ficha>);

/// Las clases que la cuenta ya puede crear, ademas de las de siempre: un bit para cada una.
#[derive(Resource, Default)]
pub struct Permitidas(pub u8);

/// Lo que se le cuenta al jugador mientras se vuelve a conectar.
#[derive(Resource, Default)]
pub struct Aviso(pub String);

/// Lo que sale bien o mal antes de entrar en el mundo, para que lo cuenten sus ventanas.
#[derive(Message, Clone, PartialEq, Debug)]
pub enum Noticia {
    /// No se ha llegado a ningun servidor de juego.
    SinServidor,
    /// La cuenta no vale; con la respuesta del servidor.
    Cuenta(u8),
    /// Se corto la conexion.
    Corte,
    Creado,
    NoCreado,
    /// Lo que respondio el servidor al borrar un personaje.
    Borrado(u8),
}

/// A que servidor se conecta.
#[derive(Resource, Clone)]
pub struct Servidor {
    pub direccion: String,
    pub puerto: u16,
    /// El de juego, de los de la lista; si no se ha elegido, el primero.
    pub numero: Option<u16>,
}

#[derive(Message)]
pub struct PedirEntrada {
    pub usuario: String,
    pub clave: String,
}

#[derive(Message)]
pub struct ElegirPersonaje(pub String);

#[derive(Message)]
pub struct BorrarPersonaje {
    pub nombre: String,
    pub clave: String,
}

#[derive(Message)]
pub struct CrearPersonaje {
    pub nombre: String,
    pub clase: u8,
}

/// Cada mensaje del servidor que no atiende este modulo.
#[derive(Message)]
pub struct Recibido(pub Vec<u8>);

/// Entrar y elegir personaje sin tocar nada, para las pruebas: `--cuenta` y `--personaje`.
#[derive(Resource, Default)]
pub struct Automatico {
    pub cuenta: Option<(String, String)>,
    pub personaje: Option<String>,
    /// Se va a entrar sin parar en los escenarios de antes: no hace falta ni cargarlos.
    pub directo: bool,
}

/// Abandona la entrada que este a medias.
pub fn dejar_de_conectar(commands: &mut Commands) {
    commands.remove_resource::<Conectando>();
    commands.remove_resource::<Red>();
}

#[derive(Resource)]
pub struct Conectando {
    tarea: Task<Result<Bienvenida, mu_red::Error>>,
    usuario: String,
    clave: String,
}

/// La posicion con la que se entra en un mapa que aun se esta cargando.
#[derive(Resource)]
pub struct Aterrizaje {
    x: u8,
    y: u8,
    direccion: u8,
}

pub struct MundoPlugin;

impl Plugin for MundoPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<Fase>()
            .init_resource::<Personajes>()
            .init_resource::<Permitidas>()
            .init_resource::<Aviso>()
            .add_message::<PedirEntrada>()
            .add_message::<ElegirPersonaje>()
            .add_message::<CrearPersonaje>()
            .add_message::<BorrarPersonaje>()
            .add_message::<Noticia>()
            .add_message::<Recibido>()
            .add_systems(PreUpdate, atender.run_if(resource_exists::<Red>).after(bevy::input::InputSystems))
            .add_systems(
                Update,
                (
                    automatico,
                    pedir,
                    conectar.run_if(resource_exists::<Conectando>),
                    (elegir, crear, borrar, aterrizar, andar, latir).run_if(resource_exists::<Red>),
                ),
            );
    }
}

fn automatico(
    mut auto: ResMut<Automatico>,
    fase: Res<State<Fase>>,
    personajes: Res<Personajes>,
    mut pedir: MessageWriter<PedirEntrada>,
    mut elegir: MessageWriter<ElegirPersonaje>,
) {
    if *fase.get() == Fase::Entrada
        && let Some((usuario, clave)) = auto.cuenta.take()
    {
        pedir.write(PedirEntrada { usuario, clave });
    }
    if *fase.get() == Fase::Personajes
        && !personajes.0.is_empty()
        && let Some(p) = auto.personaje.take()
    {
        elegir.write(ElegirPersonaje(p));
    }
}

fn pedir(mut commands: Commands, mut pedidos: MessageReader<PedirEntrada>, servidor: Res<Servidor>, mut aviso: ResMut<Aviso>, ya: Option<Res<Conectando>>) {
    let Some(p) = pedidos.read().last() else { return };
    if ya.is_some() {
        return;
    }
    aviso.0 = txt("ConnectingToTheServer").into();
    let s = servidor.clone();
    // Conectar espera a la red: va en su propio hilo y no ocupa los del motor.
    let (envia, recibe) = std::sync::mpsc::channel();
    let hilo = std::thread::Builder::new().name("red: conectar".into()).spawn(move || {
        let _ = envia.send(sesion::conectar(&s.direccion, s.puerto, s.numero));
    });
    if let Err(e) = hilo {
        aviso.0 = frase!("No se pudo conectar: {e}", "Could not connect: {e}");
        return;
    }
    let tarea = AsyncComputeTaskPool::get().spawn(async move {
        loop {
            match recibe.try_recv() {
                Ok(r) => return r,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return Err(mu_red::Error::Cerrada),
                Err(std::sync::mpsc::TryRecvError::Empty) => bevy::tasks::futures_lite::future::yield_now().await,
            }
        }
    });
    commands.insert_resource(Conectando { tarea, usuario: p.usuario.clone(), clave: p.clave.clone() });
}

fn conectar(mut commands: Commands, mut c: ResMut<Conectando>, mut aviso: ResMut<Aviso>, tiempo: Res<Time<Real>>, mut noticias: MessageWriter<Noticia>) {
    let Some(r) = block_on(poll_once(&mut c.tarea)) else { return };
    commands.remove_resource::<Conectando>();
    let b = match r {
        Ok(b) => b,
        Err(e) => {
            warn!("No se pudo conectar: {e}");
            aviso.0 = frase!("No se pudo conectar: {e}", "Could not connect: {e}");
            noticias.write(Noticia::SinServidor);
            return;
        }
    };
    let Some(m) = sesion::entrar(&c.usuario, &c.clave, tiempo.elapsed().as_millis() as u32) else {
        noticias.write(Noticia::Cuenta(CUENTA_IMPOSIBLE));
        aviso.0 = di("La cuenta admite 10 letras, y la clave, 20", "The account allows 10 letters, and the password, 20").into();
        return;
    };
    let red = Red {
        conexion: std::sync::Mutex::new(b.conexion),
        yo: b.yo,
        servidor: b.servidor,
        actores: HashMap::new(),
        elegido: None,
        enviado: None,
        latido: Timer::from_seconds(20.0, TimerMode::Repeating),
        velocidad: (0, 0),
        acceso: (c.usuario.clone(), c.clave.clone()),
        despedida: std::sync::atomic::AtomicBool::new(false),
    };
    red.enviar(m);
    aviso.0 = txt("VerifyingYourAccount").into();
    commands.insert_resource(red);
}

/// La respuesta a una cuenta que ni siquiera cabe en el mensaje: la misma que si no existiera.
const CUENTA_IMPOSIBLE: u8 = 2;

/// Lo que responde el servidor a la cuenta, en palabras.
pub fn motivo(r: u8) -> &'static str {
    match r {
        0 => txt("PasswordIsIncorrect"),
        2 => txt("YourAccountIsInvalid"),
        3 => txt("YourAccountIsAlreadyConnected"),
        4 => txt("TheServerIsFull"),
        5 | 14 => txt("ThisAccountIsBlocked"),
        6 => txt("NewVersionOfGameIsRequired"),
        8 => txt("ConnectionClosedDueTo3FailedAttempts"),
        _ => txt("ConnectionError"),
    }
}

fn elegir(mut pedidos: MessageReader<ElegirPersonaje>, personajes: Res<Personajes>, mut red: ResMut<Red>, mut aviso: ResMut<Aviso>) {
    let Some(ElegirPersonaje(nombre)) = pedidos.read().last() else { return };
    let Some(f) = personajes.0.iter().find(|p| p.nombre == *nombre) else {
        aviso.0 = frase!("No hay ningún personaje llamado {nombre}", "There is no character named {nombre}");
        return;
    };
    red.elegido = Some(f.clone());
    *red.despedida.get_mut() = false;
    red.enviar(envio::select_character(nombre));
}

fn crear(mut pedidos: MessageReader<CrearPersonaje>, red: Res<Red>) {
    for p in pedidos.read() {
        red.enviar(envio::create_character(&p.nombre, p.clase));
    }
}

fn borrar(mut pedidos: MessageReader<BorrarPersonaje>, red: Res<Red>) {
    for p in pedidos.read() {
        red.enviar(envio::delete_character(&p.nombre, &p.clave));
    }
}

/// El servidor cuenta con noticias periodicas del cliente.
fn latir(tiempo: Res<Time>, reloj: Res<Time<Real>>, mut red: ResMut<Red>, fase: Res<State<Fase>>) {
    if red.latido.tick(tiempo.delta()).just_finished() && *fase.get() == Fase::Mundo {
        let (a, m) = red.velocidad;
        red.enviar(envio::ping(reloj.elapsed().as_millis() as u32, a, m));
    }
}

/// Cuenta al servidor el paseo del heroe, por tramos de los pasos que caben en un mensaje.
fn andar(mut pedidos: MessageReader<Andar>, mut red: ResMut<Red>, heroe: Query<&Actor, With<Heroe>>) {
    let nuevo = pedidos.read().last().is_some();
    let Ok(a) = heroe.single() else { return };
    let Some(&primera) = a.camino.front() else {
        red.enviado = None;
        return;
    };
    // El tramo anterior ya se anduvo y queda camino.
    let seguir = red.enviado.is_some_and(|e| primera == e && a.camino.len() > 1);
    if !nuevo && !seguir {
        return;
    }
    // Parado, el camino empieza en la casilla que pisa; a medio paso, en la que va a pisar.
    let pisa = a.casilla();
    let medio = crate::actores::centro(pisa).distance(a.pos) > 1.0 || seguir;
    let (origen, pasos): (_, Vec<_>) =
        if medio { (primera, a.camino.iter().skip(1).copied().collect()) } else { (pisa, a.camino.iter().copied().collect()) };
    let (Ok(x), Ok(y)) = (u8::try_from(origen.0), u8::try_from(origen.1)) else { return };
    if pasos.is_empty() {
        return;
    }
    let (m, n) = sesion::caminar((x, y), &pasos);
    if n > 0 {
        red.enviar(m);
        red.enviado = pasos.get(n - 1).copied();
    }
}

/// Con el mapa ya cargado, pone al heroe en su sitio y avisa al servidor.
fn aterrizar(
    mut commands: Commands,
    mut llegadas: MessageReader<Llegada>,
    (a, terreno): (Option<Res<Aterrizaje>>, Option<Res<Terreno>>),
    mut red: ResMut<Red>,
    mut heroe: Query<(Entity, &mut Actor), With<Heroe>>,
    mut fase: ResMut<NextState<Fase>>,
) {
    if llegadas.read().last().is_none() {
        return;
    }
    let Some(a) = a else { return };
    // El escenario de los personajes puede acabar de cargarse cuando ya se ha pedido entrar.
    if terreno.is_none_or(|t| [mu_datos::catalogo::ENTRADA, mu_datos::catalogo::PERSONAJES].contains(&t.lugar.carpeta)) {
        return;
    }
    commands.remove_resource::<Aterrizaje>();
    let yo = red.yo;
    let nuevo = Actor::en(yo, a.x, a.y, a.direccion);
    if let Ok((e, mut h)) = heroe.single_mut() {
        *h = nuevo;
        red.actores.insert(yo, e);
    } else if let Some(f) = red.elegido.clone() {
        let (c, _) = vestuario::clase(f.aspecto.clase);
        let e = commands.spawn((Heroe, nuevo, Estados::default(), Jugador { nombre: f.nombre, aspecto: f.aspecto }, escalado(vestuario::escala(c)), Visibility::default())).id();
        red.actores.insert(yo, e);
    }
    red.enviar(envio::client_ready_after_map_change());
    // Al viajar ya se estaba en el mundo: volver a entrar vaciaria la mochila y las habilidades.
    fase.set_if_different(Fase::Mundo);
}

fn escalado(e: f32) -> Transform {
    Transform::from_scale(Vec3::splat(e * crate::ejes::U))
}

fn atender(
    mut commands: Commands,
    mut red: ResMut<Red>,
    (mut personajes, mut permitidas): (ResMut<Personajes>, ResMut<Permitidas>),
    mut aviso: ResMut<Aviso>,
    mut fase: ResMut<NextState<Fase>>,
    lugares: Res<Lugares>,
    terreno: Option<Res<Terreno>>,
    catalogos: Res<crate::actores::Catalogos>,
    mut actores: Query<(Entity, &mut Actor, Option<&mut Jugador>)>,
    mut viajar: MessageWriter<Viajar>,
    (mut otros, mut noticias): (MessageWriter<Recibido>, MessageWriter<Noticia>),
) {
    // Un tope por fotograma: una avalancha de mensajes no congela la imagen.
    for _ in 0..512 {
        let m = match red.recibir() {
            None => return,
            Some(Ok(m)) => m,
            Some(Err(e)) => {
                warn!("Conexion terminada: {e}");
                aviso.0 = frase!("Conexión terminada: {e}", "Connection closed: {e}");
                for e in red.actores.values() {
                    commands.entity(*e).try_despawn();
                }
                // Un corte en medio de la partida; si fue al entrar, decide el jugador.
                let fuera = red.despedida.load(std::sync::atomic::Ordering::Relaxed);
                if let Some(f) = red.elegido.as_ref().filter(|_| !fuera && red.actores.contains_key(&red.yo)) {
                    commands.insert_resource(crate::volver::Volver::nuevo(red.acceso.clone(), f.nombre.clone()));
                }
                if !fuera {
                    noticias.write(Noticia::Corte);
                }
                commands.remove_resource::<Red>();
                fase.set_if_different(Fase::Entrada);
                return;
            }
        };
        let mut viaje = |commands: &mut Commands, red: &mut Red, mapa: u16, a: Aterrizaje| {
            let yo = red.yo;
            red.actores.retain(|id, e| {
                let queda = *id == yo;
                if !queda {
                    commands.entity(*e).try_despawn();
                }
                queda
            });
            red.enviado = None;
            commands.insert_resource(a);
            match lugares.todos.iter().position(|l| l.mapas.iter().any(|m| u16::from(*m) == mapa)) {
                Some(i) => {
                    viajar.write(Viajar(i));
                }
                None => error!("El servidor pide el mapa {mapa}, que no esta en el catalogo"),
            }
        };

        if let Some(r) = juego::LoginResponse::leer(&m) {
            if r.success() == 1 {
                permitidas.0 = 0;
                red.enviar(envio::request_character_list(0));
            } else {
                aviso.0 = motivo(r.success()).into();
                noticias.write(Noticia::Cuenta(r.success()));
                commands.remove_resource::<Red>();
                return;
            }
        } else if let Some(l) = juego::CharacterListExtended::leer(&m) {
            personajes.0 = l
                .characters()
                .filter_map(|c| {
                    Some(Ficha { puesto: c.slot_index(), nombre: c.name(), nivel: c.level(), aspecto: Aspecto::leer(c.appearance())?, rango: c.guild_position(), bloqueado: c.status() & 1 != 0, sin_objetos: c.is_item_block_active() || c.status() & 2 != 0 })
                })
                .collect();
            aviso.0.clear();
            fase.set(Fase::Personajes);
        } else if let Some(c) = juego::CharacterCreationSuccessful::leer(&m).filter(|c| c.success()) {
            // El servidor no vuelve a mandar la lista: lo nuevo se anade aqui, sin la ropa con la que empieza.
            let aspecto = Aspecto { clase: c.class(), ..Aspecto::default() };
            personajes.0.push(Ficha { puesto: c.character_slot(), nombre: c.character_name(), nivel: c.level(), aspecto, rango: SIN_GREMIO, bloqueado: false, sin_objetos: false });
            noticias.write(Noticia::Creado);
        } else if let Some(u) = juego::CharacterClassCreationUnlock::leer(&m) {
            permitidas.0 = u.unlock_flags();
        } else if juego::CharacterCreationFailed::leer(&m).is_some() {
            noticias.write(Noticia::NoCreado);
        } else if let Some(r) = juego::CharacterDeleteResponse::leer(&m) {
            noticias.write(Noticia::Borrado(r.result()));
        } else if let Some(i) = juego::CharacterInformationExtended::leer(&m) {
            red.velocidad = (i.attack_speed(), i.magic_speed());
            let (x, y) = (i.x(), i.y());
            viaje(&mut commands, &mut red, i.map_id(), Aterrizaje { x, y, direccion: 1 });
            otros.write(Recibido(m));
        } else if let Some(c) = juego::MapChangedExtended::leer(&m) {
            let a = Aterrizaje { x: c.position_x(), y: c.position_y(), direccion: c.rotation() };
            let mismo = terreno.as_ref().is_some_and(|t| t.lugar.mapas.iter().any(|m| u16::from(*m) == c.map_number()));
            if c.is_map_change() && !mismo {
                viaje(&mut commands, &mut red, c.map_number(), a);
            } else {
                if let Some((e, mut h, _)) = red.actores.get(&red.yo).and_then(|e| actores.get_mut(*e).ok()) {
                    commands.entity(e).insert(Nuevo);
                    h.llevar_a(a.x, a.y);
                    h.giro = crate::actores::giro_de(a.direccion);
                }
                red.enviado = None;
                red.enviar(envio::client_ready_after_map_change());
            }
        } else if let Some(r) = juego::RespawnAfterDeathExtended::leer(&m) {
            viaje(&mut commands, &mut red, r.map_number().into(), Aterrizaje { x: r.position_x(), y: r.position_y(), direccion: r.direction() });
            otros.write(Recibido(m));
        } else if let Some(j) = juego::AddCharacterToScopeExtended::leer(&m) {
            let id = j.id() & 0x7FFF;
            let Some(aspecto) = Aspecto::leer(j.appearance_and_effects()) else { continue };
            let jugador = Jugador { nombre: j.name(), aspecto };
            let estados = Estados(Aspecto::estados(j.appearance_and_effects()).iter().copied().collect());
            if id == red.yo {
                // Tambien dice hacia donde mira y que mejoras lleva.
                if let Some((e, mut h, Some(mut mio))) = red.actores.get(&id).and_then(|e| actores.get_mut(*e).ok()) {
                    mio.set_if_neq(jugador);
                    h.giro = crate::actores::giro_de(j.rotation());
                    commands.entity(e).insert(estados);
                }
                continue;
            }
            let mut a = Actor::en(id, j.current_position_x(), j.current_position_y(), j.rotation());
            if let Some(t) = &terreno {
                a.caminar_a(t, (j.target_position_x().into(), j.target_position_y().into()));
            }
            let (c, _) = vestuario::clase(jugador.aspecto.clase);
            let e = commands.spawn((a, jugador, estados, crate::nombres::Fama(j.hero_state()), escalado(vestuario::escala(c)), Visibility::default())).id();
            if j.id() & 0x8000 != 0 {
                commands.entity(e).insert(Nuevo);
            }
            if let Some(viejo) = red.actores.insert(id, e) {
                commands.entity(viejo).try_despawn();
            }
        } else if let Some(l) = juego::AddNpcsToScope::leer(&m) {
            for n in l.np_cs() {
                let id = n.id() & 0x7FFF;
                let mut a = Actor::en(id, n.current_position_x(), n.current_position_y(), n.rotation());
                if let Some(t) = &terreno {
                    a.caminar_a(t, (n.target_position_x().into(), n.target_position_y().into()));
                }
                let escala = catalogos.monstruos.de(n.type_number()).map_or(0.9, |m| m.escala);
                // Los bits altos dicen de quien es en el asedio.
                let numero = n.type_number() & 0x3FF;
                let estados = Estados(catalogos.monstruos.de(numero).filter(|m| m.envenenado).map(|_| crate::hud::VENENO).into_iter().collect());
                let e = commands.spawn((a, Criatura { numero, dueno: None }, estados, escalado(escala), Visibility::default())).id();
                if n.id() & 0x8000 != 0 {
                    commands.entity(e).insert(Nuevo);
                }
                if let Some(viejo) = red.actores.insert(id, e) {
                    commands.entity(viejo).try_despawn();
                }
            }
        } else if let Some(l) = juego::AddSummonedMonstersToScope::leer(&m) {
            let mut resto = l.summoned_monsters();
            for _ in 0..l.monster_count() {
                let Some((&[i1, i2, t1, t2, x, y, tx, ty, giro, n @ .., cuantos], cola)) = resto.split_first_chunk::<20>() else { break };
                let (suyos, cola) = cola.split_at_checked(cuantos.into()).unwrap_or((cola, &[]));
                resto = cola;
                let (id, numero) = (u16::from_be_bytes([i1, i2]), u16::from_be_bytes([t1, t2]) & 0x3FF);
                let mut a = Actor::en(id & 0x7FFF, x, y, giro >> 4);
                if let Some(t) = &terreno {
                    a.caminar_a(t, (tx.into(), ty.into()));
                }
                let dueno = String::from_utf8_lossy(n.split(|b| *b == 0).next().unwrap_or_default()).into_owned();
                let escala = catalogos.monstruos.de(numero).map_or(0.9, |m| m.escala);
                let e = commands.spawn((a, Criatura { numero, dueno: Some(dueno).filter(|d| !d.is_empty()) }, Estados(suyos.iter().copied().collect()), escalado(escala), Visibility::default())).id();
                if id & 0x8000 != 0 {
                    commands.entity(e).insert(Nuevo);
                }
                if let Some(viejo) = red.actores.insert(id & 0x7FFF, e) {
                    commands.entity(viejo).try_despawn();
                }
            }
        } else if let Some(l) = juego::MapObjectOutOfScope::leer(&m) {
            for o in l.objects() {
                let id = o.id() & 0x7FFF;
                if id != red.yo && let Some(e) = red.actores.remove(&id) {
                    commands.entity(e).try_despawn();
                }
            }
        } else if let Some(w) = juego::ObjectWalkedExtended::leer(&m) {
            let id = w.object_id() & 0x7FFF;
            // El propio paseo ya se ve: el servidor solo lo repite.
            if id != red.yo
                && let Some((_, mut a, _)) = red.actores.get(&id).and_then(|e| actores.get_mut(*e).ok())
                && let Some(t) = &terreno
            {
                a.caminar_a(t, (w.target_x().into(), w.target_y().into()));
            }
        } else if let Some(w) = juego::ObjectMoved::leer(&m) {
            let id = w.object_id() & 0x7FFF;
            if let Some((_, mut a, _)) = red.actores.get(&id).and_then(|e| actores.get_mut(*e).ok()) {
                a.llevar_a(w.position_x(), w.position_y());
            }
            if id == red.yo {
                red.enviado = None;
            }
        } else if let Some(s) = juego::LogoutResponse::leer(&m) {
            // 0 cierra el juego, 1 vuelve a los personajes y 2 a los servidores.
            for e in red.actores.drain().map(|(_, e)| e) {
                commands.entity(e).try_despawn();
            }
            red.elegido = None;
            red.enviado = None;
            if s.type_() == 1 {
                red.enviar(envio::request_character_list(0));
            } else {
                commands.remove_resource::<Red>();
                fase.set(Fase::Entrada);
                return;
            }
        } else {
            otros.write(Recibido(m));
        }
    }
}
