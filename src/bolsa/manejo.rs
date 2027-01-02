//! Lo que pasa al pulsar un objeto: cogerlo, soltarlo, usarlo, ponerselo, venderlo, guardarlo o tirarlo.

use super::{mezcla::Fase, Almacen, Bolsa, COLUMNAS, Hueco, PUESTOS, Recoger, EnSuelo, lustre, nombre, objeto_en};
use crate::{
    actores::{Catalogos, Heroe, Jugador, RatonEnVentana, casilla_del_raton},
    charla::Charla,
    combate::Ficha,
    detalle::{Contador, ejemplar},
    dialogos::{Accion, Campo, Dialogo, Dialogos, Pregunta, Respuesta},
    iconos::Iconos,
    idioma::{con, di, txt},
    mapas::Terreno,
    mundo::Red,
    vestuario::{Clase, clase},
};
use bevy::{picking::hover::HoverMap, prelude::*, ui::UiGlobalTransform, window::PrimaryWindow};
use mu_datos::detalle::{Detalles, Manejo, Trato, arregla_fenrir, impide, joya_vale, se_juntan, se_usa, valioso};
use mu_red::{Objeto, paquetes::envio};
use std::{sync::atomic::Ordering, time::{Duration, Instant}};

/// Lo que mide una casilla.
pub(super) const CASILLA_UI: f32 = 20.0;
/// El zen que cabe en el baul y en la mochila.
const TOPE_BAUL: u64 = 2_100_000_000;
const TOPE_MOCHILA: u64 = 2_000_000_000;

/// Un clic sobre una casilla o sobre un hueco del cuerpo.
#[derive(Message, Clone, Copy)]
pub(super) struct Pulsacion {
    pub hueco: Hueco,
    pub derecho: bool,
    /// En que punto de la casilla, de 0 a 1.
    pub punto: Vec2,
}

/// En que parte de un nodo cae un punto de la ventana, de 0 a 1.
fn fraccion(p: Vec2, escala: f32, n: &ComputedNode, t: &UiGlobalTransform) -> Vec2 {
    (p * escala - t.translation) / n.size.max(Vec2::ONE) + 0.5
}

pub(super) fn pulsar(clic: On<PointerClick>, huecos: Query<(&Hueco, &ComputedNode, &UiGlobalTransform)>, ventana: Single<&Window, With<PrimaryWindow>>, mut pulsaciones: MessageWriter<Pulsacion>) {
    if let Ok((&hueco, n, t)) = huecos.get(clic.entity) {
        let punto = ventana.cursor_position().map_or(Vec2::splat(0.5), |p| fraccion(p, ventana.scale_factor(), n, t));
        pulsaciones.write(Pulsacion { hueco, derecho: clic.button == PointerButton::Secondary, punto });
    }
}

/// Lo que ocupa un objeto en casillas.
fn medida(o: &Objeto, c: &Catalogos) -> (u8, u8) {
    c.objetos.objeto(o.grupo, o.numero).map_or((1, 1), |t| (t.width.max(1), t.height.max(1)))
}

/// Las casillas que taparia lo que se lleva en la mano, y si sobresale. La primera es la suya.
fn bajo_la_mano(b: &Bolsa, o: &Objeto, Hueco(a, h): Hueco, punto: Vec2, c: &Catalogos) -> (Option<u8>, Vec<u8>, bool) {
    let (w, al) = medida(o, c);
    let i = i32::from(h.saturating_sub(a.primero()));
    let columnas = i32::from(COLUMNAS);
    // La que tiene debajo el centro de su primera casilla.
    let salto = |f: f32, ancla: f32| (f - ancla + 0.5).floor() as i32;
    let (x, y) = (i % columnas + salto(punto.x, b.ancla.x), i / columnas + salto(punto.y, b.ancla.y));
    let filas = i32::from(a.filas());
    let (w, al) = (i32::from(w), i32::from(al));
    let dentro = |x: i32, y: i32| (0..columnas).contains(&x) && (0..filas).contains(&y);
    let casilla = |x: i32, y: i32| u8::try_from(y * columnas + x).ok().map(|i| i + a.primero());
    let tapa: Vec<u8> = (0..w * al).map(|k| (x + k % w, y + k / w)).filter(|(x, y)| dentro(*x, *y)).filter_map(|(x, y)| casilla(x, y)).collect();
    let sobresale = tapa.len() < (w * al) as usize;
    (dentro(x, y).then(|| casilla(x, y)).flatten(), tapa, sobresale)
}

/// El objeto de una casilla, sin contar el que se lleva en la mano.
fn ocupa(b: &Bolsa, a: Almacen, h: u8, c: &Catalogos) -> Option<u8> {
    objeto_en(b, Hueco(a, h), c).filter(|d| b.en_mano != Some((a, *d)))
}

/// El primer hueco donde cabe un objeto.
fn hueco_libre(b: &Bolsa, a: Almacen, o: &Objeto, c: &Catalogos) -> Option<u8> {
    libre(b, a, medida(o, c), c)
}

fn libre(b: &Bolsa, a: Almacen, (w, h): (u8, u8), c: &Catalogos) -> Option<u8> {
    (0..COLUMNAS * a.filas()).find(|i| {
        let (x, y) = (i % COLUMNAS, i / COLUMNAS);
        x + w <= COLUMNAS && y + h <= a.filas() && (0..w * h).all(|k| ocupa(b, a, a.primero() + (y + k / w) * COLUMNAS + x + k % w, c).is_none())
    }).map(|i| i + a.primero())
}

/// Si en la mochila queda sitio para algo de ese tamano.
pub(super) fn cabe_en_la_mochila(b: &Bolsa, (w, h): (u8, u8), c: &Catalogos) -> bool {
    libre(b, Almacen::Mochila, (w, h), c).is_some()
}

/// El hueco del cuerpo en el que va un objeto.
fn sitio_de(o: &Objeto, b: &Bolsa, c: &Catalogos, clase: Clase) -> Option<u8> {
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
        // Solo estas clases llevan un arma en cada mano.
        "mainHand" if !t.dos_manos && matches!(clase, Clase::Caballero | Clase::Gladiador | Clase::Luchador) => libre(0, 1),
        "mainHand" => 0,
        "offHand" if (o.grupo, o.numero) == (4, 15) => 0,
        "offHand" => 1,
        _ => return None,
    })
}

/// Los huecos del cuerpo que admiten cada clase de objeto.
fn sitios(slot: &str) -> &'static [u8] {
    match slot {
        "helm" => &[2],
        "armor" => &[3],
        "pants" => &[4],
        "gloves" => &[5],
        "boots" => &[6],
        "wings" => &[7],
        "pet" => &[8],
        "pendant" => &[9],
        "ring" => &[10, 11],
        "mainHand" | "offHand" => &[0, 1],
        _ => &[],
    }
}

pub(super) fn mover(b: &mut Bolsa, red: &Red, de: (Almacen, u8), a: (Almacen, u8)) {
    (b.moviendo, b.desde) = (Some(de), Some(Instant::now()));
    red.enviar(mensaje_de_mover(de, a));
}

fn mensaje_de_mover(de: (Almacen, u8), a: (Almacen, u8)) -> Vec<u8> {
    envio::item_move_request_extended(de.0.numero(), de.1, a.0.numero(), a.1)
}

/// Lo que hace falta para mover un objeto: todo menos la bolsa.
struct Manos<'a> {
    c: &'a Catalogos,
    red: &'a Red,
    dialogos: &'a mut Dialogos,
    charla: &'a mut Charla,
    ficha: &'a Ficha,
    clase: Clase,
    /// Lo que dan por el objeto en una tienda, y lo que vale para el arreglo.
    valor: (i64, i64),
    /// Si sirve para la mezcla que hay abierta.
    mezcla: bool,
}

impl Manos<'_> {
    fn error(&mut self, t: &'static str) {
        self.charla.decir(txt(t), "error");
    }

    /// Si el original no deja hacer eso con el objeto, lo dice.
    fn prohibe(&mut self, o: &Objeto, que: Manejo) -> bool {
        let no = self.c.objetos.objeto(o.grupo, o.numero).is_some_and(|t| impide(&ejemplar(o), t, que));
        if no {
            match que {
                Manejo::Comerciar => self.error("TheseItemsCannotBeTraded"),
                Manejo::Tirar => self.error("ThisItemCannotBeDropped"),
                Manejo::TiendaPropia => self.error("ThisItemIsNotAllowedToUseThePrivateStore"),
                Manejo::Guardar => {
                    self.dialogos.poner(Dialogo::Aviso(Some(txt("Error")), txt("TheseItemsCannotBeStoredInTheInventory").into()));
                    self.error("TheseItemsCannotBeStoredInTheInventory");
                }
            }
        }
        no
    }

    fn vale_mucho(&self, o: &Objeto) -> bool {
        self.c.objetos.objeto(o.grupo, o.numero).is_some_and(|t| valioso(&ejemplar(o), t))
    }

    /// Lleva un objeto a otro sitio, con lo que pide cada uno.
    fn llevar(&mut self, b: &mut Bolsa, o: &Objeto, de: (Almacen, u8), a: (Almacen, u8)) {
        let entra = de.0 != a.0;
        match a.0 {
            // Solo entra lo que pide alguna receta, y mientras no haya un resultado que recoger.
            Almacen::Mezcla if entra && (!self.mezcla || b.fase != Fase::Lista) => {}
            Almacen::Baul if entra && self.prohibe(o, Manejo::Guardar) => {}
            Almacen::Trato if entra && self.prohibe(o, Manejo::Comerciar) => {}
            Almacen::Puesto if entra && self.prohibe(o, Manejo::TiendaPropia) => {}
            // En la tienda propia no entra nada sin su precio.
            Almacen::Puesto if entra => self.pedir_precio(b, o, de, Some(a)),
            Almacen::Mochila if de.0 == Almacen::Baul && b.cerrado && !b.clave_dada => {
                b.pendiente = Some((de, a));
                b.zen_pendiente.store(0, Ordering::Relaxed);
                self.dialogos.poner(pedir_clave());
            }
            _ => mover(b, self.red, de, a),
        }
    }

    fn vender(&mut self, b: &mut Bolsa, o: &Objeto, h: u8) {
        if h < PUESTOS {
            return self.error("EquippedItemsCanTBeSold");
        }
        if u64::from(self.ficha.zen) + self.valor.0.max(0).cast_unsigned() > TOPE_MOCHILA {
            return self.charla.decir(txt("ExceededMaximumAmountOfZenYouCanPossess"), "system");
        }
        if o.armonia != 0 {
            return self.error("ReinforcedItemCanTBeSold");
        }
        if !self.c.objetos.objeto(o.grupo, o.numero).is_some_and(|t| Detalles::se_vende(&ejemplar(o), t)) {
            return self.error("TheseItemsCannotBeTraded");
        }
        let vende = envio::sell_item_to_npc_request(h);
        b.moviendo = Some((Almacen::Mochila, h));
        if self.vale_mucho(o) {
            let lineas = ["AnExpensiveItem", "CheckTheItemPlease", "AreYouSureYouWantToSellIt"].map(|t| txt(t).to_owned()).to_vec();
            self.dialogos.preguntar_por(o.clone(), lineas, Accion::Enviar(vende));
        } else {
            b.desde = Some(Instant::now());
            self.red.enviar(vende);
        }
    }

    fn tirar(&mut self, o: &Objeto, h: u8, (x, y): (i32, i32)) {
        if o.armonia != 0 {
            return self.error("ReinforcedItemCanTBeDropped");
        }
        let (false, Ok(x), Ok(y)) = (self.prohibe(o, Manejo::Tirar), u8::try_from(x), u8::try_from(y)) else { return };
        let tira = envio::drop_item_request(x, y, h);
        if self.vale_mucho(o) {
            let lineas = vec![txt("AnExpensiveItem").to_owned(), con("DropItemQuestion", &[&nombre(o, self.c)])];
            self.dialogos.preguntar_por(o.clone(), lineas, Accion::Enviar(tira));
        } else {
            self.red.enviar(tira);
        }
    }

    /// Pregunta cuanto pedir por algo de la tienda propia, o por algo que se va a poner en ella.
    fn pedir_precio(&mut self, b: &mut Bolsa, o: &Objeto, de: (Almacen, u8), a: Option<(Almacen, u8)>) {
        if a.is_some() {
            b.moviendo = Some(de);
        }
        let (pedido, vale, objeto, atiende) = (b.precio_pedido.clone(), self.valor.1, o.clone(), b.atiende);
        self.dialogos.poner(Dialogo::escribir(&[txt("EnterSellingPrice")], Campo::Cifras(8, None), move |t| {
            let Some(n) = crate::dialogos::cifras(t).filter(|n| *n > 0) else { return Respuesta::Sigue };
            pedido.store(n, Ordering::Relaxed);
            // Con la tienda abierta no se puede cambiar: el original la cierra.
            let mut mensajes = if atiende { vec![envio::player_shop_close()] } else { vec![] };
            mensajes.push(envio::player_shop_set_item_price_extended(n, 0, 0, de.1));
            mensajes.extend(a.map(|a| mensaje_de_mover(de, a)));
            let pone = Accion::Varios(mensajes);
            if i64::from(n) >= vale {
                return Respuesta::Hacer(pone);
            }
            let lineas = vec![con("SellingPriceSZen", &[&t]), txt("DoYouWantToSellItemAtThisPrice").into()];
            Respuesta::Otro(Dialogo::Pregunta(Pregunta { lineas, gruesas: 1, objeto: Some(objeto.clone()), si: pone, ..default() }))
        }));
    }

    fn usar(&mut self, b: &Bolsa, h: u8, a: u8, fruta: u8) {
        if matches!(b.abierto, Some(Almacen::Baul | Almacen::Trato)) {
            self.error("YouCannotUseYourItemsWhileUsingTheVaultOrWhileTrading");
        } else {
            self.red.enviar(envio::consume_item_request(h, a, fruta));
        }
    }

    /// El boton derecho en la mochila, sin otra ventana al lado. Dice si el objeto era de los que se usan.
    fn gastar(&mut self, b: &Bolsa, o: &Objeto, h: u8) -> bool {
        let usa = |f: u8| Accion::Enviar(envio::consume_item_request(h, 0, f));
        let senor = self.clase == Clase::Senor;
        let atributos = ["STR", "AGI", "STA", "ENG", "Command"];
        let sitio = |t: &'static str| Dialogo::Pregunta(Pregunta { lineas: vec![txt(t).into()], si: usa(0), ..default() });
        match (o.grupo, o.numero) {
            (13, 58) if !senor => self.dialogos.avisar(txt("OnlyDarklordCanUseIt")),
            // Una fruta que quita mas puntos de los que se han puesto avisa antes.
            (13, 54..=58) => {
                let i = usize::from(o.numero - 54);
                let puestos = self.ficha.atributos.get(i).copied().unwrap_or(0).saturating_sub(base(self.clase).get(i).copied().unwrap_or(0));
                if puestos < u32::from(o.durabilidad) * 10 {
                    let lineas = vec![txt(atributos.get(i).copied().unwrap_or("STR")).to_owned(), txt("ThisIsMoreThanTheValueOfYourResettablePoints").into(), txt("WouldYouLikeToReset").into()];
                    self.dialogos.preguntar_por(o.clone(), lineas, usa(0));
                } else {
                    self.usar(b, h, 0, 0);
                }
            }
            (13, 15) => {
                if self.ficha.nivel < 10 {
                    self.dialogos.avisar(txt("MustBeOverLevel10ToUseFruits"));
                } else if b.mochila.range(..PUESTOS).next().is_some() {
                    self.dialogos.avisar(txt("ToDecreaseTheFruitWeaponsArmorsAndOthersMustBeRemoved"));
                } else if o.nivel == 4 && !senor {
                    self.dialogos.avisar(txt("OnlyDarklordCanUseIt"));
                } else {
                    let cual = txt(["ENG", "STA", "AGI", "STR", "Command"].get(usize::from(o.nivel)).copied().unwrap_or("ENG"));
                    let elige = Pregunta {
                        lineas: vec![con("FruitCaption", &[&cual]), txt("Choose").into()],
                        gruesas: 2,
                        objeto: Some(o.clone()),
                        si: usa(0),
                        etiqueta: Some(txt("Create")),
                        otra: Some((txt("Decrease"), usa(1))),
                        ..default()
                    };
                    self.dialogos.preguntar_por(o.clone(), vec![cual.to_owned(), txt("DoYouWantToUseTheFruit").into()], Accion::Preguntar(Box::new(elige)));
                }
            }
            // Las invitaciones de los eventos preguntan primero si estan abiertos.
            (13, 51) => self.red.enviar(envio::mini_game_opening_state_request(3, o.nivel)),
            (14, 19) => self.red.enviar(envio::mini_game_opening_state_request(1, o.nivel)),
            (13, 18) if o.nivel == 0 => self.error("IncorrectItem"),
            (13, 18) => self.red.enviar(envio::mini_game_opening_state_request(2, o.nivel - 1)),
            (13, 29 | 121) => self.red.enviar(envio::mini_game_opening_state_request(4, o.nivel)),
            (13, 11) => self.usar(b, h, 0, 0),
            (13, 69 | 70) => self.dialogos.poner(sitio("WouldYouLikeToSaveTheLocation")),
            (13, 66) => self.dialogos.poner(sitio("WouldYouLikeToMoveToTheSantaSVillage")),
            _ if self.c.objetos.objeto(o.grupo, o.numero).is_some_and(|t| se_usa(&ejemplar(o), t)) => self.usar(b, h, 0, 0),
            _ => return false,
        }
        true
    }

    fn derecho(&mut self, b: &mut Bolsa, o: &Objeto, de: (Almacen, u8), pies: Option<(i32, i32)>) {
        let (almacen, h) = de;
        let otro = match (almacen, b.abierto) {
            // Lo puesto se quita, salvo delante de un mercader.
            (Almacen::Mochila, abierto) if h < PUESTOS => (abierto != Some(Almacen::Tienda)).then_some(Almacen::Mochila),
            (Almacen::Mochila, Some(Almacen::Tienda)) => return self.vender(b, o, h),
            (Almacen::Mochila, Some(a @ (Almacen::Baul | Almacen::Trato | Almacen::Mezcla))) => Some(a),
            (Almacen::Baul | Almacen::Trato | Almacen::Mezcla, _) => Some(Almacen::Mochila),
            (Almacen::Mochila, None) => {
                if self.gastar(b, o, h) {
                    return;
                }
                match sitio_de(o, b, self.c, self.clase) {
                    Some(s) if b.mochila.contains_key(&s) => {}
                    Some(s) => mover(b, self.red, de, (Almacen::Mochila, s)),
                    None => {
                        if let Some(p) = pies {
                            self.tirar(o, h, p);
                        }
                    }
                }
                return;
            }
            (Almacen::Puesto, _) => return self.pedir_precio(b, o, de, None),
            _ => None,
        };
        if let Some((a, s)) = otro.and_then(|a| Some((a, hueco_libre(b, a, o, self.c)?))) {
            self.llevar(b, o, de, (a, s));
        }
    }

    /// Suelta lo que se lleva en la mano. Si no cabe, sigue en ella.
    fn soltar(&mut self, b: &mut Bolsa, o: &Objeto, de: (Almacen, u8), p: Pulsacion) {
        let Hueco(a, h) = p.hueco;
        match a {
            Almacen::Ajeno | Almacen::Escaparate => return,
            Almacen::Tienda => {
                b.en_mano = None;
                if de.0 == Almacen::Mochila {
                    self.vender(b, o, de.1);
                }
                return;
            }
            Almacen::Mochila if h < PUESTOS => {
                if o.caduca && o.caducado {
                    b.en_mano = None;
                    self.error("CanTWearItem");
                } else if !b.mochila.contains_key(&h) || de == (a, h) {
                    b.en_mano = None;
                    if de != (a, h) {
                        self.llevar(b, o, de, (a, h));
                    }
                }
                return;
            }
            _ => {}
        }
        let (Some(sitio), tapa, sobresale) = bajo_la_mano(b, o, p.hueco, p.punto, self.c) else { return };
        let sobre = ocupa(b, a, sitio, self.c);
        let dos = (de.0, a) == (Almacen::Mochila, Almacen::Mochila);
        if let Some((s, otro)) = sobre.filter(|_| dos).and_then(|s| Some((s, b.ver(a).get(&s)?.clone()))) {
            let (Some(tj), Some(t)) = (self.c.objetos.objeto(o.grupo, o.numero), self.c.objetos.objeto(otro.grupo, otro.numero)) else { return };
            if arregla_fenrir(&ejemplar(o), &ejemplar(&otro)) {
                b.en_mano = None;
                let si = Accion::Enviar(envio::consume_item_request(de.1, s, 0));
                self.dialogos.poner(Dialogo::Pregunta(Pregunta { lineas: vec![txt("WouldYouLikeToRepairFenrirSHorn").into()], gruesas: 1, si, ..default() }));
                return;
            }
            if joya_vale(&ejemplar(o), tj, &ejemplar(&otro), t) {
                b.en_mano = None;
                return self.usar(b, de.1, s, 0);
            }
            if se_juntan(&ejemplar(o), &ejemplar(&otro)) {
                b.en_mano = None;
                return mover(b, self.red, de, (a, sitio));
            }
        }
        if sobresale || tapa.iter().any(|h| ocupa(b, a, *h, self.c).is_some()) {
            return;
        }
        b.en_mano = None;
        if de != (a, sitio) {
            self.llevar(b, o, de, (a, sitio));
        }
    }
}

/// Los atributos con los que empieza cada clase.
fn base(c: Clase) -> [u32; 5] {
    match c {
        Clase::Mago => [18, 18, 15, 30, 0],
        Clase::Caballero => [28, 20, 25, 10, 0],
        Clase::Elfa => [22, 25, 20, 15, 0],
        Clase::Gladiador => [26, 26, 26, 26, 0],
        Clase::Senor => [26, 20, 20, 15, 25],
        Clase::Invocadora => [21, 21, 18, 23, 0],
        Clase::Luchador => [32, 27, 25, 20, 0],
    }
}

type Yo<'w, 's> = Query<'w, 's, (&'static Jugador, &'static crate::actores::Actor), With<Heroe>>;

/// Clic: coger y dejar. Boton derecho: lo que toque segun la ventana que haya abierta.
pub(super) fn manejar(mut pulsaciones: MessageReader<Pulsacion>, mut dos: ParamSet<(Contador, ResMut<Bolsa>)>, c: Res<Catalogos>, ficha: Res<Ficha>, yo: Yo, red: Res<Red>, mut dialogos: ResMut<Dialogos>, mut charla: ResMut<Charla>) {
    for p in pulsaciones.read() {
        let (clase, pies) = yo.single().map_or((Clase::Mago, None), |(j, a)| (clase(j.aspecto.clase).0, Some(a.casilla())));
        let b = dos.p1();
        let hay = objeto_en(&b, p.hueco, &c);
        let trata = b.en_mano.or(hay.map(|h| (p.hueco.0, h)));
        let o = trata.and_then(|(a, h)| b.ver(a).get(&h)).cloned();
        let k = dos.p0();
        let valor = o.as_ref().map_or((0, 0), |o| (k.valor(o, Trato::Vender), k.valor(o, Trato::Reparar)));
        let mezcla = o.as_ref().is_some_and(|o| k.entra_en_la_mezcla(k.clase_de_mezcla(), o));
        let mut b = dos.p1();
        if let Some(propio) = b.repara {
            // El martillo se guarda solo al pulsar fuera de un objeto.
            match hay.filter(|_| p.hueco.0 == Almacen::Mochila) {
                Some(h) => red.enviar(envio::repair_item_request(h, propio)),
                None => b.repara = None,
            }
            continue;
        }
        // Mientras se mezcla no se toca nada.
        if b.abierto == Some(Almacen::Mezcla) && b.fase == Fase::Pedida {
            continue;
        }
        // Mientras el servidor no contesta al ultimo movimiento no se hace otro.
        if b.moviendo.is_some() && b.desde.is_some_and(|d| d.elapsed() < Duration::from_secs(3)) {
            continue;
        }
        let Some(o) = o else { continue };
        let mut m = Manos { c: &c, red: &red, dialogos: &mut dialogos, charla: &mut charla, ficha: &ficha, clase, valor, mezcla };
        match (p.hueco.0, hay, b.en_mano) {
            (_, _, Some(de)) if !p.derecho => m.soltar(&mut b, &o, de, *p),
            (Almacen::Ajeno, ..) | (_, _, Some(_)) | (_, None, None) => {}
            (Almacen::Escaparate, Some(h), None) => {
                if let Some((id, quien)) = &b.vendedor {
                    let precio = b.costes.get(&h).map_or(String::new(), |p| p.texto(&c));
                    let lineas = vec![txt("DoYouWantToBuyAnItem").into(), nombre(&o, &c), precio];
                    m.dialogos.preguntar(lineas, Accion::Enviar(envio::player_shop_item_buy_request(*id, quien, h)), Accion::Nada);
                }
            }
            (Almacen::Tienda, Some(h), None) => red.enviar(envio::buy_item_from_npc_request(h)),
            (Almacen::Puesto, ..) if b.atiende && !p.derecho => m.charla.decir(di("Cierra la tienda para cambiar lo que vende", "Close the store to change what it sells"), "error"),
            (a, Some(h), None) if p.derecho => m.derecho(&mut b, &o, (a, h), pies),
            (a, Some(h), None) => {
                // Se coge por donde se pulsa; lo puesto, por el medio.
                let i = |h: u8| Vec2::new(f32::from((h - a.primero()) % COLUMNAS), f32::from((h - a.primero()) / COLUMNAS));
                let (w, al) = medida(&o, &c);
                b.ancla = if h < a.primero() { Vec2::new(w.into(), al.into()) / 2.0 } else { i(p.hueco.1) - i(h) + p.punto };
                b.en_mano = Some((a, h));
            }
        }
    }
}

/// Un clic en el suelo con un objeto en la mano lo tira; sobre algo tirado, va a recogerlo.
pub(super) fn senalar(
    botones: Res<ButtonInput<MouseButton>>,
    encima: Res<RatonEnVentana>,
    ventana: Single<&Window, With<PrimaryWindow>>,
    camara: Single<(&Camera, &GlobalTransform), With<crate::camara::CamaraMapa>>,
    (terreno, catalogos, red, ficha): (Res<Terreno>, Res<Catalogos>, Res<Red>, Res<Ficha>),
    suelo: Query<&EnSuelo>,
    mut recoger: ResMut<Recoger>,
    mut b: ResMut<Bolsa>,
    (mut dialogos, mut charla): (ResMut<Dialogos>, ResMut<Charla>),
) {
    if !botones.just_pressed(MouseButton::Left) || encima.0 {
        return;
    }
    let Some(c) = casilla_del_raton(&ventana, *camara, &terreno) else { return };
    if let Some((a, h)) = b.en_mano {
        // Con otra ventana abierta no se tira nada.
        if a == Almacen::Mochila && b.abierto.is_none() {
            b.en_mano = None;
            if let Some(o) = b.mochila.get(&h) {
                Manos { c: &catalogos, red: &red, dialogos: &mut dialogos, charla: &mut charla, ficha: &ficha, clase: Clase::Mago, valor: (0, 0), mezcla: false }.tirar(o, h, c);
            }
        }
        return;
    }
    recoger.0 = suelo.iter().find(|s| s.casilla == c).map(|s| s.id);
}

#[derive(Component)]
pub(super) struct Llevado;

/// Lo que se lleva en la mano sigue al raton, cogido por el mismo punto.
pub(super) fn en_la_mano(mut commands: Commands, b: Res<Bolsa>, ventana: Single<&Window, With<PrimaryWindow>>, escala: Res<UiScale>, catalogos: Res<Catalogos>, mut iconos: Iconos, mut llevado: Query<(Entity, &mut Node), With<Llevado>>) {
    let o = b.en_mano.and_then(|(a, h)| b.ver(a).get(&h));
    let (Some(o), Some(p)) = (o, ventana.cursor_position()) else {
        for (e, _) in &llevado {
            commands.entity(e).try_despawn();
        }
        return;
    };
    let p = p / escala.0 - b.ancla * CASILLA_UI;
    if let Ok((_, mut n)) = llevado.single_mut() {
        (n.left, n.top) = (px(p.x), px(p.y));
        return;
    }
    let (w, h) = medida(o, &catalogos);
    let (w, h) = (CASILLA_UI * f32::from(w), CASILLA_UI * f32::from(h));
    commands.spawn((
        Llevado,
        Node { position_type: PositionType::Absolute, left: px(p.x), top: px(p.y), width: px(w), height: px(h), ..default() },
        GlobalZIndex(20),
        Pickable::IGNORE,
        children![iconos.de(lustre(o), false, (0.0, 0.0), (w, h))],
    ));
}

/// El color de una casilla sobre la que se soltaria algo.
#[derive(Component)]
pub(super) struct Previa;

/// Colorea las casillas donde caeria lo que se lleva: azul si cabe, verde si se usa ahi, rojo si no.
pub(super) fn previsualizar(mut commands: Commands, b: Res<Bolsa>, c: Res<Catalogos>, raton: Res<HoverMap>, padres: Query<&ChildOf>, ventana: Single<&Window, With<PrimaryWindow>>, huecos: Query<(Entity, &Hueco, &ComputedNode, &UiGlobalTransform)>, contador: Contador, puestas: Query<Entity, With<Previa>>, mut antes: Local<Vec<(u8, u8)>>) {
    let quiero = || -> Option<(Almacen, Vec<(u8, u8)>)> {
        let (de, h) = b.en_mano?;
        let o = b.ver(de).get(&h)?;
        let (_, hueco, n, t) = raton.values().flat_map(|m| m.keys()).flat_map(|e| std::iter::once(*e).chain(padres.iter_ancestors(*e))).find_map(|e| huecos.get(e).ok())?;
        let a = hueco.0;
        if matches!(a, Almacen::Ajeno | Almacen::Escaparate | Almacen::Tienda) {
            return None;
        }
        // En el cuerpo solo se avisa de lo que no entra.
        if hueco.1 < a.primero() {
            let no = ocupa(&b, a, hueco.1, &c).is_some() || !c.objetos.objeto(o.grupo, o.numero).is_some_and(|t| sitios(&t.slot).contains(&hueco.1));
            return Some((a, if no { vec![(hueco.1, 3)] } else { vec![] }));
        }
        let (sitio, tapa, sobresale) = bajo_la_mano(&b, o, *hueco, fraccion(ventana.cursor_position()?, ventana.scale_factor(), n, t), &c);
        // Lo que recibiria la joya, o el monton que creceria.
        let sobre = sitio.filter(|_| (de, a) == (Almacen::Mochila, Almacen::Mochila)).and_then(|s| ocupa(&b, a, s, &c));
        let vale = sobre.filter(|s| {
            let Some(otro) = b.ver(a).get(s) else { return false };
            let (Some(tj), Some(t)) = (c.objetos.objeto(o.grupo, o.numero), c.objetos.objeto(otro.grupo, otro.numero)) else { return false };
            joya_vale(&ejemplar(o), tj, &ejemplar(otro), t) || se_juntan(&ejemplar(o), &ejemplar(otro))
        });
        let no_entra = a == Almacen::Mezcla && de != a && (b.fase != Fase::Lista || !contador.entra_en_la_mezcla(b.clase, o));
        Some((a, tapa.into_iter().map(|h| {
            let dueno = ocupa(&b, a, h, &c);
            (h, match dueno {
                _ if sobresale => 2,
                Some(_) if dueno == vale => 1,
                Some(_) => 2,
                None if no_entra => 2,
                None => 0,
            })
        }).collect()))
    };
    let (a, quiero) = quiero().unwrap_or((Almacen::Mochila, vec![]));
    if *antes == quiero && puestas.iter().len() == quiero.len() {
        return;
    }
    for e in &puestas {
        commands.entity(e).try_despawn();
    }
    for (e, h, ..) in &huecos {
        if let Some((_, color)) = quiero.iter().find(|q| h.0 == a && h.1 == q.0) {
            let color = match color {
                0 => Color::srgba_u8(26, 102, 204, 102),
                1 => Color::srgba_u8(51, 102, 51, 102),
                2 => Color::srgba_u8(255, 51, 51, 102),
                _ => Color::srgba_u8(230, 26, 26, 102),
            };
            // En el cuerpo queda por debajo del objeto y algo mas pequeno que su hueco.
            let (orden, [l, r, b]) = if h.1 < a.primero() { (-1, [1.0, 3.0, 4.0]) } else { (0, [0.0; 3]) };
            commands.spawn((Previa, Node { position_type: PositionType::Absolute, left: px(l), right: px(r), top: px(0), bottom: px(b), ..default() }, ZIndex(orden), BackgroundColor(color), Pickable::IGNORE, ChildOf(e)));
        }
    }
    *antes = quiero;
}

/// Las cuatro cifras de la clave, para abrir el baul.
fn pedir_clave() -> Dialogo {
    Dialogo::escribir(&[txt("PasswordVerification"), txt("Choose4DigitsForPassword")], Campo::Teclado, |t| cuatro(t).map(|n| envio::unlock_vault(n, "")))
}

fn cuatro(t: &str) -> Option<u16> {
    t.parse().ok().filter(|_| t.len() == 4)
}

/// Las cuatro cifras iguales no valen.
fn repetida(t: &str) -> bool {
    t.chars().skip(1).zip(t.chars()).all(|(a, b)| a == b)
}

/// Poner una clave: se elige, se repite y se confirma con la de la cuenta.
fn poner_clave() -> Dialogo {
    let iguales = || Respuesta::Otro(Dialogo::aviso(txt("ItIsNotAllowedToUseSame4Numbers")));
    Dialogo::escribir(&[txt("ChooseNewPassword"), txt("Choose4DigitsForPassword")], Campo::Teclado, move |primera| {
        if cuatro(primera).is_none() {
            return Respuesta::Sigue;
        }
        if repetida(primera) {
            return iguales();
        }
        let primera = primera.to_owned();
        Respuesta::Otro(Dialogo::escribir(&[txt("VerifyNewPassword"), txt("EnterPasswordAgain")], Campo::Teclado, move |t| {
            let Some(n) = cuatro(t) else { return Respuesta::Sigue };
            if repetida(t) {
                return iguales();
            }
            if t != primera {
                return Respuesta::Otro(Dialogo::aviso(txt("PasswordIsIncorrect")));
            }
            let lineas = [txt("EnterYourWEBZENCOMPassword"), txt("EnterYourWEBZENCOMPassword697")];
            Respuesta::Otro(Dialogo::escribir(&lineas, Campo::Secreto, move |clave| (!clave.is_empty()).then(|| envio::set_vault_pin(n, clave))))
        }))
    })
}

/// El candado del baul.
pub(super) fn candado(b: &Bolsa) -> Dialogo {
    if b.cerrado {
        Dialogo::escribir(&[txt("WarehouseLockUnlock"), txt("EnterYourWEBZENCOMPassword697")], Campo::Secreto, |clave| (!clave.is_empty()).then(|| envio::remove_vault_pin(clave)))
    } else {
        poner_clave()
    }
}

/// Meter zen en el baul, o sacarlo.
pub(super) fn zen_del_baul(b: &Bolsa, zen: u32, mete: bool) -> Dialogo {
    let (mio, suyo) = (u64::from(zen), u64::from(b.zen_baul));
    let (hay, cabe, lleno) = if mete { (mio, TOPE_BAUL.saturating_sub(suyo), "CannotStoreInVault") } else { (suyo, TOPE_MOCHILA.saturating_sub(mio), "ExceededMaximumAmountOfZenYouCanPossess") };
    let tope = hay.min(cabe);
    if tope == 0 {
        return Dialogo::aviso(txt(if hay == 0 { "YouAreShortOfZen" } else { lleno }));
    }
    let linea = txt(if mete { "EnterTheAmountOfZenYouWouldLikeToDeposit" } else { "EnterTheAmountOfZenYouWouldLikeToWithdraw" });
    let (con_clave, pendiente) = (!mete && b.cerrado && !b.clave_dada, b.zen_pendiente.clone());
    Dialogo::escribir(&[linea], Campo::Cifras(10, Some(tope)), move |t| {
        let n = t.parse::<u64>().unwrap_or(0);
        match u32::try_from(n) {
            Ok(0) => Respuesta::Sigue,
            _ if n > hay => Respuesta::Otro(Dialogo::aviso(txt("YouAreShortOfZen"))),
            _ if n > cabe => Respuesta::Otro(Dialogo::aviso(txt(lleno))),
            Ok(n) if con_clave => {
                pendiente.store(n, Ordering::Relaxed);
                Respuesta::Otro(pedir_clave())
            }
            Ok(n) => Respuesta::Hacer(Accion::Enviar(envio::vault_move_money_request(u8::from(!mete), n))),
            Err(_) => Respuesta::Sigue,
        }
    })
}

/// Lo que dice el servidor del candado.
pub(super) fn candado_dice(b: &mut Bolsa, estado: u8, red: &Red, dialogos: &mut Dialogos) {
    match estado {
        0 | 1 => (b.cerrado, b.clave_dada) = (estado == 1, false),
        10 => {
            b.pendiente = None;
            dialogos.avisar(txt("IncorrectPassword"));
        }
        11 => dialogos.avisar(txt("InventoryIsAlreadyLocked")),
        // La clave vale: se hace lo que se habia pedido.
        12 => {
            if b.cerrado && !b.clave_dada {
                let (zen, objeto) = (b.zen_pendiente.swap(0, Ordering::Relaxed), b.pendiente.take());
                if zen > 0 {
                    red.enviar(envio::vault_move_money_request(1, zen));
                } else if let Some((de, a)) = objeto {
                    mover(b, red, de, a);
                }
            }
            (b.cerrado, b.clave_dada) = (true, true);
        }
        13 => dialogos.avisar(txt("ThePasswordYouHaveEnteredIsIncorrect")),
        _ => {}
    }
}

/// Lo que cobra el baul, redondeado como en el original.
pub(super) fn tarifa(nivel: u32, maestro: u32, cerrado: bool) -> u32 {
    let total = f64::from(nivel + maestro);
    let t = ((total * total * 0.04) as u32 + if cerrado { nivel * 2 } else { 0 }).max(1);
    match t {
        1000.. => t / 100 * 100,
        100.. => t / 10 * 10,
        _ => t,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_tarifa_y_la_clave() {
        assert_eq!((tarifa(400, 0, false), tarifa(400, 0, true), tarifa(1, 0, false), tarifa(60, 0, false)), (6400, 7200, 1, 140));
        assert!(repetida("1111") && !repetida("1121"));
        assert_eq!((cuatro("0042"), cuatro("42")), (Some(42), None));
    }

    #[test]
    fn el_zen_que_cabe() {
        let b = Bolsa::default();
        assert!(matches!(zen_del_baul(&b, 0, true), Dialogo::Aviso(..)));
        assert!(matches!(zen_del_baul(&b, 10, true), Dialogo::Escribir(_)));
        assert!(matches!(zen_del_baul(&b, 10, false), Dialogo::Aviso(..)));
    }
}
