//! Los objetos: la mochila, lo que se lleva puesto, el suelo, las tiendas y el baul.

use crate::{
    actores::{Actor, Andar, Catalogos, Heroe, Jugador, RatonEnVentana, casilla_del_raton},
    combate::Ficha,
    ejes::*,
    figuras::{Figurante, Gesto},
    guion::{Orden, decir},
    iconos::Iconos,
    mapas::{Llegada, Terreno},
    mundo::{Fase, Recibido, Red},
    ventanas::{CLARO, ORO, Tapa, letra},
};
use bevy::{prelude::*, window::PrimaryWindow};
use mu_datos::mapa::CASILLA;
use mu_red::{Aspecto, Objeto, Puesto, paquetes::{envio, juego}};
use std::collections::BTreeMap;

/// Los huecos de lo que se lleva puesto van antes que los de la mochila.
pub const PUESTOS: u8 = 12;
/// Lo que bebe cada tecla: vida, mana, escudo y antidoto, por su numero en el grupo de las pociones.
pub const POCIONES: [std::ops::RangeInclusive<u16>; 4] = [0..=3, 4..=6, 35..=40, 8..=8];
const COLUMNAS: u8 = 8;
const FILAS: u8 = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Almacen {
    Mochila,
    Baul,
    Tienda,
}

impl Almacen {
    /// Su numero en los mensajes.
    fn numero(self) -> u8 {
        match self {
            Self::Mochila => 0,
            Self::Baul => 2,
            Self::Tienda => 5,
        }
    }
}

#[derive(Resource, Default)]
pub struct Bolsa {
    pub mochila: BTreeMap<u8, Objeto>,
    pub baul: BTreeMap<u8, Objeto>,
    pub tienda: BTreeMap<u8, Objeto>,
    /// La ventana que abrio un NPC.
    pub abierto: Option<Almacen>,
    pub visible: bool,
    en_mano: Option<(Almacen, u8)>,
    /// El movimiento que espera respuesta.
    moviendo: Option<(Almacen, u8)>,
}

impl Bolsa {
    fn de(&mut self, a: Almacen) -> &mut BTreeMap<u8, Objeto> {
        match a {
            Almacen::Mochila => &mut self.mochila,
            Almacen::Baul => &mut self.baul,
            Almacen::Tienda => &mut self.tienda,
        }
    }

    fn ver(&self, a: Almacen) -> &BTreeMap<u8, Objeto> {
        match a {
            Almacen::Mochila => &self.mochila,
            Almacen::Baul => &self.baul,
            Almacen::Tienda => &self.tienda,
        }
    }
}

/// Algo que hay en el suelo.
#[derive(Component)]
pub struct EnSuelo {
    pub id: u16,
    pub casilla: (i32, i32),
    pub nombre: String,
}

/// Lo que el heroe va a recoger al llegar.
#[derive(Resource, Default)]
pub struct Recoger(pub Option<u16>);

#[derive(Component)]
struct Ventana;

#[derive(Component, Clone, Copy)]
struct Hueco(Almacen, u8);

#[derive(Component)]
struct Cerrar;

#[derive(Component)]
struct Detalle;

#[derive(Component)]
struct Cartel(Entity);

pub struct BolsaPlugin;

impl Plugin for BolsaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Bolsa>()
            .init_resource::<Recoger>()
            .add_observer(pulsar)
            .add_observer(mirar)
            .add_systems(OnExit(Fase::Mundo), |mut b: ResMut<Bolsa>| *b = Bolsa::default())
            // La mochila llega antes que el mapa: se escucha desde que hay conexion.
            .add_systems(Update, recibir.before(teclas).run_if(resource_exists::<Red>))
            .add_systems(
                Update,
                (
                    (teclas, pintar.run_if(hay_que_pintar), vestir_heroe.run_if(resource_changed::<Bolsa>), ordenes).chain(),
                    senalar.before(crate::actores::elegir_destino),
                    (ir_a_recoger, carteles, limpiar_suelo),
                )
                    .run_if(in_state(Fase::Mundo))
                    .run_if(resource_exists::<Terreno>),
            );
    }
}

fn hay_que_pintar(b: Res<Bolsa>, f: Res<Ficha>, mut zen: Local<u32>) -> bool {
    std::mem::replace(&mut *zen, f.zen) != f.zen || b.is_changed()
}

/// El nombre con su nivel, como lo muestra el juego.
pub fn nombre(o: &Objeto, c: &Catalogos) -> String {
    let n = c.objetos.objeto(o.grupo, o.numero).map_or_else(|| format!("Objeto {}-{}", o.grupo, o.numero), |x| x.nombre("es").to_owned());
    let e = if o.excelentes > 0 && o.grupo < 12 { "Excelente " } else { "" };
    if o.nivel > 0 && o.grupo < 14 { format!("{e}{n} +{}", o.nivel) } else { format!("{e}{n}") }
}

fn recibir(
    mut commands: Commands,
    mut recibidos: MessageReader<Recibido>,
    mut bolsa: ResMut<Bolsa>,
    mut ficha: ResMut<Ficha>,
    catalogos: Res<Catalogos>,
    terreno: Option<Res<Terreno>>,
    suelo: Query<(Entity, &EnSuelo)>,
) {
    let poner = |commands: &mut Commands, id: u16, (x, y): (u8, u8), nombre: String, modelo: Option<&str>, giro: [f32; 3]| {
        for (e, _) in suelo.iter().filter(|(_, s)| s.id == id) {
            commands.entity(e).try_despawn();
        }
        let c = crate::actores::centro((x.into(), y.into()));
        let Some(t) = &terreno else { return };
        let lugar = pos(c.x, c.y, t.mapa.altura(c.x, c.y) + 8.0);
        let mut e = commands.spawn((
            EnSuelo { id, casilla: (x.into(), y.into()), nombre },
            Transform { translation: lugar, rotation: rot(giro), scale: Vec3::splat(0.9 * U) },
            Visibility::default(),
        ));
        if let Some(m) = modelo {
            e.insert((Figurante { esqueleto: m.to_owned(), ..default() }, Gesto { velocidad: 0.0, ..default() }));
        }
    };
    for Recibido(m) in recibidos.read() {
        if let Some(l) = juego::CharacterInventory::leer(m) {
            bolsa.mochila = Objeto::lista(l.items(), l.item_count()).into_iter().collect();
        } else if juego::InventoryMoneyUpdate::leer(m).is_some() {
            // Lo lleva la ficha. Comparte codigo con el siguiente, que lo tomaria por un hueco.
        } else if let Some(a) = juego::ItemAddedToInventory::leer(m).filter(|a| a.inventory_slot() < 0xFD) {
            if let Some((o, _)) = Objeto::leer(a.item_data()) {
                bolsa.mochila.insert(a.inventory_slot(), o);
            }
        } else if juego::NpcItemBuyFailed::leer(m).is_some() {
            warn!("No se pudo comprar");
        } else if let Some(a) = juego::ItemBought::leer(m) {
            if let Some((o, _)) = Objeto::leer(a.item_data()) {
                bolsa.mochila.insert(a.inventory_slot(), o);
            }
        } else if juego::ItemMoveRequestFailed::leer(m).is_some() {
            bolsa.moviendo = None;
        } else if let Some(a) = juego::ItemMoved::leer(m) {
            let destino = match a.target_storage_type() {
                2 => Almacen::Baul,
                _ => Almacen::Mochila,
            };
            if let Some((de, hueco)) = bolsa.moviendo.take() {
                bolsa.de(de).remove(&hueco);
            }
            if let Some((o, _)) = Objeto::leer(a.item_data()) {
                bolsa.de(destino).insert(a.target_slot(), o);
            }
        } else if let Some(r) = juego::ItemRemoved::leer(m) {
            bolsa.mochila.remove(&r.inventory_slot());
        } else if let Some(r) = juego::ItemDropResponse::leer(m) {
            if r.success() {
                bolsa.mochila.remove(&r.inventory_slot());
            }
        } else if let Some(d) = juego::ItemDurabilityChanged::leer(m) {
            if let Some(o) = bolsa.mochila.get_mut(&d.inventory_slot()) {
                o.durabilidad = d.durability();
            }
        } else if let Some(w) = juego::NpcWindowResponse::leer(m) {
            // Los demas dialogos llegan con sus propias pantallas.
            if matches!(w.window(), 0..=2) {
                bolsa.abierto = Some(if w.window() == 2 { Almacen::Baul } else { Almacen::Tienda });
                bolsa.visible = true;
            }
        } else if let Some(l) = juego::StoreItemList::leer(m) {
            let objetos = Objeto::lista(l.items(), l.item_count()).into_iter().collect();
            if let Some(a) = bolsa.abierto {
                *bolsa.de(a) = objetos;
            }
        } else if let Some(v) = juego::NpcItemSellResult::leer(m) {
            if v.success() {
                ficha.zen = v.money();
                if let Some((de, hueco)) = bolsa.moviendo.take() {
                    bolsa.de(de).remove(&hueco);
                }
            }
        } else if let Some(d) = juego::ItemsDropped::leer(m) {
            for (id, _, casilla, o) in Objeto::suelo(d.items(), d.item_count()) {
                let modelo = catalogos.objetos.modelo(o.grupo, o.numero);
                let giro = modelo.and_then(|m| m.ground.rotation).unwrap_or([0.0, 0.0, 45.0]);
                poner(&mut commands, id, casilla, nombre(&o, &catalogos), modelo.and_then(|m| m.archivo()), giro);
            }
        } else if let Some(d) = juego::MoneyDroppedExtended::leer(m) {
            let modelo = catalogos.objetos.modelo(14, 15).and_then(|m| m.archivo());
            poner(&mut commands, d.id() & 0x7FFF, (d.position_x(), d.position_y()), format!("{} Zen", d.amount()), modelo, [0.0; 3]);
        } else if let Some(r) = juego::ItemDropRemoved::leer(m) {
            for i in r.item_data() {
                for (e, _) in suelo.iter().filter(|(_, s)| s.id == i.id() & 0x7FFF) {
                    commands.entity(e).try_despawn();
                }
            }
        }
    }
}

/// Al cambiar de mapa, lo del suelo se queda atras.
fn limpiar_suelo(mut commands: Commands, mut llegadas: MessageReader<Llegada>, suelo: Query<Entity, With<EnSuelo>>) {
    if llegadas.read().last().is_some() {
        for e in &suelo {
            commands.entity(e).try_despawn();
        }
    }
}

fn teclas(teclas: Res<ButtonInput<KeyCode>>, foco: Res<bevy::input_focus::InputFocus>, cuadros: Query<(), With<crate::ventanas::Cuadro>>, mut b: ResMut<Bolsa>, red: Res<Red>) {
    // Mientras se escribe, las letras son letras.
    if foco.get().is_some_and(|f| cuadros.contains(f)) {
        return;
    }
    let cerrar = teclas.just_pressed(KeyCode::Escape) && b.visible;
    if cerrar || teclas.any_just_pressed([KeyCode::KeyI, KeyCode::KeyV]) {
        b.visible = !b.visible && !cerrar;
        b.en_mano = None;
        if !b.visible && b.abierto.take().is_some() {
            red.enviar(envio::close_npc_request());
        }
    }
    // Q, W, E y R beben lo primero que haya de su clase: vida, mana, escudo y antidoto.
    for (t, numeros) in [KeyCode::KeyQ, KeyCode::KeyW, KeyCode::KeyE, KeyCode::KeyR].into_iter().zip(POCIONES) {
        if teclas.just_pressed(t)
            && let Some((h, _)) = b.mochila.iter().filter(|(h, _)| **h >= PUESTOS).find(|(_, o)| o.grupo == 14 && numeros.contains(&o.numero))
        {
            red.enviar(envio::consume_item_request(*h, 0, 0));
        }
    }
}

/// Lo que se lleva puesto se ve en el heroe.
fn vestir_heroe(b: Res<Bolsa>, mut heroe: Query<&mut Jugador, With<Heroe>>) {
    let Ok(mut j) = heroe.single_mut() else { return };
    if b.mochila.is_empty() {
        return;
    }
    let p = |h: u8| {
        b.mochila.get(&h).map(|o| Puesto {
            grupo: o.grupo,
            numero: o.numero,
            brillo: o.nivel.saturating_sub(1) / 2,
            excelente: o.excelentes > 0,
            antiguo: o.antiguo.is_some(),
        })
    };
    let nuevo = Aspecto {
        armas: [p(0), p(1)],
        ropa: [p(2), p(3), p(4), p(5), p(6)],
        alas: p(7).map(|a| Puesto { brillo: 0, excelente: false, antiguo: false, ..a }),
        mascota: p(8).map(|a| Puesto { brillo: 0, excelente: false, antiguo: false, ..a }),
        ..j.aspecto.clone()
    };
    if j.aspecto != nuevo {
        j.aspecto = nuevo;
    }
}

/// El sitio de cada prenda en la ventana, con su imagen.
const SITIOS: [(u8, f32, f32, f32, f32, &str); 12] = [
    (8, 15.0, 44.0, 46.0, 46.0, "newui_item_fairy.png"),
    (2, 75.0, 44.0, 46.0, 46.0, "newui_item_cap.png"),
    (7, 120.0, 44.0, 61.0, 46.0, "newui_item_wing.png"),
    (0, 15.0, 87.0, 46.0, 66.0, "newui_item_weapon(R).png"),
    (3, 75.0, 87.0, 46.0, 66.0, "newui_item_upper.png"),
    (1, 135.0, 87.0, 46.0, 66.0, "newui_item_weapon(L).png"),
    (5, 15.0, 150.0, 46.0, 46.0, "newui_item_gloves.png"),
    (4, 75.0, 150.0, 46.0, 46.0, "newui_item_lower.png"),
    (6, 135.0, 150.0, 46.0, 46.0, "newui_item_boots.png"),
    (10, 54.0, 150.0, 28.0, 28.0, "newui_item_ring.png"),
    (9, 54.0, 87.0, 28.0, 28.0, "newui_item_necklace.png"),
    (11, 114.0, 150.0, 28.0, 28.0, "newui_item_ring.png"),
];

fn en(x: f32, y: f32, w: f32, h: f32) -> Node {
    Node { position_type: PositionType::Absolute, left: px(x), top: px(y), width: px(w), height: px(h), ..default() }
}

fn pintar(
    mut commands: Commands,
    b: Res<Bolsa>,
    ficha: Res<Ficha>,
    catalogos: Res<Catalogos>,
    assets: Res<AssetServer>,
    mut iconos: ResMut<Iconos>,
    mut imagenes: ResMut<Assets<Image>>,
    viejas: Query<Entity, With<Ventana>>,
) {
    for v in &viejas {
        commands.entity(v).try_despawn();
    }
    if !b.visible {
        return;
    }
    let pedidos = std::cell::RefCell::new((&mut *iconos, &mut *imagenes));
    let icono = |p: &mut ChildSpawnerCommands, o: &Objeto, n: Node, tomado: bool| {
        let (iconos, imagenes) = &mut *pedidos.borrow_mut();
        let color = if tomado { Color::WHITE.with_alpha(0.35) } else { Color::WHITE };
        p.spawn((ImageNode { image: iconos.de(o.grupo, o.numero, imagenes), color, ..default() }, n, Pickable::IGNORE));
    };
    let imagen = |a: &str| ImageNode::new(assets.load(format!("Interface/{a}")));
    // La rejilla y sus objetos.
    let rejilla = |p: &mut ChildSpawnerCommands, a: Almacen, y0: f32, primero: u8, filas: u8| {
        p.spawn((en(15.0, y0, 160.0, 20.0 * f32::from(filas)), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6))));
        for i in 0..COLUMNAS * filas {
            let (x, y) = (15.0 + 20.0 * f32::from(i % COLUMNAS), y0 + 20.0 * f32::from(i / COLUMNAS));
            p.spawn((Hueco(a, primero + i), Tapa, en(x, y, 20.0, 20.0), BorderColor::all(Color::srgba(0.6, 0.5, 0.3, 0.25)))).entry::<Node>().and_modify(|mut n| n.border = UiRect::all(px(0.5)));
        }
        for (h, o) in b.ver(a).iter().filter(|(h, _)| **h >= primero && **h < primero.saturating_add(COLUMNAS * filas)) {
            let i = h - primero;
            let t = catalogos.objetos.objeto(o.grupo, o.numero);
            let (w, al) = t.map_or((1.0, 1.0), |t| (f32::from(t.width.max(1)), f32::from(t.height.max(1))));
            let (x, y) = (15.0 + 20.0 * f32::from(i % COLUMNAS), y0 + 20.0 * f32::from(i / COLUMNAS));
            let tomado = b.en_mano == Some((a, *h));
            p.spawn((en(x, y, 20.0 * w, 20.0 * al), BackgroundColor(Color::srgba(0.25, 0.45, 0.35, 0.35)), Pickable::IGNORE));
            icono(p, o, en(x, y, 20.0 * w, 20.0 * al), tomado);
            if o.grupo == 14 && o.durabilidad > 1 {
                p.spawn((letra(o.durabilidad.to_string(), 7.0, CLARO), en(x + 20.0 * w - 9.0, y + 1.0, 12.0, 9.0), Pickable::IGNORE));
            }
        }
    };
    let marco = |x: f32| (Ventana, Tapa, Node { position_type: PositionType::Absolute, right: px(x), top: px(0), width: px(190), height: px(429), ..default() }, BackgroundColor(Color::srgba(0.05, 0.045, 0.04, 0.95)));
    let orla = |p: &mut ChildSpawnerCommands, titulo: &str| {
        p.spawn((imagen("newui_msgbox_back.jpg"), en(0.0, 0.0, 190.0, 429.0), Pickable::IGNORE));
        p.spawn((imagen("newui_item_back01.png"), en(0.0, 0.0, 190.0, 64.0), Pickable::IGNORE));
        p.spawn((imagen("newui_item_back02-L.png"), en(0.0, 64.0, 21.0, 320.0), Pickable::IGNORE));
        p.spawn((imagen("newui_item_back02-R.png"), en(169.0, 64.0, 21.0, 320.0), Pickable::IGNORE));
        p.spawn((imagen("newui_item_back03.png"), en(0.0, 384.0, 190.0, 45.0), Pickable::IGNORE));
        p.spawn((letra(titulo, 10.0, ORO), Node { justify_self: JustifySelf::Center, ..en(60.0, 11.0, 80.0, 12.0) }, Pickable::IGNORE));
    };
    commands.spawn(marco(0.0)).with_children(|p| {
        orla(p, "Inventario");
        for (h, x, y, w, al, fondo) in SITIOS {
            p.spawn((Hueco(Almacen::Mochila, h), Tapa, imagen(fondo), en(x, y, w, al)));
            if let Some(o) = b.mochila.get(&h) {
                icono(p, o, en(x + 3.0, y + 3.0, w - 6.0, al - 6.0), b.en_mano == Some((Almacen::Mochila, h)));
            }
        }
        rejilla(p, Almacen::Mochila, 200.0, PUESTOS, FILAS);
        p.spawn((letra(format!("{} Zen", ficha.zen), 9.0, ORO), en(50.0, 366.0, 120.0, 12.0), Pickable::IGNORE));
        p.spawn((Cerrar, Tapa, letra("Cerrar", 9.0, CLARO), en(14.0, 396.0, 40.0, 14.0)));
    });
    if let Some(a) = b.abierto {
        commands.spawn(marco(190.0)).with_children(|p| {
            orla(p, if a == Almacen::Baul { "Baúl" } else { "Tienda" });
            rejilla(p, a, 50.0, 0, 15);
        });
    }
    commands.spawn((
        Ventana,
        Detalle,
        Node { position_type: PositionType::Absolute, display: Display::None, padding: UiRect::all(px(5)), max_width: px(190), ..default() },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.9)),
        GlobalZIndex(10),
        Pickable::IGNORE,
        letra("", 8.0, CLARO),
    ));
}

/// El objeto que ocupa una casilla, aunque empiece en otra.
fn objeto_en(b: &Bolsa, Hueco(a, h): Hueco, c: &Catalogos) -> Option<u8> {
    let lista = b.ver(a);
    let primero = if a == Almacen::Mochila { PUESTOS } else { 0 };
    if h < primero || lista.contains_key(&h) {
        return lista.contains_key(&h).then_some(h);
    }
    let (x, y) = ((h - primero) % COLUMNAS, (h - primero) / COLUMNAS);
    lista.iter().filter(|(k, _)| **k >= primero).find_map(|(k, o)| {
        let (ox, oy) = ((k - primero) % COLUMNAS, (k - primero) / COLUMNAS);
        let t = c.objetos.objeto(o.grupo, o.numero)?;
        (x >= ox && x < ox + t.width && y >= oy && y < oy + t.height).then_some(*k)
    })
}

/// El hueco del cuerpo en el que va un objeto.
fn sitio_de(o: &Objeto, b: &Bolsa, c: &Catalogos) -> Option<u8> {
    let t = c.objetos.objeto(o.grupo, o.numero)?;
    let libre = |a: u8, z: u8| if b.mochila.contains_key(&a) && !b.mochila.contains_key(&z) { z } else { a };
    Some(match t.slot.as_str() {
        "helm" => 2,
        "armor" => 3,
        "pants" => 4,
        "gloves" => 5,
        "boots" => 6,
        "wings" => 7,
        "pet" => 8,
        "pendant" => 9,
        "ring" => libre(10, 11),
        // El arco va en la izquierda y sus flechas en la derecha; la ballesta, al reves.
        "mainHand" if t.arma == mu_datos::objetos::Arma::Bow => 1,
        "mainHand" => libre(0, 1),
        "offHand" if (o.grupo, o.numero) == (4, 15) => 0,
        "offHand" => 1,
        _ => return None,
    })
}

fn mover(b: &mut Bolsa, red: &Red, de: (Almacen, u8), a: (Almacen, u8)) {
    b.moviendo = Some(de);
    red.enviar(envio::item_move_request_extended(de.0.numero(), de.1, a.0.numero(), a.1));
}

/// Clic: coger y dejar. Boton derecho: usar, ponerse o quitarse. En una tienda, comprar y vender.
fn pulsar(clic: On<PointerClick>, huecos: Query<&Hueco>, cerrar: Query<(), With<Cerrar>>, mut b: ResMut<Bolsa>, c: Res<Catalogos>, red: Option<Res<Red>>) {
    let Some(red) = red else { return };
    if cerrar.contains(clic.entity) {
        b.visible = false;
        b.en_mano = None;
        if b.abierto.take().is_some() {
            red.enviar(envio::close_npc_request());
        }
        return;
    }
    let Ok(&hueco) = huecos.get(clic.entity) else { return };
    let hay = objeto_en(&b, hueco, &c);
    let derecho = clic.button == PointerButton::Secondary;
    match (hueco.0, hay, b.en_mano) {
        (Almacen::Tienda, Some(h), None) => red.enviar(envio::buy_item_from_npc_request(h)),
        (Almacen::Tienda, _, Some((Almacen::Mochila, h))) => {
            (b.moviendo, b.en_mano) = (Some((Almacen::Mochila, h)), None);
            red.enviar(envio::sell_item_to_npc_request(h));
        }
        (a, Some(h), None) if derecho => {
            let Some(o) = b.ver(a).get(&h).cloned() else { return };
            if a == Almacen::Mochila && h < PUESTOS {
                if let Some(libre) = hueco_libre(&b, &o, &c) {
                    mover(&mut b, &red, (a, h), (Almacen::Mochila, libre));
                }
            } else if let Some(s) = sitio_de(&o, &b, &c) {
                mover(&mut b, &red, (a, h), (Almacen::Mochila, s));
            } else if a == Almacen::Mochila {
                red.enviar(envio::consume_item_request(h, 0, 0));
            }
        }
        (a, Some(h), None) => b.en_mano = Some((a, h)),
        (_, _, Some(de)) => {
            b.en_mano = None;
            if de != (hueco.0, hueco.1) {
                // Una joya sobre un objeto se gasta en el.
                let joya = b.ver(de.0).get(&de.1).is_some_and(|o| (o.grupo == 14 && matches!(o.numero, 13 | 14 | 16)) && hay.is_some());
                match hay {
                    Some(sobre) if joya && de.0 == Almacen::Mochila && hueco.0 == Almacen::Mochila => {
                        red.enviar(envio::consume_item_request(de.1, sobre, 0));
                    }
                    _ => mover(&mut b, &red, de, (hueco.0, hueco.1)),
                }
            }
        }
        _ => {}
    }
}

/// El primer hueco de la mochila donde cabe un objeto.
fn hueco_libre(b: &Bolsa, o: &Objeto, c: &Catalogos) -> Option<u8> {
    let t = c.objetos.objeto(o.grupo, o.numero)?;
    let (w, h) = (t.width.max(1), t.height.max(1));
    (0..COLUMNAS * FILAS).find(|i| {
        let (x, y) = (i % COLUMNAS, i / COLUMNAS);
        x + w <= COLUMNAS
            && y + h <= FILAS
            && (0..w * h).all(|k| objeto_en(b, Hueco(Almacen::Mochila, PUESTOS + (y + k / w) * COLUMNAS + x + k % w), c).is_none())
    }).map(|i| i + PUESTOS)
}

/// Lo que se cuenta de un objeto.
fn describir(o: &Objeto, c: &Catalogos) -> String {
    let mut l = vec![nombre(o, c)];
    if let Some(t) = c.objetos.objeto(o.grupo, o.numero) {
        if t.damage_max > 0 {
            l.push(format!("Daño: {} ~ {}", t.damage_min, t.damage_max));
        }
        if t.defense > 0 {
            l.push(format!("Defensa: {}", t.defense));
        }
        if t.durability > 0 {
            l.push(format!("Durabilidad: {}", o.durabilidad));
        }
        for (k, v) in &t.requirements {
            let k = match k.as_str() {
                "strength" => "Fuerza",
                "dexterity" => "Agilidad",
                "energy" => "Energía",
                "vitality" => "Vitalidad",
                "charisma" | "command" => "Mando",
                "level" => "Nivel",
                _ => continue,
            };
            l.push(format!("{k} necesaria: {v}"));
        }
    }
    if o.habilidad {
        l.push("Con habilidad".into());
    }
    if o.suerte {
        l.push("Suerte".into());
    }
    if let Some((_, n)) = o.opcion {
        l.push(format!("Opción adicional +{}", n * 4));
    }
    if o.excelentes > 0 {
        l.push(format!("Opciones excelentes: {}", o.excelentes.count_ones()));
    }
    if !o.engarces.is_empty() {
        l.push(format!("Engarces: {}", o.engarces.len()));
    }
    l.join("\n")
}

fn mirar(sobre: On<PointerOver>, huecos: Query<&Hueco>, b: Res<Bolsa>, c: Res<Catalogos>, ventana: Single<&Window, With<PrimaryWindow>>, escala: Res<UiScale>, mut detalle: Query<(&mut Text, &mut Node), With<Detalle>>) {
    let Ok((mut t, mut n)) = detalle.single_mut() else { return };
    let o = huecos.get(sobre.entity).ok().and_then(|h| b.ver(h.0).get(&objeto_en(&b, *h, &c)?));
    let Some(o) = o else {
        if huecos.contains(sobre.entity) {
            n.display = Display::None;
        }
        return;
    };
    t.0 = describir(o, &c);
    n.display = Display::Flex;
    if let Some(p) = ventana.cursor_position() {
        // A la izquierda del raton: las ventanas estan a la derecha.
        (n.right, n.top) = (px((ventana.width() - p.x) / escala.0 + 12.0), px((p.y / escala.0 - 10.0).clamp(0.0, 300.0)));
    }
}

/// Un clic en el suelo con un objeto en la mano lo tira; sobre algo tirado, va a recogerlo.
fn senalar(
    botones: Res<ButtonInput<MouseButton>>,
    encima: Res<RatonEnVentana>,
    ventana: Single<&Window, With<PrimaryWindow>>,
    camara: Single<(&Camera, &GlobalTransform), With<crate::camara::CamaraMapa>>,
    terreno: Res<Terreno>,
    suelo: Query<&EnSuelo>,
    red: Res<Red>,
    mut recoger: ResMut<Recoger>,
    mut b: ResMut<Bolsa>,
) {
    if !botones.just_pressed(MouseButton::Left) || encima.0 {
        return;
    }
    let Some(c) = casilla_del_raton(&ventana, *camara, &terreno) else { return };
    if let Some((Almacen::Mochila, h)) = b.en_mano {
        b.en_mano = None;
        if let (Ok(x), Ok(y)) = (u8::try_from(c.0), u8::try_from(c.1)) {
            red.enviar(envio::drop_item_request(x, y, h));
        }
        return;
    }
    recoger.0 = suelo.iter().find(|s| (s.casilla.0 - c.0).abs() <= 0 && (s.casilla.1 - c.1).abs() <= 0).map(|s| s.id);
}

fn ir_a_recoger(
    mut recoger: ResMut<Recoger>,
    suelo: Query<&EnSuelo>,
    terreno: Res<Terreno>,
    red: Res<Red>,
    mut heroe: Query<&mut Actor, With<Heroe>>,
    mut andar: MessageWriter<Andar>,
) {
    let Some(id) = recoger.0 else { return };
    let (Some(s), Ok(mut h)) = (suelo.iter().find(|s| s.id == id), heroe.single_mut()) else {
        recoger.0 = None;
        return;
    };
    if h.pos.distance(crate::actores::centro(s.casilla)) <= 2.0 * CASILLA {
        red.enviar(envio::pickup_item_request(id));
        recoger.0 = None;
    } else if h.camino.is_empty() {
        if terreno.mapa.camino(h.apoyo(), s.casilla).is_empty() {
            recoger.0 = None;
            return;
        }
        h.caminar_a(&terreno, s.casilla);
        andar.write(Andar);
    }
}

/// El nombre de cada cosa que hay en el suelo.
fn carteles(
    mut commands: Commands,
    escala: Res<UiScale>,
    camara: Single<(&Camera, &GlobalTransform), With<crate::camara::CamaraMapa>>,
    nuevos: Query<(Entity, &EnSuelo), Added<EnSuelo>>,
    lugares: Query<&GlobalTransform, With<EnSuelo>>,
    mut carteles: Query<(Entity, &Cartel, &mut Node)>,
) {
    for (e, s) in &nuevos {
        commands.spawn((Cartel(e), letra(&s.nombre, 7.5, ORO), Node { position_type: PositionType::Absolute, left: px(-500), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)), Pickable::IGNORE));
    }
    for (e, c, mut n) in &mut carteles {
        let Ok(t) = lugares.get(c.0) else {
            commands.entity(e).try_despawn();
            continue;
        };
        if let Ok(p) = camara.0.world_to_viewport(camara.1, t.translation() + Vec3::Y * 0.4) {
            (n.left, n.top) = (px(p.x / escala.0 - 25.0), px(p.y / escala.0 - 8.0));
        }
    }
}

fn ordenes(mut recibidas: MessageReader<Orden>, mut b: ResMut<Bolsa>, c: Res<Catalogos>, suelo: Query<&EnSuelo>, mut recoger: ResMut<Recoger>, red: Res<Red>) {
    for o in recibidas.read() {
        let n = o.resto.trim().parse::<u8>().unwrap_or_default();
        match o.nombre.as_str() {
            "bolsa" => {
                let l = |m: &BTreeMap<u8, Objeto>| m.iter().map(|(h, o)| format!("{h}: {} x{}", nombre(o, &c), o.durabilidad)).collect::<Vec<_>>();
                decir(&serde_json::json!({"mochila": l(&b.mochila), "abierto": b.abierto.map(|a| (format!("{a:?}"), l(b.ver(a))))}));
            }
            "hueco" => decir(&serde_json::json!({"hueco": n, "hay": b.mochila.get(&n).map(|o| format!("{} x{}", nombre(o, &c), o.durabilidad)), "cuantos": b.mochila.len()})),
            "suelo" => decir(&serde_json::json!(suelo.iter().map(|s| (s.id, &s.nombre, s.casilla)).collect::<Vec<_>>())),
            "recoger" => recoger.0 = suelo.iter().next().map(|s| s.id),
            "abrir" => b.visible = true,
            "usar" => red.enviar(envio::consume_item_request(n, 0, 0)),
            "comprar" => red.enviar(envio::buy_item_from_npc_request(n)),
            "vender" => {
                b.moviendo = Some((Almacen::Mochila, n));
                red.enviar(envio::sell_item_to_npc_request(n));
            }
            "hablar" => red.enviar(envio::talk_to_npc_request(o.resto.trim().parse().unwrap_or_default())),
            "mover" => {
                if let Some((de, a)) = o.resto.split_once(',').and_then(|(d, a)| Some((d.trim().parse().ok()?, a.trim().parse().ok()?))) {
                    mover(&mut b, &red, (Almacen::Mochila, de), (Almacen::Mochila, a));
                }
            }
            "guardar" | "sacar" => {
                if let Some((de, a)) = o.resto.split_once(',').and_then(|(d, a)| Some((d.trim().parse().ok()?, a.trim().parse().ok()?))) {
                    let (x, y) = if o.nombre == "guardar" { (Almacen::Mochila, Almacen::Baul) } else { (Almacen::Baul, Almacen::Mochila) };
                    mover(&mut b, &red, (x, de), (y, a));
                }
            }
            _ => {}
        }
    }
}
