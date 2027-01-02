//! Las tiendas personales: el rotulo sobre cada jugador que vende, y los textos de las dos ventanas. Los objetos los lleva `bolsa`.

use crate::{
    actores::{Actor, Catalogos, Jugador},
    bolsa::{Almacen, Bolsa, PUESTO, Precio, rejilla},
    charla::Charla,
    dialogos::{Accion, Dialogos},
    guion::{Orden, decir},
    idioma::{codigo, con, txt},
    menus::Encargo,
    mundo::{Fase, Recibido, Red},
    nombres::Fama,
    pantallas::{Abierta, Suceso},
    ventanas::{Cuadro, NATIVA, Tapa, fuente},
};
use bevy::{picking::pointer::PointerButton, prelude::*, text::{EditableText, LineHeight}, window::PrimaryWindow};
use mu_red::{Objeto, paquetes::{envio, juego}};
use mu_rml::Valor;
use std::collections::HashMap;

/// Las tiendas abiertas que se ven: su nombre, y si ya se vio a su dueño.
#[derive(Resource, Default)]
pub struct Puestos(HashMap<u16, (String, bool)>);

impl Puestos {
    /// Si ese jugador tiene su tienda abierta.
    pub fn tiene(&self, id: u16) -> bool {
        self.0.contains_key(&id)
    }
}

/// Cuanto queda para dar por rechazada la apertura: el servidor solo contesta cuando la acepta.
#[derive(Resource, Default)]
struct Abriendo(Option<f32>);

/// El rotulo de la tienda de un jugador.
#[derive(Component)]
struct Rotulo(u16, String);

/// A que altura va sobre los pies de su dueño: lo que mide, y algo mas.
const ALTO: f32 = 180.0;

pub struct PuestosPlugin;

impl Plugin for PuestosPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Puestos>()
            .init_resource::<Abriendo>()
            .add_observer(visitar)
            .add_systems(OnExit(Fase::Mundo), |mut p: ResMut<Puestos>| p.0.clear())
            .add_systems(Update, (recibir, atender, rotulos, ordenes).chain().run_if(resource_exists::<Red>).run_if(in_state(Fase::Mundo)));
    }
}

/// Los objetos de una tienda, cada uno detras de su precio. Se para en el primero cortado.
fn lista(mut b: &[u8], cuantos: u8) -> Vec<(u8, Precio, Objeto)> {
    let mut v = vec![];
    for _ in 0..cuantos {
        let Some((&[z0, z1, z2, z3, t0, t1, c0, c1, hueco], resto)) = b.split_first_chunk() else { break };
        let Some((o, n)) = Objeto::leer(resto) else { break };
        b = resto.get(n..).unwrap_or_default();
        v.push((hueco, Precio { zen: u32::from_le_bytes([z0, z1, z2, z3]), tipo: u16::from_le_bytes([t0, t1]), cuantos: u16::from_le_bytes([c0, c1]) }, o));
    }
    v
}

fn recibir(mut recibidos: MessageReader<Recibido>, mut puestos: ResMut<Puestos>, mut b: ResMut<Bolsa>, mut charla: ResMut<Charla>, red: Res<Red>) {
    for Recibido(m) in recibidos.read() {
        if let Some(l) = juego::PlayerShops::leer(m) {
            for s in l.shops() {
                let id = s.player_id() & 0x7FFF;
                puestos.0.insert(id, (s.store_name(), false));
                if id == red.yo() {
                    b.atiende = true;
                    b.rotulo = s.store_name();
                }
            }
        } else if let Some(s) = juego::PlayerShopOpenSuccessful::leer(m) {
            if s.success() {
                puestos.0.insert(red.yo(), (b.rotulo.trim().to_owned(), true));
                b.atiende = true;
            }
        } else if let Some(s) = juego::PlayerShopClosed::leer(m) {
            let id = s.player_id() & 0x7FFF;
            puestos.0.remove(&id);
            if id == red.yo() {
                b.atiende = false;
            }
            if b.vendedor.as_ref().is_some_and(|v| v.0 == id) {
                dejar(&mut b);
            }
        } else if let Some(s) = juego::ClosePlayerShopDialog::leer(m) {
            if b.vendedor.as_ref().is_some_and(|v| v.0 == s.player_id() & 0x7FFF) {
                charla.decir(txt("TheOtherCharacterHasClosedTheStore"), "error");
                dejar(&mut b);
            }
        } else if let Some(l) = juego::PlayerShopItemListExtended::leer(m) {
            let id = l.player_id() & 0x7FFF;
            let cosas = lista(l.items(), l.item_count());
            // Una actualizacion de una tienda que ya se cerro no la vuelve a abrir.
            if l.action() != 5 && b.vendedor.is_none() {
                continue;
            }
            b.costes = cosas.iter().map(|x| (x.0, x.1)).collect();
            b.escaparate = cosas.into_iter().map(|x| (x.0, x.2)).collect();
            (b.visible, b.abierto, b.vendedor) = (true, Some(Almacen::Escaparate), Some((id, l.player_name())));
            puestos.0.entry(id).or_insert_with(|| (l.shop_name(), true));
            b.rotulo_ajeno = l.shop_name();
        } else if let Some(r) = juego::PlayerShopBuyResultExtended::leer(m) {
            if r.result() == 1 {
                if let Some((o, _)) = Objeto::leer(r.item_data()) {
                    b.mochila.insert(r.item_slot(), o);
                    if let Some((id, quien)) = &b.vendedor {
                        // Para ver lo que queda.
                        red.enviar(envio::player_shop_item_list_request(*id, quien));
                    }
                }
            } else {
                match r.result() {
                    5 => {
                        charla.decir(txt("FailedToPurchasePleaseTryAgain"), "error");
                        dejar(&mut b);
                    }
                    7 => charla.decir(txt("YouAreShortOfZen"), "error"),
                    8 => charla.decir(txt("InventoryIsFull"), "error"),
                    _ => {}
                }
            }
        } else if let Some(s) = juego::PlayerShopItemSoldToPlayer::leer(m) {
            b.vender(s.inventory_slot());
            charla.decir(con("ItemWasSoldToS", &[&s.buyer_name()]), "system");
        }
    }
}

fn dejar(b: &mut Bolsa) {
    if b.abierto == Some(Almacen::Escaparate) {
        (b.abierto, b.visible) = (None, false);
    }
    b.vendedor = None;
}

/// Los botones de la tienda propia y el nombre que se escribe en ella.
fn atender(
    (mut sucesos, mut encargos, mut dialogos): (MessageReader<Suceso>, MessageReader<Encargo>, ResMut<Dialogos>),
    campos: Query<(Entity, &EditableText), (With<Cuadro>, Changed<EditableText>)>,
    padres: Query<&ChildOf>,
    ventanas: Query<&Abierta>,
    mut b: ResMut<Bolsa>,
    mut charla: ResMut<Charla>,
    red: Res<Red>,
    tiempo: Res<Time>,
    mut abriendo: ResMut<Abriendo>,
) {
    if b.atiende {
        abriendo.0 = None;
    }
    if let Some(t) = &mut abriendo.0 {
        *t -= tiempo.delta_secs();
        if *t <= 0.0 {
            abriendo.0 = None;
            charla.decir(txt("ThereSNoStoreNameOrItemPrice"), "error");
        }
    }
    let escrito = campos.iter().find(|(e, _)| padres.iter_ancestors(*e).any(|p| ventanas.get(p).is_ok_and(|a| a.nombre == "my_shop")));
    if let Some((_, t)) = escrito {
        // Al volver a montar la ventana se pierde lo escrito: se guarda mientras se escribe.
        b.bypass_change_detection().rotulo = t.value().into_iter().collect::<String>().chars().take(26).collect();
    }
    if encargos.read().any(|e| *e == Encargo::AbrirTienda) {
        // Los precios de otro dia los recuerda el servidor, asi que decide el.
        abriendo.0 = Some(2.0);
        red.enviar(envio::player_shop_open(b.rotulo.trim()));
        (b.visible, b.abierto) = (false, None);
    }
    for s in sucesos.read().filter(|s| s.pantalla == "my_shop") {
        match s.nombre.as_str() {
            "my_shop_open_click" => {
                let rotulo = b.rotulo.trim().to_owned();
                if rotulo.is_empty() || b.ver(Almacen::Puesto).is_empty() {
                    charla.decir(txt("ThereSNoStoreNameOrItemPrice"), "error");
                } else if b.atiende {
                    // Ya abierta, el boton cambia el nombre.
                    red.enviar(envio::player_shop_open(&rotulo));
                    (b.visible, b.abierto) = (false, None);
                } else {
                    dialogos.preguntar(vec![txt("DoYouWantToOpenAStore").into()], Accion::Encargo(Encargo::AbrirTienda), Accion::Nada);
                }
            }
            "my_shop_close_click" if b.atiende => {
                red.enviar(envio::player_shop_close());
                (b.visible, b.abierto) = (false, None);
            }
            _ => {}
        }
    }
}

const CUERO: Color = Color::srgba(108.0 / 255.0, 57.0 / 255.0, 41.0 / 255.0, 0.5);

/// Parte el nombre de una tienda en dos, por el espacio que haya antes de su mitad o por el primero de despues.
fn partir(t: &str) -> (&str, &str) {
    let medio = t.char_indices().nth(t.chars().count() / 2).map_or(0, |c| c.0);
    let corte = t.char_indices().filter(|(i, c)| *c == ' ' && *i <= medio).last().map(|c| c.0).or_else(|| t.find(' '));
    corte.and_then(|i| t.split_at_checked(i)).map_or((t, ""), |(a, b)| (a, b.trim_start_matches(' ')))
}

/// El rotulo sigue a su dueño y se va con el: quien vende, y debajo el nombre de su tienda.
fn rotulos(
    mut commands: Commands,
    mut puestos: ResMut<Puestos>,
    red: Res<Red>,
    (ventana, escala): (Single<&Window, With<PrimaryWindow>>, Res<UiScale>),
    camara: Single<(&Camera, &GlobalTransform), With<crate::camara::CamaraMapa>>,
    lugares: Query<(&GlobalTransform, &Jugador, Option<&Fama>), With<Actor>>,
    mut carteles: Query<(Entity, &Rotulo, &ComputedNode, &mut Node)>,
) {
    let de = |id: u16| red.actor(id).and_then(|e| lugares.get(e).ok());
    puestos.0.retain(|id, (_, visto)| {
        let hay = de(*id).is_some();
        let sigue = hay || !*visto;
        *visto |= hay;
        sigue
    });
    for (id, (titulo, _)) in &puestos.0 {
        let Some((_, j, fama)) = de(*id) else { continue };
        if carteles.iter().any(|c| c.1.0 == *id) {
            continue;
        }
        // El de un asesino va de su color.
        let (tienda, nombre) = match fama.map_or(3, |f| f.0) {
            4 => (Color::srgb_u8(230, 180, 0), Color::srgb_u8(230, 180, 0)),
            5 => (Color::srgb_u8(230, 110, 0), Color::srgb_u8(230, 110, 0)),
            6 => (Color::srgb_u8(240, 20, 0), Color::srgb_u8(240, 20, 0)),
            _ => (Color::srgb_u8(250, 150, 0), Color::srgb_u8(230, 230, 0)),
        };
        let linea = |t: &str, negrita: bool, color: Color| (Text::new(t), fuente(NATIVA as f32, negrita), TextColor(color), LineHeight::Px(10.0), TextLayout::linebreak(LineBreak::NoWrap), Pickable::IGNORE);
        let (arriba, abajo) = partir(titulo);
        commands
            .spawn((Rotulo(*id, titulo.clone()), DespawnOnExit(Fase::Mundo), Tapa, GlobalZIndex(-1), Node { position_type: PositionType::Absolute, left: px(-500), flex_direction: FlexDirection::Column, ..default() }))
            .with_children(|p| {
                p.spawn((Node::default(), Pickable::IGNORE)).with_children(|p| {
                    p.spawn((linea(txt("Store"), true, tienda), BackgroundColor(CUERO), Node { padding: UiRect::right(px(2.5)), ..default() }));
                    p.spawn((linea(&j.nombre, true, nombre), BackgroundColor(CUERO), Node { flex_grow: 1.0, ..default() }));
                });
                for t in [arriba, abajo].into_iter().filter(|t| !t.is_empty()) {
                    p.spawn((linea(t, false, Color::WHITE), BackgroundColor(CUERO.with_alpha(200.0 / 255.0))));
                }
            });
    }
    // Ninguno tapa a otro ni se sale de la pantalla.
    let pantalla = ventana.size() / escala.0;
    let mut puestas: Vec<Rect> = vec![];
    for (e, r, caja, mut n) in &mut carteles {
        let (Some((titulo, _)), Some((l, ..))) = (puestos.0.get(&r.0), de(r.0)) else {
            commands.entity(e).try_despawn();
            continue;
        };
        if *titulo != r.1 {
            commands.entity(e).try_despawn();
            continue;
        }
        let Ok(p) = camara.0.world_to_viewport(camara.1, l.translation() + Vec3::Y * (ALTO * crate::ejes::U)) else { continue };
        let medida = caja.size * caja.inverse_scale_factor;
        let mut caja = Rect::from_corners(Vec2::ZERO, medida);
        let esquina = (p / escala.0 - Vec2::new(medida.x / 2.0, 36.0)).clamp(Vec2::ZERO, (pantalla - medida).max(Vec2::ZERO));
        caja = Rect { min: caja.min + esquina, max: caja.max + esquina };
        for otra in &puestas {
            if !caja.intersect(*otra).is_empty() {
                let y = if caja.max.y < otra.center().y { otra.min.y - medida.y } else { otra.max.y };
                caja = Rect::from_corners(Vec2::new(caja.min.x, y), Vec2::new(caja.max.x, y + medida.y));
            }
        }
        puestas.push(caja);
        (n.left, n.top) = (px(caja.min.x), px(caja.min.y));
    }
}

/// Un clic en el rotulo abre la tienda.
fn visitar(clic: On<PointerClick>, rotulos: Query<&Rotulo>, red: Option<Res<Red>>, jugadores: Query<&crate::actores::Jugador>, mut b: ResMut<Bolsa>) {
    let (Ok(r), Some(red)) = (rotulos.get(clic.entity), red) else { return };
    if clic.button != PointerButton::Primary || b.abierto.is_some() {
        return;
    }
    if r.0 == red.yo() {
        (b.visible, b.abierto) = (true, Some(Almacen::Puesto));
    } else if let Some(j) = red.actor(r.0).and_then(|e| jugadores.get(e).ok()) {
        red.enviar(envio::player_shop_item_list_request(r.0, &j.nombre));
    }
}

pub fn propia(b: &Bolsa, c: &Catalogos) -> Valor {
    Valor::mapa([
        ("text_px", Valor::Numero(crate::ventanas::NATIVA)),
        ("title", txt("PersonalStore").into()),
        ("shop_title", b.rotulo.as_str().into()),
        ("exit_tooltip", txt("Close388").into()),
        ("open_tooltip", txt(if b.atiende { "Apply" } else { "Open1107" }).into()),
        ("close_tooltip", txt("Closed").into()),
        ("open_locked", false.into()),
        ("close_locked", (!b.atiende).into()),
        ("show_still_opening", b.atiende.into()),
        ("still_opening_text", txt("StillOpening").into()),
        ("warning_text", txt("Warning").into()),
        ("selling_price_text", txt("SellingPriceWhenOpeningTheStore").into()),
        ("please_verify_text", txt("PleaseVerify").into()),
        ("already_in_store_text", txt("AlreadyInThePersonalStore").into()),
        ("cancel_sold_text", txt("CancelSoldItem").into()),
        ("cant_be_returned_text", txt("CanTBeReturned").into()),
        ("all_item_trading_text", txt("AllItemTrading").into()),
        ("can_only_be_done_using_zen_text", txt("CanOnlyBeDoneUsingZen").into()),
        ("grid_cells", rejilla(b, Almacen::Puesto, 4, c)),
    ])
}

pub fn ajena(b: &Bolsa, c: &Catalogos) -> Valor {
    Valor::mapa([
        ("text_px", Valor::Numero(crate::ventanas::NATIVA)),
        ("title", txt("PersonalStore").into()),
        ("shop_owner_text", b.rotulo_ajeno.as_str().into()),
        ("warning_label", txt("Warning").into()),
        ("selling_price_line", txt("SellingPriceWhenOpeningTheStore").into()),
        ("verify_line", txt("PleaseVerify").into()),
        ("already_in_store_line", txt("AlreadyInThePersonalStore").into()),
        ("cancel_purchased_line", txt("CancelPurchasedItem").into()),
        ("cant_be_returned_line", txt("CanTBeReturned").into()),
        ("all_item_trading_line", txt("AllItemTrading").into()),
        ("zen_only_line", txt("CanOnlyBeDoneUsingZen").into()),
        ("grid_cells", rejilla(b, Almacen::Escaparate, 4, c)),
    ])
}

/// `tiendas` cuenta lo que se sabe; `visitar nombre` abre la de un jugador; `rotulo texto` escribe el nombre de la propia.
fn ordenes(mut recibidas: MessageReader<Orden>, p: Res<Puestos>, mut b: ResMut<Bolsa>, c: Res<Catalogos>, red: Res<Red>, jugadores: Query<(&Actor, &crate::actores::Jugador)>) {
    for o in recibidas.read() {
        match o.nombre.as_str() {
            "tiendas" => {
                let l = |a: Almacen, m: &std::collections::BTreeMap<u8, Precio>| b.ver(a).iter().map(|(h, o)| format!("{}: {} = {:?}", h - PUESTO, crate::bolsa::nombre(o, &c), m.get(h).map(|p| p.zen))).collect::<Vec<_>>();
                decir(&serde_json::json!({"abiertas": p.0, "atiende": b.atiende, "propia": l(Almacen::Puesto, &b.precios), "ajena": l(Almacen::Escaparate, &b.costes), "idioma": codigo()}));
            }
            "visitar" => {
                if let Some((a, j)) = jugadores.iter().find(|(_, j)| j.nombre == o.resto.trim()) {
                    red.enviar(envio::player_shop_item_list_request(a.id, &j.nombre));
                }
            }
            "rotulo" => b.rotulo = o.resto.trim().to_owned(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_nombre_se_parte_por_la_mitad() {
        assert_eq!(partir("Joyas y alas baratas"), ("Joyas y", "alas baratas"));
        assert_eq!((partir("Joyas"), partir("ab cdefgh")), (("Joyas", ""), ("ab", "cdefgh")));
    }

    #[test]
    fn lee_los_objetos_con_su_precio() {
        // Una pocion por 1.000 zen y otra cortada.
        let uno = [0xE8, 3, 0, 0, 0, 0, 0, 0, 205, 0xE0, 3, 0, 5, 0];
        let l = lista(&[&uno[..], &uno[..6]].concat(), 2);
        assert_eq!(l.len(), 1);
        assert_eq!(l.first().map(|x| (x.0, x.1.zen, x.2.grupo, x.2.numero)), Some((205, 1000, 14, 3)));
    }
}
