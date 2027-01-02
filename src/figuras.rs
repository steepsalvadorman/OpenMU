//! Dibujo de los modelos con esqueleto: personajes, monstruos, armas y alas.
//!
//! Los archivos se leen en segundo plano con el lector propio de `mu-datos` y se comparten entre todos los que los usan.

use crate::ejes::*;
use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    camera::{primitives::Aabb, visibility::{NoAutoAabb, NoFrustumCulling, RenderLayers, VisibilitySystems}},
    light::NotShadowCaster,
    mesh::{Indices, MeshTag, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexAttributeValues, skinning::{SkinnedMesh, SkinnedMeshInverseBindposes}},
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError},
    shader::{ShaderRef, load_shader_library},
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use mu_datos::{Error, Figura, Textura, brillo::{Encima, Lustre}, estilos::{Capa, Destello, Donde, Estilo, Luz, Malla, Mallas, Numero, Tipo}, figura::Postura, guiones::guiones, textura::Marcas};
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}, sync::Arc};

/// Lo que tarda en pasar de una accion a otra.
const MEZCLA: f32 = 0.18;

/// Algo que cuelga de un hueso: un arma, unas alas.
#[derive(Clone, PartialEq, Debug)]
pub struct Colgado {
    pub archivo: String,
    pub hueso: usize,
    /// El papel o el nombre del hueso en el modelo, que manda sobre su numero.
    pub papel: Option<String>,
    /// Un giro antes de colocarlo, que solo cuenta si el lugar lo aplasta.
    pub dentro: Quat,
    /// Lugar en los ejes del hueso, que son los del MU.
    pub lugar: Transform,
    pub accion: usize,
    /// Fotogramas por segundo.
    pub velocidad: f32,
    pub lustre: Option<Lustre>,
    /// Si es un arma que va en una mano, cual.
    pub mano: Option<usize>,
}

/// La imagen que se mueve sobre la malla segun hacia donde mira: reflejos y brillos por nivel.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
struct Reflejo {
    #[uniform(100)]
    datos: DatosReflejo,
}

#[derive(ShaderType, Reflect, Debug, Clone)]
struct DatosReflejo {
    modo: u32,
    recorta: u32,
}

type MaterialReflejo = ExtendedMaterial<StandardMaterial, Reflejo>;

impl MaterialExtension for Reflejo {
    fn fragment_shader() -> ShaderRef {
        "embedded://mu_rust/reflejo.wesl".into()
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

/// Un cuerpo con la luz del suelo encima.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
#[bind_group_data(Tapa)]
pub struct Iluminado {
    /// Lo que vale entera la altura que lleva la imagen, y como cuenta la luz: 0 la del suelo segun hacia donde mira cada
    /// punto, 1 la del suelo sin mas, 2 blanca segun hacia donde mira y 3 blanca.
    #[uniform(100)]
    datos: Vec2,
    #[texture(101)]
    #[sampler(102)]
    suelo: Handle<Image>,
    /// Deja ver lo de detras, pero no lo que el mismo tapa.
    tapa: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tapa(bool);

impl From<&Iluminado> for Tapa {
    fn from(i: &Iluminado) -> Self {
        Self(i.tapa)
    }
}

impl Iluminado {
    /// Para lo que recibe la luz del suelo tal cual, mire hacia donde mire.
    pub fn plano(suelo: &Handle<Image>, alto: f32) -> Self {
        Self { datos: Vec2::new(alto, 1.0), suelo: suelo.clone(), tapa: false }
    }
}

pub type MaterialCuerpo = ExtendedMaterial<StandardMaterial, Iluminado>;

impl MaterialExtension for Iluminado {
    fn fragment_shader() -> ShaderRef {
        "embedded://mu_rust/cuerpo.wesl".into()
    }
    fn specialize(_: &MaterialExtensionPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, clave: MaterialExtensionKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        crate::mapas::mezclar_recortes(d, clave.mesh_key);
        if let Some(z) = d.depth_stencil.as_mut().filter(|_| clave.bind_group_data.0) {
            z.depth_write_enabled = Some(true);
        }
        Ok(())
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

/// La sombra plana de un cuerpo.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
struct Tumbada {
    #[uniform(100)]
    datos: Vec2,
    #[texture(101, visibility(vertex))]
    #[sampler(102, visibility(vertex))]
    suelo: Handle<Image>,
}

type MaterialSombra = ExtendedMaterial<StandardMaterial, Tumbada>;

impl MaterialExtension for Tumbada {
    fn vertex_shader() -> ShaderRef {
        "embedded://mu_rust/sombra.wesl".into()
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

/// Lo que es solo la sombra de otra cosa.
#[derive(Component)]
pub struct EnElSuelo;

/// La sombra, igual para todos.
#[derive(Resource)]
struct Negra(Handle<MaterialSombra>);

/// Al llegar a un mapa, los cuerpos que ya estaban cogen su luz.
fn alumbrar(luz: Res<crate::mapas::LuzSuelo>, mut cuerpos: ResMut<Assets<MaterialCuerpo>>, mut sombras: ResMut<Assets<MaterialSombra>>, mut negra: ResMut<Negra>) {
    for (_, m) in cuerpos.iter_mut() {
        (m.extension.suelo, m.extension.datos.x) = (luz.imagen.clone(), luz.alto);
    }
    let base = StandardMaterial { base_color: Color::BLACK, depth_bias: 5.0, ..crate::mapas::mate() };
    negra.0 = sombras.add(MaterialSombra { base, extension: Tumbada { datos: Vec2::new(luz.alto, 0.0), suelo: luz.imagen.clone() } });
}

/// El numero de `RENDER_CHROME` de un movimiento, y la imagen que usa si la capa no da otra.
fn modo(movimiento: Option<&str>) -> (u32, &'static str) {
    match movimiento {
        Some("fastSweep") => (2, "Effect/Chrome02.jpg"),
        Some("followsLight") => (3, "Effect/Chrome02.jpg"),
        Some("swirl") => (4, "Effect/Chrome02.jpg"),
        Some("strongSwirl") => (5, "Effect/Chrome02.jpg"),
        Some("stripes") => (6, "Effect/Chrome06.jpg"),
        Some("verySlowDrift") => (7, "Effect/Chrome07.jpg"),
        Some("oilSheen") => (8, "Effect/Chrome01.jpg"),
        Some("stillShine") => (9, "Effect/Shiny01.jpg"),
        _ => (1, "Effect/Chrome01.jpg"),
    }
}

/// La sombra que deja una figura en el suelo.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Sombra {
    #[default]
    Cuerpo,
    Entera,
    Ninguna,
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
    /// El brillo del esqueleto, si es un objeto, y el de cada pieza.
    pub lustre: Option<Lustre>,
    pub lustres: Vec<Option<Lustre>>,
    pub sombra: Sombra,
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

/// Un cuerpo que no se dibuja como siempre.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Velo {
    /// Aparece o se va poco a poco, con todo lo que lleva y su luz de siempre.
    Niebla(f32),
    /// Deja ver lo de detras, con toda su luz y sin los brillos de su nivel.
    Alfa(f32),
    /// Solo suma su luz a lo de detras.
    Suma(f32),
}

impl Velo {
    /// Como lo lee `cuerpo.wesl`.
    fn tinte(self) -> u32 {
        let (v, marca) = match self {
            Self::Niebla(v) => (v, 5 << 24),
            Self::Alfa(v) => (v, 1 << 26),
            Self::Suma(v) => (v, 3 << 26),
        };
        (v.clamp(0.0, 1.0) * 255.0) as u32 | marca
    }
}

/// El material que tenia una malla antes de ponerle un velo.
#[derive(Component)]
struct Debajo(Handle<MaterialCuerpo>);

/// Cambia los materiales de quien lleva un velo, tambien los de lo que se monta despues, y los devuelve al quitarselo.
fn velar(
    mut commands: Commands,
    velados: Query<(Entity, &Velo)>,
    mut quitados: RemovedComponents<Velo>,
    hijos: Query<&Children>,
    mut mallas: Query<(&MeshMaterial3d<MaterialCuerpo>, Option<&Debajo>, Option<&mut MeshTag>)>,
    mut reflejos: Query<(&mut Visibility, Option<&mut MeshTag>), (With<MeshMaterial3d<MaterialReflejo>>, Without<MeshMaterial3d<MaterialCuerpo>>)>,
    mut sombras: Query<&mut Visibility, (With<EnElSuelo>, Without<MeshMaterial3d<MaterialReflejo>>)>,
    mut cuerpos: ResMut<Assets<MaterialCuerpo>>,
    mut hechos: Local<HashMap<(AssetId<MaterialCuerpo>, u8), Handle<MaterialCuerpo>>>,
) {
    for (e, velo) in &velados {
        let (clase, t) = (match velo { Velo::Niebla(_) => 0, Velo::Alfa(_) => 1, Velo::Suma(_) => 2 }, velo.tinte());
        // La niebla cubre tambien lo que cuelga de el.
        let suyos: Vec<Entity> = if clase == 0 { hijos.iter_descendants(e).collect() } else { hijos.get(e).into_iter().flatten().copied().collect() };
        for h in suyos {
            if let Ok((mut v, tinte)) = reflejos.get_mut(h) {
                if clase != 0 {
                    v.set_if_neq(Visibility::Hidden);
                } else if let Some(mut viejo) = tinte {
                    viejo.set_if_neq(MeshTag::new(t));
                } else {
                    commands.entity(h).try_insert(MeshTag::new(t));
                }
                continue;
            }
            if let (Ok(mut v), Velo::Niebla(a)) = (sombras.get_mut(h), velo) {
                v.set_if_neq(if *a < 0.5 { Visibility::Hidden } else { Visibility::Inherited });
                continue;
            }
            let Ok((material, debajo, tinte)) = mallas.get_mut(h) else { continue };
            if debajo.is_some() {
                if let Some(mut viejo) = tinte {
                    viejo.set_if_neq(MeshTag::new(t));
                }
                continue;
            }
            let clave = (material.0.id(), clase);
            if !hechos.contains_key(&clave) {
                let Some(mut m) = cuerpos.get(&material.0).cloned() else { continue };
                // Lo que ya sumaba luz sigue sumandola.
                let suma = clase == 2 || m.base.alpha_mode == AlphaMode::Add;
                m.base.alpha_mode = if suma { AlphaMode::Add } else { AlphaMode::Blend };
                m.extension.tapa = !suma;
                if clase != 0 {
                    m.base.base_color = Color::WHITE;
                    m.extension.datos.y = 3.0;
                }
                al_final(&mut m.base);
                hechos.insert(clave, cuerpos.add(m));
            }
            let Some(nuevo) = hechos.get(&clave) else { continue };
            commands.entity(h).try_insert((Debajo(material.0.clone()), MeshMaterial3d(nuevo.clone()), MeshTag::new(t)));
        }
    }
    for e in quitados.read().filter(|e| !velados.contains(*e)) {
        for h in hijos.iter_descendants(e) {
            if let Ok((mut v, tinte)) = reflejos.get_mut(h) {
                v.set_if_neq(Visibility::Inherited);
                if let Some(mut t) = tinte {
                    t.set_if_neq(MeshTag::new(0));
                }
            }
            if let Ok(mut v) = sombras.get_mut(h) {
                v.set_if_neq(Visibility::Inherited);
            }
            if let Ok((_, Some(Debajo(m)), _)) = mallas.get(h) {
                commands.entity(h).try_insert((MeshMaterial3d(m.clone()), MeshTag::new(0))).try_remove::<Debajo>();
            }
        }
    }
    // Los materiales de antes pueden haberse soltado.
    hechos.retain(|(viejo, _), _| cuerpos.contains(*viejo));
}

/// El esqueleto ya montado.
#[derive(Component)]
pub struct Huesos {
    /// A quien pertenecen.
    cuerpo: Entity,
    fuente: Arc<Lista>,
    juntas: Vec<Entity>,
    accion: usize,
    cuadro: f32,
    /// Postura que se abandona y cuanto queda de ella.
    antes: Option<(usize, f32)>,
    resto: f32,
}

impl Huesos {
    /// Donde estaria cada hueso en otro fotograma de la misma accion, respecto a su dueno.
    pub fn en_pose(&self, cuadro: f32) -> (Entity, Vec<Mat4>) {
        (self.cuerpo, self.fuente.figura.esqueleto(Some((self.accion, cuadro.max(0.0)))))
    }

    pub fn junta(&self, n: usize) -> Option<Entity> {
        self.juntas.get(n).copied()
    }

    pub fn cuantas(&self) -> usize {
        self.juntas.len()
    }

    pub fn union(&self, papel: &str) -> Option<usize> {
        self.fuente.figura.union(papel)
    }

    pub fn llamada(&self, nombre: &str) -> Option<usize> {
        self.fuente.figura.huesos.iter().position(|h| h.nombre.eq_ignore_ascii_case(nombre))
    }

    pub fn cuadro(&self) -> f32 {
        self.cuadro
    }

    /// El fotograma de una accion que puede estar a punto de empezar.
    pub fn cuadro_de(&self, accion: usize) -> f32 {
        if self.accion == accion { self.cuadro } else { 0.0 }
    }

    /// Lo pone en un fotograma de su accion.
    pub fn poner(&mut self, cuadro: f32) {
        self.cuadro = cuadro;
    }

    /// Los fotogramas de su accion.
    pub fn claves(&self) -> usize {
        self.claves_de(self.accion)
    }

    pub fn claves_de(&self, accion: usize) -> usize {
        self.fuente.figura.acciones.get(accion).map_or(0, |a| a.claves)
    }

    /// La accion llego a su ultimo fotograma.
    pub fn termino(&self) -> bool {
        self.fuente.figura.acciones.get(self.accion).is_none_or(|a| self.cuadro >= (a.claves - 1) as f32)
    }

    /// Repite desde el principio la accion actual, por ejemplo otro golpe igual.
    pub fn reiniciar(&mut self) {
        self.cuadro = 0.0;
    }
}

/// Un destello: mira a la camara y su tamano late.
#[derive(Component, Clone)]
pub struct Chispa {
    escala: Numero,
    giro: Numero,
    /// Lado de su imagen, en unidades del MU.
    lado: Vec2,
    /// De una figura que se dibuja aparte del mapa, en unidades del MU.
    aparte: bool,
}

impl Chispa {
}

/// Despues de mover los huesos: cada destello se queda en su sitio, de cara a la camara y con su tamano.
fn mirar(tiempo: Res<Time>, camara: Query<&GlobalTransform, (With<crate::camara::CamaraMapa>, Without<Chispa>)>, mut chispas: Query<(&Chispa, &mut GlobalTransform)>) {
    let t = tiempo.elapsed_secs();
    let giro = camara.single().map_or(Quat::IDENTITY, GlobalTransform::rotation);
    for (c, mut g) in &mut chispas {
        let (giro, unidad) = if c.aparte { (Quat::IDENTITY, 1.0) } else { (giro, U) };
        *g = Transform {
            translation: g.translation(),
            rotation: giro * Quat::from_rotation_z(c.giro.en(t).to_radians()),
            scale: (c.lado * (c.escala.en(t) * unidad).abs()).max(Vec2::splat(1e-4)).extend(1.0),
        }
        .into();
    }
}

/// Lo que monta [`Figurante`]: cuelga de la entidad y se cambia entero.
#[derive(Component)]
struct Montaje;

/// Cuelga de un cuerpo: las armas, las alas y los adornos.
#[derive(Component)]
pub struct Colgante {
    /// De quien.
    pub dueno: Entity,
    /// Su modelo, como lo numera el original.
    pub tipo: i32,
    /// Si va en una mano, cual, en que hueso y de que nivel es.
    pub mano: Option<(usize, usize, u8)>,
}

#[derive(Clone)]
enum Materia {
    Cuerpo(Handle<MaterialCuerpo>),
    Reflejo(Handle<MaterialReflejo>),
}

impl Materia {
    fn poner(&self, e: &mut EntityCommands) {
        match self {
            Self::Cuerpo(h) => e.insert(MeshMaterial3d(h.clone())),
            Self::Reflejo(h) => e.insert(MeshMaterial3d(h.clone())),
        };
    }
}

#[derive(Clone)]
struct Parte {
    malla: Handle<Mesh>,
    material: Materia,
    /// Es una malla del archivo, y no una capa puesta encima.
    propia: bool,
    textura: String,
    /// Sigue la luz del cuerpo: no es una capa con luz propia.
    del_cuerpo: bool,
}

/// Una malla del archivo, para ponerle capas encima.
struct Base {
    malla: Handle<Mesh>,
    nombre: String,
    numero: u16,
    textura: Option<Handle<Image>>,
    sin_brillo: bool,
}

/// Donde se crean los materiales.
struct Taller<'a> {
    reflejos: &'a mut Assets<MaterialReflejo>,
    cuerpos: &'a mut Assets<MaterialCuerpo>,
    luz: Option<&'a crate::mapas::LuzSuelo>,
    /// Lo que cuelga de un cuerpo lleva la luz del suelo sin mas.
    plana: bool,
    vivos: &'a mut Vivos,
}

/// Lo que se mezcla se dibuja despues del suelo y de los objetos del mapa; lo macizo, solo por delante.
fn al_final(m: &mut StandardMaterial) {
    m.cull_mode = crate::mapas::caras(m.alpha_mode);
    if !matches!(m.alpha_mode, AlphaMode::Opaque | AlphaMode::Mask(_)) {
        m.depth_bias = 1000.0;
    }
}

impl Taller<'_> {
    /// Un material que quita luz en vez de sumarla.
    fn oscura(&mut self, mut m: StandardMaterial, capa: &Capa) -> Materia {
        pintar(&mut m, capa, 0.0);
        m.alpha_mode = AlphaMode::Multiply;
        al_final(&mut m);
        let material = Materia::Reflejo(self.reflejos.add(ExtendedMaterial { base: m, extension: Reflejo { datos: DatosReflejo { modo: 10, recorta: 0 } } }));
        self.vivos.0.push((material.clone(), capa.clone()));
        material
    }

    /// La malla que suma luz de un monstruo: lleva la del suelo, mire hacia donde mire.
    fn iluminada(&mut self, mut m: StandardMaterial, capa: Option<&Capa>) -> Materia {
        al_final(&mut m);
        if let Some(c) = capa {
            pintar(&mut m, c, 0.0);
        }
        let (suelo, alto) = self.luz.map_or((Handle::default(), 1.0), |l| (l.imagen.clone(), l.alto));
        let material = Materia::Cuerpo(self.cuerpos.add(ExtendedMaterial { base: m, extension: Iluminado { datos: Vec2::new(alto, 1.0), suelo, tapa: false } }));
        if let Some(c) = capa.filter(|c| c.cambia()) {
            self.vivos.0.push((material.clone(), c.clone()));
        }
        material
    }

    fn capa(&mut self, mut m: StandardMaterial, capa: Option<&Capa>) -> Materia {
        al_final(&mut m);
        if let Some(c) = capa {
            pintar(&mut m, c, 0.0);
        }
        let material = match capa.filter(|c| c.tipo == Tipo::Reflejo) {
            Some(c) => {
                let (modo, _) = modo(c.movimiento.as_deref());
                // El original repite `Chrome01` y las imagenes propias; las demas acaban en su borde.
                let recorta = u32::from(c.textura.is_none() && !matches!(modo, 1 | 8));
                Materia::Reflejo(self.reflejos.add(ExtendedMaterial { base: m, extension: Reflejo { datos: DatosReflejo { modo, recorta } } }))
            }
            None => {
                let (suelo, alto) = self.luz.map_or((Handle::default(), 1.0), |l| (l.imagen.clone(), l.alto));
                // La malla que brilla no mira hacia donde esta vuelta; la que solo se suma, si.
                let brilla = m.alpha_mode == AlphaMode::Add && capa.is_none_or(|c| !c.suma || c.brilla != Mallas::Ninguna);
                let modo = match capa.map_or(Luz::Suelo, |c| c.de_donde) {
                    Luz::Suelo => f32::from(u8::from(self.plana || brilla)),
                    Luz::Propia => 2.0,
                    Luz::Llana => 3.0,
                };
                Materia::Cuerpo(self.cuerpos.add(ExtendedMaterial { base: m, extension: Iluminado { datos: Vec2::new(alto, modo), suelo, tapa: false } }))
            }
        };
        if let Some(c) = capa.filter(|c| c.cambia()) {
            self.vivos.0.push((material.clone(), c.clone()));
        }
        material
    }
}

/// Un reflejo de estos siempre se suma a lo de debajo.
fn suma_siempre(c: &Capa) -> bool {
    c.tipo == Tipo::SoloBrillo || (c.tipo == Tipo::Reflejo && matches!(modo(c.movimiento.as_deref()).0, 3 | 4 | 5 | 7))
}

/// Un archivo listo para usarse.
pub struct Lista {
    pub figura: Figura,
    partes: Arc<Vec<Parte>>,
    bases: Vec<Base>,
    inversas: Handle<SkinnedMeshInverseBindposes>,
    /// Las mismas con cada hueso hinchado, para el borde del que se senala.
    hinchadas: [Handle<SkinnedMeshInverseBindposes>; 4],
    caja: Aabb,
}

struct Cruda {
    figura: Figura,
    mallas: Vec<(Mesh, String, Option<PathBuf>, Marcas, u16)>,
    /// Las imagenes que pone el estilo en lugar de las de las mallas, por capa.
    de_capa: Vec<Option<PathBuf>>,
    estilo: Option<Arc<Estilo>>,
    /// Las mallas que suman luz por quien las lleva, y cuanta.
    brilla: Option<(Mallas, f32)>,
    texturas: Vec<(PathBuf, Textura)>,
    caja: Aabb,
}

enum Estado {
    Cargando(Task<Result<Cruda, Error>>),
    Lista(Arc<Lista>),
    Falla,
}

/// Un archivo que alguien dibuja a su manera: los monstruos que comparten modelo.
struct Variante {
    archivo: String,
    estilo: Option<Arc<Estilo>>,
    brilla: Option<Mallas>,
    brillo: f32,
    /// La imagen que lleva en lugar de la suya.
    piel: Option<String>,
}

/// El archivo de una figura, sin lo que la distingue de otras que lo comparten.
fn archivo_de(figura: &str) -> &str {
    figura.split('#').next().unwrap_or(figura)
}

#[derive(Resource)]
pub struct Figuras {
    datos: PathBuf,
    variantes: HashMap<String, Variante>,
    /// Todas las imagenes por su nombre en minusculas y sin extension.
    indice: Arc<HashMap<String, Vec<PathBuf>>>,
    archivos: HashMap<String, Estado>,
    texturas: HashMap<PathBuf, Handle<Image>>,
    /// Las de la interfaz, que no van con los colores del mundo.
    dibujos: HashMap<PathBuf, Handle<Image>>,
    estilos: HashMap<String, Arc<Estilo>>,
    /// Las luces que lleva cada archivo sobre sus huesos.
    destellos: HashMap<String, Arc<Vec<Destello>>>,
    /// El cuadrado de todos los destellos, y el material de cada uno.
    cuadrado: Option<Handle<Mesh>>,
    luces: HashMap<(String, usize), Materia>,
    /// Las partes de cada archivo con cada brillo.
    con_brillo: HashMap<(String, Lustre), Arc<Vec<Parte>>>,
}

/// Materiales cuya luz o textura cambia con el tiempo.
#[derive(Resource, Default)]
struct Vivos(Vec<(Materia, Capa)>);

impl Figuras {
    /// `None` mientras se lee; `Some(None)` si no se pudo leer.
    pub fn pedir(&mut self, archivo: &str) -> Option<Option<Arc<Lista>>> {
        match self.archivos.get(archivo) {
            Some(Estado::Lista(l)) => Some(Some(l.clone())),
            Some(Estado::Falla) => Some(None),
            Some(Estado::Cargando(_)) => None,
            None => {
                let (datos, indice) = (self.datos.clone(), self.indice.clone());
                let propia = self.variantes.get(archivo);
                let estilo = propia.map_or_else(|| self.estilos.get(archivo).cloned(), |v| v.estilo.clone());
                let piel = propia.and_then(|v| v.piel.clone());
                let brilla = propia.and_then(|v| Some((v.brilla.clone()?, v.brillo)));
                let nombre = propia.map_or(archivo, |v| &v.archivo).to_owned();
                let tarea = AsyncComputeTaskPool::get().spawn(async move { preparar(&datos, &nombre, &indice, estilo, piel.as_deref()).map(|c| Cruda { brilla, ..c }) });
                self.archivos.insert(archivo.to_owned(), Estado::Cargando(tarea));
                None
            }
        }
    }

    /// Una imagen de la interfaz.
    pub fn textura(&mut self, ruta: &Path, imagenes: &mut Assets<Image>) -> Option<Handle<Image>> {
        pedir_imagen(&mut self.dibujos, ruta, imagenes, crate::preparar::imagen)
    }

    /// Una imagen del mundo.
    pub fn lamina(&mut self, ruta: &Path, imagenes: &mut Assets<Image>) -> Option<Handle<Image>> {
        pedir_imagen(&mut self.texturas, ruta, imagenes, crate::preparar::lamina)
    }

    /// El cuadrado que comparten todas las luces.
    pub fn cuadrado(&mut self, mallas: &mut Assets<Mesh>) -> Handle<Mesh> {
        self.cuadrado.get_or_insert_with(|| mallas.add(Rectangle::new(1.0, 1.0))).clone()
    }

    /// Lo que hace falta para encender cada destello de un archivo: donde van, su componente y su dibujo.
    fn encender(&mut self, archivo: &str, imagenes: &mut Assets<Image>, mallas: &mut Assets<Mesh>, taller: &mut Taller) -> Vec<(Vec<Donde>, Chispa, Handle<Mesh>, Materia)> {
        let Some(l) = self.destellos.get(archivo).cloned() else { return vec![] };
        let malla = self.cuadrado(mallas);
        let uno = |(i, d): (usize, &Destello)| {
            let clave = (archivo.to_owned(), i);
            let material = match self.luces.get(&clave) {
                Some(m) => m.clone(),
                None => {
                    let imagen = self.lamina(&self.datos.join(&d.imagen), imagenes)?;
                    let mut m = StandardMaterial { base_color_texture: Some(imagen), ..crate::mapas::mate() };
                    crate::mapas::sumar_luz(&mut m);
                    let capa = Capa { suma: true, luz: d.color, ..Capa::simple(Tipo::Textura) };
                    let h = if d.oscurece { taller.oscura(m, &capa) } else { taller.capa(m, Some(&capa)) };
                    self.luces.insert(clave, h.clone());
                    h
                }
            };
            // Su imagen da el tamano.
            let lado = mu_datos::hallar(&self.datos.join(&d.imagen)).and_then(|r| image::image_dimensions(r).ok()).map_or(Vec2::splat(64.0), |(w, h)| Vec2::new(w as f32, h as f32));
            Some((d.donde.clone(), Chispa { escala: d.escala, giro: d.giro, lado, aparte: false }, malla.clone(), material))
        };
        l.iter().enumerate().filter_map(uno).collect()
    }

    /// Las partes de un archivo con el brillo de un objeto encima.
    fn brillar(&mut self, archivo: &str, l: &Lista, lustre: Lustre, encima: &Encima, imagenes: &mut Assets<Image>, taller: &mut Taller) -> Arc<Vec<Parte>> {
        let clave = (archivo.to_owned(), lustre);
        if let Some(p) = self.con_brillo.get(&clave) {
            return p.clone();
        }
        let cuerpo = Capa { luz: encima.cuerpo, ..Capa::simple(Tipo::Textura) };
        let mut partes: Vec<Parte> = l
            .partes
            .iter()
            .map(|p| match &p.material {
                Materia::Cuerpo(h) if p.del_cuerpo => {
                    let material = taller.cuerpos.get(h).map(|m| m.base.clone()).map(|m| taller.capa(m, Some(&cuerpo)));
                    Parte { material: material.unwrap_or_else(|| p.material.clone()), ..p.clone() }
                }
                _ => p.clone(),
            })
            .collect();
        for c in &encima.capas {
            let reflejo = c.tipo == Tipo::Reflejo;
            let imagen = reflejo.then(|| self.datos.join(modo(c.movimiento.as_deref()).1)).and_then(|r| self.lamina(&r, imagenes));
            for b in l.bases.iter().filter(|b| !(reflejo && b.sin_brillo) && c.mallas.incluye(b.numero, &b.nombre)) {
                let mut m = StandardMaterial { base_color_texture: if reflejo { imagen.clone() } else { b.textura.clone() }, ..crate::mapas::mate() };
                crate::mapas::sumar_luz(&mut m);
                let material = taller.capa(m, Some(c));
                partes.push(Parte { malla: b.malla.clone(), material, propia: false, textura: b.nombre.clone(), del_cuerpo: false });
            }
        }
        let partes = Arc::new(partes);
        self.con_brillo.insert(clave, partes.clone());
        partes
    }

    /// Suelta lo que ya no usa nadie.
    pub fn limpiar(&mut self) {
        self.archivos.retain(|_, e| !matches!(e, Estado::Lista(l) if Arc::strong_count(l) == 1));
        let Self { archivos, con_brillo, .. } = self;
        con_brillo.retain(|(a, _), _| archivos.contains_key(a));
        for t in [&mut self.texturas, &mut self.dibujos] {
            t.retain(|_, h| matches!(h, Handle::Strong(h) if Arc::strong_count(h) > 1));
        }
    }
}

fn pedir_imagen(hechas: &mut HashMap<PathBuf, Handle<Image>>, ruta: &Path, imagenes: &mut Assets<Image>, hacer: fn(Textura) -> Image) -> Option<Handle<Image>> {
    if let Some(h) = hechas.get(ruta) {
        return Some(h.clone());
    }
    let t = Textura::leer(ruta).inspect_err(|e| warn!("{e}")).ok()?;
    let h = imagenes.add(hacer(t));
    hechas.insert(ruta.to_owned(), h.clone());
    Some(h)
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

fn preparar(datos: &Path, archivo: &str, indice: &HashMap<String, Vec<PathBuf>>, estilo: Option<Arc<Estilo>>, piel: Option<&str>) -> Result<Cruda, Error> {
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
        let junto = piel.filter(|_| m.numero == 0).map(str::to_owned).or(m.textura).and_then(|t| mu_datos::hallar(&dir.join(t)));
        // Algunos modelos no dicen su ruta: suele estar a su lado.
        let junto = junto.or_else(|| ["jpg", "png"].iter().find_map(|e| mu_datos::hallar(&dir.join(format!("{nombre}.{e}")))));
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
        mallas.push((malla, if m.material.is_empty() { nombre } else { m.material }, textura, marcas, m.numero));
    }
    // Las acciones salen bastante de la postura de reposo.
    let (centro, medio) = if minimo.x <= maximo.x { ((minimo + maximo) / 2.0, (maximo - minimo) / 2.0) } else { (Vec3::ZERO, Vec3::splat(100.0)) };
    let medio = medio + Vec3::splat(medio.max_element() * 0.8);
    let caja = Aabb::from_min_max(centro - medio, centro + medio);
    let de_capa = estilo.iter().flat_map(|e| &e.capas).map(|c| {
        // Un `.tga` puede estar guardado como `.png`.
        let propia = c.textura.as_deref().or_else(|| (c.tipo == Tipo::Reflejo).then(|| modo(c.movimiento.as_deref()).1));
        let t = datos.join(propia?);
        let t = [t.clone(), t.with_extension("png"), t.with_extension("jpg")].iter().find_map(|t| mu_datos::hallar(t))?;
        leer_textura(&t, &mut texturas);
        Some(t)
    });
    let de_capa = de_capa.collect();
    Ok(Cruda { figura, mallas, de_capa, estilo, brilla: None, texturas: texturas.into_iter().collect(), caja })
}

fn terminar(
    mut figuras: ResMut<Figuras>,
    mut mallas: ResMut<Assets<Mesh>>,
    mut imagenes: ResMut<Assets<Image>>,
    mut inversas: ResMut<Assets<SkinnedMeshInverseBindposes>>,
    mut vivos: ResMut<Vivos>,
    mut reflejos: ResMut<Assets<MaterialReflejo>>,
    mut cuerpos: ResMut<Assets<MaterialCuerpo>>,
    luz: Option<Res<crate::mapas::LuzSuelo>>,
) {
    // Solo se marca como cambiado si algo termino.
    let Figuras { archivos, texturas, .. } = figuras.bypass_change_detection();
    for (archivo, estado) in archivos.iter_mut() {
        let Estado::Cargando(tarea) = estado else { continue };
        let Some(r) = block_on(poll_once(tarea)) else { continue };
        *estado = match r {
            Ok(c) => {
                for (ruta, t) in c.texturas {
                    texturas.entry(ruta).or_insert_with(|| imagenes.add(crate::preparar::lamina(t)));
                }
                let (mut partes, mut bases) = (vec![], vec![]);
                let mut taller = Taller { reflejos: &mut reflejos, cuerpos: &mut cuerpos, luz: luz.as_deref(), plana: archivo.starts_with("Item/"), vivos: &mut vivos };
                for (malla, nombre, textura, marcas, numero) in c.mallas {
                    let suya = c.brilla.as_ref().filter(|(m, _)| m.incluye(numero, &nombre)).map(|(_, cuanto)| *cuanto);
                    let suma_luz = marcas.suma_luz || suya.is_some();
                    let malla = mallas.add(malla);
                    let mut parte = |textura: Option<&PathBuf>, suma_luz: bool, capa: Option<&Capa>| {
                        let mut m = StandardMaterial {
                            base_color_texture: textura.and_then(|t| texturas.get(t)).cloned(),
                            // Si dos mallas coinciden, se ve la ultima.
                            depth_bias: f32::from(numero),
                            // Las texturas con transparencia recortan; las demas son opacas de por si.
                            alpha_mode: match textura.and_then(|t| t.extension()) {
                                Some(e) if e.eq_ignore_ascii_case("png") || e.eq_ignore_ascii_case("tga") => AlphaMode::Mask(0.25),
                                _ => AlphaMode::Opaque,
                            },
                            ..crate::mapas::mate()
                        };
                        if suma_luz {
                            crate::mapas::sumar_luz(&mut m);
                            m.base_color = Color::linear_rgb(suya.unwrap_or(1.0), suya.unwrap_or(1.0), suya.unwrap_or(1.0));
                        }
                        let material = if suya.is_some() && capa.is_none_or(|c| c.tipo != Tipo::Reflejo) { taller.iluminada(m, capa) } else { taller.capa(m, capa) };
                        partes.push(Parte { malla: malla.clone(), material, propia: true, textura: nombre.clone(), del_cuerpo: capa.is_none() && !suma_luz });
                    };
                    match &c.estilo {
                        None => parte(textura.as_ref(), suma_luz, None),
                        Some(e) => {
                            for (capa, propia) in e.capas.iter().zip(&c.de_capa) {
                                if !(capa.tipo == Tipo::Reflejo && marcas.sin_brillo) && capa.mallas.incluye(numero, &nombre) {
                                    let suma = suma_luz || suma_siempre(capa) || capa.suma_malla(numero, &nombre);
                                    parte(propia.as_ref().or(textura.as_ref()), suma, Some(capa));
                                }
                            }
                        }
                    }
                    let textura = textura.as_ref().and_then(|t| texturas.get(t)).cloned();
                    bases.push(Base { malla, nombre, numero, textura, sin_brillo: marcas.sin_brillo });
                }
                let mut con = |escala: f32| inversas.add(SkinnedMeshInverseBindposes::from(c.figura.huesos.iter().map(|h| Mat4::from_scale(Vec3::splat(escala)) * h.inversa).collect::<Vec<_>>()));
                let (hinchadas, inversas) = (HINCHADAS.map(&mut con), con(1.0));
                Estado::Lista(Arc::new(Lista { figura: c.figura, partes: Arc::new(partes), bases, inversas, hinchadas, caja: c.caja }))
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
    m.base_color = Color::linear_rgb(r, g, b);
    m.uv_transform.translation = Vec2::from(c.corre.map(|n| n.en(t)));
}

/// Cada cambio vuelve a subir el material a la tarjeta: con treinta por segundo el brillo ya se ve continuo.
fn latir(tiempo: Res<Time>, mut ultimo: Local<f32>, mut vivos: ResMut<Vivos>, mut reflejos: ResMut<Assets<MaterialReflejo>>, mut cuerpos: ResMut<Assets<MaterialCuerpo>>) {
    fn sobra<T: Asset>(h: &Handle<T>) -> bool {
        matches!(h, Handle::Strong(h) if Arc::strong_count(h) == 1)
    }
    let t = tiempo.elapsed_secs();
    if t - *ultimo < 1.0 / 30.0 {
        return;
    }
    *ultimo = t;
    vivos.bypass_change_detection().0.retain(|(h, c)| {
        // Cuando nadie mas lo usa, sobra.
        match h {
            Materia::Cuerpo(h) if !sobra(h) => {
                if let Some(mut m) = cuerpos.get_mut(h) {
                    pintar(&mut m.base, c, t);
                }
            }
            Materia::Reflejo(h) if !sobra(h) => {
                if let Some(mut m) = reflejos.get_mut(h) {
                    pintar(&mut m.base, c, t);
                }
            }
            _ => return false,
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
    catalogos: Res<crate::actores::Catalogos>,
    mut imagenes: ResMut<Assets<Image>>,
    mut mallas: ResMut<Assets<Mesh>>,
    (mut reflejos, mut cuerpos, mut vivos): (ResMut<Assets<MaterialReflejo>>, ResMut<Assets<MaterialCuerpo>>, ResMut<Vivos>),
    (luz, negra): (Option<Res<crate::mapas::LuzSuelo>>, Res<Negra>),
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
        let luces = figuras.encender(archivo_de(&f.esqueleto), &mut imagenes, &mut mallas, &mut Taller { reflejos: &mut reflejos, cuerpos: &mut cuerpos, luz: luz.as_deref(), plana: false, vivos: &mut vivos });
        // Las luces son del que lo lleva puesto: los iconos no las tienen.
        for (donde, chispa, malla, material) in luces.into_iter().filter(|_| f.capa.is_none()) {
            for d in donde {
                let hueso = match &d {
                    Donde::Origen => Some(raiz),
                    Donde::Numero(n) => juntas.get(*n).copied(),
                    Donde::Nombre(n) => cuerpo.figura.huesos.iter().position(|h| h.nombre.eq_ignore_ascii_case(n)).and_then(|i| juntas.get(i)).copied(),
                };
                let Some(hueso) = hueso else { continue };
                let mut e = commands.spawn((chispa.clone(), Mesh3d(malla.clone()), NotShadowCaster, ChildOf(hueso)));
                material.poner(&mut e);
            }
        }
        // Algunos objetos esconden una malla, segun su nivel.
        let oculta = f.oculta.as_deref().or_else(|| catalogos.objetos.oculta(f.lustre?));
        for (i, l) in std::iter::once(Some(&cuerpo)).chain(piezas.iter().map(Option::as_ref)).enumerate() {
            let Some(l) = l else { continue };
            let ultima = juntas.last().copied().unwrap_or(raiz);
            let suyas: Vec<Entity> = (0..l.figura.huesos.len()).map(|i| juntas.get(i).copied().unwrap_or(ultima)).collect();
            let (archivo, lustre) = match i.checked_sub(1) {
                None => (Some(&f.esqueleto), f.lustre),
                Some(i) => (f.piezas.get(i), f.lustres.get(i).copied().flatten()),
            };
            let encima = lustre.and_then(|l| Some((archivo?, l, catalogos.objetos.encima(l)?)));
            let partes = encima.map_or_else(
                || l.partes.clone(),
                |(archivo, lustre, encima)| {
                    let mut taller = Taller { reflejos: &mut reflejos, cuerpos: &mut cuerpos, luz: luz.as_deref(), plana: archivo.starts_with("Item/"), vivos: &mut vivos };
                    figuras.brillar(archivo, l, lustre, &encima, &mut imagenes, &mut taller)
                },
            );
            for p in partes.iter() {
                if i == 0 && oculta.is_some_and(|o| o.eq_ignore_ascii_case(&p.textura)) {
                    continue;
                }
                let mut m = commands.spawn((
                    Montaje,
                    Mesh3d(p.malla.clone()),
                    SkinnedMesh { inverse_bindposes: l.inversas.clone(), joints: suyas.clone() },
                    l.caja,
                    // Sin esto Bevy la cambia por la de los vertices sin huesos, que queda en otro lugar.
                    NoAutoAabb,
                    ChildOf(e),
                ));
                p.material.poner(&mut m);
                if let Some(c) = f.capa {
                    m.insert(RenderLayers::layer(c));
                }
                m.insert(NotShadowCaster);
                if f.capa.is_none() && matches!(p.material, Materia::Cuerpo(_)) {
                    m.insert(Hinchable(l.hinchadas.clone()));
                }
                // Las alas dan sombra enteras; de un cuerpo, lo que solo suma luz no la da. Las armas y los iconos, tampoco.
                let sombra = match f.sombra {
                    Sombra::Ninguna => false,
                    Sombra::Cuerpo => matches!(p.material, Materia::Cuerpo(_)),
                    Sombra::Entera => p.propia,
                };
                if f.capa.is_none() && sombra {
                    commands.spawn((
                        Montaje,
                        EnElSuelo,
                        Mesh3d(p.malla.clone()),
                        MeshMaterial3d(negra.0.clone()),
                        SkinnedMesh { inverse_bindposes: l.inversas.clone(), joints: suyas.clone() },
                        l.caja,
                        NoAutoAabb,
                        NoFrustumCulling,
                        NotShadowCaster,
                        ChildOf(e),
                    ));
                }
            }
        }
        for c in &f.colgados {
            let cual = c.papel.as_deref().and_then(|p| cuerpo.figura.union(p)).unwrap_or(c.hueso);
            let Some(hueso) = juntas.get(cual) else { continue };
            // El modelo colgado trae su propio giro a los ejes del motor, que aqui sobra.
            let hueso = if c.dentro == Quat::IDENTITY { hueso } else { &commands.spawn((Montaje, c.lugar, Visibility::default(), ChildOf(*hueso))).id() };
            let lugar = if c.dentro == Quat::IDENTITY { c.lugar } else { Transform::from_rotation(c.dentro) };
            let lugar = lugar.with_rotation(lugar.rotation * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
            commands.spawn((
                Colgante {
                    dueno: e,
                    tipo: guiones().adorno(&c.archivo).or_else(|| c.lustre.map(|l| guiones().tipos.objeto + i32::from(l.grupo) * 512 + i32::from(l.numero))).unwrap_or(-1),
                    mano: c.mano.map(|m| (m, cual, c.lustre.map_or(0, |l| l.nivel))),
                },
                Figurante { esqueleto: c.archivo.clone(), lustre: c.lustre, sombra: if c.lustre.is_some_and(|l| l.grupo == 12) { Sombra::Entera } else { Sombra::Ninguna }, ..default() },
                Gesto { accion: c.accion, velocidad: c.velocidad, repite: true },
                lugar,
                Visibility::default(),
                ChildOf(*hueso),
            ));
        }
        commands.entity(e).try_insert(Huesos {
            cuerpo: e,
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

/// Cuanto crece cada hueso para el borde: por fuera y por dentro, de un personaje del juego y de los demas.
const HINCHADAS: [f32; 4] = [1.2, 1.08, 1.11, 1.044];

/// Una malla que puede llevar borde.
#[derive(Component)]
struct Hinchable([Handle<SkinnedMeshInverseBindposes>; 4]);

#[derive(Component)]
struct Borde;

/// El que esta bajo el raton lleva un borde de luz: verde si es un personaje del juego, rojo si no (`RenderPartObjectEdge`).
fn bordear(
    mut commands: Commands,
    senalado: Res<crate::nombres::Senalado>,
    viejos: Query<Entity, With<Borde>>,
    hijos: Query<&Children>,
    mallas: Query<(&Mesh3d, &SkinnedMesh, &Hinchable, &Aabb)>,
    mut materiales: ResMut<Assets<StandardMaterial>>,
    mut hechos: Local<Option<[Handle<StandardMaterial>; 4]>>,
) {
    use crate::nombres::Que;
    for e in &viejos {
        commands.entity(e).try_despawn();
    }
    let Some((e, que)) = senalado.0.filter(|s| s.1 != Que::Objeto) else { return };
    let tintas = hechos.get_or_insert_with(|| {
        [[0.02, 0.1, 0.0], [0.16, 0.7, 0.0], [0.1, 0.01, 0.0], [0.7, 0.07, 0.0]].map(|[r, g, b]| {
            materiales.add(StandardMaterial {
                base_color: Color::linear_rgb(r, g, b),
                alpha_mode: AlphaMode::Add,
                // Solo la cara de detras: el cuerpo tapa el resto.
                cull_mode: Some(bevy::render::render_resource::Face::Front),
                double_sided: false,
                ..crate::mapas::mate()
            })
        })
    });
    let cual = if que == Que::Npc { 0..2 } else { 2..4 };
    for (malla, piel, h, caja) in hijos.get(e).into_iter().flatten().filter_map(|h| mallas.get(*h).ok()) {
        for (inversas, tinta) in h.0.iter().zip(tintas.iter()).skip(cual.start).take(2) {
            commands.spawn((
                Borde,
                Montaje,
                malla.clone(),
                MeshMaterial3d(tinta.clone()),
                SkinnedMesh { inverse_bindposes: inversas.clone(), joints: piel.joints.clone() },
                *caja,
                NoAutoAabb,
                NoFrustumCulling,
                NotShadowCaster,
                ChildOf(e),
            ));
        }
    }
}

fn animar(
    tiempo: Res<Time>,
    mut figuras: Query<(&Gesto, &mut Huesos, &InheritedVisibility, Option<&crate::cabezas::Cabeza>)>,
    mut lugares: Query<&mut Transform, (Without<Gesto>, Without<Figurante>)>,
) {
    let dt = tiempo.delta_secs();
    for (g, mut h, visible, cabeza) in &mut figuras {
        if g.accion != h.accion {
            h.antes = Some((h.accion, h.cuadro));
            h.resto = MEZCLA;
            h.accion = g.accion;
            h.cuadro = 0.0;
        }
        let fuente = h.fuente.clone();
        let Some(a) = fuente.figura.acciones.get(h.accion).or_else(|| fuente.figura.acciones.first()) else { continue };
        let claves = a.claves as f32;
        // La cabeza, vuelta hacia donde mira (`TurnHead`).
        let cabeza = cabeza.zip(fuente.figura.cabeza());
        let quieta = a.claves <= 1 && h.antes.is_none() && cabeza.is_none();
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
            if let Some((c, _)) = cabeza.filter(|(_, hueso)| *hueso == i) {
                let [lado, arriba] = c.ahora.map(f32::to_radians);
                t.rotation = Quat::from_rotation_z(-arriba) * t.rotation * Quat::from_rotation_x(-lado);
            }
        }
    }
}

pub struct FigurasPlugin;

impl Plugin for FigurasPlugin {
    fn build(&self, app: &mut App) {
        load_shader_library!(app, "luz_mu.wesl");
        embedded_asset!(app, "reflejo.wesl");
        embedded_asset!(app, "cuerpo.wesl");
        embedded_asset!(app, "sombra.wesl");
        let datos = app.world().resource::<crate::Datos>().0.clone();
        let indice = Arc::new(indice(&datos));
        let catalogos = app.world().resource::<crate::actores::Catalogos>();
        let estilos = mu_datos::Estilos::cargar(&datos).unwrap_or_else(|e| {
            error!("{e}");
            mu_datos::Estilos::default()
        });
        let variantes = catalogos.monstruos.todos().filter_map(|(n, m)| {
            let figura = m.figura(n).filter(|f| f.contains('#'))?;
            let archivo = archivo_de(&figura).to_owned();
            let estilo = m.estilo.as_deref().or_else(|| catalogos.monstruos.estilo_de(&archivo)).and_then(|e| estilos.de(e, &serde_json::Map::new())).map(Arc::new);
            // Los duendes se dibujan otra vez encima, con la mitad de luz.
            let encima = || Capa { suma: true, luz: [0.5; 3].map(Numero::Fijo), ..Capa::simple(Tipo::Textura) };
            let estilo = estilo.or_else(|| m.piel.as_ref().map(|_| Arc::new(Estilo { capas: vec![Capa::simple(Tipo::Textura), encima()] })));
            Some((figura, Variante { archivo, estilo, brilla: m.brilla.clone(), brillo: m.brillo, piel: m.piel.clone() }))
        });
        // Los peces y las mariposas llevan toda su luz (`LightEnable` apagado), y los del fondo de Atlans suman la suya.
        let claros = |archivo: String, suma: bool| {
            let capa = Capa { de_donde: Luz::Llana, ..Capa::simple(Tipo::Textura) };
            let figura = format!("{archivo}#{}", if suma { "suma" } else { "luz" });
            let estilo = (!suma).then(|| Arc::new(Estilo { capas: vec![capa] }));
            (figura, Variante { archivo, estilo, brilla: suma.then(|| Mallas::Solo(vec![Malla::Numero(0)])), brillo: 0.5, piel: None })
        };
        let peces = [2, 3, 8, 9].map(|n| claros(format!("Object8/Fish{n:02}.glb"), n >= 8));
        // Los dragones que vuelan por debajo de Icaro.
        let oscura = Capa { luz: [0.02, 0.05, 0.15].map(Numero::Fijo), de_donde: Luz::Propia, ..Capa::simple(Tipo::Textura) };
        let dragon = ("Monster/Monster32.glb#icaro".to_owned(), Variante { archivo: "Monster/Monster32.glb".into(), estilo: Some(Arc::new(Estilo { capas: vec![oscura] })), brilla: None, brillo: 1.0, piel: None });
        // El cuervo oscuro cambia de plumas a los niveles 20 y 40 (`MODEL_DARK_SPIRIT`).
        let cuervo = [(0, 2), (20, 1), (40, 0)].map(|(nivel, cuerpo)| {
            let solo = |l: &[u16]| Mallas::Solo(l.iter().map(|n| Malla::Numero(*n)).collect());
            let mut capas = vec![Capa { mallas: solo(&[3, cuerpo]), ..Capa::simple(Tipo::Textura) }];
            if nivel == 40 {
                capas.push(Capa { suma: true, mallas: solo(&[0]), luz: [0.3, 0.6, 1.0].map(Numero::Fijo), de_donde: Luz::Propia, ..Capa::simple(Tipo::Reflejo) });
                capas.push(Capa { suma: true, mallas: solo(&[3]), textura: Some("Skill/dkthreebody_r.jpg".into()), luz: [Numero::Onda { de: -1.0, a: 1.0, segundos: std::f32::consts::TAU }; 3], de_donde: Luz::Propia, ..Capa::simple(Tipo::Textura) });
            }
            (format!("Skill/DarkSpirit.glb#{nivel}"), Variante { archivo: "Skill/DarkSpirit.glb".into(), estilo: Some(Arc::new(Estilo { capas })), brilla: None, brillo: 1.0, piel: None })
        });
        let variantes = variantes.chain([dragon]).chain(cuervo).chain(peces).chain([claros("Object1/Butterfly01.glb".into(), false)]).collect();
        let de_monstruos = catalogos.monstruos.con_estilo().filter_map(|(a, n)| Some((a.to_owned(), estilos.de(n, &serde_json::Map::new())?)));
        let de_objetos = catalogos
            .objetos
            .con_estilo()
            .filter_map(|(a, m)| Some((a.to_owned(), estilos.de(m.render_style.as_ref()?, &m.render_style_values)?)));
        // Las monturas llevan en el codigo del original lo que los demas en `RenderStyles.json`.
        let brillan = |mallas: &[u16], luz: [f32; 3]| Estilo {
            capas: vec![
                Capa { de_donde: Luz::Propia, ..Capa::simple(Tipo::Textura) },
                Capa { suma: true, mallas: Mallas::Solo(mallas.iter().map(|n| Malla::Numero(*n)).collect()), luz: luz.map(Numero::Fijo), ..Capa::simple(Tipo::Reflejo) },
            ],
        };
        // La primera malla de los Fenrir va con toda la luz (`StreamMesh`).
        let fenrir = |brilla: u16| {
            let mut e = brillan(&[brilla], [1.0; 3]);
            if let Some(c) = e.capas.first_mut() {
                c.mallas = Mallas::Menos(vec![Malla::Numero(0)]);
            }
            e.capas.insert(0, Capa { mallas: Mallas::Solo(vec![Malla::Numero(0)]), de_donde: Luz::Llana, ..Capa::simple(Tipo::Textura) });
            e
        };
        let monturas = [
            ("Skill/DarkHorse.glb", brillan(&[12, 13, 14, 15], [1.0, 0.8, 0.3])),
            ("Skill/fenril_gold.glb", fenrir(0)),
            ("Skill/fenril_red.glb", fenrir(1)),
            ("Skill/fenril_blue.glb", fenrir(1)),
            ("Skill/fenril_black.glb", fenrir(1)),
        ];
        let monturas = monturas.map(|(a, e)| (a.to_owned(), e));
        // Un estilo manda sobre un efecto: va despues.
        let de_efectos = catalogos.objetos.con_efecto().filter_map(|(a, e, m)| Some((a.to_owned(), estilos.de_efecto(e, &m.effect_values)?)));
        let destellos = catalogos.objetos.con_efecto().map(|(a, e, _)| (a.to_owned(), Arc::new(estilos.destellos(e)))).filter(|(_, d)| !d.is_empty()).collect();
        // Los adornos de la ropa de nivel 15.
        let adorno = estilos.de("grade15Decoration", &serde_json::Map::new());
        let fenix = estilos.de("phoenixSoulStar", &serde_json::Map::new());
        let guantes = ["Item/sword36wing.glb", "Item/Sword36L.glb", "Item/Sword36R.glb"].into_iter().filter_map(move |a| Some((a.to_owned(), fenix.clone()?)));
        let adornos = crate::vestuario::ADORNOS.iter().flat_map(|(_, l)| l.iter()).filter_map(|(a, ..)| Some(((*a).to_owned(), adorno.clone()?)));
        let estilos = de_efectos.chain(adornos).chain(guantes).chain(de_monstruos).chain(de_objetos).chain(monturas).map(|(a, e)| (a, Arc::new(e))).collect();
        app.insert_resource(Figuras { datos, variantes, indice, archivos: HashMap::new(), texturas: HashMap::new(), dibujos: HashMap::new(), estilos, destellos, cuadrado: None, luces: HashMap::new(), con_brillo: HashMap::new() })
            .insert_resource(Negra(Handle::default()))
            .add_plugins((MaterialPlugin::<MaterialReflejo>::default(), MaterialPlugin::<MaterialCuerpo>::default(), MaterialPlugin::<MaterialSombra>::default()))
            .add_systems(Update, bordear.run_if(resource_exists_and_changed::<crate::nombres::Senalado>))
            .add_systems(Update, alumbrar.run_if(resource_exists_and_changed::<crate::mapas::LuzSuelo>))
            .init_resource::<Vivos>()
            .add_systems(PreUpdate, terminar)
            .add_systems(Update, latir)
            .add_systems(PostUpdate, mirar.after(TransformSystems::Propagate).before(VisibilitySystems::CheckVisibility))
            .add_systems(PostUpdate, (montar, velar, animar).chain().before(TransformSystems::Propagate));
    }
}

/// Un lugar en los ejes del MU, como lo escribe el original: angulos en grados y desplazamiento.
pub fn lugar(angulos: [f32; 3], en: [f32; 3]) -> Transform {
    Transform { translation: en.into(), rotation: rot_mu(angulos), ..default() }
}
