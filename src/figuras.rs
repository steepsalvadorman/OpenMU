//! Dibujo de los modelos con esqueleto: personajes, monstruos, armas y alas.
//!
//! Los archivos se leen en segundo plano con el lector propio de `mu-datos` y se comparten entre todos los que los usan.

use crate::ejes::*;
use bevy::{
    asset::RenderAssetUsages,
    camera::primitives::Aabb,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues, skinning::{SkinnedMesh, SkinnedMeshInverseBindposes}},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use mu_datos::{Error, Figura, Textura, figura::Postura, textura::Marcas};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::Arc};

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

    pub fn hueso(&self, i: usize) -> Option<Entity> {
        self.juntas.get(i).copied()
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
}

struct Cruda {
    figura: Figura,
    mallas: Vec<(Mesh, String, Option<PathBuf>, bool)>,
    texturas: Vec<(PathBuf, Textura)>,
    caja: Aabb,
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
}

impl Figuras {
    /// `None` mientras se lee; `Some(None)` si no se pudo leer.
    pub fn pedir(&mut self, archivo: &str) -> Option<Option<Arc<Lista>>> {
        match self.archivos.get(archivo) {
            Some(Estado::Lista(l)) => Some(Some(l.clone())),
            Some(Estado::Falla) => Some(None),
            Some(Estado::Cargando(_)) => None,
            None => {
                let (ruta, indice) = (self.datos.join(archivo), self.indice.clone());
                let tarea = AsyncComputeTaskPool::get().spawn(async move { preparar(&ruta, &indice) });
                self.archivos.insert(archivo.to_owned(), Estado::Cargando(tarea));
                None
            }
        }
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

fn preparar(ruta: &Path, indice: &HashMap<String, Vec<PathBuf>>) -> Result<Cruda, Error> {
    let mut figura = Figura::leer(ruta)?;
    let dir = ruta.parent().unwrap_or(ruta);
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
        if let Some(t) = &textura
            && !texturas.contains_key(t)
            && let Ok(x) = Textura::leer(t)
        {
            texturas.insert(t.clone(), x);
        }
        let malla = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, m.posiciones)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, m.normales)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, m.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(m.huesos))
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, m.pesos)
            .with_inserted_indices(Indices::U32(m.indices));
        mallas.push((malla, nombre, textura, marcas.suma_luz));
    }
    // Las acciones salen bastante de la postura de reposo.
    let (centro, medio) = if minimo.x <= maximo.x { ((minimo + maximo) / 2.0, (maximo - minimo) / 2.0) } else { (Vec3::ZERO, Vec3::splat(100.0)) };
    let medio = medio + Vec3::splat(medio.max_element() * 0.8);
    let caja = Aabb::from_min_max(centro - medio, centro + medio);
    Ok(Cruda { figura, mallas, texturas: texturas.into_iter().collect(), caja })
}

fn terminar(
    mut figuras: ResMut<Figuras>,
    mut mallas: ResMut<Assets<Mesh>>,
    mut imagenes: ResMut<Assets<Image>>,
    mut materiales: ResMut<Assets<StandardMaterial>>,
    mut inversas: ResMut<Assets<SkinnedMeshInverseBindposes>>,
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
                let partes = c.mallas.into_iter().map(|(malla, nombre, textura, suma_luz)| {
                    let mut m = StandardMaterial {
                        base_color_texture: textura.as_ref().and_then(|t| texturas.get(t)).cloned(),
                        // Las texturas con transparencia recortan; las demas son opacas de por si.
                        alpha_mode: match textura.as_ref().and_then(|t| t.extension()) {
                            Some(e) if e.eq_ignore_ascii_case("png") || e.eq_ignore_ascii_case("tga") => AlphaMode::Mask(0.25),
                            _ => AlphaMode::Opaque,
                        },
                        ..crate::mapas::mate()
                    };
                    if suma_luz {
                        crate::mapas::sumar_luz(&mut m);
                    }
                    Parte { malla: mallas.add(malla), material: materiales.add(m), suma_luz, textura: nombre }
                });
                let partes = partes.collect();
                let inversas = inversas.add(SkinnedMeshInverseBindposes::from(
                    c.figura.huesos.iter().map(|h| h.inversa).collect::<Vec<_>>(),
                ));
                Estado::Lista(Arc::new(Lista { figura: c.figura, partes, inversas, caja: c.caja }))
            }
            Err(e) => {
                warn!("{archivo}: {e}");
                Estado::Falla
            }
        };
    }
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
) {
    for e in &cambiados {
        if !pendientes.contains(&e) {
            pendientes.push(e);
        }
    }
    let figuras = figuras.bypass_change_detection();
    pendientes.retain(|&e| {
        let Ok((f, hijos, gesto)) = figurantes.get(e) else { return false };
        // Se piden todos antes de esperar a ninguno.
        let cuerpo = figuras.pedir(&f.esqueleto);
        let piezas: Vec<_> = f.piezas.iter().map(|p| figuras.pedir(p)).collect();
        let (Some(cuerpo), Some(piezas)) = (cuerpo, piezas.into_iter().collect::<Option<Vec<_>>>()) else { return true };
        for h in hijos.into_iter().flatten().filter(|h| montajes.contains(**h)) {
            commands.entity(*h).despawn();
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
                    ChildOf(e),
                ));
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
        commands.entity(e).insert(Huesos {
            fuente: cuerpo,
            juntas,
            accion: gesto.map_or(0, |g| g.accion),
            cuadro: 0.0,
            antes: None,
            resto: 0.0,
        });
        if gesto.is_none() {
            commands.entity(e).insert(Gesto::default());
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
        app.insert_resource(Figuras { datos, indice, archivos: HashMap::new(), texturas: HashMap::new() })
            .add_systems(PreUpdate, terminar)
            .add_systems(PostUpdate, (montar, animar).chain().before(TransformSystems::Propagate));
    }
}

/// Un lugar en los ejes del MU, como lo escribe el original: angulos en grados y desplazamiento.
pub fn lugar(angulos: [f32; 3], en: [f32; 3]) -> Transform {
    Transform { translation: en.into(), rotation: rot_mu(angulos), ..default() }
}
