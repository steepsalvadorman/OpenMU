//! Los menus con los que empiezan a hablar algunos personajes del juego, y lo que hace cada respuesta.

use crate::{
    actores::{Catalogos, Heroe, Jugador},
    bolsa::{Bolsa, PUESTOS, dinero},
    charla::Charla,
    combate::Ficha,
    detalle::Contador,
    guion::Orden,
    dialogos::{Accion, BotonMenu, Dialogo, Dialogos, Linea, Lista, Menu, Pregunta},
    idioma::{codigo, con, txt},
    mundo::{Fase, Recibido, Red},
};
use bevy::prelude::*;
use mu_datos::detalle::mezclas::Clase;
use mu_red::paquetes::{envio, juego};

/// Lo que pide una respuesta, cuando hace falta mirar la mochila.
#[derive(Message, Clone, Debug, PartialEq)]
pub enum Encargo {
    /// Abre la ventana de mezcla de esa clase, o la cierra.
    Abrir(Clase),
    Cerrar,
    /// El jugador ha confirmado la mezcla.
    Mezcla { numero: u16, hueco: u8, veces: u8 },
    /// Curar a la mascota de ese hueco.
    Curar(u8),
    Puntos,
    /// Estar conforme en un comercio aunque algo haya empeorado.
    Conforme,
    /// Abrir la tienda propia: lo hace `puestos.rs`.
    AbrirTienda,
    /// Elpis cuenta algo y sigue con su menu.
    Elpis(&'static str),
    /// Juntar joyas: cual, y cuantas decenas.
    Juntar(u8, u8),
    Separar,
    /// Deshacer el monton de ese hueco de la mochila.
    Deshacer(u8),
}

pub struct MenusPlugin;

impl Plugin for MenusPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Encargo>().add_systems(Update, (abrir, atender).chain().run_if(in_state(Fase::Mundo)).run_if(resource_exists::<Red>));
    }
}

const NARANJA: &str = "#ff8000";

fn cerca(accion: Accion) -> BotonMenu {
    BotonMenu { etiqueta: txt("Close388").into(), accion, compacto: true, ..default() }
}

fn boton(etiqueta: &str, accion: Accion) -> BotonMenu {
    BotonMenu { etiqueta: txt(etiqueta).into(), accion, ..default() }
}

fn linea(t: impl Into<String>) -> Linea {
    Linea { texto: t.into(), ..default() }
}

/// El menu de un personaje con dos respuestas y el boton de cerrar.
fn de_dos(id: &'static str, titulo: &str, lineas: Vec<Linea>, botones: [BotonMenu; 2], cierra: Accion) -> Menu {
    let [a, b] = botones;
    Menu { id, clase: "npc-menu", titulo: txt(titulo).into(), lineas, botones: vec![a, b, cerca(cierra.clone())], cancelar: cierra, ..default() }
}

fn abre(c: Clase) -> Accion {
    Accion::Encargo(Encargo::Abrir(c))
}

fn goblin() -> Menu {
    let receta = |t: &str, c: Clase, l: &[&str]| BotonMenu { lineas: l.iter().map(|t| linea(txt(t))).collect(), ..boton(t, abre(c)) };
    let cierra = Accion::Encargo(Encargo::Cerrar);
    Menu {
        id: "chaos-mix",
        clase: "chaos-mix",
        titulo: txt("SelectMethodOfCombination").into(),
        destaca: true,
        botones: vec![
            receta("RegularCombination", Clase::GoblinNormal, &["Wings7TypesFruitDevilSInvitation", "Dinorant1015ItemsCloakOfInvisibility", "FenrirSHornScrollOfBloodCondorSFeather"]),
            receta("ChaosWeaponCombination", Clase::GoblinChaosItem, &["ChaosDragonAxeChaosLightningStaff", "ChaosNatureBow"]),
            receta("ItemOptionCombination", Clase::GoblinAdd380, &["Add380ItemOption"]),
            cerca(cierra.clone()),
        ],
        cancelar: cierra,
        ..default()
    }
}

fn entrenador(yo: &str, k: &Contador) -> Menu {
    let sale = || Accion::Enviar(envio::close_npc_request());
    let mascota = |t: &str, hueco: u8, numero: u16| {
        let dice = match k.curar(hueco, numero) {
            None => txt("PetIsNotEquipped").to_owned(),
            Some(0) => txt("LifeHasBeenRecovered").to_owned(),
            Some(v) => {
                let v = u32::try_from(v).unwrap_or(u32::MAX);
                let falta = v.saturating_sub(k.ficha().zen);
                if falta > 0 { con("SZenIsLackingToRecoverLife", &[&dinero(falta).0]) } else { con("SZenIsRequiredToRecoverLife", &[&dinero(v).0]) }
            }
        };
        BotonMenu { lineas: vec![Linea { texto: dice, color: "#cec092", ..default() }], debajo: true, ..boton(t, Accion::Encargo(Encargo::Curar(hueco))) }
    };
    let curar = Menu {
        id: "trainer-recover",
        clase: "trainer-recover",
        titulo: txt("Trainer").into(),
        lineas: vec![linea(txt("SelectThePetToRecoverLife"))],
        botones: vec![mascota("DarkHorse", 8, 4), mascota("DarkRaven", 1, 5), cerca(sale())],
        cancelar: sale(),
        ..default()
    };
    let lineas = vec![linea(txt("Hi")), linea(con("SWhatIsYourCommand", &[&yo]))];
    de_dos("trainer", "Trainer", lineas, [boton("RestoreLifeDurability", Accion::Menu(Box::new(curar))), boton("ResurrectSpirit", abre(Clase::Trainer))], sale())
}

/// Elpis cuenta lo que hace antes de refinar; cada respuesta vuelve al mismo menu con otro texto.
fn elpis(cuenta: Option<&'static str>, joya: &str) -> Menu {
    let sale = || Accion::Enviar(envio::crafting_dialog_close_request());
    let otra = |t: &'static str| Accion::Encargo(Encargo::Elpis(t));
    Menu {
        id: "elpis",
        clase: if cuenta.is_some() { "elpis-about" } else { "elpis" },
        titulo: txt("Elpis").into(),
        lineas: vec![Linea { texto: txt(cuenta.unwrap_or("WhatWouldYouLikeToKnow")).into(), gruesa: true, color: "#dcb783" }],
        botones: vec![
            boton("AboutRefinery", otra("GemstoneOfJewelOfHarmonyHas")),
            BotonMenu { etiqueta: joya.into(), accion: otra("NewPowerCanBeGrantedTo"), ..default() },
            boton("RefineGemstone", abre(Clase::Elpis)),
            cerca(sale()),
        ],
        cancelar: sale(),
        ..default()
    }
}

/// Las joyas que junta Lahap, en su orden: el objeto suelto y el monton.
const JOYAS: [((u8, u16), (u8, u16)); 10] = [
    ((14, 13), (12, 30)),
    ((14, 14), (12, 31)),
    ((14, 16), (12, 136)),
    ((14, 22), (12, 137)),
    ((14, 31), (12, 138)),
    ((14, 41), (12, 139)),
    ((14, 42), (12, 140)),
    ((12, 15), (12, 141)),
    ((14, 43), (12, 142)),
    ((14, 44), (12, 143)),
];

fn nombre_de_joya(i: u8, c: &Catalogos) -> String {
    JOYAS.get(usize::from(i)).and_then(|j| c.objetos.objeto(j.0.0, j.0.1)).map_or(String::new(), |o| o.nombre(codigo()).to_owned())
}

fn sale_de_lahap() -> Accion {
    Accion::Enviar(envio::close_npc_request())
}

fn titulo_de_joyas(dice: &str) -> Vec<Linea> {
    vec![Linea { texto: txt("JewelCombination").into(), gruesa: true, color: NARANJA }, linea(txt(dice))]
}

fn lahap(c: &Catalogos) -> Menu {
    let mut lineas = titulo_de_joyas("YouCanCombineOrDissolve");
    lineas.push(linea(txt("VariousJewels")));
    let estrecho = |t: &str, a: Accion| BotonMenu { estrecho: true, ..boton(t, a) };
    Menu {
        id: "gem-integration",
        clase: "gem-integration",
        lineas,
        botones: vec![estrecho("JewelCombination", Accion::Menu(Box::new(que_joya(c)))), estrecho("DismantleJewel", Accion::Encargo(Encargo::Separar)), cerca(sale_de_lahap())],
        cancelar: sale_de_lahap(),
        ..default()
    }
}

fn que_joya(c: &Catalogos) -> Menu {
    let mut botones: Vec<BotonMenu> = (0..JOYAS.len() as u8).map(|i| {
        let montones = (0..3_u8).map(|k| BotonMenu { etiqueta: con("CombineDDZenIsRequired", &[&(10 * (u32::from(k) + 1)), &(500_000 * (u32::from(k) + 1))]), accion: Accion::Encargo(Encargo::Juntar(i, k)), ..default() });
        let cuantas = Menu {
            id: "gem-integration-amount",
            clase: "gem-integration-amount",
            lineas: titulo_de_joyas("ChooseANumberButtonToCombine"),
            botones: montones.chain([cerca(sale_de_lahap())]).collect(),
            cancelar: sale_de_lahap(),
            ..default()
        };
        BotonMenu { etiqueta: nombre_de_joya(i, c), accion: Accion::Menu(Box::new(cuantas)), doble: true, ..default() }
    }).collect();
    botones.push(cerca(sale_de_lahap()));
    Menu { id: "gem-integration-jewel", clase: "gem-integration-jewel", lineas: titulo_de_joyas("SelectAJewelToCombine"), botones, cancelar: sale_de_lahap(), ..default() }
}

/// Lo que abre cada personaje. `menu n` abre uno sin hablar con nadie, para verlo.
fn abrir(mut recibidos: MessageReader<Recibido>, mut ordenes: MessageReader<Orden>, k: Contador, c: Res<Catalogos>, yo: Query<&Jugador, With<Heroe>>, mut dialogos: ResMut<Dialogos>, mut charla: ResMut<Charla>, mut encargos: MessageWriter<Encargo>) {
    let sale = || Accion::Enviar(envio::crafting_dialog_close_request());
    let mut ventanas = vec![];
    for Recibido(m) in recibidos.read() {
        ventanas.extend(juego::NpcWindowResponse::leer(m).map(|w| w.window()));
        if let Some(r) = juego::LahapJewelMixResult::leer(m) {
            match r.result() {
                1 => dialogos.poner(Dialogo::Pregunta(Pregunta { lineas: vec![txt("JewelCombinationSucceeded").into()], gruesas: 1, solo_si: true, si: sale_de_lahap(), ..default() })),
                4 => charla.decir(txt("ItemsForCombinationSystemIsLacking"), "system"),
                5 => charla.decir(txt("ZenIsInsufficient"), "system"),
                _ => charla.decir(txt("JewelCombinationFailed"), "system"),
            }
        } else if let Some(r) = juego::LahapJewelUnmixResult::leer(m) {
            match r.result() {
                1 => dialogos.poner(Dialogo::Pregunta(Pregunta { lineas: vec![txt("JewelDismantlingSucceeded").into()], gruesas: 1, solo_si: true, si: sale_de_lahap(), ..default() })),
                2 | 3 | 4 | 6 => charla.decir(txt("CorrespondingItemIsInappropriate"), "system"),
                7 => charla.decir(txt("InventorySpaceIsInsufficient"), "system"),
                8 => charla.decir(txt("ZenIsInsufficient"), "system"),
                _ => charla.decir(txt("JewelDismantlingFailed"), "system"),
            }
        }
    }
    let pedidos = ordenes.read().filter(|o| o.nombre == "menu").filter_map(|o| o.resto.trim().parse().ok());
    for w in ventanas.into_iter().chain(pedidos) {
        let menu = match w {
            3 => {
                encargos.write(Encargo::Abrir(Clase::GoblinNormal));
                goblin()
            }
            7 => entrenador(yo.single().map_or("", |j| &j.nombre), &k),
            9 => lahap(&c),
            17 => elpis(None, &nombre_de_joya(6, &c)),
            18 => {
                let aviso = Pregunta {
                    lineas: vec![txt("Warning2223").into(), " ".into(), txt("RefineryHasStartedRefineryIsA").into()],
                    gruesas: 3,
                    colores: vec!["#ff0000", "", "#dfbf67"],
                    solo_si: true,
                    si: abre(Clase::Osbourne),
                    ..default()
                };
                dialogos.poner(Dialogo::Pregunta(aviso));
                continue;
            }
            n @ (19 | 21 | 22) => {
                encargos.write(Encargo::Abrir(match n {
                    19 => Clase::Jerridon,
                    21 => Clase::ChaosCard,
                    _ => Clase::CherryBlossom,
                }));
                continue;
            }
            23 => de_dos("seed-master", "SeedMaster", vec![linea(txt("ExtractTheSeedOrTheSeedSphere")), linea(txt("YouMayAssemblyThemTogether"))], [boton("SeedExtraction", abre(Clase::ExtractSeed)), boton("SeedSphereAssembly", abre(Clase::SeedSphere))], sale()),
            24 => de_dos("seed-researcher", "SeedResearcher", vec![linea(txt("EitherApplyTheSeedSphere")), linea(txt("OrDestroyTheSeedSphereAccordingly"))], [boton("SeedSphereApplication", abre(Clase::AttachSocket)), boton("SeedSphereDestruction", abre(Clase::DetachSocket))], sale()),
            25 => Menu {
                id: "reset-points",
                clase: "reset-points",
                titulo: txt("ReInitializationHelper").into(),
                lineas: vec![linea(txt("ClickOnTheButtonToReinitializeAllStatPoints"))],
                botones: vec![boton("StatReInitialization", Accion::Encargo(Encargo::Puntos)), cerca(Accion::Nada)],
                ..default()
            },
            _ => continue,
        };
        dialogos.poner(Dialogo::Menu(menu));
    }
}

fn atender(mut encargos: MessageReader<Encargo>, mut b: ResMut<Bolsa>, c: Res<Catalogos>, ficha: Res<Ficha>, red: Res<Red>, mut dialogos: ResMut<Dialogos>, mut charla: ResMut<Charla>) {
    for e in encargos.read() {
        match e {
            Encargo::Abrir(clase) => b.abrir_mezcla(*clase),
            Encargo::Cerrar => _ = crate::bolsa::cerrar(&mut b, &red),
            Encargo::Mezcla { numero, hueco, veces } => b.pedir_mezcla(&red, *numero, *hueco, *veces),
            Encargo::AbrirTienda => {}
            Encargo::Conforme => b.cambiar_conforme(&red),
            Encargo::Curar(hueco) => {
                // El servidor cobra lo suyo y contesta si llega.
                if b.mochila.contains_key(hueco) && ficha.zen > 0 {
                    red.enviar(envio::repair_item_request(*hueco, false));
                }
                red.enviar(envio::close_npc_request());
            }
            Encargo::Elpis(t) => dialogos.poner(Dialogo::Menu(elpis(Some(t), &nombre_de_joya(6, &c)))),
            Encargo::Puntos => {
                if b.mochila.range(..PUESTOS).next().is_some() {
                    charla.decir(txt("TheAppliedEquipmentsCannotBeReset"), "error");
                } else {
                    red.enviar(envio::reset_character_point_request());
                }
            }
            Encargo::Juntar(i, k) => {
                let pide = 10 * (usize::from(*k) + 1);
                let suelta = JOYAS.get(usize::from(*i)).map(|j| j.0);
                if b.mochila.range(PUESTOS..).filter(|(_, o)| Some((o.grupo, o.numero)) == suelta).count() < pide {
                    charla.decir(txt("ItemsForCombinationSystemIsLacking"), "error");
                    dialogos.poner(Dialogo::Menu(que_joya(&c)));
                    continue;
                }
                dialogos.poner(Dialogo::Pregunta(Pregunta {
                    lineas: vec![con("AreYouSureToCombineSXD", &[&nombre_de_joya(*i, &c), &pide]), con("CombinationCostDZen", &[&(pide * 50_000)])],
                    gruesas: 2,
                    si: Accion::Varios(vec![envio::lahap_jewel_mix_request(0, *i, *k, 0), envio::close_npc_request()]),
                    no: Accion::Menu(Box::new(que_joya(&c))),
                    ..default()
                }));
            }
            Encargo::Separar => {
                let filas: Vec<(String, Accion)> = b.mochila.range(PUESTOS..).filter_map(|(h, o)| {
                    let i = JOYAS.iter().position(|j| j.1 == (o.grupo, o.numero))?;
                    Some((format!("{},  {}", nombre_de_joya(i as u8, &c), (u32::from(o.nivel) + 1) * 10), Accion::Encargo(Encargo::Deshacer(*h))))
                }).collect();
                if filas.is_empty() {
                    charla.decir(txt("CanTBeDismantled"), "error");
                    dialogos.poner(Dialogo::Menu(lahap(&c)));
                } else {
                    dialogos.poner(Dialogo::Lista(Lista { titulo: txt("DismantleJewel"), dice: txt("SelectAJewelToDissolve"), boton: txt("Disband"), filas, elegida: None, cancelar: sale_de_lahap() }));
                }
            }
            Encargo::Deshacer(h) => {
                let Some((i, nivel)) = b.mochila.get(h).and_then(|o| Some((JOYAS.iter().position(|j| j.1 == (o.grupo, o.numero))? as u8, o.nivel))) else { continue };
                dialogos.poner(Dialogo::Pregunta(Pregunta {
                    lineas: vec![con("AreYouSureToDisbandSD", &[&nombre_de_joya(i, &c), &(nivel + 1)]), con("DissolvingCostDZen", &[&1_000_000])],
                    gruesas: 2,
                    si: Accion::Varios(vec![envio::lahap_jewel_mix_request(1, i, nivel, *h), envio::close_npc_request()]),
                    no: Accion::Encargo(Encargo::Separar),
                    ..default()
                }));
            }
        }
    }
}
