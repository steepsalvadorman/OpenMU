//! El comercio con otro jugador: lo que ofrece cada uno, y el aviso de que algo ha cambiado a peor tras un intento fallido.

use super::{Almacen, Bolsa, CASILLA_UI, COLUMNAS, dinero, rejilla};
use crate::{
    actores::Catalogos,
    charla::Charla,
    dialogos::{Accion, Campo, Dialogo, Dialogos, Pregunta, Respuesta, cifras},
    gremio::Gremio,
    idioma::{con, txt},
    mundo::Red,
    pantallas::Pieza,
};
use bevy::prelude::*;
use mu_red::{Objeto, paquetes::{envio, juego}};
use mu_rml::Valor;
use std::{cmp::Ordering, sync::atomic::{AtomicU32, Ordering as Orden}};

/// Lo que se sabe de un comercio.
#[derive(Clone, Debug, Default)]
pub struct Trato {
    pub quien: String,
    nivel: u16,
    gremio: u32,
    /// El zen que ofrece cada uno, y el que se acaba de pedir poner.
    zen: (u32, u32),
    pedido: std::sync::Arc<AtomicU32>,
    /// Quien esta conforme: uno mismo y el otro.
    conformes: (bool, bool),
    /// Tras un cambio en la oferta hay que esperar para aceptar, y asi dar tiempo a verlo.
    espera: f32,
}

/// Lo que espera el original, en segundos.
const ESPERA: f32 = 1.5;

/// Como es el segundo objeto respecto al primero, si son de la misma clase. `None` si sus opciones no se pueden comparar.
fn comparar(a: &Objeto, b: &Objeto) -> Option<Ordering> {
    let (x, y) = (a.opcion, b.opcion);
    let cuantas = |o: &Objeto| u8::from(o.suerte) + u8::from(o.opcion.is_some()) + o.excelentes.count_ones() as u8;
    let antes = a.nivel.cmp(&b.nivel).then(a.habilidad.cmp(&b.habilidad)).then(a.excelentes.cmp(&b.excelentes)).then(cuantas(a).cmp(&cuantas(b)));
    if antes != Ordering::Equal {
        return Some(antes);
    }
    if let (Some(x), Some(y)) = (x, y) && x.0 != y.0 {
        return None;
    }
    Some(x.map_or(0, |o| o.1).cmp(&y.map_or(0, |o| o.1)).then(a.durabilidad.cmp(&b.durabilidad)))
}

/// Lo que merece la pena recordar: mascotas, joyas, alas, y lo excelente o de nivel alto.
fn se_recuerda(o: &Objeto) -> bool {
    o.excelentes > 0
        || match o.grupo {
            0..=11 => o.nivel > 4,
            12 => matches!(o.numero, 0..=6 | 15 | 30 | 31 | 36..=43 | 49 | 50 | 136..=143),
            13 => matches!(o.numero, 0..=4 | 30 | 37),
            14 => matches!(o.numero, 13 | 14 | 16 | 31),
            _ => false,
        }
}

impl Bolsa {
    /// Cambio lo que se ofrece: uno deja de estar conforme, y quiza tiene que esperar.
    pub(super) fn reofrecer(&mut self, red: &Red, espera: bool) {
        if let Some(t) = &mut self.trato {
            if espera {
                t.espera = ESPERA;
            }
            if std::mem::take(&mut t.conformes.0) {
                red.enviar(envio::trade_button_state_change(0));
            }
        }
    }

    /// Guarda lo que ofrecia el otro: si vuelve con algo peor, se avisa.
    pub(super) fn recordar(&mut self) {
        let Self { ajeno, recuerdo, .. } = self;
        for o in ajeno.values() {
            recordar(&mut recuerdo.1, o);
        }
    }

    /// Si lo que ofrece el otro en ese hueco es peor que lo que ofrecia, y no ofrece tambien lo de antes.
    pub(super) fn empeora(&self, h: u8) -> bool {
        let Some(o) = self.ajeno.get(&h) else { return false };
        let de_antes = |o: &Objeto| self.recuerdo.1.iter().find(|r| (r.grupo, r.numero) == (o.grupo, o.numero));
        let Some(r) = de_antes(o) else { return false };
        let igual = |x: &Objeto| comparar(r, x) == Some(Ordering::Equal);
        comparar(r, o).is_none_or(|c| c == Ordering::Greater) && !self.ajeno.values().any(|x| (x.grupo, x.numero) == (r.grupo, r.numero) && igual(x))
    }

    /// Lo que dice el servidor de un comercio. Falso si el mensaje es de otra cosa.
    pub(super) fn de_trato(&mut self, m: &[u8], red: &Red, dialogos: &mut Dialogos, charla: &mut Charla) -> bool {
        if let Some(p) = juego::TradeRequest::leer(m) {
            // Con el baul o una mezcla abiertos se dice que no.
            if matches!(self.abierto, Some(Almacen::Mezcla | Almacen::Baul)) {
                red.enviar(envio::trade_request_response(false));
                return true;
            }
            self.en_mano = None;
            dialogos.preguntar(
                vec![p.name(), txt("WouldLikeToTradeWithYou").into()],
                Accion::Enviar(envio::trade_request_response(true)),
                Accion::Enviar(envio::trade_request_response(false)),
            );
        } else if let Some(r) = juego::TradeRequestAnswer::leer(m) {
            if r.accepted() {
                let t = Trato { quien: r.name(), nivel: r.trade_partner_level(), gremio: r.guild_id(), ..default() };
                // Lo que se recuerda es del ultimo con quien se trato.
                if self.recuerdo.0 != t.quien {
                    self.recuerdo = (t.quien.clone(), vec![]);
                }
                *self = Self { visible: true, abierto: Some(Almacen::Trato), trato: Some(t), ..self.recoger() };
            } else {
                charla.decir(txt("YourTradeHasBeenCanceled"), "error");
            }
        } else if let Some(a) = juego::TradeItemAdded::leer(m) {
            if let Some((o, _)) = Objeto::leer(a.item_data()) {
                self.ajeno.insert(a.to_slot(), o);
            }
        } else if let Some(r) = juego::TradeItemRemoved::leer(m) {
            if let Some(o) = self.ajeno.remove(&r.slot()) {
                recordar(&mut self.recuerdo.1, &o);
            }
        } else if juego::TradeMoneySetResponse::leer(m).is_some() {
            if let Some(t) = &mut self.trato {
                t.zen.0 = t.pedido.load(Orden::Relaxed);
            }
        } else if let Some(z) = juego::TradeMoneyUpdate::leer(m) {
            if let Some(t) = &mut self.trato {
                t.zen.1 = z.money_amount();
            }
        } else if let Some(s) = juego::TradeButtonStateChanged::leer(m) {
            if let Some(t) = &mut self.trato {
                match s.state() {
                    0 => t.conformes.1 = false,
                    1 => t.conformes.1 = true,
                    // Cambio algo: los dos vuelven a mirarlo.
                    2 => (t.conformes, t.espera) = ((false, false), ESPERA),
                    _ => {}
                }
            }
        } else if let Some(f) = juego::TradeFinished::leer(m) {
            match f.result() {
                1 => self.recuerdo.1.clear(),
                0 | 2 | 4 => self.recordar(),
                _ => {}
            }
            if self.trato.is_some() {
                *self = self.recoger();
            }
            dialogos.olvidar_de_trato();
            match f.result() {
                1 => {}
                2 => charla.decir(txt("YourTradeHasBeenCanceledBecauseYourInventoryIsFull"), "error"),
                3 => charla.decir(txt("TradeRequestIsCanceled"), "error"),
                4 => charla.decir(txt("ReinforcedItemCanTBeTraded"), "error"),
                _ => charla.decir(txt("YourTradeHasBeenCanceled"), "error"),
            }
        } else {
            return false;
        }
        true
    }

    /// Ofrecer zen: lo que ya se ofrece cuenta como propio.
    pub(super) fn zen_del_trato(&self, zen: u32) -> Dialogo {
        let (pedido, puesto, conforme) = self.trato.as_ref().map(|t| (t.pedido.clone(), t.zen.0, t.conformes.0)).unwrap_or_default();
        Dialogo::de_trato(&[txt("EnterTheAmountOfZenYouWouldLikeToTrade")], Campo::Cifras(8, None), move |t| {
            let Some(n) = cifras(t).filter(|n| *n > 0) else { return Respuesta::Sigue };
            if n > zen.saturating_add(puesto) {
                return Respuesta::Otro(Dialogo::aviso(txt("YouAreShortOfZen")));
            }
            // El servidor solo contesta que si: la cantidad se guarda al pedirla.
            pedido.store(n, Orden::Relaxed);
            let mut l = if conforme { vec![envio::trade_button_state_change(0)] } else { vec![] };
            l.push(envio::set_trade_money(n));
            Respuesta::Hacer(Accion::Varios(l))
        })
    }

    /// El boton de estar conforme. Si algo ha empeorado, pregunta antes.
    pub(super) fn conformar(&mut self, red: &Red, dialogos: &mut Dialogos) {
        let peor = self.ajeno.keys().any(|h| self.empeora(*h));
        let Some(t) = self.trato.as_mut().filter(|t| t.espera <= 0.0 && self.en_mano.is_none()) else { return };
        if peor && !t.conformes.0 {
            let lineas = ["TheLevelsAndOptionsOfSomeItems", "HaveBeenChangedInTrade", "PleaseCheckWhetherTheItemIs", "TheSameItemThatYouWantToTrade"].map(|t| txt(t).to_owned()).to_vec();
            dialogos.poner(Dialogo::Pregunta(Pregunta { gruesas: lineas.len(), lineas, si: Accion::Encargo(crate::menus::Encargo::Conforme), de_trato: true, ..default() }));
        } else {
            self.cambiar_conforme(red);
        }
    }

    pub fn cambiar_conforme(&mut self, red: &Red) {
        if let Some(t) = &mut self.trato {
            t.conformes.0 = !t.conformes.0;
            red.enviar(envio::trade_button_state_change(t.conformes.0.into()));
        }
    }
}

/// Guarda el mejor de cada clase.
fn recordar(l: &mut Vec<Objeto>, o: &Objeto) {
    if !se_recuerda(o) {
        return;
    }
    match l.iter_mut().find(|r| (r.grupo, r.numero) == (o.grupo, o.numero)) {
        Some(r) => if comparar(r, o) == Some(Ordering::Less) {
            r.clone_from(o);
        },
        None => l.push(o.clone()),
    }
}

/// Los datos de la ventana de comercio.
pub(super) fn rml(b: &Bolsa, c: &Catalogos, yo: &str, gremios: &Gremio) -> Valor {
    let t = b.trato.clone().unwrap_or_default();
    let tramo = [400, 300, 200, 100, 50].into_iter().find(|n| t.nivel >= *n).unwrap_or(10);
    let gremio = gremios.nombre_de(t.gremio).unwrap_or_default();
    Valor::mapa([
        ("text_px", Valor::Numero(crate::ventanas::NATIVA)),
        ("big_text_px", Valor::Numero(14.9)),
        ("title", txt("Trade").into()),
        ("partner_cells", rejilla(b, Almacen::Ajeno, 4, c)),
        ("grid_cells", rejilla(b, Almacen::Trato, 4, c)),
        ("your_guild_visible", (!gremio.is_empty()).into()),
        ("your_guild_name", gremio.into()),
        ("your_id_text", t.quien.as_str().into()),
        // Del nivel del otro solo se sabe el tramo.
        ("your_level_text", format!("Lv.{}", if tramo == 400 { tramo.to_string() } else { con("AboutD", &[&tramo]) }).into()),
        ("your_level_bucket", Valor::Numero(tramo.into())),
        ("your_gold_text", dinero(t.zen.1).0.into()),
        ("your_gold_tier", dinero(t.zen.1).1.into()),
        ("your_confirm_checked", t.conformes.1.into()),
        ("my_id_text", yo.into()),
        ("my_gold_text", dinero(t.zen.0).0.into()),
        ("my_gold_tier", dinero(t.zen.0).1.into()),
        ("my_confirm_checked", t.conformes.0.into()),
        ("my_confirm_waiting", (t.espera > 0.0).into()),
        ("warning_label", txt("Warning").into()),
        ("warning_opacity", Valor::Numero(1.0)),
        ("notice_line1", txt("NoticePleaseCheckOut").into()),
        ("notice_line2", txt("TheLevelOfThePlayer").into()),
        ("notice_line3", txt("AndTheItemsBeforeTrading").into()),
        ("close_tooltip", txt("Close388").into()),
        ("zen_tooltip", txt("ZenTrade").into()),
        ("item_warning_badges", vec![].into()),
    ])
}

/// Cuenta la espera para poder aceptar.
pub(super) fn esperar(tiempo: Res<Time>, mut b: ResMut<Bolsa>) {
    let Some(t) = &mut b.bypass_change_detection().trato else { return };
    if t.espera > 0.0 {
        t.espera -= tiempo.delta_secs();
        if t.espera <= 0.0 {
            b.set_changed();
        }
    }
}

/// El escudo del gremio del otro, junto a su nombre.
pub(super) fn escudo(mut commands: Commands, b: Res<Bolsa>, gremios: Res<Gremio>, nuevas: Query<(Entity, &Pieza), Added<Pieza>>) {
    for (e, _) in nuevas.iter().filter(|(_, p)| p.pantalla == "trade" && p.id == "panel") {
        let Some(l) = b.trato.as_ref().and_then(|t| gremios.dibujo(t.gremio)) else { continue };
        for (i, color) in l {
            let (x, y) = (15 + i % 8 * 2, 42 + i / 8 * 2);
            commands.spawn((Node { position_type: PositionType::Absolute, left: px(x as f32), top: px(y as f32), width: px(2), height: px(2), ..default() }, BackgroundColor(color), Pickable::IGNORE, ChildOf(e)));
        }
    }
}

/// La etiqueta sobre algo que ha empeorado: el hueco, y a que altura va.
#[derive(Component)]
pub(super) struct Etiqueta(u8, f32);

/// La palabra de aviso late, y las etiquetas de lo que ha empeorado se mecen.
pub(super) fn avisar(mut commands: Commands, tiempo: Res<Time>, (b, c): (Res<Bolsa>, Res<Catalogos>), piezas: Query<(Entity, &Pieza)>, hijos: Query<&Children>, mut letras: Query<&mut TextColor>, mut etiquetas: Query<(Entity, &Etiqueta, &mut Node)>) {
    if b.abierto != Some(Almacen::Trato) {
        return;
    }
    let ms = tiempo.elapsed_secs() * 1000.0;
    let alfa = (((ms / 200.0).sin() * 200.0 + 275.0) / 255.0).clamp(0.0, 1.0);
    for (e, _) in piezas.iter().filter(|(_, p)| p.pantalla == "trade" && p.id == "warning_label") {
        for h in hijos.iter_descendants(e) {
            if let Ok(mut t) = letras.get_mut(h) {
                t.0.set_alpha(alfa);
            }
        }
    }
    let peores: Vec<u8> = b.ver(Almacen::Ajeno).keys().copied().filter(|h| b.empeora(*h)).collect();
    let mece = (ms * 0.015).sin();
    let mut puestas = vec![];
    for (e, t, mut n) in &mut etiquetas {
        if peores.contains(&t.0) {
            n.top = px(t.1 + mece);
            puestas.push(t.0);
        } else {
            commands.entity(e).try_despawn();
        }
    }
    let Some((rejilla, _)) = piezas.iter().find(|(_, p)| p.pantalla == "trade" && p.id == "partner_grid") else { return };
    for h in peores.into_iter().filter(|h| !puestas.contains(h)) {
        let ancho = b.ver(Almacen::Ajeno).get(&h).and_then(|o| c.objetos.objeto(o.grupo, o.numero)).map_or(1, |t| t.width.max(1));
        let (x, y) = (CASILLA_UI * f32::from(h % COLUMNAS), CASILLA_UI * f32::from(h / COLUMNAS));
        commands.spawn((
            Etiqueta(h, y),
            Node { position_type: PositionType::Absolute, left: px(x), top: px(y), width: px(CASILLA_UI * f32::from(ancho)), justify_content: JustifyContent::Center, overflow: Overflow::visible(), ..default() },
            BackgroundColor(Color::srgb_u8(210, 0, 0)),
            ZIndex(5),
            Pickable::IGNORE,
            ChildOf(rejilla),
            children![(Text::new(txt("Warning")), crate::ventanas::fuente(crate::ventanas::NATIVA as f32, true), TextLayout::linebreak(LineBreak::NoWrap), Pickable::IGNORE)],
        ));
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod pruebas {
    use super::*;

    fn espada(nivel: u8, durabilidad: u8) -> Objeto {
        Objeto { grupo: 0, numero: 3, nivel, durabilidad, ..default() }
    }

    #[test]
    fn avisa_si_lo_que_vuelve_es_peor() {
        let mut b = Bolsa::default();
        b.ajeno.insert(0, espada(9, 20));
        b.recordar();
        assert!(!b.empeora(0), "es la misma");
        b.ajeno.insert(0, espada(7, 20));
        assert!(b.empeora(0));
        // Si tambien ofrece la de antes, no hay nada que avisar.
        b.ajeno.insert(8, espada(9, 20));
        assert!(!b.empeora(0) && !b.empeora(8));
        b.ajeno.insert(8, espada(11, 20));
        assert!(b.empeora(0) && !b.empeora(8));
    }

    #[test]
    fn solo_recuerda_lo_que_importa() {
        let mut l = vec![];
        recordar(&mut l, &espada(3, 20));
        assert!(l.is_empty());
        recordar(&mut l, &espada(7, 20));
        recordar(&mut l, &espada(9, 20));
        recordar(&mut l, &espada(8, 20));
        assert_eq!(l.iter().map(|o| o.nivel).collect::<Vec<_>>(), [9]);
    }
}
