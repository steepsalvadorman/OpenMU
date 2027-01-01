//! Los objetos: la mochila, lo que se lleva puesto, el suelo, las tiendas y el baul.

use crate::idioma::{codigo, di, frase};
use crate::{
    actores::{Actor, Andar, Catalogos, Heroe, Jugador, RatonEnVentana, casilla_del_raton},
    combate::Ficha,
    ejes::*,
    figuras::{Figurante, Gesto},
    dialogos::{Accion, Dialogos},
    guion::{Orden, decir},
    iconos::Iconos,
    mapas::{Llegada, Terreno},
    mundo::{Fase, Recibido, Red},
    pantallas::{Abierta, Pieza, Suceso},
    ventanas::{CLARO, ORO, Tapa, letra},
};
use bevy::{prelude::*, window::PrimaryWindow};
use mu_datos::{brillo::Lustre, mapa::CASILLA};
use mu_red::{Aspecto, Objeto, Puesto, paquetes::{envio, juego}};
use mu_rml::Valor;
use std::sync::atomic::{AtomicU32, Ordering};
use std::collections::BTreeMap;

/// Los huecos de lo que se lleva puesto van antes que los de la mochila.
pub const PUESTOS: u8 = 12;
/// Lo que bebe cada tecla: vida, mana, escudo y antidoto, por su numero en el grupo de las pociones.
pub const POCIONES: [std::ops::RangeInclusive<u16>; 4] = [0..=3, 4..=6, 35..=40, 8..=8];
/// La tienda personal va detras de la mochila y sus ampliaciones.
pub const PUESTO: u8 = 204;
const COLUMNAS: u8 = 8;
const FILAS: u8 = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Almacen {
    Mochila,
    Baul,
    Tienda,
    /// Lo que se ofrece a otro jugador, y lo que ofrece el.
    Trato,
    Ajeno,
    /// Lo puesto en la maquina del caos y las demas mezclas.
    Mezcla,
    /// La tienda personal propia, y la de otro jugador.
    Puesto,
    Escaparate,
}

impl Almacen {
    /// Su numero en los mensajes.
    fn numero(self) -> u8 {
        match self {
            Self::Mochila => 0,
            Self::Baul => 2,
            Self::Tienda => 5,
            Self::Trato | Self::Ajeno => 1,
            Self::Mezcla => 3,
            Self::Puesto | Self::Escaparate => 4,
        }
    }

    /// El numero de su primera casilla.
    fn primero(self) -> u8 {
        match self {
            Self::Mochila => PUESTOS,
            Self::Puesto | Self::Escaparate => PUESTO,
            _ => 0,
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
    zen_baul: u32,
    /// El comercio abierto con otro jugador.
    pub trato: Option<Trato>,
    ofrecido: BTreeMap<u8, Objeto>,
    ajeno: BTreeMap<u8, Objeto>,
    mezclado: BTreeMap<u8, Objeto>,
    /// La ventana del servidor que abrio la mezcla, y lo que dice de lo que hay puesto.
    ventana: u8,
    receta: Option<Receta>,
    /// Acaba de hacerse una mezcla: lo que hay es su resultado.
    recoge: bool,
    /// El martillo esta en la mano: el siguiente clic repara. Dice si lo hace uno mismo o el herrero.
    repara: Option<bool>,
    puesto: BTreeMap<u8, Objeto>,
    pub escaparate: BTreeMap<u8, Objeto>,
    /// Lo que cuesta cada cosa en la tienda propia y en la que se mira.
    pub precios: BTreeMap<u8, Precio>,
    pub costes: BTreeMap<u8, Precio>,
    quitado: Option<(u8, Objeto)>,
    precio_pedido: std::sync::Arc<AtomicU32>,
    /// La tienda propia esta abierta, y como se llama.
    pub atiende: bool,
    pub rotulo: String,
    pub rotulo_ajeno: String,
    /// De quien es la tienda que se mira.
    pub vendedor: Option<(u16, String)>,
}

/// Un precio de una tienda personal: zen, u objetos si `cuantos` no es cero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Precio {
    pub zen: u32,
    pub tipo: u16,
    pub cuantos: u16,
}

impl Precio {
    fn texto(self, c: &Catalogos) -> String {
        let moneda = |m: &str| format!("{} {m}", dinero(self.zen).0);
        match (self.cuantos, self.tipo) {
            (0, 0xFFF0) => moneda("WCoin C"),
            (0, 0xFFF1) => moneda("WCoin P"),
            (0, 0xFFF2) => moneda(di("puntos Goblin", "Goblin points")),
            (0, _) => moneda("zen"),
            (n, t) => format!("{n} x {}", c.objetos.objeto((t >> 12) as u8, t & 0xFFF).map_or("?", |o| o.nombre(codigo()))),
        }
    }
}

/// Lo que se sabe de un comercio.
#[derive(Clone, Debug, Default)]
pub struct Trato {
    pub quien: String,
    nivel: u16,
    /// El zen que ofrece cada uno, y el que se acaba de pedir poner.
    zen: (u32, u32),
    pedido: std::sync::Arc<AtomicU32>,
    /// Quien esta conforme: uno mismo y el otro.
    conformes: (bool, bool),
    /// Tras un cambio en la oferta hay que esperar para aceptar, y asi dar tiempo a verlo.
    espera: f32,
}

/// La mezcla que sale de lo que hay puesto, segun el servidor.
#[derive(Clone, Copy, Debug)]
struct Receta {
    numero: u16,
    exito: u8,
    precio: u32,
    veces: u8,
}

/// Lo que espera el original, en segundos.
const ESPERA_TRATO: f32 = 1.5;

impl Bolsa {
    /// Quita de la tienda propia algo que se vendio.
    pub fn vender(&mut self, hueco: u8) -> Option<Objeto> {
        self.precios.remove(&hueco);
        // Lo normal es que el servidor lo haya quitado justo antes.
        self.puesto.remove(&hueco).or_else(|| self.quitado.take().filter(|q| q.0 == hueco).map(|q| q.1))
    }

    /// Cierra todo y conserva lo que es del jugador.
    fn recoger(&mut self) -> Self {
        Self {
            mochila: std::mem::take(&mut self.mochila),
            puesto: std::mem::take(&mut self.puesto),
            precios: std::mem::take(&mut self.precios),
            rotulo: std::mem::take(&mut self.rotulo),
            atiende: self.atiende,
            ..Default::default()
        }
    }

    fn de(&mut self, a: Almacen) -> &mut BTreeMap<u8, Objeto> {
        match a {
            Almacen::Mochila => &mut self.mochila,
            Almacen::Baul => &mut self.baul,
            Almacen::Tienda => &mut self.tienda,
            Almacen::Trato => &mut self.ofrecido,
            Almacen::Ajeno => &mut self.ajeno,
            Almacen::Mezcla => &mut self.mezclado,
            Almacen::Puesto => &mut self.puesto,
            Almacen::Escaparate => &mut self.escaparate,
        }
    }

    pub fn ver(&self, a: Almacen) -> &BTreeMap<u8, Objeto> {
        match a {
            Almacen::Mochila => &self.mochila,
            Almacen::Baul => &self.baul,
            Almacen::Tienda => &self.tienda,
            Almacen::Trato => &self.ofrecido,
            Almacen::Ajeno => &self.ajeno,
            Almacen::Mezcla => &self.mezclado,
            Almacen::Puesto => &self.puesto,
            Almacen::Escaparate => &self.escaparate,
        }
    }

    /// Cambio lo que se ofrece: uno deja de estar conforme.
    fn reofrecer(&mut self, red: &Red) {
        if let Some(t) = &mut self.trato {
            t.espera = ESPERA_TRATO;
            if std::mem::take(&mut t.conformes.0) {
                red.enviar(envio::trade_button_state_change(0));
            }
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
struct Detalle;

#[derive(Component)]
struct Cartel(Entity);

pub struct BolsaPlugin;

impl Plugin for BolsaPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Mezclas(mu_datos::reglas::mezclas()));
        app.add_systems(PostUpdate, decorar.in_set(crate::pantallas::Adornar).run_if(in_state(Fase::Mundo)));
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
                    (en_la_mano, botones, esperar_trato),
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

/// Lo que hace brillar a un objeto.
pub fn lustre(o: &Objeto) -> Lustre {
    Lustre { grupo: o.grupo, numero: o.numero, nivel: o.nivel, excelente: o.excelentes > 0, antiguo: o.antiguo.is_some() }
}

/// El nombre con su nivel, como lo muestra el juego.
pub fn nombre(o: &Objeto, c: &Catalogos) -> String {
    let n = c.objetos.objeto(o.grupo, o.numero).map_or_else(|| frase!("Objeto {}-{}", "Item {}-{}", o.grupo, o.numero), |x| x.nombre(codigo()).to_owned());
    let e = if o.excelentes > 0 && o.grupo < 12 { di("Excelente ", "Excellent ") } else { "" };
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
    red: Res<Red>,
    mut dialogos: ResMut<Dialogos>,
    mut charla: ResMut<crate::charla::Charla>,
) {
    let poner = |commands: &mut Commands, id: u16, (x, y): (u8, u8), nombre: String, modelo: Option<&str>, lustre: Option<Lustre>, giro: [f32; 3]| {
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
            e.insert((Figurante { esqueleto: m.to_owned(), lustre, ..default() }, Gesto { velocidad: 0.0, ..default() }));
        }
    };
    for Recibido(m) in recibidos.read() {
        if let Some(l) = juego::CharacterInventory::leer(m) {
            (bolsa.puesto, bolsa.mochila) = Objeto::lista(l.items(), l.item_count()).into_iter().partition(|(h, _)| *h >= PUESTO);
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
                1 => Almacen::Trato,
                2 => Almacen::Baul,
                3 => Almacen::Mezcla,
                _ if a.target_slot() >= PUESTO => Almacen::Puesto,
                _ => Almacen::Mochila,
            };
            if let Some((de, hueco)) = bolsa.moviendo.take() {
                bolsa.de(de).remove(&hueco);
                bolsa.recoge &= destino != Almacen::Mezcla && !bolsa.mezclado.is_empty();
                if de == Almacen::Trato || destino == Almacen::Trato {
                    bolsa.reofrecer(&red);
                }
                let precio = if de == Almacen::Puesto { bolsa.precios.remove(&hueco) } else { None };
                match (destino, precio) {
                    // El servidor guarda el precio con el objeto.
                    (Almacen::Puesto, Some(p)) => _ = bolsa.precios.insert(a.target_slot(), p),
                    (Almacen::Puesto, None) => poner_precio(&bolsa, &mut dialogos, a.target_slot()),
                    _ => {}
                }
            }
            if let Some((o, _)) = Objeto::leer(a.item_data()) {
                bolsa.de(destino).insert(a.target_slot(), o);
            }
        } else if let Some(r) = juego::ItemRemoved::leer(m) {
            bolsa.mochila.remove(&r.inventory_slot());
            bolsa.quitado = bolsa.puesto.remove(&r.inventory_slot()).map(|o| (r.inventory_slot(), o));
        } else if let Some(r) = juego::PlayerShopSetItemPriceResponse::leer(m) {
            if r.result() == 1 {
                let zen = bolsa.precio_pedido.load(Ordering::Relaxed);
                bolsa.precios.insert(r.inventory_slot(), Precio { zen, tipo: 0, cuantos: 0 });
            } else {
                charla.decir(if r.result() == 4 { di("Te falta nivel para tener una tienda", "Your level is too low to have a store") } else { di("No se pudo poner ese precio", "That price could not be set") }, "error");
            }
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
            } else if clase_de_mezcla(w.window()).is_some() {
                (bolsa.abierto, bolsa.visible, bolsa.ventana, bolsa.receta) = (Some(Almacen::Mezcla), true, w.window(), None);
                bolsa.mezclado.clear();
            }
        } else if let Some(p) = juego::ItemCraftingPreviewExtended::leer(m) {
            bolsa.receta = (p.run_count() > 0).then(|| Receta { numero: p.mix_number(), exito: p.success_rate(), precio: p.price(), veces: p.run_count() });
        } else if let Some(r) = juego::ItemCraftingResult::leer(m) {
            bolsa.recoge = matches!(r.result(), 0 | 1);
            charla.decir(match r.result() {
                1 => di("La mezcla salió bien", "The combination succeeded"),
                0 => di("La mezcla falló", "The combination failed"),
                2 | 11 => di("No tienes bastante zen para la mezcla", "You do not have enough zen for this combination"),
                3 => di("Hay demasiados objetos para esa mezcla", "Too many items for that combination"),
                4 => di("Te falta nivel para esa mezcla", "Your level is too low for that combination"),
                6 | 7 | 10 => di("Esos objetos no forman ninguna mezcla", "Those items do not make any combination"),
                8 => di("El nivel del objeto no sirve para esa mezcla", "The item level does not fit that combination"),
                9 => di("Tu clase aún no puede hacer esa mezcla", "Your class cannot do that combination yet"),
                _ => di("No se pudo mezclar", "The combination could not be done"),
            }, if r.result() == 1 { "system" } else { "error" });
        } else if let Some(l) = juego::StoreItemList::leer(m) {
            let objetos = Objeto::lista(l.items(), l.item_count()).into_iter().collect();
            if let Some(a) = bolsa.abierto {
                *bolsa.de(a) = objetos;
            }
        } else if let Some(v) = juego::VaultMoneyUpdate::leer(m) {
            (bolsa.zen_baul, ficha.zen) = (v.vault_money(), v.inventory_money());
        } else if let Some(v) = juego::NpcItemSellResult::leer(m) {
            if v.success() {
                ficha.zen = v.money();
                if let Some((de, hueco)) = bolsa.moviendo.take() {
                    bolsa.de(de).remove(&hueco);
                }
            }
        } else if let Some(p) = juego::TradeRequest::leer(m) {
            dialogos.preguntar(
                vec![p.name(), di("quiere comerciar contigo", "wants to trade with you").into()],
                Accion::Enviar(envio::trade_request_response(true)),
                Accion::Enviar(envio::trade_request_response(false)),
            );
        } else if let Some(r) = juego::TradeRequestAnswer::leer(m) {
            if r.accepted() {
                let t = Trato { quien: r.name(), nivel: r.trade_partner_level(), ..default() };
                *bolsa = Bolsa { visible: true, abierto: Some(Almacen::Trato), trato: Some(t), ..bolsa.recoger() };
            } else {
                charla.decir(di("El otro jugador no quiere comerciar ahora", "The other player does not want to trade now"), "error");
            }
        } else if let Some(a) = juego::TradeItemAdded::leer(m) {
            if let Some((o, _)) = Objeto::leer(a.item_data()) {
                bolsa.ajeno.insert(a.to_slot(), o);
                bolsa.reofrecer(&red);
            }
        } else if let Some(r) = juego::TradeItemRemoved::leer(m) {
            bolsa.ajeno.remove(&r.slot());
            bolsa.reofrecer(&red);
        } else if juego::TradeMoneySetResponse::leer(m).is_some() {
            if let Some(t) = &mut bolsa.trato {
                t.zen.0 = t.pedido.load(Ordering::Relaxed);
            }
            bolsa.reofrecer(&red);
        } else if let Some(z) = juego::TradeMoneyUpdate::leer(m) {
            if let Some(t) = &mut bolsa.trato {
                t.zen.1 = z.money_amount();
            }
            bolsa.reofrecer(&red);
        } else if let Some(s) = juego::TradeButtonStateChanged::leer(m) {
            if let Some(t) = &mut bolsa.trato {
                t.conformes = match s.state() {
                    0 => (t.conformes.0, false),
                    1 => (t.conformes.0, true),
                    2 => (false, false),
                    _ => t.conformes,
                };
            }
        } else if let Some(f) = juego::TradeFinished::leer(m) {
            if bolsa.trato.is_some() {
                *bolsa = bolsa.recoger();
            }
            charla.decir(match f.result() {
                1 => di("Comercio terminado", "Trade completed"),
                2 => di("Comercio cancelado: no hay sitio en la mochila", "Trade cancelled: not enough room in the inventory"),
                3 => di("El comercio se canceló por tardar demasiado", "The trade took too long and was cancelled"),
                4 => di("Alguno de esos objetos no se puede comerciar", "One of those items cannot be traded"),
                _ => di("Comercio cancelado", "Trade cancelled"),
            }, if f.result() == 1 { "system" } else { "error" });
        } else if let Some(d) = juego::ItemsDropped::leer(m) {
            for (id, _, casilla, o) in Objeto::suelo(d.items(), d.item_count()) {
                let modelo = catalogos.objetos.modelo(o.grupo, o.numero);
                let giro = modelo.and_then(|m| m.ground.rotation).unwrap_or([0.0, 0.0, 45.0]);
                poner(&mut commands, id, casilla, nombre(&o, &catalogos), modelo.and_then(|m| m.archivo()), Some(lustre(&o)), giro);
            }
        } else if let Some(d) = juego::MoneyDroppedExtended::leer(m) {
            let modelo = catalogos.objetos.modelo(14, 15).and_then(|m| m.archivo());
            poner(&mut commands, d.id() & 0x7FFF, (d.position_x(), d.position_y()), format!("{} Zen", d.amount()), modelo, None, [0.0; 3]);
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
        if b.visible {
            self::cerrar(&mut b, &red);
        } else {
            b.visible = true;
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

/// Los huecos del cuerpo en la pantalla original.
const SITIOS: [(&str, u8); 12] = [
    ("slot_weapon_right", 0),
    ("slot_weapon_left", 1),
    ("slot_helm", 2),
    ("slot_armor", 3),
    ("slot_pants", 4),
    ("slot_gloves", 5),
    ("slot_boots", 6),
    ("slot_wing", 7),
    ("slot_helper", 8),
    ("slot_amulet", 9),
    ("slot_ring_right", 10),
    ("slot_ring_left", 11),
];
/// Lado de una casilla de la rejilla.
const CASILLA_UI: f32 = 20.0;

/// El zen con puntos, y el color que le da el original segun cuanto es.
fn dinero(zen: u32) -> (String, &'static str) {
    let n = zen.to_string();
    let con_puntos = n.chars().enumerate().fold(String::new(), |mut s, (i, c)| {
        if i > 0 && (n.len() - i).is_multiple_of(3) {
            s.push('.');
        }
        s.push(c);
        s
    });
    let tono = match zen {
        10_000_000.. => "ten-million",
        1_000_000.. => "million",
        100_000.. => "hundred-thousand",
        _ => "base",
    };
    (con_puntos, tono)
}

/// Las casillas de una rejilla: el color de las ocupadas y cuantos hay en cada monton.
pub fn rejilla(b: &Bolsa, a: Almacen, filas: u8, c: &Catalogos) -> Valor {
    let primero = a.primero();
    let celdas = (0..COLUMNAS * filas).map(|i| {
        let h = primero + i;
        let dueno = objeto_en(b, Hueco(a, h), c);
        // La cantidad va en la ultima casilla de arriba del objeto.
        let cuenta = dueno.filter(|d| *d == h).and_then(|d| b.ver(a).get(&d)).filter(|o| o.grupo == 14 && o.durabilidad > 1);
        Valor::mapa([
            ("tint", Valor::from(if dueno.is_some() { "tint-normal" } else { "" })),
            ("drop", "".into()),
            ("count", cuenta.map_or(String::new(), |o| o.durabilidad.to_string()).into()),
        ])
    });
    celdas.collect::<Vec<_>>().into()
}

/// Cada ventana de mezcla del servidor: las clases de receta que admite y su titulo.
fn clase_de_mezcla(ventana: u8) -> Option<(&'static [&'static str], &'static str)> {
    Some(match ventana {
        3 => (&["goblinNormal", "goblinChaosItem", "goblinAdd380"], di("Máquina del caos", "Chaos Machine")),
        7 => (&["trainer"], di("Revivir a la mascota", "Revive pet")),
        17 => (&["elpis"], di("Refinar", "Refine")),
        18 => (&["osbourne"], di("Refinar", "Refine")),
        19 => (&["jerridon"], di("Restaurar", "Restore")),
        21 => (&["chaosCard"], di("Carta del caos", "Chaos Card")),
        22 => (&["cherryBlossom"], di("Flor de cerezo", "Cherry Blossom")),
        23 => (&["extractSeed", "seedSphere"], di("Semillas", "Seeds")),
        24 => (&["attachSocket", "detachSocket"], di("Engarces", "Sockets")),
        _ => return None,
    })
}

/// Los textos de las mezclas.
#[derive(Resource)]
struct Mezclas(std::collections::HashMap<String, std::collections::HashMap<u16, mu_datos::reglas::Mezcla>>);

/// Los datos de la ventana de mezcla.
fn mezcla_rml(b: &Bolsa, c: &Catalogos, textos: &Mezclas) -> Valor {
    let (clases, titulo) = clase_de_mezcla(b.ventana).unwrap_or((&[], ""));
    let receta = b.receta.and_then(|r| Some((r, clases.iter().find_map(|k| textos.0.get(*k)?.get(&r.numero)))));
    let nombre = receta.map_or(String::new(), |(r, t)| {
        let n = t.map_or_else(|| frase!("Mezcla {}", "Combination {}", r.numero), |t| t.nombre(codigo()).to_owned());
        if r.veces > 1 { format!("{n} x{}", r.veces) } else { n }
    });
    let aviso = match (receta, b.mezclado.is_empty()) {
        (Some(_), _) => None,
        (None, true) => Some(di("Pon aquí los objetos para mezclar", "Put here the items to combine")),
        (None, false) if b.recoge => Some(di("Recoge lo que quedó de la mezcla", "Take what is left of the combination")),
        (None, false) => Some(di("Esos objetos no forman ninguna mezcla", "Those items do not make any combination")),
    };
    let linea = |t: &str, clase: &str| Valor::mapa([("text", Valor::from(t)), ("kind", clase.into()), ("fit", Valor::Numero(1.0))]);
    let avisos = receta.and_then(|(_, t)| t).filter(|t| t.peligrosa).map_or(vec![], |_| vec![di("Si la mezcla falla, los objetos", "If the combination fails,"), di("pueden perderse.", "the items may be lost.")]);
    let avisos = avisos.iter().enumerate().map(|(i, t)| {
        Valor::mapa([("text", Valor::from(*t)), ("kind", "warning".into()), ("fit", Valor::Numero(1.0)), ("row", Valor::Numero(i as f64)), ("align_left", false.into())])
    });
    Valor::mapa([
        ("text_px", Valor::Numero(8.0)),
        ("title", titulo.into()),
        ("grid_cells", rejilla(b, Almacen::Mezcla, 4, c)),
        ("show_recipe", true.into()),
        ("recipe_ready", receta.is_some().into()),
        ("recipe_line1", nombre.into()),
        ("show_recipe_line2", false.into()),
        ("show_success_rate", receta.is_some().into()),
        ("success_rate_text", receta.map_or(String::new(), |(r, _)| frase!("Probabilidad de éxito: {} %", "Success rate: {} %", r.exito)).into()),
        ("show_required_zen", receta.is_some().into()),
        ("required_zen_text", receta.map_or(String::new(), |(r, _)| frase!("Zen necesario: {}", "Required zen: {}", dinero(r.precio).0)).into()),
        ("show_prediction", false.into()),
        ("prediction_fit", Valor::Numero(1.0)),
        ("tax_rate_fit", Valor::Numero(1.0)),
        ("source_lines", vec![].into()),
        ("status_lines", aviso.map(|t| linea(t, if b.mezclado.is_empty() || b.recoge { "normal" } else { "missing" })).into_iter().collect::<Vec<_>>().into()),
        ("advice_lines", vec![].into()),
        ("description_lines", avisos.collect::<Vec<_>>().into()),
        ("show_socket_list", false.into()),
        ("show_socket_prompt", false.into()),
        ("mix_visible", true.into()),
        ("mix_locked", receta.is_none().into()),
        ("mix_tooltip", di("Mezclar", "Combine").into()),
    ])
}

/// Los datos de la ventana de comercio.
fn trato_rml(b: &Bolsa, c: &Catalogos, yo: &str) -> Valor {
    let t = b.trato.clone().unwrap_or_default();
    let tramo = [400, 300, 200, 100, 50].into_iter().find(|n| t.nivel >= *n).unwrap_or(10);
    Valor::mapa([
        ("text_px", Valor::Numero(8.0)),
        ("big_text_px", Valor::Numero(9.0)),
        ("title", di("Comercio", "Trade").into()),
        ("partner_cells", rejilla(b, Almacen::Ajeno, 4, c)),
        ("grid_cells", rejilla(b, Almacen::Trato, 4, c)),
        ("your_guild_visible", false.into()),
        ("your_id_text", t.quien.as_str().into()),
        ("your_level_text", frase!("Nivel {}", "Level {}", t.nivel).into()),
        ("your_level_bucket", Valor::Numero(tramo.into())),
        ("your_gold_text", dinero(t.zen.1).0.into()),
        ("your_gold_tier", dinero(t.zen.1).1.into()),
        ("your_confirm_checked", t.conformes.1.into()),
        ("my_id_text", yo.into()),
        ("my_gold_text", dinero(t.zen.0).0.into()),
        ("my_gold_tier", dinero(t.zen.0).1.into()),
        ("my_confirm_checked", t.conformes.0.into()),
        ("my_confirm_waiting", (t.espera > 0.0).into()),
        ("warning_label", di("Atención", "Warning").into()),
        ("warning_opacity", Valor::Numero(1.0)),
        ("notice_line1", di("Revisa el nivel del jugador", "Check the player's level").into()),
        ("notice_line2", di("y los objetos antes", "and the items before").into()),
        ("notice_line3", di("de aceptar.", "you accept.").into()),
    ])
}

/// Cuenta la espera para poder aceptar.
fn esperar_trato(tiempo: Res<Time>, mut b: ResMut<Bolsa>) {
    let Some(t) = &mut b.bypass_change_detection().trato else { return };
    if t.espera > 0.0 {
        t.espera -= tiempo.delta_secs();
        if t.espera <= 0.0 {
            b.set_changed();
        }
    }
}

fn pintar(mut commands: Commands, textos: Res<Mezclas>, b: Res<Bolsa>, yo: Query<&Jugador, With<Heroe>>, ficha: Res<Ficha>, catalogos: Res<Catalogos>, viejas: Query<(Entity, &Abierta), With<Ventana>>, mas_viejas: Query<Entity, (With<Ventana>, Without<Abierta>)>) {
    let mut quiero: Vec<(&'static str, f32, Valor)> = vec![];
    if b.visible {
        let (zen, tono) = dinero(ficha.zen);
        let letra = ("text_px".to_owned(), Valor::Numero(9.0));
        quiero.push(("my_inventory", 0.0, Valor::mapa([
            letra.clone(),
            ("title".into(), di("Inventario", "Inventory").into()),
            ("gold_text".into(), zen.clone().into()),
            ("gold_tier".into(), tono.into()),
            ("slot_states".into(), vec![Valor::from(""); 12].into()),
            ("exit_tooltip".into(), di("Cerrar (I)", "Close (I)").into()),
            ("repair_tooltip".into(), di("Reparar", "Repair").into()),
            ("myshop_tooltip".into(), di("Tienda personal", "Personal store").into()),
            ("repair_visible".into(), true.into()),
            ("myshop_visible".into(), true.into()),
            ("grid_cells".into(), rejilla(&b, Almacen::Mochila, FILAS, &catalogos)),
        ])));
        match b.abierto {
            Some(Almacen::Baul) => quiero.push(("storage", 190.0, Valor::mapa([
                letra,
                ("title".into(), di("Baúl", "Vault").into()),
                ("insert_tooltip".into(), di("Guardar zen", "Store zen").into()),
                ("take_tooltip".into(), di("Sacar zen", "Take out zen").into()),
                ("zen_text".into(), dinero(b.zen_baul).0.into()),
                ("zen_tier".into(), dinero(b.zen_baul).1.into()),
                ("grid_cells".into(), rejilla(&b, Almacen::Baul, 15, &catalogos)),
            ]))),
            Some(Almacen::Puesto) => quiero.push(("my_shop", 190.0, crate::puestos::propia(&b, &catalogos))),
            Some(Almacen::Escaparate) => quiero.push(("purchase_shop", 190.0, crate::puestos::ajena(&b, &catalogos))),
            Some(Almacen::Mezcla) => quiero.push(("mix_inventory", 190.0, mezcla_rml(&b, &catalogos, &textos))),
            Some(Almacen::Trato | Almacen::Ajeno) => quiero.push(("trade", 190.0, trato_rml(&b, &catalogos, yo.single().map_or("", |j| &j.nombre)))),
            Some(_) => quiero.push(("npc_shop", 190.0, Valor::mapa([
                letra,
                ("title".into(), di("Tienda", "Shop").into()),
                ("repair_tooltip".into(), di("Reparar", "Repair").into()),
                ("repair_all_tooltip".into(), di("Reparar lo que llevas puesto", "Repair what you wear").into()),
                ("repair_visible".into(), true.into()),
                ("repair_all_label".into(), di("Reparar todo", "Repair all").into()),
                ("grid_cells".into(), rejilla(&b, Almacen::Tienda, 15, &catalogos)),
            ]))),
            None => {}
        }
    }
    for e in &mas_viejas {
        commands.entity(e).try_despawn();
    }
    for (e, _) in &viejas {
        commands.entity(e).try_despawn();
    }
    if quiero.is_empty() {
        return;
    }
    for (nombre, derecha, datos) in quiero {
        commands.spawn((
            Ventana,
            Abierta { nombre, datos },
            Node { position_type: PositionType::Absolute, right: px(derecha), top: px(0), width: px(190), height: px(429), ..default() }, Tapa,
        ));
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

/// Pone los objetos sobre las pantallas recien montadas.
fn decorar(
    mut commands: Commands,
    b: Res<Bolsa>,
    catalogos: Res<Catalogos>,
    piezas: Query<(Entity, &Pieza), Added<Pieza>>,
    mut iconos: Iconos,
) {
    for (e, p) in &piezas {
        let a = match p.pantalla {
            "my_inventory" => Almacen::Mochila,
            "storage" => Almacen::Baul,
            "npc_shop" => Almacen::Tienda,
            // Primero van las casillas del otro jugador y despues las propias.
            "trade" if p.id == "partner_grid" || (p.id == "celda" && p.numero < 32) => Almacen::Ajeno,
            "trade" => Almacen::Trato,
            "mix_inventory" => Almacen::Mezcla,
            "my_shop" => Almacen::Puesto,
            "purchase_shop" => Almacen::Escaparate,
            _ => continue,
        };
        let primero = a.primero();
        let mut poner = |h: u8, o: &Objeto, n: Node| {
            // Lo que se lleva en la mano queda como una sombra en su sitio.
            let imagen = iconos.de(lustre(o), b.en_mano == Some((a, h)));
            commands.spawn((imagen, n, Pickable::IGNORE, ChildOf(e)));
        };
        if matches!(p.id.as_str(), "item_grid" | "partner_grid") {
            for (h, o) in b.ver(a).iter().filter(|(h, _)| **h >= primero && (a != Almacen::Mochila || **h < PUESTOS + COLUMNAS * FILAS)) {
                let i = h - primero;
                let t = catalogos.objetos.objeto(o.grupo, o.numero);
                let (w, al) = t.map_or((1.0, 1.0), |t| (f32::from(t.width.max(1)), f32::from(t.height.max(1))));
                poner(*h, o, Node {
                    position_type: PositionType::Absolute,
                    left: px(CASILLA_UI * f32::from(i % COLUMNAS)),
                    top: px(CASILLA_UI * f32::from(i / COLUMNAS)),
                    width: px(CASILLA_UI * w),
                    height: px(CASILLA_UI * al),
                    ..default()
                });
            }
        } else if p.id == "celda" {
            let n = if a == Almacen::Trato { p.numero.saturating_sub(32) } else { p.numero };
            if let Ok(n) = u8::try_from(n) {
                commands.entity(e).try_insert(Hueco(a, primero + n)).try_remove::<Pickable>();
            }
        } else if let Some((_, h)) = SITIOS.iter().find(|(id, _)| *id == p.id) {
            if let Some(o) = b.mochila.get(h) {
                poner(*h, o, Node { position_type: PositionType::Absolute, left: percent(6), top: percent(6), width: percent(88), height: percent(88), ..default() });
            }
            commands.entity(e).try_insert((Hueco(a, *h), Tapa)).try_remove::<Pickable>();
        }
    }
}

/// Lo que se lleva en la mano sigue al raton.
fn en_la_mano(
    mut commands: Commands,
    b: Res<Bolsa>,
    ventana: Single<&Window, With<PrimaryWindow>>,
    escala: Res<UiScale>,
    catalogos: Res<Catalogos>,
    mut iconos: Iconos,
    mut llevado: Query<(Entity, &mut Node), With<Llevado>>,
) {
    let o = b.en_mano.and_then(|(a, h)| b.ver(a).get(&h));
    let (Some(o), Some(p)) = (o, ventana.cursor_position()) else {
        for (e, _) in &llevado {
            commands.entity(e).try_despawn();
        }
        return;
    };
    let (x, y) = (px(p.x / escala.0 - 8.0), px(p.y / escala.0 - 8.0));
    if let Ok((_, mut n)) = llevado.single_mut() {
        (n.left, n.top) = (x, y);
        return;
    }
    let t = catalogos.objetos.objeto(o.grupo, o.numero);
    let (w, h) = t.map_or((1.0, 1.0), |t| (f32::from(t.width.max(1)), f32::from(t.height.max(1))));
    commands.spawn((
        Llevado,
        iconos.de(lustre(o), false),
        Node { position_type: PositionType::Absolute, left: x, top: y, width: px(CASILLA_UI * w), height: px(CASILLA_UI * h), ..default() },
        GlobalZIndex(20),
        Pickable::IGNORE,
    ));
}

#[derive(Component)]
struct Llevado;

/// Los botones de estas pantallas.
fn botones(mut sucesos: MessageReader<Suceso>, mut b: ResMut<Bolsa>, red: Res<Red>, mut dialogos: ResMut<Dialogos>) {
    for s in sucesos.read().filter(|s| matches!(s.pantalla, "my_inventory" | "storage" | "npc_shop" | "trade" | "mix_inventory" | "my_shop" | "purchase_shop")) {
        match s.nombre.as_str() {
            "mix_inventory_mix_click" => {
                if let Some(r) = b.receta {
                    dialogos.preguntar(
                        vec![di("¿Mezclar estos objetos?", "Combine these items?").into(), frase!("Éxito: {} %. Zen: {}", "Success: {} %. Zen: {}", r.exito, dinero(r.precio).0)],
                        Accion::Enviar(envio::chaos_machine_mix_request_extended(r.numero, 0xFF, r.veces)),
                        Accion::Nada,
                    );
                }
            }
            "my_inventory_myshop_click" => match b.abierto {
                None => b.abierto = Some(Almacen::Puesto),
                Some(Almacen::Puesto) => b.abierto = None,
                _ => {}
            },
            "window_close" | "my_inventory_exit_click" | "trade_exit_click" | "my_shop_exit_click" | "purchase_shop_exit_click" => cerrar(&mut b, &red),
            "my_inventory_repair_click" => b.repara = if b.repara.is_none() { Some(true) } else { None },
            "npc_shop_repair_click" => b.repara = if b.repara.is_none() { Some(false) } else { None },
            // 255 es todo lo que se lleva puesto.
            "npc_shop_repair_all_click" => red.enviar(envio::repair_item_request(0xFF, false)),
            "storage_insert_click" => dialogos.pedir_cantidad(di("¿Cuánto zen quieres guardar?", "How much zen do you want to store?"), |n| envio::vault_move_money_request(0, n)),
            "storage_take_click" => dialogos.pedir_cantidad(di("¿Cuánto zen quieres sacar?", "How much zen do you want to take out?"), |n| envio::vault_move_money_request(1, n)),
            "trade_zen_click" => {
                // El servidor solo contesta que si: la cantidad se guarda al pedirla.
                let pedido = b.trato.as_ref().map(|t| t.pedido.clone()).unwrap_or_default();
                dialogos.pedir(di("¿Cuánto zen quieres ofrecer?", "How much zen do you want to offer?"), move |t| {
                    let n = crate::dialogos::cifras(t)?;
                    pedido.store(n, Ordering::Relaxed);
                    Some(envio::set_trade_money(n))
                });
            }
            "trade_my_confirm_click" => {
                if let Some(t) = b.trato.as_mut().filter(|t| t.espera <= 0.0) {
                    t.conformes.0 = !t.conformes.0;
                    red.enviar(envio::trade_button_state_change(t.conformes.0.into()));
                }
            }
            _ => {}
        }
    }
}

pub fn cerrar(b: &mut Bolsa, red: &Red) {
    // Como en el original, primero hay que recoger lo que queda en la mezcla.
    if b.abierto == Some(Almacen::Mezcla) && !b.mezclado.is_empty() {
        return;
    }
    b.visible = false;
    (b.en_mano, b.repara) = (None, None);
    match b.abierto.take() {
        // La tienda propia sigue atendiendo con la ventana cerrada.
        None | Some(Almacen::Puesto) => {}
        Some(Almacen::Escaparate) => {
            if let Some((id, nombre)) = b.vendedor.take() {
                red.enviar(envio::player_shop_close_other(id, &nombre));
            }
        }
        // Lo ofrecido vuelve cuando el servidor lo confirma.
        Some(Almacen::Trato | Almacen::Ajeno) => red.enviar(envio::trade_cancel()),
        Some(Almacen::Mezcla) => red.enviar(envio::crafting_dialog_close_request()),
        Some(_) => red.enviar(envio::close_npc_request()),
    }
}

/// El objeto que ocupa una casilla, aunque empiece en otra.
fn objeto_en(b: &Bolsa, Hueco(a, h): Hueco, c: &Catalogos) -> Option<u8> {
    let lista = b.ver(a);
    let primero = a.primero();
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

/// Pregunta cuanto pedir por algo de la tienda propia.
fn poner_precio(b: &Bolsa, dialogos: &mut Dialogos, hueco: u8) {
    let pedido = b.precio_pedido.clone();
    dialogos.pedir(di("¿Por cuánto zen lo vendes?", "How much zen do you sell it for?"), move |t| {
        let n = crate::dialogos::cifras(t).filter(|n| *n > 0)?;
        pedido.store(n, Ordering::Relaxed);
        Some(envio::player_shop_set_item_price_extended(n, 0, 0, hueco))
    });
}

/// Clic: coger y dejar. Boton derecho: usar, ponerse o quitarse. En una tienda, comprar y vender.
fn pulsar(clic: On<PointerClick>, huecos: Query<&Hueco>, mut b: ResMut<Bolsa>, c: Res<Catalogos>, red: Option<Res<Red>>, mut dialogos: ResMut<Dialogos>, mut charla: ResMut<crate::charla::Charla>) {
    let Some(red) = red else { return };
    let Ok(&hueco) = huecos.get(clic.entity) else { return };
    let hay = objeto_en(&b, hueco, &c);
    let derecho = clic.button == PointerButton::Secondary;
    if let Some(propio) = b.repara {
        // El martillo se guarda solo al pulsar fuera de un objeto.
        match hay.filter(|_| hueco.0 == Almacen::Mochila) {
            Some(h) => red.enviar(envio::repair_item_request(h, propio)),
            None => b.repara = None,
        }
        return;
    }
    let puesto = Almacen::Puesto;
    if b.atiende && (hueco.0 == puesto || b.en_mano.is_some_and(|m| m.0 == puesto)) {
        charla.decir(di("Cierra la tienda para cambiar lo que vende", "Close the store to change what it sells"), "error");
        b.en_mano = None;
        return;
    }
    match (hueco.0, hay, b.en_mano) {
        (Almacen::Ajeno, ..) => {}
        (Almacen::Escaparate, Some(h), None) => {
            if let (Some((id, quien)), Some(o)) = (&b.vendedor, b.escaparate.get(&h)) {
                let precio = b.costes.get(&h).map_or(String::new(), |p| p.texto(&c));
                let lineas = vec![di("¿Comprar este objeto?", "Buy this item?").into(), nombre(o, &c), precio];
                dialogos.preguntar(lineas, Accion::Enviar(envio::player_shop_item_buy_request(*id, quien, h)), Accion::Nada);
            }
        }
        (Almacen::Escaparate, ..) => {}
        (Almacen::Puesto, Some(h), None) if derecho => poner_precio(&b, &mut dialogos, h),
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
            l.push(frase!("Daño: {} ~ {}", "Damage: {} ~ {}", t.damage_min, t.damage_max));
        }
        if t.defense > 0 {
            l.push(frase!("Defensa: {}", "Defense: {}", t.defense));
        }
        if t.durability > 0 {
            l.push(frase!("Durabilidad: {}", "Durability: {}", o.durabilidad));
        }
        for (k, v) in &t.requirements {
            let k = match k.as_str() {
                "strength" => di("Fuerza", "Strength"),
                "dexterity" => di("Agilidad", "Agility"),
                "energy" => di("Energía", "Energy"),
                "vitality" => di("Vitalidad", "Vitality"),
                "charisma" | "command" => di("Mando", "Command"),
                "level" => di("Nivel", "Level"),
                _ => continue,
            };
            l.push(frase!("{k} necesaria: {v}", "Required {k}: {v}"));
        }
    }
    if o.habilidad {
        l.push(di("Con habilidad", "With skill").into());
    }
    if o.suerte {
        l.push(di("Suerte", "Luck").into());
    }
    if let Some((_, n)) = o.opcion {
        l.push(frase!("Opción adicional +{}", "Additional option +{}", n * 4));
    }
    if o.excelentes > 0 {
        l.push(frase!("Opciones excelentes: {}", "Excellent options: {}", o.excelentes.count_ones()));
    }
    if !o.engarces.is_empty() {
        l.push(frase!("Engarces: {}", "Sockets: {}", o.engarces.len()));
    }
    l.join("\n")
}

fn mirar(sobre: On<PointerOver>, huecos: Query<&Hueco>, b: Res<Bolsa>, c: Res<Catalogos>, ventana: Single<&Window, With<PrimaryWindow>>, escala: Res<UiScale>, mut detalle: Query<(&mut Text, &mut Node), With<Detalle>>) {
    let Ok((mut t, mut n)) = detalle.single_mut() else { return };
    let o = huecos.get(sobre.entity).ok().and_then(|h| {
        let i = objeto_en(&b, *h, &c)?;
        let precio = match h.0 {
            Almacen::Puesto => Some(b.precios.get(&i)),
            Almacen::Escaparate => Some(b.costes.get(&i)),
            _ => None,
        };
        Some((b.ver(h.0).get(&i)?, precio))
    });
    let Some((o, precio)) = o else {
        if huecos.contains(sobre.entity) {
            n.display = Display::None;
        }
        return;
    };
    t.0 = describir(o, &c);
    if let Some(p) = precio {
        let p = p.map_or_else(|| di("¿? (botón derecho para ponerlo)", "? (right click to set it)").to_owned(), |p| p.texto(&c));
        t.0 = format!("{}\n{}", frase!("Precio: {p}", "Price: {p}"), t.0);
    }
    if let Some(p) = ventana.cursor_position() {
        n.display = Display::Flex;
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
            "hueco" => decir(&serde_json::json!({"hueco": n, "hay": b.mochila.get(&n).map(|o| format!("{} x{}", nombre(o, &c), o.durabilidad)), "cuantos": b.mochila.len(), "en_mano": b.en_mano.map(|(a, h)| format!("{a:?} {h}"))})),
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
            "mezclar" => {
                if let Some((de, a)) = o.resto.split_once(',').and_then(|(d, a)| Some((d.trim().parse().ok()?, a.trim().parse().ok()?))) {
                    mover(&mut b, &red, (Almacen::Mochila, de), (Almacen::Mezcla, a));
                }
            }
            "receta" => decir(&serde_json::json!({"receta": b.receta.map(|r| format!("{r:?}")), "puesto": b.mezclado.iter().map(|(h, o)| format!("{h}: {}", nombre(o, &c))).collect::<Vec<_>>()})),
            "ofrecer" => {
                if let Some((de, a)) = o.resto.split_once(',').and_then(|(d, a)| Some((d.trim().parse().ok()?, a.trim().parse().ok()?))) {
                    mover(&mut b, &red, (Almacen::Mochila, de), (Almacen::Trato, a));
                }
            }
            "puesto" => {
                if let Some((de, a)) = o.resto.split_once(',').and_then(|(d, a)| Some((d.trim().parse().ok()?, a.trim().parse().ok()?))) {
                    (b.visible, b.abierto) = (true, Some(Almacen::Puesto));
                    mover(&mut b, &red, (Almacen::Mochila, de), (Almacen::Puesto, a));
                }
            }
            "trato" => decir(&serde_json::json!({"trato": b.trato.as_ref().map(|t| format!("{t:?}")), "ofrecido": b.ofrecido.len(), "ajeno": b.ajeno.values().map(|o| nombre(o, &c)).collect::<Vec<_>>(), "mochila": b.mochila.len()})),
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
