//! Prepara un mapa entero fuera del hilo principal: lee, decodifica y construye las mallas.
//!
//! El juego sigue dibujando mientras tanto, y al terminar solo queda entregar el resultado a la tarjeta grafica.

use crate::{
    efectos::{self, Esqueleto},
    ejes::{U, pos, rot},
    pasadas,
};
use bevy::{
    asset::RenderAssetUsages,
    camera::primitives::Aabb,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{Extent3d, ShaderType, TextureDimension, TextureFormat},
};
use mu_datos::{
    Error, Mapa, Modelo, Textura,
    catalogo::{Disposicion, Lugar},
    mapa::{CASILLA, LADO, SIN_SUELO, SIN_TEXTURA},
    reglas::{self, Regla},
    textura::Marcas,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

/// El suelo se corta en cuadros de este lado para no dibujar lo que no se ve.
const TROZO: usize = 32;
const AGUA: u8 = 5;
const LAVA: u8 = 11;
/// Ancho de las texturas que guardan animaciones.
const ANCHO_POSES: u32 = 2048;

/// Como se dibuja una parte del suelo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Capa {
    Base,
    Encima,
    /// Con huecos transparentes.
    Recortada,
    /// Los 32 cuadros de agua que Atlans suma sobre el fondo.
    Olas,
    Hierba,
    HierbaLuminosa,
}

pub struct Suelo {
    pub malla: Mesh,
    pub capa: Capa,
    pub textura: usize,
    /// Vueltas por segundo de la textura.
    pub corre: Vec2,
}

/// Lo que el sombreador necesita saber de un objeto; igual que `DatosObjeto` en `objeto_comun.wesl`.
#[derive(Clone, Copy, Debug, Default, Reflect, ShaderType)]
pub struct DatosObjeto {
    /// Cuanto se desplaza la textura.
    pub mueve: Vec2,
    pub fotogramas: u32,
    pub vertices: u32,
    pub velocidad: f32,
    pub por_escala: f32,
    pub reflejo: u32,
    pub ancho: u32,
    /// Lo de `Regla::brillo`.
    pub brillo: Vec3,
    /// La luz propia y de que clase es (`Hecha::luz`).
    pub color: Vec4,
}

pub struct Pieza {
    pub malla: Mesh,
    pub caja: Aabb,
    pub textura: Option<usize>,
    pub suma_luz: bool,
    pub recorte: bool,
    pub datos: DatosObjeto,
    pub poses: Option<Image>,
    /// Se quita cuando el heroe entra en la casa.
    pub tejado: bool,
    /// Lo opaca que es.
    pub alfa: f32,
    /// Otra pasada opaca de una malla ya dibujada: solo se ve por sus huecos.
    pub debajo: bool,
    /// Si su aspecto cambia con el tiempo: que modelo, en que pasada y que malla.
    pub late: Option<(usize, usize, u16)>,
}

pub struct Preparado {
    pub mapa: Mapa,
    pub texturas: Vec<Image>,
    pub suelo: Vec<Suelo>,
    pub olas: Vec<usize>,
    pub piezas: Vec<Pieza>,
    /// Pieza y lugar de cada ejemplar.
    pub ejemplares: Vec<(usize, Transform)>,
    pub luces: Vec<[f32; 4]>,
    /// Lo que vale el alfa entero de esa imagen.
    pub alto: f32,
    /// Los esqueletos de los objetos cuyos efectos salen de un hueso.
    pub esqueletos: HashMap<u8, Arc<Esqueleto>>,
    /// Los modelos cuyo aspecto cambia con el tiempo.
    pub vivos: Vec<pasadas::Modelo>,
    pub avisos: Vec<String>,
}

/// Aplica `f` a cada elemento repartiendo el trabajo entre los nucleos. El resultado conserva el orden.
fn en_paralelo<T: Sync, R: Send>(xs: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let hilos = std::thread::available_parallelism().map_or(4, usize::from).saturating_sub(1).clamp(1, 12);
    let siguiente = AtomicUsize::new(0);
    let trabajar = || {
        let mut hechos = vec![];
        while let Some((i, x)) = Some(siguiente.fetch_add(1, Ordering::Relaxed)).and_then(|i| Some((i, xs.get(i)?))) {
            hechos.push((i, f(x)));
        }
        hechos
    };
    let mut todos: Vec<(usize, R)> = std::thread::scope(|s| {
        let tareas: Vec<_> = (0..hilos.min(xs.len())).map(|_| s.spawn(trabajar)).collect();
        tareas.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect()
    });
    todos.sort_unstable_by_key(|(i, _)| *i);
    todos.into_iter().map(|(_, r)| r).collect()
}

/// Las imagenes que usa el mapa, cada archivo una sola vez.
#[derive(Default)]
struct Imagenes {
    rutas: Vec<PathBuf>,
    numero: HashMap<PathBuf, usize>,
}

impl Imagenes {
    fn pedir(&mut self, ruta: PathBuf) -> usize {
        *self.numero.entry(ruta).or_insert_with_key(|r| {
            self.rutas.push(r.clone());
            self.rutas.len() - 1
        })
    }
}

pub fn buscar(dir: &Path, nombre: &str, extensiones: &[&str]) -> Option<PathBuf> {
    extensiones.iter().find_map(|e| mu_datos::hallar(&dir.join(format!("{nombre}.{e}"))))
}

/// El archivo de una textura de suelo, y si tiene huecos transparentes.
fn textura_suelo(datos: &Path, l: &Lugar, t: u8) -> Option<(PathBuf, bool)> {
    const COMUNES: [&str; 14] = [
        "TileGrass01", "TileGrass02", "TileGround01", "TileGround02", "TileGround03", "TileWater01", "TileWood01",
        "TileRock01", "TileRock02", "TileRock03", "TileRock04", "TileRock05", "TileRock06", "TileRock07",
    ];
    let dir = datos.join(format!("World{}", l.carpeta));
    let recortada = match (l.carpeta, t) {
        (52, 2) => Some("AlphaTileGround01"),
        (40, 3) => Some("AlphaTileGround02"),
        (47, 4) => Some("AlphaTileGround03"),
        (70..=75, 10) | (81 | 82, 12) => Some("AlphaTile01"),
        _ if l.disposicion == Disposicion::AlphaTileFirst && t == 14 => Some("AlphaTile01"),
        _ => None,
    };
    if let Some(n) = recortada {
        return Some((buscar(&dir, n, &["png", "tga"])?, true));
    }
    if matches!(l.carpeta, 64 | 67) && t == LAVA {
        return Some((buscar(&datos.join("Object64"), "song_lava1", &["jpg"])?, false));
    }
    if let Some(n) = COMUNES.get(usize::from(t)) {
        return Some((buscar(&dir, n, &["jpg", "png"])?, false));
    }
    let primera = if l.disposicion == Disposicion::Classic { 14 } else { 15 };
    let i = (t - primera).checked_add(1).filter(|&i| i <= l.ext_tiles)?;
    Some((buscar(&dir, &format!("ExtTile{i:02}"), &["jpg", "png"])?, false))
}

/// La textura de hierba de una casilla, y si suma luz.
fn textura_hierba(datos: &Path, l: &Lugar, t: u8) -> Option<(PathBuf, bool)> {
    // Atlans, los castillos y el segundo mapa submarino no llevan hierba.
    if t > 2 || matches!(l.carpeta, 8 | 12 | 19 | 31 | 68) {
        return None;
    }
    let dir = datos.join(format!("World{}", l.carpeta));
    if matches!(l.carpeta, 64 | 67) && t == 0 {
        return Some((buscar(&dir, "TileGrass01_R", &["jpg"])?, true));
    }
    Some((buscar(&dir, &format!("TileGrass0{}", t + 1), &["png", "tga"])?, false))
}

#[derive(Default)]
struct Malla {
    pos: Vec<Vec3>,
    normal: Vec<Vec3>,
    uv: Vec<[f32; 2]>,
    color: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Malla {
    fn cuadro(&mut self, pos: [Vec3; 4], normal: [Vec3; 4], uv: [[f32; 2]; 4], color: [[f32; 4]; 4]) {
        // Un mapa entero tiene 65.536 casillas: cabe de sobra en 32 bits.
        let i = self.pos.len() as u32;
        self.pos.extend(pos);
        self.normal.extend(normal);
        self.uv.extend(uv);
        self.color.extend(color);
        self.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }

    fn lista(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normal)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.color)
            .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// Vueltas por segundo del agua de cada mapa.
fn corriente(carpeta: u16, t: u8) -> Vec2 {
    match (carpeta, t) {
        (64 | 67, LAVA) => Vec2::new(0.05, 0.0),
        (9, AGUA) => Vec2::new(0.025, 0.0),
        (31, AGUA) => Vec2::new(-0.05, 0.0),
        (43, AGUA) => Vec2::new(0.02, 0.0),
        (_, AGUA) => Vec2::new(0.05, 0.0),
        _ => Vec2::ZERO,
    }
}

fn suelo(mapa: &Mapa, l: &Lugar, datos: &Path, imagenes: &mut Imagenes) -> (Vec<Suelo>, Vec<usize>) {
    let mut archivos: HashMap<u8, Option<(usize, bool, f32)>> = HashMap::new();
    let mut hierbas: HashMap<u8, Option<(usize, bool, f32)>> = HashMap::new();
    let lado = |r: &Path| image::image_dimensions(r).unwrap_or((256, 64));
    let submarino = matches!(l.carpeta, 8 | 68);
    let olas: Vec<usize> = (0..32)
        .filter(|_| submarino)
        .filter_map(|i| buscar(&datos.join("Object8"), &format!("wt{i:02}"), &["jpg"]))
        .map(|r| imagenes.pedir(r))
        .collect();

    let normal = |x: usize, y: usize| {
        let h = |x: usize, y: usize| mapa.esquina(x.min(LADO - 1), y.min(LADO - 1));
        let dx = h(x + 1, y) - h(x.saturating_sub(1), y);
        let dy = h(x, y + 1) - h(x, y.saturating_sub(1));
        Vec3::new(-dx, 2.0 * CASILLA, dy).normalize()
    };
    let luz = |(x, y): (usize, usize), alfa: f32| {
        // La luz la pone el sombreador: aqui solo cuenta lo que tapa.
        let _ = (x, y);
        [1.0, 1.0, 1.0, alfa]
    };

    let mut hechos = vec![];
    for ty in (0..LADO).step_by(TROZO) {
        for tx in (0..LADO).step_by(TROZO) {
            // Por textura, capa y si corre.
            let mut mallas: BTreeMap<(usize, Capa, bool), (Malla, u8)> = BTreeMap::new();
            for y in ty..(ty + TROZO).min(LADO - 1) {
                for x in tx..(tx + TROZO).min(LADO - 1) {
                    if mapa.atributo(x as i32, y as i32) & SIN_SUELO != 0 {
                        continue;
                    }
                    let e = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)];
                    let [e0, _, e2, _] = e;
                    let p = e.map(|(x, y)| pos(x as f32 * CASILLA, y as f32 * CASILLA, mapa.esquina(x, y)));
                    let [p0, _, p2, _] = p;
                    let n = e.map(|(x, y)| normal(x, y));
                    let alfa = e.map(|(x, y)| mapa.mezcla(x, y));
                    let uv = |paso: f32| e.map(|(x, y)| [x as f32 * paso, y as f32 * paso]);
                    let mut archivo = |t: u8| {
                        *archivos.entry(t).or_insert_with(|| {
                            let (ruta, recortada) = textura_suelo(datos, l, t)?;
                            let paso = 64.0 / lado(&ruta).0.max(1) as f32;
                            Some((imagenes.pedir(ruta), recortada, paso))
                        })
                    };
                    let tapada = alfa.iter().all(|&a| a >= 1.0);
                    let algo = alfa.iter().any(|&a| a > 0.0);
                    let (primera, sobre) = (mapa.capa1(x, y), mapa.capa2(x, y));
                    let base = if tapada { sobre } else { primera };
                    let corre = !tapada && corriente(l.carpeta, base) != Vec2::ZERO;
                    if let Some((i, recortada, paso)) = archivo(base) {
                        let capa = if recortada { Capa::Recortada } else { Capa::Base };
                        let m = mallas.entry((i, capa, corre)).or_insert_with(|| (Malla::default(), base));
                        m.0.cuadro(p, n, uv(paso), e.map(|c| luz(c, 1.0)));
                    }
                    if algo && submarino && sobre == AGUA {
                        if let Some(&i) = olas.first() {
                            let m = mallas.entry((i, Capa::Olas, false)).or_default();
                            m.0.cuadro(p, n, uv(0.25), alfa.map(|a| [a, a, a, 1.0]));
                        }
                    } else if algo && !tapada && sobre != SIN_TEXTURA
                        && let Some((i, _, paso)) = archivo(sobre)
                    {
                        let m = mallas.entry((i, Capa::Encima, corre && sobre == AGUA)).or_insert_with(|| (Malla::default(), sobre));
                        let [a0, a1, a2, a3] = alfa;
                        let [c0, c1, c2, c3] = e;
                        m.0.cuadro(p, n, uv(paso), [luz(c0, a0), luz(c1, a1), luz(c2, a2), luz(c3, a3)]);
                    }
                    if algo {
                        continue;
                    }
                    let mata = *hierbas.entry(primera).or_insert_with(|| {
                        let (ruta, suma) = textura_hierba(datos, l, primera)?;
                        let alto = lado(&ruta).1 as f32 * 2.0 * U;
                        Some((imagenes.pedir(ruta), suma, alto))
                    });
                    if let Some((i, suma, alto)) = mata {
                        // Como el original: una lamina en la diagonal de la casilla, algo inclinada.
                        let arriba = Vec3::new(-0.5, alto, 0.0);
                        let u = x as f32 * 0.25 + ((y * 7919) % 4) as f32 * 0.25;
                        let capa = if suma { Capa::HierbaLuminosa } else { Capa::Hierba };
                        let (c0, c2) = (luz(e0, 1.0), luz(e2, 1.0));
                        mallas.entry((i, capa, false)).or_default().0.cuadro(
                            [p0 + arriba, p2 + arriba, p2, p0],
                            [Vec3::Y; 4],
                            [[u, 0.0], [u + 0.25, 0.0], [u + 0.25, 1.0], [u, 1.0]],
                            [c0, c2, c2, c0],
                        );
                    }
                }
            }
            hechos.extend(mallas.into_iter().map(|((textura, capa, corre), (malla, t))| Suelo {
                malla: malla.lista(),
                capa,
                textura,
                corre: if corre { corriente(l.carpeta, t) } else { Vec2::ZERO },
            }));
        }
    }
    (hechos, olas)
}

/// Los modelos de Lorencia tienen nombre propio: primer numero de tipo, archivo y cuantos hay seguidos.
const LORENCIA: &[(u8, &str, u8)] = &[
    (0, "Tree", 13), (20, "Grass", 8), (30, "Stone", 5), (40, "StoneStatue", 3), (43, "SteelStatue", 1),
    (44, "Tomb", 3), (50, "FireLight", 2), (52, "Bonfire", 1), (55, "DoungeonGate", 1), (56, "MerchantAnimal", 2),
    (58, "TreasureDrum", 1), (59, "TreasureChest", 1), (60, "Ship", 1), (65, "SteelWall", 3), (68, "SteelDoor", 1),
    (69, "StoneWall", 6), (75, "StoneMuWall", 4), (80, "Bridge", 1), (81, "Fence", 4), (85, "BridgeStone", 1),
    (90, "StreetLight", 1), (91, "Cannon", 3), (95, "Curtain", 1), (96, "Sign", 2), (98, "Carriage", 4),
    (102, "Straw", 2), (105, "Waterspout", 1), (106, "Well", 4), (110, "Hanging", 1), (111, "Stair", 1),
    (115, "House", 5), (120, "Tent", 1), (121, "HouseWall", 6), (127, "HouseEtc", 3), (130, "Light", 3),
    (133, "PoseBox", 1), (140, "Furniture", 7), (150, "Candle", 1), (151, "Beer", 3),
];

fn archivo_modelo(carpeta: u16, tipo: u8) -> String {
    let propio = LORENCIA.iter().filter(|_| carpeta == 1).find(|(b, _, n)| (*b..b + n).contains(&tipo));
    match propio {
        Some((b, nombre, _)) => format!("{nombre}{:02}.glb", tipo - b + 1),
        None => format!("Object{:02}.glb", u16::from(tipo) + 1),
    }
}

/// La imagen de una malla. Si no esta junto al modelo, el original usa la del mismo nombre que ya tenga leida: la de un objeto.
fn textura_objeto(dir: &Path, junto: Option<&str>, nombre: &str) -> Option<PathBuf> {
    let suya = junto.map(|t| dir.join(t));
    if suya.as_deref().and_then(mu_datos::hallar).is_some() {
        return suya;
    }
    let (datos, nombre) = (dir.parent()?, nombre.split('.').next().filter(|n| !n.is_empty())?);
    ["Item", "NPC"].iter().find_map(|d| buscar(&datos.join(d), nombre, &["jpg", "png"])).or(suya)
}

/// Cuantos fotogramas pasan por segundo: los arboles grandes de Lorencia se mueven mas despacio.
fn velocidad(carpeta: u16, tipo: u8, r: &Regla) -> f32 {
    25.0 * if carpeta == 1 && tipo <= 1 { 0.4 } else { r.velocidad.unwrap_or(0.16) }
}

/// Los instantes en que se mira un modelo para saber si cambia con el tiempo.
const INSTANTES: [f32; 4] = [0.0, 0.37, 1.3, 3.1];

/// Convierte un modelo en piezas listas, sin las que no se dibujan: una por malla y pasada. Si alguna cambia con el
/// tiempo, devuelve tambien con que calcularlo; `cual` sera su numero.
fn piezas(m: Modelo, l: &Lugar, mundo: u16, tipo: u8, r: &Regla, (datos, dir): (&Path, &Path), imagenes: &mut Imagenes, cual: usize) -> (Vec<Pieza>, Option<pasadas::Modelo>) {
    let arbol = l.carpeta == 1 && tipo <= 1;
    let velocidad = velocidad(l.carpeta, tipo, r);
    let fotogramas = if velocidad > 0.0 { m.fotogramas } else { 1 };
    let mallas = m.piezas.iter().map(|p| pasadas::Malla {
        numero: p.numero_malla,
        textura: p.numero_textura,
        nombre: p.nombre_textura.split('.').next().unwrap_or_default().to_owned(),
        marcas: Marcas::de(&p.nombre_textura),
    });
    let mut modelo = pasadas::Modelo::nuevo(mundo, tipo, r, mallas.collect());
    let momentos = INSTANTES.map(|t| modelo.pasadas(t));
    let [ahora, despues @ ..] = &momentos;
    let mut hechas = vec![];
    for p in m.piezas {
        let Some(malla) = modelo.mallas().iter().find(|m| m.numero == p.numero_malla) else { continue };
        let n = p.posiciones.len();
        let (minimo, maximo) = (Vec3::from(p.minimo), Vec3::from(p.maximo));
        let suya = textura_objeto(dir, p.textura.as_deref(), &p.nombre_textura);
        let animada = fotogramas > 1 && !p.poses.is_empty();
        let mut geometria = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p.posiciones)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, p.normales)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, p.uv)
            // El sombreador pone aqui la luz del suelo.
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0_f32; 4]; n])
            .with_inserted_indices(Indices::U32(p.indices));
        if animada {
            // El numero de vertice, para encontrar su posicion en cada fotograma.
            let ids: Vec<[f32; 2]> = (0..n).map(|i| [i as f32, 0.0]).collect();
            geometria.insert_attribute(Mesh::ATTRIBUTE_UV_1, ids);
        }
        let ancho = ANCHO_POSES.min(u32::try_from(p.poses.len()).unwrap_or(ANCHO_POSES)).max(1);
        let mut ya = false;
        for (i, pasada) in ahora.iter().enumerate() {
            // Lo que resta aun no se dibuja en los objetos.
            let Some(h) = pasadas::resolver(pasada, malla).filter(|h| !h.resta) else { continue };
            let debajo = ya && !h.suma && h.alfa >= 0.99;
            ya |= !h.suma;
            let late = despues.iter().any(|d| d.get(i).and_then(|d| pasadas::resolver(d, malla)) != Some(h));
            let textura = match h.imagen {
                pasadas::Imagen::Suya => suya.clone(),
                pasadas::Imagen::Archivo(a) => mu_datos::hallar(&datos.join(a)),
                pasadas::Imagen::Otra(t) => mu_datos::guiones::guiones().textura(mundo, t).and_then(|(a, _)| {
                    let a = datos.join(a.replace('*', &l.carpeta.to_string()));
                    [a.clone(), a.with_extension("png"), a.with_extension("jpg")].iter().find_map(|a| mu_datos::hallar(a))
                }),
            };
            let recorte = match h.imagen {
                pasadas::Imagen::Suya => p.recorte,
                _ => textura.as_ref().and_then(|t| t.extension()).is_some_and(|e| !e.eq_ignore_ascii_case("jpg")),
            };
            let mut datos_objeto = DatosObjeto {
                fotogramas: if animada { fotogramas } else { 1 },
                vertices: u32::try_from(n).unwrap_or_default(),
                velocidad,
                por_escala: f32::from(u8::from(arbol)),
                ancho,
                // Solo tiembla asi lo que suma luz sin ser un reflejo.
                brillo: r.brillo.filter(|b| b[2] == 0.0 && h.suma && h.reflejo == 0).map_or(Vec3::new(1.0, 1.0, 0.0), Vec3::from),
                ..default()
            };
            h.poner(&mut datos_objeto);
            hechas.push(Pieza {
                malla: geometria.clone(),
                caja: Aabb::from_min_max(minimo, maximo),
                textura: textura.map(|t| imagenes.pedir(t)),
                suma_luz: h.suma,
                recorte: recorte || h.alfa < 0.99,
                datos: datos_objeto,
                poses: animada.then(|| imagen_poses(&p.poses, ancho)),
                tejado: matches!((l.carpeta, tipo), (1, 125 | 126) | (3, 81 | 82 | 96 | 98 | 99)),
                alfa: h.alfa,
                debajo,
                late: late.then_some((cual, i, p.numero_malla)),
            });
        }
    }
    let late = hechas.iter().any(|p| p.late.is_some());
    (hechas, late.then_some(modelo))
}

fn imagen_poses(poses: &[[u32; 4]], ancho: u32) -> Image {
    let filas = poses.len().div_ceil(ancho as usize);
    let mut datos: Vec<u8> = Vec::with_capacity(filas * ancho as usize * 16);
    datos.extend(poses.iter().flatten().flat_map(|v| v.to_le_bytes()));
    datos.resize(filas * ancho as usize * 16, 0);
    let tamano = Extent3d { width: ancho, height: u32::try_from(filas).unwrap_or(1), depth_or_array_layers: 1 };
    Image::new(tamano, TextureDimension::D2, datos, TextureFormat::Rgba32Uint, RenderAssetUsages::RENDER_WORLD)
}

pub fn imagen(t: Textura) -> Image {
    con_formato(t, TextureFormat::Rgba8UnormSrgb)
}

/// Una textura del mundo: sus colores se usan como estan guardados, sin corregir.
pub fn lamina(t: Textura) -> Image {
    con_formato(t, TextureFormat::Rgba8Unorm)
}

fn con_formato(t: Textura, formato: TextureFormat) -> Image {
    let tamano = Extent3d { width: t.ancho, height: t.alto, depth_or_array_layers: 1 };
    let mut i = Image::new_uninit(tamano, TextureDimension::D2, formato, RenderAssetUsages::RENDER_WORLD);
    i.texture_descriptor.mip_level_count = t.niveles;
    i.data = Some(t.datos);
    i.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    i
}

/// Una textura gris de un pixel, para lo que no se pudo leer.
fn gris() -> Image {
    lamina(Textura { ancho: 1, alto: 1, niveles: 1, datos: vec![128, 128, 128, 255] })
}

/// La luz pintada de una esquina, que baja en las cuestas que no miran al sol (`CreateStaticLightCell`).
fn luz_de(mapa: &Mapa, x: usize, y: usize) -> [f32; 3] {
    let e = |x: usize, y: usize| Vec3::new(x as f32 * CASILLA, y as f32 * CASILLA, mapa.esquina(x.min(LADO - 1), y.min(LADO - 1)));
    let (v4, v1, v2, v3) = (e(x, y), e(x + 1, y), e(x + 1, y + 1), e(x, y + 1));
    // Las dos caras de la casilla, en los ejes del MU y sin volver a dejar en uno su suma.
    let cara = |a: Vec3, b: Vec3, c: Vec3| (b - a).cross(c - a).normalize_or_zero();
    let normal = cara(v1, v2, v3) + cara(v3, v4, v1);
    let cuanto = (normal.dot(Vec3::new(0.5, -0.5, 0.5)) + 0.5).clamp(0.0, 1.0);
    mapa.luz(x, y).map(|c| f32::from(c) / 255.0 * cuanto)
}

/// La luz de cada esquina y, en el cuarto numero, su altura en partes de la mayor; y lo que vale esa, en unidades del motor.
fn luces(mapa: &Mapa) -> (Vec<[f32; 4]>, f32) {
    let puntos = || (0..LADO).flat_map(|y| (0..LADO).map(move |x| (x, y)));
    let alto = puntos().map(|(x, y)| mapa.esquina(x, y)).fold(1.0, f32::max);
    let datos = puntos().map(|(x, y)| {
        let [r, g, b] = luz_de(mapa, x, y);
        [r, g, b, (mapa.esquina(x, y) / alto).clamp(0.0, 1.0)]
    });
    (datos.collect(), alto * U)
}

/// Las luces como las guarda la imagen. No se recortan: varias juntas pasan de uno, y el tope se pone al sombrear.
pub fn en_medios(luces: &[[f32; 4]]) -> Vec<u8> {
    luces.iter().flatten().flat_map(|v| half::f16::from_f32(*v).to_le_bytes()).collect()
}

/// La imagen que leen los sombreadores.
pub fn imagen_luz(luces: &[[f32; 4]]) -> Image {
    let lado = LADO as u32;
    let tamano = Extent3d { width: lado, height: lado, depth_or_array_layers: 1 };
    let mut i = Image::new(tamano, TextureDimension::D2, en_medios(luces), TextureFormat::Rgba16Float, RenderAssetUsages::RENDER_WORLD);
    i.sampler = ImageSampler::linear();
    i
}

/// Lee y prepara el mapa de un lugar.
pub fn preparar(datos: &Path, l: &Lugar) -> Result<Preparado, Error> {
    let mapa = Mapa::cargar(datos, l.carpeta, l.tipos_objeto)?;
    let mut avisos = mapa.avisos.clone();
    let mut imagenes = Imagenes::default();
    // En Icaro se vuela sobre las nubes: sus archivos traen un suelo que el original no dibuja.
    let (suelo, olas) = if l.carpeta == 11 { default() } else { suelo(&mapa, l, datos, &mut imagenes) };

    let dir = datos.join(format!("Object{}", l.carpeta));
    let mundo = efectos::mundo_de(&l.mapas);
    let tipos: Vec<(u8, Regla)> = mapa
        .objetos
        .iter()
        .map(|o| o.tipo)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|t| {
            let mut r = reglas::de(l.carpeta, t);
            r.oculto |= mu_datos::guiones::guiones().se_esconde(mundo, t);
            (t, r)
        })
        .collect();
    let modelos = en_paralelo(&tipos, |(t, r)| {
        (!r.oculto).then(|| Modelo::leer(&dir.join(archivo_modelo(l.carpeta, *t))))
    });
    let (mut listas, mut vivos): (Vec<Pieza>, Vec<pasadas::Modelo>) = (vec![], vec![]);
    let mut por_tipo: HashMap<u8, (Regla, std::ops::Range<usize>)> = HashMap::new();
    for ((t, r), m) in tipos.into_iter().zip(modelos) {
        let inicio = listas.len();
        match m {
            Some(Ok(m)) => {
                let (suyas, late) = piezas(m, l, mundo, t, &r, (datos, &dir), &mut imagenes, vivos.len());
                listas.extend(suyas);
                vivos.extend(late);
            }
            // El original tampoco dibuja los tipos sin modelo.
            Some(Err(Error::Falta(_))) | None => {}
            Some(Err(e)) => avisos.push(e.to_string()),
        }
        por_tipo.insert(t, (r, inicio..listas.len()));
    }

    let esqueletos = por_tipo.iter().filter(|(t, _)| efectos::con_huesos(mundo, **t));
    let esqueletos = esqueletos.filter_map(|(t, (r, _))| Some((*t, Arc::new(efectos::esqueleto(&dir.join(archivo_modelo(l.carpeta, *t)), velocidad(l.carpeta, *t, r))?)))).collect();
    let mut ejemplares = vec![];
    for o in &mapa.objetos {
        let Some((_, rango)) = por_tipo.get(&o.tipo) else { continue };
        let [x, y, z] = o.pos;
        let lugar = Transform { translation: pos(x, y, z), rotation: rot(o.angulo), scale: Vec3::splat(o.escala * U) };
        ejemplares.extend(rango.clone().map(|p| (p, lugar)));
    }

    let texturas = en_paralelo(&imagenes.rutas, |r| Textura::leer(r).map(lamina).map_err(|e| e.to_string()))
        .into_iter()
        .map(|t| t.unwrap_or_else(|e| { avisos.push(e); gris() }))
        .collect();
    let (luces, alto) = luces(&mapa);
    Ok(Preparado { mapa, texturas, suelo, olas, piezas: listas, ejemplares, luces, alto, esqueletos, vivos, avisos })
}
