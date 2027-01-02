//! Los objetos: la mochila, lo que se lleva puesto, el suelo, las tiendas y el baul.

mod manejo;
mod mezcla;
mod trato;

use crate::idioma::{codigo, con, di, frase, txt};
use crate::{
    actores::{Actor, Andar, Catalogos, Heroe, Jugador},
    combate::Ficha,
    detalle::ejemplar,
    dialogos::Dialogos,
    guion::{Orden, decir},
    iconos::Iconos,
    mapas::{Llegada, Terreno},
    mundo::{Fase, Recibido, Red},
    pantallas::{Abierta, Pieza, Suceso},
    ventanas::Tapa,
    vestuario::Clase,
};
use bevy::prelude::*;
use mu_datos::{brillo::Lustre, mapa::CASILLA};
use mu_red::{Aspecto, Objeto, Puesto, paquetes::{envio, juego}};
use mu_rml::Valor;
use manejo::{CASILLA_UI, Pulsacion, mover};
use mezcla::{Fase as Paso, Receta};
pub use trato::Trato;
use mu_datos::detalle::mezclas::Clase as Mezcla;
use std::sync::atomic::{AtomicU32, Ordering};
use std::collections::BTreeMap;

/// Los huecos de lo que se lleva puesto van antes que los de la mochila.
pub const PUESTOS: u8 = 12;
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

    /// Cuantas filas tiene su rejilla.
    fn filas(self) -> u8 {
        match self {
            Self::Mochila => FILAS,
            Self::Baul | Self::Tienda => 15,
            _ => 4,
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
    /// La batalla del castillo ha empezado.
    pub asedio: bool,
    en_mano: Option<(Almacen, u8)>,
    /// Por donde se ha cogido, en casillas desde su esquina.
    ancla: Vec2,
    /// El movimiento que espera respuesta, y desde cuando.
    moviendo: Option<(Almacen, u8)>,
    desde: Option<std::time::Instant>,
    zen_baul: u32,
    /// El baul tiene clave, y ya se ha dado en esta visita.
    cerrado: bool,
    clave_dada: bool,
    /// Lo que se hara cuando valga la clave: sacar un objeto, o zen.
    pendiente: Option<((Almacen, u8), (Almacen, u8))>,
    zen_pendiente: std::sync::Arc<AtomicU32>,
    /// El comercio abierto con otro jugador.
    pub trato: Option<Trato>,
    /// Con quien fue el ultimo comercio que no salio, y lo mejor que ofrecia.
    recuerdo: (String, Vec<Objeto>),
    ofrecido: BTreeMap<u8, Objeto>,
    ajeno: BTreeMap<u8, Objeto>,
    mezclado: BTreeMap<u8, Objeto>,
    /// Que se mezcla, como va, y lo que dice el servidor de lo que hay puesto.
    clase: Mezcla,
    fase: Paso,
    receta: Option<Receta>,
    /// El engarce elegido para poner o quitar una esfera.
    engarce: Option<usize>,
    /// Hasta cuando brillan los objetos que se mezclan.
    pub brillan: Option<std::time::Instant>,
    /// El martillo esta en la mano: el siguiente clic repara. Dice si lo hace uno mismo o el herrero.
    pub repara: Option<bool>,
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
    /// Lo que dijo el servidor de cada mascota del senor oscuro.
    pub mascotas: std::collections::HashMap<(Almacen, u8), mu_datos::detalle::Mascota>,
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
    /// El zen va sin su nombre, como en el original.
    pub fn texto(self, c: &Catalogos) -> String {
        let moneda = |m: &str| format!("{} {m}", self.zen);
        match (self.cuantos, self.tipo) {
            (0, 0xFFF0) => moneda("WCoin C"),
            (0, 0xFFF1) => moneda("WCoin P"),
            (0, 0xFFF2) => moneda(di("puntos Goblin", "Goblin points")),
            (0, _) => dinero(self.zen).0,
            (n, t) => format!("{n} x {}", c.objetos.objeto((t >> 12) as u8, t & 0xFFF).map_or("?", |o| o.nombre(codigo()))),
        }
    }
}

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
            recuerdo: std::mem::take(&mut self.recuerdo),
            zen_baul: self.zen_baul,
            atiende: self.atiende,
            ..Default::default()
        }
    }

    pub fn abrir_mezcla(&mut self, clase: Mezcla) {
        (self.abierto, self.visible, self.clase, self.fase) = (Some(Almacen::Mezcla), true, clase, Paso::Lista);
        (self.receta, self.engarce) = (None, None);
        self.mezclado.clear();
    }

    pub fn pedir_mezcla(&mut self, red: &Red, numero: u16, hueco: u8, veces: u8) {
        if self.fase == Paso::Lista && self.receta.is_some_and(|r| r.numero == numero) {
            self.fase = Paso::Pedida;
            self.brillan = Some(std::time::Instant::now() + std::time::Duration::from_secs(2));
            red.enviar(envio::chaos_machine_mix_request_extended(numero, hueco, veces));
        }
    }

    pub fn clase_de_mezcla(&self) -> Mezcla {
        self.clase
    }

    /// Si se lleva algo en la mano.
    pub fn lleva(&self) -> bool {
        self.en_mano.is_some()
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
}

/// Algo que hay en el suelo.
#[derive(Component)]
pub struct EnSuelo {
    pub id: u16,
    pub casilla: (i32, i32),
    pub nombre: String,
    /// Lo que es, o el zen que hay.
    pub objeto: Option<Objeto>,
    pub zen: u32,
}

/// Lo que el heroe va a recoger al llegar.
#[derive(Resource, Default)]
pub struct Recoger(pub Option<u16>);

#[derive(Component)]
struct Ventana;

#[derive(Component, Clone, Copy)]
pub struct Hueco(pub Almacen, pub u8);

pub struct BolsaPlugin;

impl Plugin for BolsaPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, (decorar, trato::escudo).in_set(crate::pantallas::Adornar).run_if(in_state(Fase::Mundo)));
        app.init_resource::<Bolsa>()
            .init_resource::<Recoger>()
            .init_resource::<Mezclar>()
            .add_message::<Pulsacion>()
            .add_observer(manejo::pulsar)
            .add_systems(OnExit(Fase::Mundo), |mut b: ResMut<Bolsa>| *b = Bolsa::default())
            // La mochila llega antes que el mapa: se escucha desde que hay conexion.
            .add_systems(Update, recibir.before(teclas).run_if(resource_exists::<Red>))
            .add_systems(
                Update,
                (
                    (teclas, pintar.run_if(hay_que_pintar), vestir_heroe.run_if(resource_changed::<Bolsa>), ordenes).chain(),
                    (manejo::manejar, manejo::en_la_mano, manejo::previsualizar, (botones, mezclar).chain(), mezcla::chispear, trato::esperar, trato::avisar),
                    manejo::senalar.before(crate::actores::elegir_destino),
                    (ir_a_recoger, limpiar_suelo),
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
    let poner = |commands: &mut Commands, que: EnSuelo, nuevo: bool| {
        for (e, _) in suelo.iter().filter(|(_, s)| s.id == que.id) {
            commands.entity(e).try_despawn();
        }
        if let Some(t) = &terreno {
            crate::suelo::poner(commands, t, &catalogos.objetos, que, nuevo);
        }
    };
    for Recibido(m) in recibidos.read() {
        if let Some(a) = juego::CastleSiegeBattleStartEnd::leer(m) {
            bolsa.asedio = a.is_started();
        }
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
            (bolsa.moviendo, bolsa.desde) = (None, None);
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
                if de == Almacen::Mezcla || destino == Almacen::Mezcla {
                    bolsa.engarce = None;
                    // Recogido el resultado, se puede hacer otra sin cerrar la ventana.
                    if bolsa.fase == Paso::Hecha && bolsa.mezclado.is_empty() {
                        bolsa.fase = Paso::Lista;
                    }
                }
                if de == Almacen::Trato || destino == Almacen::Trato {
                    bolsa.reofrecer(&red, de == Almacen::Trato);
                }
                // El servidor guarda el precio con el objeto, y se le da antes de ponerlo en la tienda.
                if let (Some(p), Almacen::Puesto) = (bolsa.precios.remove(&hueco), destino) {
                    bolsa.precios.insert(a.target_slot(), p);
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
            // Los demas empiezan con un menu: `menus.rs`.
            if matches!(w.window(), 0..=2) {
                bolsa.abierto = Some(if w.window() == 2 { Almacen::Baul } else { Almacen::Tienda });
                bolsa.visible = true;
            }
        } else if let Some(p) = juego::ItemCraftingPreviewExtended::leer(m) {
            bolsa.receta = (p.run_count() > 0).then(|| Receta { numero: p.mix_number(), exito: p.success_rate(), precio: p.price(), veces: p.run_count() });
        } else if let Some(r) = juego::ItemCraftingResult::leer(m) {
            bolsa.fase = if matches!(r.result(), 2 | 11) { Paso::Lista } else { Paso::Hecha };
            match r.result() {
                n @ (0 | 1) => {
                    if let Some(t) = mezcla::resultado(bolsa.clase, n == 1) {
                        charla.decir(&t, if n == 1 { "system" } else { "error" });
                    }
                }
                2 | 11 => charla.decir(txt("NotEnoughZenToCombineItems"), "error"),
                4 => dialogos.avisar(txt("MustBeOverLevel10ToCombineTheInvitationToDevilSquare")),
                9 => dialogos.avisar(txt("MustBeOverLevel15ToCombineACloakOfInvisibility")),
                _ => {}
            }
            if matches!(r.result(), 1 | 100) && let Some((o, _)) = Objeto::leer(r.item_data()) {
                bolsa.mezclado = BTreeMap::from([(0, o)]);
            } else if bolsa.mezclado.is_empty() {
                bolsa.fase = Paso::Lista;
            }
        } else if let Some(l) = juego::StoreItemList::leer(m) {
            let objetos = Objeto::lista(l.items(), l.item_count()).into_iter().collect();
            if let Some(a) = bolsa.abierto {
                *bolsa.de(a) = objetos;
            }
        } else if let Some(v) = juego::VaultMoneyUpdate::leer(m) {
            (bolsa.zen_baul, ficha.zen) = (v.vault_money(), v.inventory_money());
        } else if let Some(v) = juego::VaultProtectionInformation::leer(m) {
            manejo::candado_dice(&mut bolsa, v.protection_state(), &red, &mut dialogos);
        } else if let Some(v) = juego::NpcItemSellResult::leer(m) {
            let vendido = bolsa.moviendo.take();
            if v.success() {
                ficha.zen = v.money();
                if let Some((de, hueco)) = vendido {
                    bolsa.de(de).remove(&hueco);
                }
            }
        } else if bolsa.de_trato(m, &red, &mut dialogos, &mut charla) {
        } else if let Some(d) = juego::ItemsDropped::leer(m) {
            for (id, nuevo, (x, y), o) in Objeto::suelo(d.items(), d.item_count()) {
                poner(&mut commands, EnSuelo { id, casilla: (x.into(), y.into()), nombre: nombre(&o, &catalogos), objeto: Some(o), zen: 0 }, nuevo);
            }
        } else if let Some(d) = juego::MoneyDroppedExtended::leer(m) {
            let casilla = (d.position_x().into(), d.position_y().into());
            poner(&mut commands, EnSuelo { id: d.id() & 0x7FFF, casilla, nombre: format!("{} Zen", d.amount()), objeto: None, zen: d.amount() }, d.is_fresh_drop());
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

fn teclas(teclas: Res<ButtonInput<KeyCode>>, foco: Res<bevy::input_focus::InputFocus>, cuadros: Query<(), With<crate::ventanas::Cuadro>>, mut b: ResMut<Bolsa>, red: Res<Red>, mut charla: ResMut<crate::charla::Charla>) {
    // Mientras se escribe, las letras son letras.
    if foco.get().is_some_and(|f| cuadros.contains(f)) {
        return;
    }
    let cerrar = teclas.just_pressed(KeyCode::Escape) && b.visible;
    if cerrar || teclas.any_just_pressed([KeyCode::KeyI, KeyCode::KeyV]) {
        if b.visible {
            if !self::cerrar(&mut b, &red) {
                charla.decir(txt("CloseInventoryAfterMovingYourItemsInTheInventory"), "error");
            }
        } else {
            b.visible = true;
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
/// Las ventanas acopladas asoman tres puntos por arriba, como en el original.
use crate::personaje::ARRIBA;
/// Lado de una casilla de la rejilla.

/// El zen con comas, y el color que le da el original segun cuanto es.
pub fn dinero(zen: u32) -> (String, &'static str) {
    let n = zen.to_string();
    let con_comas = n.chars().enumerate().fold(String::new(), |mut s, (i, c)| {
        if i > 0 && (n.len() - i).is_multiple_of(3) {
            s.push(',');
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
    (con_comas, tono)
}

/// Las casillas de una rejilla: el color de las ocupadas y cuantos hay en cada monton.
pub fn rejilla(b: &Bolsa, a: Almacen, filas: u8, c: &Catalogos) -> Valor {
    let primero = a.primero();
    let celdas = (0..COLUMNAS * filas).map(|i| {
        let h = primero + i;
        // Lo que se lleva en la mano ya no esta en su sitio.
        let dueno = objeto_en(b, Hueco(a, h), c).filter(|d| b.en_mano != Some((a, *d)));
        let suyo = dueno.and_then(|d| Some((d, b.ver(a).get(&d)?))).and_then(|(d, o)| Some((d, o, c.objetos.objeto(o.grupo, o.numero)?)));
        // La cantidad va en su ultima casilla de arriba.
        let cuenta = suyo.filter(|(d, _, t)| h == d + t.width.max(1) - 1).and_then(|(_, o, t)| mu_datos::detalle::cuantos(&ejemplar(o), t));
        Valor::mapa([
            ("tint", Valor::from(if a == Almacen::Ajeno && suyo.is_some_and(|(d, ..)| b.empeora(d)) { "tint-untradeable" } else { suyo.map_or(if dueno.is_some() { "tint-normal" } else { "" }, |(_, o, t)| mu_datos::detalle::tinte(&ejemplar(o), t, crate::detalle::maxima(o, &c.objetos))) })),
            ("drop", "".into()),
            ("count", cuenta.map_or(String::new(), |n| n.to_string()).into()),
        ])
    });
    celdas.collect::<Vec<_>>().into()
}

fn pintar(mut commands: Commands, b: Res<Bolsa>, yo: Query<&Jugador, With<Heroe>>, (ficha, hablado): (Res<Ficha>, Res<crate::combate::Hablado>), catalogos: Res<Catalogos>, (contador, gremio): (crate::detalle::Contador, Res<crate::gremio::Gremio>), viejas: Query<(Entity, &Abierta), With<Ventana>>, mas_viejas: Query<Entity, (With<Ventana>, Without<Abierta>)>) {
    let mut quiero: Vec<(&'static str, f32, Valor)> = vec![];
    if b.visible {
        let (zen, tono) = dinero(ficha.zen);
        let en_tienda = matches!(b.abierto, Some(Almacen::Puesto | Almacen::Escaparate));
        let solo = b.abierto.is_none() || en_tienda;
        let letra = ("text_px".to_owned(), Valor::Numero(crate::ventanas::NATIVA));
        quiero.push(("my_inventory", 0.0, Valor::mapa([
            letra.clone(),
            ("title".into(), txt("Inventory").into()),
            ("gold_text".into(), zen.clone().into()),
            ("gold_tier".into(), tono.into()),
            ("slot_states".into(), estados_de_lo_puesto(&b, &catalogos, yo.single().ok()).into()),
            ("exit_tooltip".into(), txt("CloseIV").into()),
            ("repair_tooltip".into(), txt("RepairL").into()),
            ("myshop_tooltip".into(), txt(if en_tienda { "ClosePersonalStoreS" } else { "OpenPersonalStoreS" }).into()),
            // El martillo y la tienda propia piden nivel, y no salen con otra ventana al lado.
            ("repair_visible".into(), (solo && ficha.nivel >= 50).into()),
            ("repair_active".into(), (b.repara == Some(true)).into()),
            ("myshop_visible".into(), (solo && ficha.nivel >= 6).into()),
            ("myshop_mode_open".into(), (!en_tienda).into()),
            ("set_option_label".into(), format!("[{}]", txt("SetOption")).into()),
            ("socket_option_label".into(), format!("[{}]", txt("SocketOption")).into()),
            ("grid_cells".into(), rejilla(&b, Almacen::Mochila, FILAS, &catalogos)),
        ])));
        match b.abierto {
            Some(Almacen::Baul) => quiero.push(("storage", 190.0, Valor::mapa([
                letra,
                ("title".into(), format!("{} ({})", txt("Storage"), txt(if b.cerrado { "Close" } else { "Open" })).into()),
                ("title_locked".into(), b.cerrado.into()),
                ("storage_locked".into(), b.cerrado.into()),
                ("lock_tooltip".into(), txt("WarehouseLockUnlock").into()),
                ("fee_label".into(), txt("StorageFee").into()),
                ("fee_value".into(), dinero(manejo::tarifa(ficha.nivel.into(), 0, b.cerrado)).0.into()),
                ("expand_visible".into(), false.into()),
                ("insert_tooltip".into(), txt("Deposit").into()),
                ("take_tooltip".into(), txt("Withdraw").into()),
                ("zen_text".into(), dinero(b.zen_baul).0.into()),
                ("zen_tier".into(), dinero(b.zen_baul).1.into()),
                ("grid_cells".into(), rejilla(&b, Almacen::Baul, 15, &catalogos)),
            ]))),
            Some(Almacen::Puesto) => quiero.push(("my_shop", 190.0, crate::puestos::propia(&b, &catalogos))),
            Some(Almacen::Escaparate) => quiero.push(("purchase_shop", 190.0, crate::puestos::ajena(&b, &catalogos))),
            Some(Almacen::Mezcla) => quiero.push(("mix_inventory", 190.0, mezcla::rml(&b, &catalogos, &contador))),
            Some(Almacen::Trato | Almacen::Ajeno) => quiero.push(("trade", 190.0, trato::rml(&b, &catalogos, yo.single().map_or("", |j| &j.nombre), &gremio))),
            Some(_) => {
                let arreglo = contador.todo_el_arreglo(false);
                let (arreglo, tono) = dinero(u32::try_from(arreglo).unwrap_or(u32::MAX));
                quiero.push(("npc_shop", 190.0, Valor::mapa([
                letra,
                ("title".into(), txt("Merchant").into()),
                ("tax_rate_text".into(), con("TaxRateDChangedInRealTime", &[&0]).into()),
                ("repair_tooltip".into(), txt("RepairL").into()),
                ("repair_all_tooltip".into(), txt("RepairAllA").into()),
                ("repair_visible".into(), catalogos.monstruos.de(hablado.0).is_some_and(|m| m.repara).into()),
                ("repair_active".into(), (b.repara == Some(false)).into()),
                ("repair_gold_text".into(), arreglo.into()),
                ("repair_gold_tier".into(), tono.into()),
                ("repair_all_label".into(), txt("RepairAll").into()),
                ("grid_cells".into(), rejilla(&b, Almacen::Tienda, 15, &catalogos)),
                ])));
            }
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
            Node { position_type: PositionType::Absolute, right: px(derecha), top: px(ARRIBA), width: px(190), height: px(429), ..default() }, Tapa,
        ));
    }
    commands.spawn((Ventana, crate::detalle::cuadro()));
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
        let mut poner = |h: u8, o: &Objeto, sitio: (f32, f32), medida: (f32, f32)| {
            if b.en_mano != Some((a, h)) {
                commands.spawn((iconos.de(lustre(o), false, sitio, medida), ChildOf(e)));
            }
        };
        if matches!(p.id.as_str(), "item_grid" | "partner_grid") {
            for (h, o) in b.ver(a).iter().filter(|(h, _)| **h >= primero && (a != Almacen::Mochila || **h < PUESTOS + COLUMNAS * FILAS)) {
                let i = h - primero;
                let t = catalogos.objetos.objeto(o.grupo, o.numero);
                let (w, al) = t.map_or((1.0, 1.0), |t| (f32::from(t.width.max(1)), f32::from(t.height.max(1))));
                poner(*h, o, (CASILLA_UI * f32::from(i % COLUMNAS), CASILLA_UI * f32::from(i / COLUMNAS)), (CASILLA_UI * w, CASILLA_UI * al));
            }
        } else if p.id == "celda" {
            let n = if a == Almacen::Trato { p.numero.saturating_sub(32) } else { p.numero };
            if let Ok(n) = u8::try_from(n) {
                commands.entity(e).try_insert(Hueco(a, primero + n)).try_remove::<Pickable>();
            }
        } else if let Some((_, h)) = SITIOS.iter().find(|(id, _)| *id == p.id) {
            if let Some(o) = b.mochila.get(h) {
                // La caja del objeto dentro de cada hueco del original; la armadura va un poco mas arriba.
                let (w, al) = match *h {
                    7 => (61.0, 46.0),
                    0 | 1 | 3 => (46.0, 66.0),
                    9..=11 => (28.0, 28.0),
                    _ => (46.0, 46.0),
                };
                poner(*h, o, (1.0, if *h == 3 { -10.0 } else { 0.0 }), (w - 4.0, al - 4.0));
            }
            commands.entity(e).try_insert((Hueco(a, *h), Tapa)).try_remove::<Pickable>();
        }
    }
}

/// Como esta lo que se lleva puesto, hueco a hueco: gastado, o de una clase que ahi no lleva nada.
fn estados_de_lo_puesto(b: &Bolsa, c: &Catalogos, yo: Option<&Jugador>) -> Vec<Valor> {
    let clase = yo.map(|j| crate::vestuario::clase(j.aspecto.clase).0);
    let estado = |h: u8| match (h, clase) {
        (2, Some(Clase::Gladiador)) | (5, Some(Clase::Luchador)) => "no-art",
        _ => b.mochila.get(&h).filter(|o| !((o.grupo, o.numero) == (13, 20) && matches!(o.nivel, 1 | 2)) && (!o.caduca || o.caducado)).map_or("", |o| {
            let (queda, maxima) = (f32::from(o.durabilidad), crate::detalle::maxima(o, &c.objetos));
            match () {
                () if queda <= 0.0 => "broken",
                () if queda <= maxima * 0.2 => "durability-20",
                () if queda <= maxima * 0.3 => "durability-30",
                () if queda <= maxima * 0.5 => "durability-50",
                () => "",
            }
        }),
    };
    (0..PUESTOS).map(|h| Valor::from(estado(h))).collect()
}

/// Los botones de estas pantallas.
fn botones(mut sucesos: MessageReader<Suceso>, mut b: ResMut<Bolsa>, red: Res<Red>, ficha: Res<Ficha>, mut dialogos: ResMut<Dialogos>, mut mezclar: ResMut<Mezclar>, mut charla: ResMut<crate::charla::Charla>) {
    for s in sucesos.read().filter(|s| matches!(s.pantalla, "my_inventory" | "storage" | "npc_shop" | "trade" | "mix_inventory" | "my_shop" | "purchase_shop")) {
        match s.nombre.as_str() {
            "mix_inventory_mix_click" => mezclar.0 = true,
            "mix_inventory_select_socket" => b.engarce = s.argumentos.first().map(|a| a.numero() as usize),
            "my_inventory_myshop_click" => match b.abierto {
                None => b.abierto = Some(Almacen::Puesto),
                Some(Almacen::Puesto) => b.abierto = None,
                _ => {}
            },
            "window_close" | "my_inventory_exit_click" | "trade_exit_click" | "my_shop_exit_click" | "purchase_shop_exit_click" => {
                if !cerrar(&mut b, &red) {
                    charla.decir(txt("CloseInventoryAfterMovingYourItemsInTheInventory"), "error");
                }
            }
            "my_inventory_repair_click" => b.repara = if b.repara.is_none() { Some(true) } else { None },
            "npc_shop_repair_click" => b.repara = if b.repara.is_none() { Some(false) } else { None },
            // 255 es todo lo que se lleva puesto.
            "npc_shop_repair_all_click" => red.enviar(envio::repair_item_request(0xFF, false)),
            "storage_insert_click" | "storage_take_click" => dialogos.poner(manejo::zen_del_baul(&b, ficha.zen, s.nombre == "storage_insert_click")),
            "storage_lock_click" => dialogos.poner(manejo::candado(&b)),
            "trade_zen_click" => dialogos.poner(b.zen_del_trato(ficha.zen)),
            "trade_my_confirm_click" => b.conformar(&red, &mut dialogos),
            _ => {}
        }
    }
}

/// Cierra las ventanas de objetos. Como en el original, no se puede si queda algo en la mezcla.
pub fn cerrar(b: &mut Bolsa, red: &Red) -> bool {
    if b.abierto == Some(Almacen::Mezcla) && (!b.mezclado.is_empty() || b.en_mano.is_some()) {
        return false;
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
        Some(Almacen::Trato | Almacen::Ajeno) => {
            b.recordar();
            red.enviar(envio::trade_cancel());
        }
        Some(Almacen::Mezcla) => mezcla::cerrar(b.clase, red),
        Some(Almacen::Baul) => red.enviar(envio::vault_closed()),
        Some(_) => red.enviar(envio::close_npc_request()),
    }
    true
}

/// Se ha pulsado el boton de mezclar.
#[derive(Resource, Default)]
struct Mezclar(bool);

/// Comprueba la mezcla y pregunta antes de hacerla.
fn mezclar(mut pide: ResMut<Mezclar>, b: Res<Bolsa>, contador: crate::detalle::Contador, ficha: Res<Ficha>, c: Res<Catalogos>, mut dialogos: ResMut<Dialogos>, mut charla: ResMut<crate::charla::Charla>) {
    if std::mem::take(&mut pide.0) && let Err(t) = mezcla::mezclar(&b, &contador, &ficha, &c, &mut dialogos) {
        charla.decir(&t, "error");
    }
}

/// El objeto que ocupa una casilla, aunque empiece en otra.
pub fn objeto_en(b: &Bolsa, Hueco(a, h): Hueco, c: &Catalogos) -> Option<u8> {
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

fn ordenes(mut recibidas: MessageReader<Orden>, mut pulsaciones: MessageWriter<Pulsacion>, mut b: ResMut<Bolsa>, c: Res<Catalogos>, suelo: Query<&EnSuelo>, mut recoger: ResMut<Recoger>, red: Res<Red>, criaturas: Query<&crate::actores::Criatura>, mut hablado: ResMut<crate::combate::Hablado>, heroe: Query<&Actor, With<Heroe>>) {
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
            // `pulsar baul 3 d`: un clic en esa casilla; con d, del boton derecho.
            "pulsar" => {
                let mut p = o.resto.split_whitespace();
                let a = match p.next() {
                    Some("baul") => Almacen::Baul,
                    Some("tienda") => Almacen::Tienda,
                    Some("trato") => Almacen::Trato,
                    Some("mezcla") => Almacen::Mezcla,
                    Some("puesto") => Almacen::Puesto,
                    Some("escaparate") => Almacen::Escaparate,
                    _ => Almacen::Mochila,
                };
                if let Some(h) = p.next().and_then(|h| h.parse().ok()) {
                    pulsaciones.write(Pulsacion { hueco: Hueco(a, h), derecho: p.next() == Some("d"), punto: Vec2::splat(0.5) });
                }
            }
            "usar" => red.enviar(envio::consume_item_request(n, 0, 0)),
            // `tirar n`, a la casilla de al lado.
            "tirar" => {
                if let Ok(a) = heroe.single() {
                    let (x, y) = a.casilla();
                    red.enviar(envio::drop_item_request((x + 2) as u8, (y + i32::from(n % 5)) as u8, n));
                }
            }
            "comprar" => red.enviar(envio::buy_item_from_npc_request(n)),
            "vender" => {
                b.moviendo = Some((Almacen::Mochila, n));
                red.enviar(envio::sell_item_to_npc_request(n));
            }
            "hablar" => {
                let id = o.resto.trim().parse().unwrap_or_default();
                hablado.0 = red.actor(id).and_then(|e| criaturas.get(e).ok()).map_or(0, |c| c.numero);
                red.enviar(envio::talk_to_npc_request(id));
            }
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
