//! Las tiendas personales: el rotulo sobre cada jugador que vende, y los textos de las dos ventanas. Los objetos los lleva `bolsa`.

use crate::{
    actores::Actor,
    bolsa::{Almacen, Bolsa, PUESTO, Precio, rejilla},
    charla::Charla,
    actores::Catalogos,
    guion::{Orden, decir},
    idioma::{codigo, frase, txt},
    mundo::{Fase, Recibido, Red},
    pantallas::{Abierta, Suceso},
    ventanas::{Cuadro, ORO, Tapa, letra},
};
use bevy::{picking::pointer::PointerButton, prelude::*, text::EditableText};
use mu_red::{Objeto, paquetes::{envio, juego}};
use mu_rml::Valor;
use std::collections::HashMap;

/// Las tiendas abiertas que se ven: su nombre, y si ya se vio a su dueño.
#[derive(Resource, Default)]
struct Puestos(HashMap<u16, (String, bool)>);

/// Cuanto queda para dar por rechazada la apertura: el servidor solo contesta cuando la acepta.
#[derive(Resource, Default)]
struct Abriendo(Option<f32>);

/// El rotulo de la tienda de un jugador.
#[derive(Component)]
struct Rotulo(u16);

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

fn recibir(mut recibidos: MessageReader<Recibido>, mut puestos: ResMut<Puestos>, mut b: ResMut<Bolsa>, mut charla: ResMut<Charla>, c: Res<Catalogos>, red: Res<Red>) {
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
            if !s.success() {
                charla.decir(txt("StoreIsNotOpenAtTheMoment"), "error");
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
                    charla.decir(frase!("Compraste {}", "You bought {}", crate::bolsa::nombre(&o, &c)), "system");
                    b.mochila.insert(r.item_slot(), o);
                    if let Some((id, quien)) = &b.vendedor {
                        // Para ver lo que queda.
                        red.enviar(envio::player_shop_item_list_request(*id, quien));
                    }
                }
            } else {
                charla.decir(match r.result() {
                    2 | 6 => txt("FailedToPurchasePleaseTryAgain"),
                    3 => txt("StoreIsNotOpenAtTheMoment"),
                    4 => txt("FailedToPurchasePleaseTryAgain"),
                    7 => txt("YouAreShortOfZen"),
                    8 => txt("InventoryIsFull"),
                    _ => txt("FailedToPurchasePleaseTryAgain"),
                }, "error");
            }
        } else if let Some(s) = juego::PlayerShopItemSoldToPlayer::leer(m) {
            if let Some(o) = b.vender(s.inventory_slot()) {
                charla.decir(frase!("Vendiste {} a {}", "You sold {} to {}", crate::bolsa::nombre(&o, &c), s.buyer_name()), "system");
            }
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
    mut sucesos: MessageReader<Suceso>,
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
    for s in sucesos.read().filter(|s| s.pantalla == "my_shop") {
        match s.nombre.as_str() {
            "my_shop_open_click" if !b.atiende => {
                if b.rotulo.trim().is_empty() {
                    charla.decir(txt("ThereSNoStoreNameOrItemPrice"), "error");
                } else if b.ver(Almacen::Puesto).is_empty() {
                    charla.decir(txt("ThereSNoStoreNameOrItemPrice"), "error");
                } else {
                    // Los precios de otro dia los recuerda el servidor, asi que decide el.
                    abriendo.0 = Some(2.0);
                    red.enviar(envio::player_shop_open(b.rotulo.trim()));
                }
            }
            "my_shop_close_click" if b.atiende => red.enviar(envio::player_shop_close()),
            _ => {}
        }
    }
}

/// El rotulo sigue a su dueño y se va con el.
fn rotulos(
    mut commands: Commands,
    mut puestos: ResMut<Puestos>,
    red: Res<Red>,
    escala: Res<UiScale>,
    camara: Single<(&Camera, &GlobalTransform), With<crate::camara::CamaraMapa>>,
    lugares: Query<&GlobalTransform, With<Actor>>,
    mut carteles: Query<(Entity, &Rotulo, &ComputedNode, &mut Node, &mut Text)>,
) {
    let lugar = |id: u16| red.actor(id).and_then(|e| lugares.get(e).ok());
    puestos.0.retain(|id, (_, visto)| {
        let hay = lugar(*id).is_some();
        let sigue = hay || !*visto;
        *visto |= hay;
        sigue
    });
    for id in puestos.0.keys().filter(|id| lugar(**id).is_some()) {
        if !carteles.iter().any(|c| c.1.0 == *id) {
            commands.spawn((Rotulo(*id), DespawnOnExit(Fase::Mundo), letra("", 7.5, ORO), Tapa, GlobalZIndex(-1), BackgroundColor(Color::srgba(0.05, 0.1, 0.25, 0.85)),
                Node { position_type: PositionType::Absolute, left: px(-500), padding: UiRect::axes(px(5), px(2)), ..default() }));
        }
    }
    for (e, r, caja, mut n, mut t) in &mut carteles {
        let (Some((titulo, _)), Some(l)) = (puestos.0.get(&r.0), lugar(r.0)) else {
            commands.entity(e).try_despawn();
            continue;
        };
        if t.0 != *titulo {
            t.0.clone_from(titulo);
        }
        if let Ok(p) = camara.0.world_to_viewport(camara.1, l.translation() + Vec3::Y * 2.9) {
            (n.left, n.top) = (px(p.x / escala.0 - caja.size.x * caja.inverse_scale_factor / 2.0), px(p.y / escala.0 - 14.0));
        }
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
        ("open_tooltip", txt("Open1107").into()),
        ("close_tooltip", txt("Closed").into()),
        ("open_locked", b.atiende.into()),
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
        ("title", b.vendedor.as_ref().map_or("", |v| &v.1).into()),
        ("shop_owner_text", b.rotulo_ajeno.as_str().into()),
        ("warning_label", txt("Warning").into()),
        ("selling_price_line", txt("SellingPriceWhenOpeningTheStore").into()),
        ("verify_line", txt("PleaseVerify").into()),
        ("already_in_store_line", txt("AlreadyInThePersonalStore").into()),
        ("cancel_purchased_line", "".into()),
        ("cant_be_returned_line", txt("CanTBeReturned").into()),
        ("all_item_trading_line", "".into()),
        ("zen_only_line", "".into()),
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
    fn lee_los_objetos_con_su_precio() {
        // Una pocion por 1.000 zen y otra cortada.
        let uno = [0xE8, 3, 0, 0, 0, 0, 0, 0, 205, 0xE0, 3, 0, 5, 0];
        let l = lista(&[&uno[..], &uno[..6]].concat(), 2);
        assert_eq!(l.len(), 1);
        assert_eq!(l.first().map(|x| (x.0, x.1.zen, x.2.grupo, x.2.numero)), Some((205, 1000, 14, 3)));
    }
}
