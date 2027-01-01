//! Dibujo de los modelos con esqueleto: personajes, monstruos, armas y alas.
//!
//! Los archivos se leen en segundo plano con el lector propio de `mu-datos` y se comparten entre todos los que los usan.

use crate::ejes::*;
use bevy::{
    asset::RenderAssetUsages,
    camera::{primitives::Aabb, visibility::{NoAutoAabb, RenderLayers}},
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues, skinning::{SkinnedMesh, SkinnedMeshInverseBindposes}},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use mu_datos::{Error, Figura, Textura, estilos::{Capa, Estilo, Tipo}, figura::Postura, textura::Marcas};
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}, sync::Arc};

/// Lo que tarda en pasar de una accion a otra.
const MEZCLA: f32 = 0.18;

/// Algo que cuelga de un hueso: un arma, unas alas.
#[derive(Clone, PartialEq, Debug)]
pub struct Colgado {
    pub archivo: String,
    pub hueso: usize,
    /// Lugar en los ejes del hueso, que son los del MU.
    pub lugar: Transform,
    pub accion: usize,
    /// Fotogramas por segundo.
    pub velocidad: f32,
}

/// Lo que se quiere ver en una entidad. Al cambiarlo se vuelve a montar.
#[derive(Component, Clone, PartialEq, Debug, Default)]
pub struct Figurante {
    /// El archivo que pone los huesos y las acciones, respecto a la carpeta de datos.
    pub esqueleto: String,
    /// Archivos que solo ponen mallas, que siguen a los huesos por su numero.
    pub piezas: Vec<String>,
    pub colgados: Vec<Colgado>,
    /// Textura, sin extension, de una malla que no se dibuja.
    pub oculta: Option<String>,
    /// Capa propia, para dibujarlo aparte del mapa.
    pub capa: Option<usize>,
}

/// La accion que se reproduce.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub struct Gesto {
    pub accion: usize,
    /// Fotogramas por segundo.
    pub velocidad: f32,
    /// Al llegar al final vuelve a empezar; si no, se queda en el ultimo.
    pub repite: bool,
}

impl Default for Gesto {
    fn default() -> Self {
        Self { accion: 0, velocidad: 6.25, repite: true }
    }
}

/// El esqueleto ya montado.
#[derive(Component)]
pub struct Huesos {
    fuente: Arc<Lista>,
    juntas: Vec<Entity>,
    accion: usize,
    cuadro: f32,
    /// Postura que se abandona y cuanto queda de ella.
    antes: Option<(usize, f32)>,
    resto: f32,
}

impl Huesos {
    /// La accion llego a su ultimo fotograma.
    pub fn termino(&self) -> bool {
        self.fuente.figura.acciones.get(self.accion).is_none_or(|a| self.cuadro >= (a.claves - 1) as f32)
    }

    /// Los fotogramas de una accion.
    pub fn claves(&self, accion: usize) -> f32 {
        self.fuente.figura.acciones.get(accion).map_or(1.0, |a| a.claves as f32)
    }

    /// Repite desde el principio la accion actual, por ejemplo otro golpe igual.
    pub fn reiniciar(&mut self) {
        self.cuadro = 0.0;
    }
}

/// Lo que monta [`Figurante`]: cuelga de la entidad y se cambia entero.
#[derive(Component)]
struct Montaje;

struct Parte {
    malla: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    suma_luz: bool,
    textura: String,
}

/// Un archivo listo para usarse.
pub struct Lista {
    pub figura: Figura,
    partes: Vec<Parte>,
    inversas: Handle<SkinnedMeshInverseBindposes>,
    caja: Aabb,
    /// Las esquinas de su postura de reposo.
    pub limites: (Vec3, Vec3),
}

struct Cruda {
    figura: Figura,
    mallas: Vec<(Mesh, String, Option<PathBuf>, bool, u16)>,
    /// Las imagenes que pone el estilo en lugar de las de las mallas, por capa.
    de_capa: Vec<Option<PathBuf>>,
    estilo: Option<Arc<Estilo>>,
    texturas: Vec<(PathBuf, Textura)>,
    caja: Aabb,
    limites: (Vec3, Vec3),
}

enum Estado {
    Cargando(Task<Result<Cruda, Error>>),
    Lista(Arc<Lista>),
    Falla,
}

#[derive(Resource)]
pub struct Figuras {
    datos: PathBuf,
    /// Todas las imagenes por su nombre en minusculas y sin extension.
    indice: Arc<HashMap<String, Vec<PathBuf>>>,
    archivos: HashMap<String, Estado>,
    texturas: HashMap<PathBuf, Handle<Image>>,
    estilos: HashMap<String, Arc<Estilo>>,
}

/// Materiales cuya luz o textura cambia con el tiempo.
#[derive(Resource, Default)]
struct Vivos(Vec<(Handle<StandardMaterial>, Capa)>);

impl Figuras {
    /// `None` mientras se lee; `Some(None)` si no se pudo leer.
    pub fn pedir(&mut self, archivo: &str) -> Option<Option<Arc<Lista>>> {
        match self.archivos.get(archivo) {
            Some(Estado::Lista(l)) => Some(Some(l.clone())),
            Some(Estado::Falla) => Some(None),
            Some(Estado::Cargando(_)) => None,
            None => {
                let (datos, indice, estilo) = (self.datos.clone(), self.indice.clone(), self.estilos.get(archivo).cloned());
                let nombre = archivo.to_owned();
                let tarea = AsyncComputeTaskPool::get().spawn(async move { preparar(&datos, &nombre, &indice, estilo) });
                self.archivos.insert(archivo.to_owned(), Estado::Cargando(tarea));
                None
            }
        }
    }

    /// Una imagen suelta, compartida con los modelos.
    pub fn textura(&mut self, ruta: &Path, imagenes: &mut Assets<Image>) -> Option<Handle<Image>> {
        if let Some(h) = self.texturas.get(ruta) {
            return Some(h.clone());
        }
        let t = Textura::leer(ruta).inspect_err(|e| warn!("{e}")).ok()?;
        let h = imagenes.add(crate::preparar::imagen(t));
        self.texturas.insert(ruta.to_owned(), h.clone());
        Some(h)
    }

    /// Suelta lo que ya no usa nadie.
    pub fn limpiar(&mut self) {
        self.archivos.retain(|_, e| !matches!(e, Estado::Lista(l) if Arc::strong_count(l) == 1));
        self.texturas.retain(|_, h| matches!(h, Handle::Strong(h) if Arc::strong_count(h) > 1));
    }
}

/// Todas las imagenes de la carpeta de datos, para las texturas que un modelo nombra sin decir donde estan.
fn indice(datos: &Path) -> HashMap<String, Vec<PathBuf>> {
    let mut i: HashMap<String, Vec<PathBuf>> = HashMap::new();
    let mut pila = ["Player", "Item", "Monster", "NPC", "Skill", "Effect", "Object1"].map(|c| datos.join(c)).to_vec();
    pila.reverse();
    while let Some(d) = pila.pop() {
        let Ok(dir) = std::fs::read_dir(&d) else { continue };
        for p in dir.flatten().map(|e| e.path()) {
            if p.is_dir() {
                pila.push(p);
            } else if p.extension().is_some_and(|e| ["jpg", "png", "tga", "bmp"].iter().any(|x| e.eq_ignore_ascii_case(x)))
                && let Some(n) = p.file_stem().and_then(|n| n.to_str())
            {
                i.entry(n.to_lowercase()).or_default().push(p);
            }
        }
    }
    i
}

fn leer_textura(ruta: &PathBuf, texturas: &mut HashMap<PathBuf, Textura>) {
    if !texturas.contains_key(ruta)
        && let Ok(t) = Textura::leer(ruta)
    {
        texturas.insert(ruta.clone(), t);
    }
}

fn preparar(datos: &Path, archivo: &str, indice: &HashMap<String, Vec<PathBuf>>, estilo: Option<Arc<Estilo>>) -> Result<Cruda, Error> {
    let ruta = datos.join(archivo);
    let mut figura = Figura::leer(&ruta)?;
    let dir = ruta.parent().unwrap_or(&ruta);
    let matrices = figura.matrices(None);
    let (mut minimo, mut maximo) = (Vec3::MAX, Vec3::MIN);
    let (mut mallas, mut texturas) = (vec![], HashMap::new());
    for m in std::mem::take(&mut figura.mallas) {
        let marcas = Marcas::de(&m.nombre_textura);
        let nombre = m.nombre_textura.split('.').next().unwrap_or_default().to_owned();
        if marcas.oculta || nombre.eq_ignore_ascii_case("hide") {
            continue;
        }
        for ((p, h), w) in m.posiciones.iter().zip(&m.huesos).zip(&m.pesos) {
            let p: Vec3 = h.iter().zip(w).filter_map(|(h, w)| Some(matrices.get(usize::from(*h))?.transform_point3((*p).into()) * *w)).sum();
            (minimo, maximo) = (minimo.min(p), maximo.max(p));
        }
        let junto = m.textura.map(|t| dir.join(t)).filter(|t| t.is_file());
        let textura = junto.or_else(|| {
            let iguales = indice.get(&nombre.to_lowercase())?;
            iguales.iter().find(|p| p.parent() == Some(dir)).or_else(|| iguales.first()).cloned()
        });
        if let Some(t) = &textura {
            leer_textura(t, &mut texturas);
        }
        let malla = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, m.posiciones)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, m.normales)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, m.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(m.huesos))
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, m.pesos)
            .with_inserted_indices(Indices::U32(m.indices));
        mallas.push((malla, nombre, textura, marcas.suma_luz, m.numero));
    }
    // Las acciones salen bastante de la postura de reposo.
    let (centro, medio) = if minimo.x <= maximo.x { ((minimo + maximo) / 2.0, (maximo - minimo) / 2.0) } else { (Vec3::ZERO, Vec3::splat(100.0)) };
    let limites = (centro - medio, centro + medio);
    let medio = medio + Vec3::splat(medio.max_element() * 0.8);
    let caja = Aabb::from_min_max(centro - medio, centro + medio);
    let de_capa = estilo.iter().flat_map(|e| &e.capas).map(|c| {
        // Un `.tga` puede estar guardado como `.png`.
        let t = datos.join(c.textura.as_ref()?);
        let t = [t.clone(), t.with_extension("png"), t.with_extension("jpg")].into_iter().find(|t| t.is_file())?;
        leer_textura(&t, &mut texturas);
        Some(t)
    });
    let de_capa = de_capa.collect();
    Ok(Cruda { figura, mallas, de_capa, estilo, texturas: texturas.into_iter().collect(), caja, limites })
}

fn terminar(
    mut figuras: ResMut<Figuras>,
    mut mallas: ResMut<Assets<Mesh>>,
    mut imagenes: ResMut<Assets<Image>>,
    mut materiales: ResMut<Assets<StandardMaterial>>,
    mut inversas: ResMut<Assets<SkinnedMeshInverseBindposes>>,
    mut vivos: ResMut<Vivos>,
) {
    // Solo se marca como cambiado si algo termino.
    let Figuras { archivos, texturas, .. } = figuras.bypass_change_detection();
    for (archivo, estado) in archivos.iter_mut() {
        let Estado::Cargando(tarea) = estado else { continue };
        let Some(r) = block_on(poll_once(tarea)) else { continue };
        *estado = match r {
            Ok(c) => {
                for (ruta, t) in c.texturas {
                    texturas.entry(ruta).or_insert_with(|| imagenes.add(crate::preparar::imagen(t)));
                }
                let mut partes = vec![];
                for (malla, nombre, textura, suma_luz, numero) in c.mallas {
                    let malla = mallas.add(malla);
                    let mut parte = |textura: Option<&PathBuf>, suma_luz: bool, capa: Option<&Capa>| {
                        let mut m = StandardMaterial {
                            base_color_texture: textura.and_then(|t| texturas.get(t)).cloned(),
                            // Las texturas con transparencia recortan; las demas son opacas de por si.
                            alpha_mode: match textura.and_then(|t| t.extension()) {
                                Some(e) if e.eq_ignore_ascii_case("png") || e.eq_ignore_ascii_case("tga") => AlphaMode::Mask(0.25),
                                _ => AlphaMode::Opaque,
                            },
                            ..crate::mapas::mate()
                        };
                        if suma_luz {
                            crate::mapas::sumar_luz(&mut m);
                        }
                        if let Some(c) = capa {
                            pintar(&mut m, c, 0.0);
                        }
                        let material = materiales.add(m);
                        if let Some(c) = capa.filter(|c| c.cambia()) {
                            vivos.0.push((material.clone(), c.clone()));
                        }
                        partes.push(Parte { malla: malla.clone(), material, suma_luz, textura: nombre.clone() });
                    };
                    match &c.estilo {
                        None => parte(textura.as_ref(), suma_luz, None),
                        Some(e) => {
                            for (capa, propia) in e.capas.iter().zip(&c.de_capa) {
                                // Los reflejos necesitan su propio sombreador: de momento no se dibujan.
                                if capa.tipo != Tipo::Reflejo && capa.mallas.incluye(numero, &nombre) {
                                    let suma = suma_luz || capa.tipo == Tipo::SoloBrillo || capa.suma_malla(numero, &nombre);
                                    parte(propia.as_ref().or(textura.as_ref()), suma, Some(capa));
                                }
                            }
                        }
                    }
                }
                let inversas = inversas.add(SkinnedMeshInverseBindposes::from(
                    c.figura.huesos.iter().map(|h| h.inversa).collect::<Vec<_>>(),
                ));
                Estado::Lista(Arc::new(Lista { figura: c.figura, partes, inversas, caja: c.caja, limites: c.limites }))
            }
            Err(e) => {
                warn!("{archivo}: {e}");
                Estado::Falla
            }
        };
    }
}

/// La luz, la fuerza y el desplazamiento de una capa en un instante.
fn pintar(m: &mut StandardMaterial, c: &Capa, t: f32) {
    let fuerza = c.opacidad.en(t) * c.fuerza.en(t);
    let [r, g, b] = c.luz.map(|n| (n.en(t) * fuerza).max(0.0));
    m.base_color = Color::srgb(r, g, b);
    m.uv_transform.translation = Vec2::from(c.corre.map(|n| n.en(t)));
}

fn latir(tiempo: Res<Time>, mut vivos: ResMut<Vivos>, mut materiales: ResMut<Assets<StandardMaterial>>) {
    let t = tiempo.elapsed_secs();
    vivos.bypass_change_detection().0.retain(|(h, c)| {
        // Cuando nadie mas lo usa, sobra.
        if matches!(h, Handle::Strong(h) if Arc::strong_count(h) == 1) {
            return false;
        }
        if let Some(mut m) = materiales.get_mut(h) {
            pintar(&mut m, c, t);
        }
        true
    });
}

fn a_transform(p: Postura) -> Transform {
    Transform { translation: p.mover, rotation: p.girar, ..default() }
}

/// Monta los figurantes nuevos o cambiados, cuando todos sus archivos estan leidos.
fn montar(
    mut commands: Commands,
    mut figuras: ResMut<Figuras>,
    mut pendientes: Local<Vec<Entity>>,
    cambiados: Query<Entity, Changed<Figurante>>,
    figurantes: Query<(&Figurante, Option<&Children>, Option<&Gesto>)>,
    montajes: Query<(), With<Montaje>>,
    padres: Query<&ChildOf>,
) {
    // Lo que se desmonta en esta pasada, con todo lo que cuelga de ello.
    let mut sueltos: HashSet<Entity> = HashSet::new();
    for e in &cambiados {
        if !pendientes.contains(&e) {
            pendientes.push(e);
        }
    }
    let figuras = figuras.bypass_change_detection();
    pendientes.retain(|&e| {
        let Ok((f, hijos, gesto)) = figurantes.get(e) else { return false };
        // Un arma cuyo dueno se acaba de volver a montar: ya tiene otra en su lugar.
        if padres.iter_ancestors(e).any(|p| sueltos.contains(&p)) {
            return false;
        }
        // Se piden todos antes de esperar a ninguno.
        let cuerpo = figuras.pedir(&f.esqueleto);
        let piezas: Vec<_> = f.piezas.iter().map(|p| figuras.pedir(p)).collect();
        let (Some(cuerpo), Some(piezas)) = (cuerpo, piezas.into_iter().collect::<Option<Vec<_>>>()) else { return true };
        for h in hijos.into_iter().flatten().filter(|h| montajes.contains(**h)) {
            sueltos.insert(*h);
            commands.entity(*h).try_despawn();
        }
        let Some(cuerpo) = cuerpo else { return false };
        let raiz = commands.spawn((Montaje, Transform::from_matrix(cuerpo.figura.raiz), Visibility::default(), ChildOf(e))).id();
        let mut juntas: Vec<Entity> = Vec::with_capacity(cuerpo.figura.huesos.len());
        for h in &cuerpo.figura.huesos {
            let padre = h.padre.and_then(|p| juntas.get(p)).copied().unwrap_or(raiz);
            juntas.push(commands.spawn((a_transform(h.reposo), Visibility::default(), ChildOf(padre))).id());
        }
        for (i, l) in std::iter::once(Some(&cuerpo)).chain(piezas.iter().map(Option::as_ref)).enumerate() {
            let Some(l) = l else { continue };
            let ultima = juntas.last().copied().unwrap_or(raiz);
            let suyas: Vec<Entity> = (0..l.figura.huesos.len()).map(|i| juntas.get(i).copied().unwrap_or(ultima)).collect();
            for p in &l.partes {
                if i == 0 && f.oculta.as_ref().is_some_and(|o| o.eq_ignore_ascii_case(&p.textura)) {
                    continue;
                }
                let mut m = commands.spawn((
                    Montaje,
                    Mesh3d(p.malla.clone()),
                    MeshMaterial3d(p.material.clone()),
                    SkinnedMesh { inverse_bindposes: l.inversas.clone(), joints: suyas.clone() },
                    l.caja,
                    // Sin esto Bevy la cambia por la de los vertices sin huesos, que queda en otro lugar.
                    NoAutoAabb,
                    ChildOf(e),
                ));
                if let Some(c) = f.capa {
                    m.insert(RenderLayers::layer(c));
                }
                if p.suma_luz {
                    m.insert(NotShadowCaster);
                }
            }
        }
        for c in &f.colgados {
            let Some(hueso) = juntas.get(c.hueso) else { continue };
            // El modelo colgado trae su propio giro a los ejes del motor, que aqui sobra.
            let lugar = c.lugar.with_rotation(c.lugar.rotation * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
            commands.spawn((
                Figurante { esqueleto: c.archivo.clone(), ..default() },
                Gesto { accion: c.accion, velocidad: c.velocidad, repite: true },
                lugar,
                Visibility::default(),
                ChildOf(*hueso),
            ));
        }
        commands.entity(e).try_insert(Huesos {
            fuente: cuerpo,
            juntas,
            accion: gesto.map_or(0, |g| g.accion),
            cuadro: 0.0,
            antes: None,
            resto: 0.0,
        });
        if gesto.is_none() {
            commands.entity(e).try_insert(Gesto::default());
        }
        false
    });
}

fn animar(
    tiempo: Res<Time>,
    mut figuras: Query<(&Gesto, &mut Huesos, &InheritedVisibility)>,
    mut lugares: Query<&mut Transform, (Without<Gesto>, Without<Figurante>)>,
) {
    let dt = tiempo.delta_secs();
    for (g, mut h, visible) in &mut figuras {
        if g.accion != h.accion {
            h.antes = Some((h.accion, h.cuadro));
            h.resto = MEZCLA;
            h.accion = g.accion;
            h.cuadro = 0.0;
        }
        let fuente = h.fuente.clone();
        let Some(a) = fuente.figura.acciones.get(h.accion).or_else(|| fuente.figura.acciones.first()) else { continue };
        let claves = a.claves as f32;
        let quieta = a.claves <= 1 && h.antes.is_none();
        h.cuadro += g.velocidad * dt;
        if g.repite {
            h.cuadro = h.cuadro.rem_euclid(claves);
        } else {
            h.cuadro = h.cuadro.clamp(0.0, claves - 1.0);
        }
        h.resto -= dt;
        if h.resto <= 0.0 {
            h.antes = None;
        }
        if quieta || !visible.get() {
            continue;
        }
        let antes = h.antes.and_then(|(a, c)| Some((fuente.figura.acciones.get(a)?, c, h.resto / MEZCLA)));
        for (i, j) in h.juntas.iter().enumerate() {
            let (Some(mut p), Ok(mut t)) = (a.postura(i, h.cuadro), lugares.get_mut(*j)) else { continue };
            if let Some(v) = antes.and_then(|(a, c, w)| Some(p.mezclar(a.postura(i, c)?, w))) {
                p = v;
            }
            *t = a_transform(p);
        }
    }
}

pub struct FigurasPlugin;

impl Plugin for FigurasPlugin {
    fn build(&self, app: &mut App) {
        let datos = app.world().resource::<crate::Datos>().0.clone();
        let indice = Arc::new(indice(&datos));
        let catalogos = app.world().resource::<crate::actores::Catalogos>();
        let estilos = mu_datos::Estilos::cargar(&datos).unwrap_or_else(|e| {
            error!("{e}");
            mu_datos::Estilos::default()
        });
        let de_monstruos = catalogos.monstruos.con_estilo().filter_map(|(a, n)| Some((a.to_owned(), estilos.de(n, &serde_json::Map::new())?)));
        let de_objetos = catalogos
            .objetos
            .con_estilo()
            .filter_map(|(a, m)| Some((a.to_owned(), estilos.de(m.render_style.as_ref()?, &m.render_style_values)?)));
        let estilos = de_monstruos.chain(de_objetos).map(|(a, e)| (a, Arc::new(e))).collect();
        app.insert_resource(Figuras { datos, indice, archivos: HashMap::new(), texturas: HashMap::new(), estilos })
            .init_resource::<Vivos>()
            .add_systems(PreUpdate, terminar)
            .add_systems(Update, latir)
            .add_systems(PostUpdate, (montar, animar).chain().before(TransformSystems::Propagate));
    }
}

/// Un lugar en los ejes del MU, como lo escribe el original: angulos en grados y desplazamiento.
pub fn lugar(angulos: [f32; 3], en: [f32; 3]) -> Transform {
    Transform { translation: en.into(), rotation: rot_mu(angulos), ..default() }
}
