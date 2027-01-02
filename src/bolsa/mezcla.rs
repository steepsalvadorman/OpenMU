//! La ventana de mezcla: la receta que sale, su precio y lo que falta, con las frases del original.

use super::{Almacen, Bolsa, CASILLA_UI, dinero, rejilla};
use crate::{
    actores::Catalogos,
    combate::Ficha,
    detalle::{Contador, ejemplar},
    dialogos::{Accion, Dialogos, Pregunta, Dialogo},
    figuras::Figuras,
    iconos::Dibujo,
    idioma::{codigo, con, frase, txt},
    mundo::Red,
    pantallas::Pieza,
};
use bevy::prelude::*;
use mu_datos::guiones::Azar;
use mu_datos::detalle::mezclas::{Clase, lleva, semilla, vacio};
use mu_red::paquetes::envio;
use mu_rml::Valor;

/// En que punto esta la mezcla.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Fase {
    #[default]
    Lista,
    /// El servidor aun no ha contestado.
    Pedida,
    /// Lo que hay es el resultado: solo se puede recoger.
    Hecha,
}

/// La mezcla que sale de lo que hay puesto, segun el servidor.
#[derive(Clone, Copy, Debug)]
pub struct Receta {
    pub numero: u16,
    pub exito: u8,
    pub precio: u32,
    pub veces: u8,
}

/// Lo que se hace en cada ventana: su titulo y su boton.
fn palabras(c: Clase) -> (&'static str, &'static str) {
    let (titulo, boton) = match c {
        Clase::GoblinNormal => ("RegularCombination", "Combining"),
        Clase::GoblinChaosItem => ("ChaosWeaponCombination", "Combining"),
        Clase::GoblinAdd380 => ("ItemOptionCombination", "Combining"),
        Clase::CastleSenior => ("Store1640", "Combining"),
        Clase::Trainer => ("ResurrectSpirit", "Resurrection"),
        Clase::Osbourne | Clase::Elpis => ("Refine", "Refine"),
        Clase::Jerridon => ("Restore", "Restore"),
        Clase::ChaosCard => ("ChaosCardCombination", "Combining"),
        Clase::CherryBlossom => ("SpiritOfCherryBlossoms", "Combining"),
        Clase::ExtractSeed => ("Extraction", "Extraction"),
        Clase::SeedSphere => ("Assembly", "Assembly"),
        Clase::AttachSocket => ("Application", "Application"),
        Clase::DetachSocket => ("Destruction", "Destruction"),
    };
    (txt(titulo), txt(boton))
}

/// Lo que dice el chat al acabar.
pub fn resultado(c: Clase, bien: bool) -> Option<String> {
    let (si, no, que) = match c {
        Clase::GoblinNormal | Clase::GoblinChaosItem | Clase::GoblinAdd380 | Clase::ExtractSeed | Clase::SeedSphere => return Some(txt(if bien { "ChaosCombinationHasSucceeded" } else { "ChaosCombinationHasFailed" }).into()),
        Clase::Osbourne => ("SWasSuccessful", "SHasFailed", "OperationRefining"),
        Clase::Jerridon => ("SWasSuccessful", "SHasFailed", "OperationRestoring"),
        Clase::Elpis => ("SWasSuccessful", "SHasFailed2112", "OperationRefining"),
        Clase::ChaosCard => ("SWasSuccessful", "SHasFailed2112", "OperationChaosCardCombination"),
        Clase::CherryBlossom => ("SWasSuccessful", "SHasFailed2112", "OperationCherryBlossomAssembly"),
        _ => return None,
    };
    Some(con(if bien { si } else { no }, &[&txt(que)]))
}

/// Lo que cuenta cada ventana debajo de la receta: la frase, su color, su fila y si va a la izquierda.
fn explicacion(c: Clase) -> Vec<(String, &'static str, usize, bool)> {
    let l = |v: &[(&'static str, &'static str, usize, bool)]| v.iter().map(|(t, k, f, i)| (txt(t).to_owned(), *k, *f, *i)).collect::<Vec<_>>();
    match c {
        Clase::CastleSenior => l(&[("BraveOne", "dim", 0, false), ("NowYouHaveBecome", "dim", 1, false), ("ALordOfTheCastle", "dim", 2, false), ("MayTheBlessings", "dim", 3, false), ("OfTheGuardian", "dim", 4, false), ("BeUponYou", "dim", 5, false)]),
        Clase::Osbourne => {
            let mut v = l(&[("RefineTheItemToCreate", "normal", 0, false), ("TheRefiningStone", "normal", 1, false)]);
            v.push((con("SForOnlyS", &[&txt("OperationRefining"), &txt("WeaponsOrShields")]), "normal", 2, false));
            v.extend(l(&[("Allowed", "normal", 3, false), ("ItemWillDisappearWhenFailed", "loss", 4, false)]));
            v
        }
        Clase::Jerridon => l(&[("RestorationIsDeletingThe", "normal", 0, false), ("ReinforcementOption", "normal", 1, false), ("OfTheWeapons", "normal", 2, false), ("ForRestoringReinforcedItem", "normal", 3, false), ("ReinforcementOptionHasToBe", "normal", 4, false), ("DeletedThroughRestoration", "normal", 5, false)]),
        Clase::Elpis => l(&[("GettingThroughRefiningProcess", "normal", 0, false), ("OfJewelOfHarmonyOrignal", "normal", 1, false), ("GemstoneWillGiveMorePower", "normal", 2, false)]),
        Clase::ChaosCard => l(&[("Warning2223", "warning", 4, false), ("CombinationsCanBeUsedOnceAtATime", "normal", 6, true), ("MoreThan2X4SpaceInInventoryIsNeeded", "normal", 7, true), ("YouCanAchieveSpecialItemsWithCombinations", "normal", 8, true)]),
        Clase::CherryBlossom => l(&[("Warning2223", "warning", 0, false), ("_255GoldenCherryBlossomBranches", "normal", 2, true), ("OnlyTheSameTypeOfCherryBlossomsBranchesCanBeUploaded", "normal", 3, true), ("MoreThan2X4SpaceInInventoryIsNeeded", "normal", 4, true)]),
        _ => vec![],
    }
}

/// La frase de que lo puesto no sirve.
fn no_sirve(c: Clase) -> String {
    let que = match c {
        Clase::Trainer => "OperationResurrecting",
        Clase::Osbourne | Clase::Elpis => "OperationRefining",
        Clase::Jerridon => "OperationRestoring",
        _ => return txt("ImproperItemsForCombination").into(),
    };
    con("ItemInappropriateForS", &[&txt(que)])
}

/// Los datos de la ventana.
pub(super) fn rml(b: &Bolsa, c: &Catalogos, contador: &Contador) -> Valor {
    let (titulo, boton) = palabras(b.clase);
    let e = contador.mezcla(b.clase);
    let ve = b.fase != Fase::Hecha;
    let vacia = b.ver(Almacen::Mezcla).is_empty();
    // El servidor manda; la receta de aqui pone el nombre solo si es la misma.
    let (nombres, avisos) = match (b.receta, &e.sale) {
        (Some(r), Some((id, n, d))) if r.numero == *id => (n.clone(), d.clone()),
        (Some(r), _) => (vec![contador.receta(b.clase, r.numero).map_or_else(|| frase!("Mezcla {}", "Combination {}", r.numero), |x| x.nombre(codigo()))], contador.receta(b.clase, r.numero).map_or(vec![], |x| x.descripcion(codigo()))),
        _ => (vec![no_sirve(b.clase)], vec![]),
    };
    let veces = b.receta.map_or(1, |r| r.veces);
    let primera = nombres.first().map_or(String::new(), |n| if veces > 1 { format!("{n} x{veces}") } else { n.clone() });
    let (exito, precio) = b.receta.map_or((0, 0), |r| (r.exito, r.precio));
    let goblin = matches!(b.clase, Clase::GoblinNormal | Clase::GoblinChaosItem | Clase::GoblinAdd380);
    let que = match b.clase {
        Clase::Trainer => Some("OperationResurrecting"),
        Clase::Osbourne | Clase::Elpis => Some("OperationRefining"),
        Clase::ExtractSeed | Clase::SeedSphere => Some("Combining"),
        _ if goblin => Some("Combining"),
        _ => None,
    };
    let pide_zen = !matches!(b.clase, Clase::Osbourne | Clase::Elpis | Clase::ChaosCard | Clase::CherryBlossom);
    let pocion = contador.receta(b.clase, b.receta.map_or(0, |r| r.numero)).is_some_and(mu_datos::detalle::mezclas::Receta::es_pocion);
    let zen = dinero(precio).0;
    let impuesto = con("TaxRateDChangedInRealTime", &[&0]);
    let linea = |t: &str, clase: &str| Valor::mapa([("text", Valor::from(t)), ("kind", clase.into()), ("fit", Valor::Numero(1.0))]);
    let lista = |l: &[String]| l.iter().map(|t| linea(t, "missing")).collect::<Vec<_>>();
    let prediccion = |n: &str| con("AssemblyPredictionS", &[&n]);
    let (dice, fuentes, estado, consejos) = match &e.parece {
        Some((n, f, a)) => (b.receta.is_none().then(|| prediccion(n)), f.iter().map(|(t, k)| linea(t, k)).collect(), vec![], lista(if b.receta.is_some() { &avisos } else { a })),
        None if vacia => (None, vec![], vec![linea(txt("PleaseUploadTheAssemblyItems"), "missing")], lista(&avisos)),
        None => (None, vec![], vec![linea(&prediccion(" "), "missing"), linea(txt("ImproperItemsForCombination"), "missing")], lista(&avisos)),
    };
    let explica = explicacion(b.clase).into_iter().map(|(t, k, fila, izquierda)| {
        Valor::mapa([("fit", Valor::Numero(1.0)), ("text", t.into()), ("kind", k.into()), ("row", Valor::Numero(fila as f64)), ("align_left", izquierda.into())])
    });
    let engarces = matches!(b.clase, Clase::AttachSocket | Clase::DetachSocket);
    let huecos = contador.engarces(&e.engarces).into_iter().enumerate().map(|(i, t)| Valor::mapa([("text", Valor::from(t)), ("index", Valor::Numero(i as f64)), ("selected", (b.engarce == Some(i)).into())]));
    let mut datos = vec![
        ("text_px", Valor::Numero(crate::ventanas::NATIVA)),
        ("title", titulo.into()),
        ("grid_cells", rejilla(b, Almacen::Mezcla, 4, c)),
        ("show_tax_rate", (goblin || b.clase == Clase::Trainer).into()),
        ("tax_rate_fit", Valor::Numero(1.0)),
        ("tax_rate_text", impuesto.into()),
        ("show_recipe", ve.into()),
        ("recipe_ready", b.receta.is_some().into()),
        ("recipe_line1", primera.into()),
        ("show_recipe_line2", (nombres.len() > 1).into()),
        ("recipe_line2", nombres.get(1).cloned().unwrap_or_default().into()),
        ("show_success_rate", que.is_some().into()),
        ("success_rate_text", que.map_or(String::new(), |q| con("SSuccessRateD", &[&txt(q), &exito])).into()),
        ("show_required_zen", pide_zen.into()),
        ("required_zen_text", con(if pocion { "RequiredZenForPotionSS" } else { "RequiredZenSS" }, &[&zen, &zen]).into()),
        ("show_prediction", dice.is_some().into()),
        ("prediction_text", dice.unwrap_or_default().into()),
        ("prediction_fit", Valor::Numero(1.0)),
        ("source_lines", Valor::Lista(fuentes)),
        ("status_lines", estado.into()),
        ("advice_lines", consejos.into()),
        ("description_lines", explica.collect::<Vec<_>>().into()),
        ("descriptions_lowered", (b.clase == Clase::CastleSenior).into()),
        ("show_socket_list", engarces.into()),
        ("socket_lines", huecos.collect::<Vec<_>>().into()),
        ("show_socket_prompt", engarces.into()),
        ("socket_prompt_text", txt(if b.clase == Clase::AttachSocket { "SelectApplicableSocket" } else { "SelectDestructibleSocket" }).into()),
    ];
    datos.extend([("mix_visible", ve.into()), ("mix_locked", (b.fase == Fase::Pedida).into()), ("mix_tooltip", boton.into())]);
    Valor::mapa(datos)
}

/// El boton de mezclar. Devuelve lo que se queja, si no se puede.
pub(super) fn mezclar(b: &Bolsa, contador: &Contador, ficha: &Ficha, c: &Catalogos, dialogos: &mut Dialogos) -> Result<(), String> {
    if b.fase != Fase::Lista || b.en_mano.is_some() {
        return Ok(());
    }
    let Some(r) = b.receta else { return Err(con("YouAreLackOfSItems", &[&txt("Combining")])) };
    if r.precio > ficha.zen {
        return Err(txt("NotEnoughZenToCombineItems").into());
    }
    let mut hueco = 0xFF;
    let receta = contador.receta(b.clase, r.numero);
    if let Some(x) = receta {
        if ficha.nivel < x.required_level {
            return Err(con("FromAboveTheLevelDSEnabledAndOn", &[&x.required_level, &x.nombre(codigo())]));
        }
        if x.width > 0 && !super::manejo::cabe_en_la_mochila(b, (x.width.cast_unsigned(), x.height.cast_unsigned()), c) {
            return Err(txt("CombineItemsAfterOrganizingYourInventory").into());
        }
    }
    if matches!(b.clase, Clase::AttachSocket | Clase::DetachSocket) {
        let l = contador.mezcla(b.clase).engarces;
        let elegido = b.engarce.and_then(|i| Some((i, *l.get(i)?)));
        let pone = b.clase == Clase::AttachSocket;
        if pone && b.ver(Almacen::Mezcla).values().filter_map(|o| semilla(&ejemplar(o))).any(|s| l.iter().any(|e| lleva(*e, s))) {
            return Err(txt("YouCannotApplyTheSameTypeOfSphere").into());
        }
        let Some((i, e)) = elegido else { return Err(txt(if pone { "YouMustSelectTheSocket" } else { "YouMustSelectTheDestructibleSocket" }).into()) };
        if vacio(e) != pone {
            return Err(txt(if pone { "ItSAlreadyAppliedOnTheCharacter" } else { "ThereAreNoDestructibleSeedSpheres" }).into());
        }
        hueco = i as u8;
    }
    let mut lineas: Vec<String> = receta.map(|x| x.nombre(codigo())).into_iter().collect();
    let gruesas = lineas.len();
    lineas.push(txt("DoYouWantToCombineYourItems").into());
    dialogos.poner(Dialogo::Pregunta(Pregunta { lineas, gruesas, si: Accion::Encargo(crate::menus::Encargo::Mezcla { numero: r.numero, hueco, veces: r.veces }), ..Pregunta::default() }));
    Ok(())
}

/// Lo que se manda al cerrar cada ventana.
pub(super) fn cerrar(c: Clase, red: &Red) {
    red.enviar(if c == Clase::Trainer { envio::close_npc_request() } else { envio::crafting_dialog_close_request() });
}

#[derive(Component)]
pub(super) struct Chispa;

/// Los brillos sobre cada casilla de los objetos que se mezclan, distintos en cada paso del original.
pub(super) fn chispear(
    mut commands: Commands,
    tiempo: Res<Time>,
    (b, c, datos): (Res<Bolsa>, Res<Catalogos>, Res<crate::Datos>),
    rejillas: Query<(Entity, &Pieza)>,
    viejas: Query<Entity, With<Chispa>>,
    mut figuras: ResMut<Figuras>,
    mut imagenes: ResMut<Assets<Image>>,
    mut dibujos: ResMut<Assets<Dibujo>>,
    (mut azar, mut espera, mut hechos): (Local<Azar>, Local<f32>, Local<Vec<[Handle<Dibujo>; 3]>>),
) {
    *espera -= tiempo.delta_secs();
    let brilla = b.abierto == Some(Almacen::Mezcla) && b.brillan.is_some_and(|t| t > std::time::Instant::now());
    if *espera > 0.0 || (!brilla && viejas.is_empty()) {
        return;
    }
    *espera = 0.04;
    for e in &viejas {
        commands.entity(e).try_despawn();
    }
    let Some((rejilla, _)) = rejillas.iter().find(|(_, p)| p.pantalla == "mix_inventory" && p.id == "item_grid").filter(|_| brilla) else { return };
    if hechos.is_empty() {
        let mut t = |n: &str| figuras.bypass_change_detection().textura(&mu_datos::hallar(&datos.0.join("Effect").join(n))?, &mut imagenes);
        let (Some(a), Some(z), Some(luz)) = (t("Shiny01.jpg"), t("Shiny02.jpg"), t("flare01.jpg")) else { return };
        // El rojo mas alto se sale de su byte y vuelve a empezar, como en el original.
        for (rojo, verde) in [0.6, 0.7, 0.8, 0.9, 1.0, 0.094].into_iter().flat_map(|r| [0.4, 0.5, 0.6, 0.7].map(|v| (r, v))) {
            hechos.push([&a, &z, &luz].map(|i| dibujos.add(Dibujo::luz(i.clone(), [rojo, verde, 0.2]))));
        }
    }
    let giro = (tiempo.elapsed_secs() * 1000.0) as i32 % 100 * 20;
    for (h, o) in b.ver(Almacen::Mezcla) {
        let (w, al) = c.objetos.objeto(o.grupo, o.numero).map_or((1, 1), |t| (t.width.max(1), t.height.max(1)));
        for k in 0..w * al {
            let mut dado = |n: f32| (azar.unidad() * n).floor();
            let Some([a, z, luz]) = hechos.get(dado(hechos.len() as f32) as usize) else { continue };
            let lado = 5.0 + dado(10.0);
            let (x, y) = (f32::from(h % 8 + k % w) * CASILLA_UI + dado(CASILLA_UI), f32::from(h / 8 + k / w) * CASILLA_UI + dado(CASILLA_UI));
            for (d, lado, giro) in [(a, lado, 0), (a, lado, giro), (z, lado * 3.0, giro), (luz, lado * 6.0, 0)] {
                commands.spawn((
                    Chispa,
                    MaterialNode(d.clone()),
                    Node { position_type: PositionType::Absolute, left: px(x - lado / 2.0), top: px(y - lado / 2.0), width: px(lado), height: px(lado), ..default() },
                    UiTransform::from_rotation(Rot2::degrees(giro as f32)),
                    Pickable::IGNORE,
                    ChildOf(rejilla),
                ));
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_ventana_tiene_sus_palabras() {
        for c in [Clase::GoblinNormal, Clase::Trainer, Clase::Osbourne, Clase::Elpis, Clase::DetachSocket, Clase::CherryBlossom] {
            let (t, b) = palabras(c);
            assert!(!t.is_empty() && !b.is_empty(), "{c:?}");
            assert!(explicacion(c).iter().all(|l| !l.0.is_empty()), "{c:?}");
        }
        assert!(resultado(Clase::Trainer, true).is_none() && resultado(Clase::Elpis, false).is_some());
    }
}
