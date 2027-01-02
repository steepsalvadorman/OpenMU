//! Las capas, las faldas y las melenas que se mueven solas: quien lleva cada una (`UpdateCloakCloth` y
//! `UpdateCharacterCloth`) y como se dibujan. La cuenta de como caen esta en `mu_datos::tela`.

use crate::{
    actores::{Actor, Catalogos, Criatura, Estados, Heroe, Jugador},
    efectos::{Animados, Chispero, ESCRIBE, RECORTE, SOLIDO, SUMA, abrir, en_mu},
    ejes::pos,
    figuras::Huesos,
    mapas::Terreno,
    mundo::Fase,
    vestuario::{self, Clase},
};
use bevy::{
    asset::{AssetEventSystems, RenderAssetUsages},
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use mu_datos::{guiones::{Brillo, guiones}, tela::{Aire, Corte, Goma, Tejido, Tela, soplar}};
use mu_red::Aspecto;
use std::collections::HashMap;

/// Veces por segundo que se calculan, aunque se dibujen mas.
const RITMO: f32 = 60.0;
/// Hasta donde se ven, desde el heroe.
const LEJOS: f32 = 25.0;
const OCULTO: u8 = 18;
const QUIETOS: [u8; 2] = [61, 72];

/// Las bolas de la espalda que no atraviesa una capa.
fn espalda(x: f32, y: f32, radio: f32, arriba: f32) -> Vec<([f32; 3], f32, usize)> {
    vec![([-x, y, -10.0], radio, 17), ([x, y, -10.0], radio, 17), ([-x, y, 20.0], arriba, 17), ([x, y, 20.0], arriba, 17)]
}

fn capa(imagen: &'static str, lugar: [f32; 3], medida: [f32; 2]) -> Corte {
    Corte { lugar, medida, imagenes: [imagen; 2], curva: true, hombros: true, ..Corte::default() }
}

/// Las telas de un jugador, segun su clase y lo que lleva.
fn de_jugador(a: &Aspecto) -> Vec<Corte> {
    let (clase, grado) = vestuario::clase(a.clase);
    let alas = a.alas.map(|p| (p.grupo, p.numero));
    match clase {
        // Solo el de la primera clase.
        Clase::Gladiador if grado == 0 => vec![if alas == Some((12, 39)) {
            Corte { pesada: true, ..capa("Item/msword03.tga", [0.0, 15.0, 0.0], [120.0, 120.0]) }
        } else {
            Corte { imagenes: ["Player/Robe01.jpg", "Player/Robe02.jpg"], tejido: Tejido::Opaco, pesada: true, ..capa("", [0.0, 10.0, 0.0], [75.0, 120.0]) }
        }],
        Clase::Senor => {
            let nuca = vec![([-10.0, 20.0, 20.0], 27.0, 17), ([10.0, 20.0, 20.0], 27.0, 17)];
            let pelo = Corte { hueso: 20, medida: [30.0, 70.0], tejido: Tejido::Luz, curva: true, hombros: true, bolas: nuca, imagenes: ["Monster/iui06.jpg"; 2], ..Corte::default() };
            let mut l = vec![
                Corte { lugar: [0.0, 0.0, 20.0], puntos: [6, 5], goma: Goma::Rachas(10, 50), brilla: true, ..pelo.clone() },
                Corte { lugar: [0.0, 5.0, 18.0], puntos: [5, 5], goma: Goma::Rachas(8, 40), ..pelo },
            ];
            let bolas = espalda(10.0, -10.0, 25.0, 27.0);
            match alas {
                Some((12, 40)) => {
                    l.push(Corte { pesada: true, bolas, ..capa("Item/dl_redwings02.tga", [0.0, 8.0, 10.0], [180.0, 180.0]) });
                    for (x, y) in [(30.0, 15.0), (-30.0, 20.0)] {
                        let bolas = vec![([0.0, -15.0, -20.0], 30.0, 2), ([0.0; 3], 35.0, 17)];
                        l.push(Corte { lugar: [x, y, 10.0], puntos: [2, 5], medida: [12.0, 200.0], imagenes: ["Item/dl_redwings03.tga"; 2], bolas, ..Corte::default() });
                    }
                }
                Some((12, 130)) => l.push(Corte { bolas, ..capa("Player/DarklordRobe.tga", [0.0, 8.0, 10.0], [100.0, 100.0]) }),
                Some((13, 30)) => l.push(Corte { bolas, ..capa("Player/DarklordRobe.tga", [0.0, 8.0, 10.0], [180.0, 180.0]) }),
                _ => {}
            }
            // Sin armadura, la falda de debajo.
            if a.ropa.get(1).copied().flatten().is_none() {
                let imagen = if grado == 0 { "Player/kaa.tga" } else { "Player/dark3chima3.tga" };
                l.push(Corte { hueso: 18, lugar: [0.0, 10.0, -5.0], puntos: [5, 5], medida: [50.0, 90.0], imagenes: [imagen; 2], pegada: true, hombros: true, pesada: true, bolas: vec![([0.0, -15.0, -20.0], 30.0, 2)], ..Corte::default() });
            }
            l
        }
        Clase::Luchador => {
            let bolas = espalda(10.0, -10.0, 35.0, 37.0);
            let una = |imagen, medida| Corte { pesada: true, bolas: bolas.clone(), ..capa(imagen, [0.0, 15.0, 5.0], medida) };
            match alas {
                Some((12, 50)) => {
                    let mut l = vec![una("Item/monke_manto.tga", [180.0, 170.0])];
                    for (x, ladea, radio) in [(25.0, 0.8, 45.0), (-25.0, -0.8, 50.0)] {
                        let bolas = vec![([0.0, -15.0, -20.0], 35.0, 2), ([0.0; 3], radio, 17)];
                        l.push(Corte { lugar: [x, 15.0, 2.0], puntos: [2, 5], medida: [12.0, 180.0], imagenes: ["Item/monk_manto01.tga"; 2], ladea, bolas, ..Corte::default() });
                    }
                    l
                }
                Some((12, 135)) => vec![una("Item/NCcape.tga", [150.0, 130.0])],
                Some((12, 49)) => vec![una("Item/NCcape.tga", [180.0, 170.0])],
                _ => vec![],
            }
        }
        _ => vec![],
    }
}

fn de_monstruo(numero: u16) -> Vec<Corte> {
    let cola = |imagen| vec![Corte { lugar: [0.0, 10.0, 0.0], puntos: [5, 15], medida: [30.0, 300.0], imagenes: [imagen; 2], goma: Goma::Mucha, ..Corte::default() }];
    match numero {
        // El rey de la muerte.
        55 => vec![Corte { hombros: false, bolas: vec![([-10.0, -10.0, -10.0], 35.0, 17), ([10.0, -10.0, -10.0], 35.0, 17), ([0.0, -10.0, -40.0], 50.0, 19)], ..capa("Player/Robe03.tga", [0.0, 10.0, 0.0], [55.0, 140.0]) }],
        71 => cola("Monster/iui02.tga"),
        74 | 301 => cola("Monster/iui03.tga"),
        361 => vec![Corte { hueso: 2, puntos: [6, 6], medida: [180.0, 100.0], imagenes: ["Monster/nightmare_cloth.tga"; 2], cilindro: true, ..Corte::default() }],
        _ => vec![],
    }
}

/// Una tela de alguien, con su malla.
struct Prenda {
    corte: Corte,
    tela: Option<Tela>,
    caras: Vec<(Entity, Handle<Mesh>)>,
}

#[derive(Component)]
struct Pano;

/// Las dos caras de una red de puntos: la de delante y la de detras, o las dos a la vez.
fn coser(c: &Corte, p: &[Vec3], delante: bool, detras: bool, color: f32) -> Mesh {
    let [ancho, alto] = c.puntos;
    let uv = (0..alto).flat_map(|j| (0..ancho).map(move |i| [i as f32 / (ancho - 1) as f32, (j as f32 / (alto - 1) as f32).min(0.99)]));
    let mut indices = vec![];
    for j in 0..alto - 1 {
        for i in 0..ancho - 1 {
            let n = |i: usize, j: usize| u32::try_from(j * ancho + i).unwrap_or(0);
            let (a, b, c, d) = (n(i, j), n(i + 1, j), n(i + 1, j + 1), n(i, j + 1));
            if delante {
                indices.extend([a, b, c, a, c, d]);
            }
            if detras {
                indices.extend([a, d, c, a, c, b]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0_f32, 1.0, 0.0]; p.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p.iter().map(|p| pos(p.x, p.y, p.z).to_array()).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv.collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[color, color, color, 1.0]; p.len()])
        .with_inserted_indices(Indices::U32(indices))
}

#[derive(Default)]
struct Ropero {
    prendas: HashMap<Entity, Vec<Prenda>>,
    imagenes: HashMap<&'static str, Option<Handle<Image>>>,
    viento: f32,
    resto: f32,
    semilla: u32,
}

type Quien<'a> = (Entity, &'a Actor, &'a Huesos, Option<&'a Jugador>, Option<&'a Criatura>, Option<&'a Estados>, &'a GlobalTransform, &'a InheritedVisibility);

fn mover(
    mut commands: Commands,
    tiempo: Res<Time>,
    terreno: Option<Res<Terreno>>,
    (datos, catalogos): (Res<crate::Datos>, Res<Catalogos>),
    todos: Query<Quien>,
    heroe: Query<&GlobalTransform, With<Heroe>>,
    lugares: Query<&GlobalTransform>,
    mut ropero: Local<Ropero>,
    (mut mallas, mut materiales, mut imagenes): (ResMut<Assets<Mesh>>, ResMut<Assets<Chispero>>, ResMut<Assets<Image>>),
    mut animados: ResMut<Animados>,
) {
    let r = &mut *ropero;
    let reloj = tiempo.elapsed_secs_wrapped() * 1000.0;
    r.resto = (r.resto + tiempo.delta_secs() * RITMO).min(3.0);
    let veces = r.resto.floor();
    r.resto -= veces;
    let paso = 25.0 / RITMO;
    for _ in 0..veces as u32 {
        r.semilla = r.semilla.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        r.viento = soplar(r.viento, (r.semilla >> 8) as f32 / (1 << 24) as f32, paso);
    }
    // En el castillo del caos todos llevan lo mismo.
    let caos = terreno.is_none_or(|t| t.lugar.mapas.iter().any(|m| matches!(m, 18..=23 | 53)));
    let centro = heroe.iter().next().map(GlobalTransform::translation);
    let mut quedan = HashMap::new();
    for (e, actor, huesos, jugador, criatura, estados, lugar, visible) in &todos {
        let lleva = |n: &u8| estados.is_some_and(|s| s.0.contains(n));
        let lejos = centro.is_none_or(|c| c.distance_squared(lugar.translation()) > LEJOS * LEJOS);
        if caos || lejos || !visible.get() || lleva(&OCULTO) {
            continue;
        }
        let cortes = match (jugador, criatura) {
            (Some(j), _) => de_jugador(&j.aspecto),
            (_, Some(c)) => de_monstruo(c.numero),
            _ => continue,
        };
        if cortes.is_empty() {
            continue;
        }
        let mut suyas = r.prendas.remove(&e).unwrap_or_default();
        if !suyas.iter().map(|p| &p.corte).eq(cortes.iter()) {
            soltar(&mut commands, suyas.drain(..));
            suyas = cortes.into_iter().map(|corte| Prenda { corte, tela: None, caras: vec![] }).collect();
        }
        let hueso = |n: usize, p: Vec3| Some(Vec3::from(en_mu(lugares.get(huesos.junta(n)?).ok()?.transform_point(p))));
        let giro = criatura.and_then(|c| catalogos.monstruos.de(c.numero)?.mira).unwrap_or(actor.giro);
        let aire = Aire { paso, viento: r.viento, reloj, giro, hueso: &hueso };
        for p in &mut suyas {
            if p.tela.is_none() {
                p.tela = Tela::nueva(&p.corte, &aire);
            }
            let Some(tela) = &mut p.tela else { continue };
            // Aturdido o dormido, tambien se queda quieta.
            let sigue = (0..if QUIETOS.iter().any(lleva) { 0 } else { veces as u32 }).all(|_| tela.mover(&p.corte, &aire).is_some());
            if !sigue {
                p.tela = None;
                continue;
            }
            let sitios: Vec<Vec3> = tela.sitios().collect();
            let c = &p.corte;
            let late = (reloj * 0.001).sin() * 0.1 + 0.4;
            if c.brilla {
                let [ancho, alto] = c.puntos;
                for (n, s) in sitios.iter().enumerate() {
                    let i = n / alto;
                    let luz = late * (ancho - i) as f32 / 5.0;
                    animados.brillos.push(Brillo { tipo: guiones().tipos.resplandor, sub: 0, pos: s.to_array(), luz: [luz; 3], escala: i as f32 * 0.2 + 0.4, giro: 0.0 });
                }
            }
            // Lo opaco lleva una imagen por cada lado; lo que suma luz se dibuja dos veces.
            let caras: &[(usize, bool, bool)] = match c.tejido {
                Tejido::Opaco => &[(0, true, false), (1, false, true)],
                Tejido::Recortado => &[(0, true, false)],
                Tejido::Luz => &[(0, true, true)],
            };
            let color = if c.brilla { late } else { 1.0 };
            for (k, (imagen, delante, detras)) in caras.iter().enumerate() {
                let malla = coser(c, &sitios, *delante, *detras, color);
                if let Some((_, h)) = p.caras.get(k) {
                    let _ = mallas.insert(h, malla);
                    continue;
                }
                let Some(nombre) = c.imagenes.get(*imagen) else { continue };
                let Some(textura) = r.imagenes.entry(nombre).or_insert_with(|| hallar(&datos.0, nombre, &mut imagenes)).clone() else { continue };
                let mezcla = ESCRIBE | match c.tejido {
                    Tejido::Opaco => SOLIDO,
                    Tejido::Recortado => RECORTE,
                    Tejido::Luz => SUMA,
                };
                let h = mallas.add(malla);
                let material = materiales.add(Chispero { textura, mezcla, al_final: false });
                let cara = commands.spawn((Pano, DespawnOnExit(Fase::Mundo), Mesh3d(h.clone()), MeshMaterial3d(material), NoFrustumCulling, NotShadowCaster)).id();
                p.caras.push((cara, h));
            }
        }
        quedan.insert(e, suyas);
    }
    soltar(&mut commands, r.prendas.drain().flat_map(|(_, l)| l));
    r.prendas = quedan;
}

fn soltar(commands: &mut Commands, prendas: impl Iterator<Item = Prenda>) {
    for (e, _) in prendas.flat_map(|p| p.caras) {
        commands.entity(e).try_despawn();
    }
}

/// Algunas imagenes estan guardadas en otro formato del que dice el original.
fn hallar(datos: &std::path::Path, nombre: &str, imagenes: &mut Assets<Image>) -> Option<Handle<Image>> {
    let ruta = datos.join(nombre);
    let ruta = [ruta.with_extension("png"), ruta.clone(), ruta.with_extension("jpg")].into_iter().find_map(|r| mu_datos::hallar(&r));
    if ruta.is_none() {
        warn!("falta {nombre}");
    }
    abrir(&ruta?, imagenes).map(|d| d.imagen)
}

pub struct TelasPlugin;

impl Plugin for TelasPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, mover.after(TransformSystems::Propagate).before(AssetEventSystems).run_if(in_state(Fase::Mundo)));
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::indexing_slicing)]
mod pruebas {
    use super::*;

    #[test]
    fn las_imagenes_existen() {
        let datos = std::env::var_os("MU_DATA").map_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../MuMain/src/bin/Data").into(), std::path::PathBuf::from);
        let p = |grupo, numero| Some(mu_red::Puesto { grupo, numero, brillo: 0, excelente: false, antiguo: false });
        let vestidos = [(12, None), (12, p(12, 39)), (16, None), (17, p(12, 40)), (16, p(13, 30)), (24, p(12, 49)), (25, p(12, 50))];
        let telas = vestidos.into_iter().flat_map(|(clase, alas)| de_jugador(&Aspecto { clase, alas, ..Aspecto::default() })).chain([55, 71, 74, 361].into_iter().flat_map(de_monstruo));
        for i in telas.flat_map(|c| c.imagenes).collect::<std::collections::BTreeSet<_>>() {
            let r = datos.join(i);
            assert!([r.clone(), r.with_extension("png"), r.with_extension("jpg")].iter().any(|r| mu_datos::hallar(r).is_some()), "{i}");
        }
    }
}
