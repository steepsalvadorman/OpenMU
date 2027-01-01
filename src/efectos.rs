//! Las particulas, el clima y lo que hace cada objeto del mapa, con los programas del original (`mu_datos::guiones`).
//!
//! Se simula en los ejes del MU, al ritmo de sus 25 fotogramas por segundo repartidos entre los nuestros, y cada
//! fotograma se dibuja todo de una vez: una malla por textura y forma de mezclarse.

use crate::{actores::{Actor, Catalogos, Criatura, Heroe}, camara::CamaraMapa, ejes::*, figuras::{Gesto, Huesos}, mapas::{Llegada, Terreno}, preparar::{en_medios, lamina}};
use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, BlendComponent, BlendFactor, BlendOperation, BlendState, CompareFunction, RenderPipelineDescriptor, SpecializedMeshPipelineError},
    shader::ShaderRef,
};
use mu_datos::{Figura, Mapa, Textura, guiones::{Brillo, Dibujo, Guion, Guiones, Juego, Memoria, Nace, NaceEstela, TRAMO, guiones, matriz, rotar}, mapa::CASILLA};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::Arc};

/// La luz que se suma al suelo durante este fotograma: lugar en casillas, color y radio. Se vacia al usarla.
#[derive(Resource, Default)]
pub struct LucesVivas(pub Vec<(Vec2, Vec3, i32)>);

/// Lo que piden los animales del ambiente, que se mueven por su cuenta: donde esta cada uno, sus estelas y sus brillos.
#[derive(Resource, Default)]
pub struct Animados {
    pub sitios: HashMap<Entity, [f32; 3]>,
    pub estelas: Vec<(Entity, NaceEstela)>,
    pub brillos: Vec<Brillo>,
}

/// Un numero que sube sobre quien recibe un golpe (`CreatePoint`).
pub struct Punto {
    pos: [f32; 3],
    /// `None` si el golpe ha fallado.
    valor: Option<u32>,
    color: [f32; 3],
    escala: f32,
    /// Lo que sube en cada fotograma, que tambien dice cuanto se ve.
    sube: f32,
}

#[derive(Resource, Default)]
pub struct Puntos(Vec<Punto>);

impl Puntos {
    /// Nace sobre un lugar del motor; `alto` lo levanta, en unidades del MU.
    pub fn poner(&mut self, lugar: Vec3, alto: f32, valor: Option<u32>, color: [f32; 3], escala: f32) {
        let [x, y, z] = en_mu(lugar);
        self.0.push(Punto { pos: [x, y, z + 140.0 + alto], valor, color, escala, sube: 10.0 });
    }

    fn mover(&mut self, paso: f32) {
        for p in &mut self.0 {
            let [_, _, z] = &mut p.pos;
            *z += p.sube * paso;
            p.sube -= 0.3 * paso;
            p.escala = (p.escala - 5.0 * paso).max(15.0);
        }
        self.0.retain(|p| p.sube > 0.0);
    }
}

/// Las luces vivas se suman a la luz pintada en el suelo (`AddTerrainLight`): iluminan el mapa, los objetos y a quien pasa.
fn iluminar_suelo(luz: Option<Res<crate::mapas::LuzSuelo>>, mut vivas: ResMut<LucesVivas>, mut imagenes: ResMut<Assets<Image>>, mut encendido: Local<bool>) {
    let Some(luz) = luz else { return };
    let todas = std::mem::take(&mut vivas.0);
    if todas.is_empty() && !*encendido {
        return;
    }
    *encendido = !todas.is_empty();
    let Some(mut imagen) = imagenes.get_mut(&luz.imagen) else { return };
    let mut datos = luz.base.to_vec();
    for (p, color, radio) in todas {
        let (x0, y0) = (p.x as i32, p.y as i32);
        for y in y0 - radio..=y0 + radio {
            for x in x0 - radio..=x0 + radio {
                let cuanto = 1.0 - p.distance(Vec2::new(x as f32, y as f32)) / radio as f32;
                let (Ok(ux), Ok(uy)) = (u8::try_from(x), u8::try_from(y)) else { continue };
                if cuanto > 0.0 && let Some(c) = datos.get_mut(usize::from(uy) * 256 + usize::from(ux)) {
                    for (c, v) in c.iter_mut().zip(color.to_array()) {
                        *c = (*c + v * cuanto).max(0.0);
                    }
                }
            }
        }
    }
    imagen.data = Some(en_medios(&datos));
}

/// Las formas de mezclarse del original, con sus numeros (`Blend`).
const RECORTE: u8 = 3;
const SUMA: u8 = 4;
const RESTA: u8 = 5;
const SUAVE: u8 = 6;
/// Se suma a la mezcla de lo que tapa la pantalla, para que vaya en su propia malla.
const VELO: u8 = 16;
/// Lo que se dibuja delante de todo, aunque haya algo en medio: las cifras.
const DELANTE: u8 = 32;

/// Un cuadro con su textura y el color de cada vertice, mezclado como pida.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
#[bind_group_data(Mezcla)]
struct Chispero {
    #[texture(0)]
    #[sampler(1)]
    textura: Handle<Image>,
    mezcla: u8,
    al_final: bool,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Mezcla(u8);

impl From<&Chispero> for Mezcla {
    fn from(c: &Chispero) -> Self {
        Self(c.mezcla)
    }
}

impl Material for Chispero {
    fn fragment_shader() -> ShaderRef {
        "embedded://mu_rust/chispa.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    /// Solo para el orden: despues del suelo que se mezcla y de los cuerpos, y los velos detras de todo.
    fn depth_bias(&self) -> f32 {
        if self.al_final { 20_000.0 } else { 10_000.0 }
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(_: &MaterialPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, clave: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None;
        if let Some(p) = &mut d.depth_stencil {
            p.bias = default();
            if clave.bind_group_data.0 >= DELANTE {
                p.depth_compare = Some(CompareFunction::Always);
            }
        }
        let mezcla = clave.bind_group_data.0 % DELANTE;
        let (de, a) = match mezcla {
            SUMA => (BlendFactor::One, BlendFactor::One),
            RESTA => (BlendFactor::Zero, BlendFactor::OneMinusSrc),
            SUAVE => (BlendFactor::OneMinusSrc, BlendFactor::One),
            _ => (BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha),
        };
        let color = BlendComponent { src_factor: de, dst_factor: a, operation: BlendOperation::Add };
        if let Some(f) = &mut d.fragment {
            // Lo transparente no cambia lo opaca que es la imagen.
            let alpha = BlendComponent { src_factor: BlendFactor::Zero, dst_factor: BlendFactor::One, operation: BlendOperation::Add };
            f.targets.iter_mut().flatten().for_each(|t| t.blend = Some(BlendState { color, alpha }));
            if mezcla <= RECORTE {
                f.shader_defs.push("RECORTA".into());
            }
        }
        Ok(())
    }
}

/// Un objeto del mapa que hace algo.
struct Cosa {
    tipo: u8,
    casilla: Vec2,
    lugar: Transform,
    esqueleto: Option<Arc<Esqueleto>>,
}

/// Los huesos de un modelo del mapa y como se mueven.
pub struct Esqueleto {
    pub figura: Figura,
    /// Los fotogramas y cuantos pasan por segundo, igual que en el sombreador.
    pub fotogramas: u32,
    pub velocidad: f32,
}

/// De quien es una particula.
#[derive(Clone, Copy)]
enum Dueno {
    /// Un objeto del mapa, por su orden.
    Cosa(usize),
    Criatura(Entity),
}

struct Particula {
    tipo: i32,
    yo: Vec<f32>,
    dueno: Option<Dueno>,
}

/// Un rayo o una estela: la cola que deja algo al moverse.
struct Estela {
    tipo: i32,
    yo: Vec<f32>,
    dueno: Option<Dueno>,
}

/// Una textura de efecto, ya leida.
#[derive(Clone)]
struct Dibujada {
    imagen: Handle<Image>,
    tamano: [f32; 2],
    /// Las que no llevan transparencia suman luz.
    suma: bool,
}

/// Todo lo que esta vivo en el mapa.
#[derive(Resource)]
pub struct Efectos {
    datos: PathBuf,
    memoria: Memoria,
    mundo: u16,
    cosas: Vec<Cosa>,
    /// La memoria de cada uno, por el mismo orden.
    suyas: Vec<Vec<f32>>,
    /// La de cada monstruo que esta a la vista.
    criaturas: HashMap<Entity, Vec<f32>>,
    particulas: Vec<Particula>,
    estelas: Vec<Estela>,
    hojas: Vec<Vec<f32>>,
    texturas: HashMap<i32, Option<Dibujada>>,
    brillos: Vec<Brillo>,
    velos: Vec<Velo>,
    reloj: f32,
    grupos: HashMap<(i32, u8), (Entity, Handle<Mesh>)>,
}

/// Cuantas particulas caben, como en el original.
const MUCHAS: usize = 3000;
const HOJAS: usize = 200;
const ESTELAS: usize = 500;

/// Quien ejecuta un programa, para saber donde estan sus huesos.
#[derive(Clone, Copy)]
enum Quien<'a> {
    Nadie,
    Cosa(&'a Cosa),
    Criatura(&'a Huesos, &'a dyn Fn(Entity) -> Option<GlobalTransform>),
}

/// Una textura que cubre la pantalla: cual, que trozo, de que color y como se mezcla.
struct Velo(i32, [f32; 4], [f32; 3], u8);

/// Lo que un programa puede preguntar y pedir mientras se ejecuta.
struct Escena<'a> {
    velos: Vec<Velo>,
    paso: f32,
    segundos: f32,
    mapa: &'a Mapa,
    quien: Quien<'a>,
    texturas: &'a HashMap<i32, Option<Dibujada>>,
    nacen: Vec<Nace>,
    rayos: Vec<NaceEstela>,
    brillos: Vec<Brillo>,
    luces: &'a mut Vec<(Vec2, Vec3, i32)>,
    dibujos: Vec<(Dibujo, u8)>,
    mezcla: u8,
}

impl Juego for Escena<'_> {
    fn paso(&self) -> f32 {
        self.paso
    }
    fn particula(&mut self, p: Nace) {
        self.nacen.push(p);
    }
    fn estela(&mut self, e: NaceEstela) {
        self.rayos.push(e);
    }
    fn brillo(&mut self, b: Brillo) {
        self.brillos.push(b);
    }
    fn luz(&mut self, x: f32, y: f32, color: [f32; 3], radio: i32) {
        self.luces.push((Vec2::new(x, y) / CASILLA, color.into(), radio.clamp(0, 20)));
    }
    fn dibujo(&mut self, d: Dibujo) {
        self.dibujos.push((d, self.mezcla));
    }
    fn mezcla(&mut self, m: u8) {
        self.mezcla = m;
    }
    fn velo(&mut self, textura: i32, uv: [f32; 4], color: [f32; 3]) {
        self.velos.push(Velo(textura, uv, color, self.mezcla));
    }
    fn suelo(&self, x: f32, y: f32) -> f32 {
        self.mapa.altura(x, y)
    }
    fn atributo(&self, x: f32, y: f32) -> i32 {
        i32::from(self.mapa.atributo((x / CASILLA) as i32, (y / CASILLA) as i32))
    }
    fn hueso(&self, n: i32, p: [f32; 3], _: bool) -> Option<[f32; 3]> {
        let n = usize::try_from(n).ok()?;
        let donde = match self.quien {
            Quien::Nadie => return None,
            Quien::Cosa(c) => {
                let e = c.esqueleto.as_ref()?;
                let ciclo = (e.fotogramas.max(2) - 1) as f32;
                // Las mismas cuentas que `pose_de` en el sombreador.
                let fase = c.lugar.translation.xz().dot(Vec2::new(0.3719, 0.6131)).rem_euclid(1.0) * ciclo;
                let cuadro = ((self.segundos * e.velocidad / ciclo).fract() * ciclo + fase) % ciclo;
                let huesos = e.figura.esqueleto((e.fotogramas > 1).then_some((0, cuadro)));
                c.lugar.transform_point(huesos.get(n)?.transform_point3(p.into()))
            }
            Quien::Criatura(h, donde) => donde(h.junta(n)?)?.transform_point(p.into()),
        };
        Some(en_mu(donde))
    }
    fn hueso_llamado(&self, nombre: &str) -> i32 {
        let n = match self.quien {
            Quien::Nadie => None,
            Quien::Cosa(c) => c.esqueleto.as_ref().and_then(|e| e.figura.huesos.iter().position(|h| h.nombre == nombre)),
            Quien::Criatura(h, _) => h.llamada(nombre),
        };
        // Como `FindBoneOrRoot`: el que no esta es el primero.
        n.and_then(|n| i32::try_from(n).ok()).unwrap_or(0)
    }
    fn cuantos_huesos(&self) -> i32 {
        let n = match self.quien {
            Quien::Nadie => 1,
            Quien::Cosa(c) => c.esqueleto.as_ref().map_or(1, |e| e.figura.huesos.len()),
            Quien::Criatura(h, _) => h.cuantas(),
        };
        i32::try_from(n).unwrap_or(1)
    }
    fn tamano(&self, textura: i32) -> [f32; 2] {
        self.texturas.get(&textura).and_then(Option::as_ref).map_or([64.0; 2], |t| t.tamano)
    }
}

/// Un lugar del motor en los ejes del MU.
fn en_mu(v: Vec3) -> [f32; 3] {
    [v.x / U, -v.z / U, v.y / U]
}

/// La memoria del dueno de una particula, si sigue ahi.
fn de_dueno<'a>(d: Option<Dueno>, suyas: &'a mut [Vec<f32>], criaturas: &'a mut HashMap<Entity, Vec<f32>>) -> Option<&'a mut [f32]> {
    match d? {
        Dueno::Cosa(i) => suyas.get_mut(i),
        Dueno::Criatura(e) => criaturas.get_mut(&e),
    }
    .map(Vec::as_mut_slice)
}

fn leer(v: &[f32], i: usize) -> f32 {
    v.get(i).copied().unwrap_or(0.0)
}

fn tres(v: &[f32], i: usize) -> [f32; 3] {
    [0, 1, 2].map(|k| leer(v, i + k))
}

fn poner<const N: usize>(v: &mut [f32], i: usize, x: [f32; N]) {
    if let Some(d) = v.get_mut(i..i + N) {
        d.copy_from_slice(&x);
    }
}

impl Efectos {
    fn nuevo(datos: PathBuf) -> Self {
        Self {
            datos,
            memoria: guiones().memoria(),
            mundo: 0,
            cosas: vec![],
            suyas: vec![],
            criaturas: HashMap::new(),
            particulas: vec![],
            estelas: vec![],
            hojas: vec![],
            texturas: HashMap::new(),
            brillos: vec![],
            velos: vec![],
            reloj: 0.0,
            grupos: HashMap::new(),
        }
    }

    /// La textura de una clase de efecto; se lee la primera vez que hace falta.
    fn textura(&mut self, tipo: i32, carpeta: u16, imagenes: &mut Assets<Image>) {
        if self.texturas.contains_key(&tipo) {
            return;
        }
        let leida = guiones().textura(self.mundo, tipo).and_then(|(n, _)| {
            let ruta = self.datos.join(n.replace('*', &carpeta.to_string()));
            // Solo tres mapas usan la hoja recortada; en los demas manda la que no tiene transparencia, si esta.
            let clara = (n.ends_with("leaf01.tga") && !matches!(self.mundo, 0 | 3 | 63)).then(|| ruta.with_extension("jpg"));
            let ruta = clara.into_iter().chain([ruta.clone(), ruta.with_extension("png"), ruta.with_extension("jpg")]).find_map(|r| mu_datos::hallar(&r))?;
            let t = Textura::leer(&ruta).inspect_err(|e| warn!("{e}")).ok()?;
            let tamano = [t.ancho as f32, t.alto as f32];
            let suma = ruta.extension().is_some_and(|e| e.eq_ignore_ascii_case("jpg"));
            Some(Dibujada { imagen: imagenes.add(lamina(t)), tamano, suma })
        });
        self.texturas.insert(tipo, leida);
    }
}

/// De que mundo del servidor son los programas de un lugar: el primero de sus numeros que tenga.
pub fn mundo_de(mapas: &[u8]) -> u16 {
    let con = mapas.iter().map(|m| u16::from(*m)).find(|m| (0..=255).any(|t| guiones().objeto(*m, t).is_some()) || guiones().clima(*m).is_some());
    con.or_else(|| mapas.first().map(|m| u16::from(*m))).unwrap_or(0)
}

pub struct EfectosPlugin;

impl Plugin for EfectosPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "chispa.wesl");
        let datos = app.world().resource::<crate::Datos>().0.clone();
        app.add_plugins(MaterialPlugin::<Chispero>::default())
            .insert_resource(Efectos::nuevo(datos))
            .init_resource::<LucesVivas>()
            .init_resource::<Animados>()
            .init_resource::<Puntos>()
            .add_systems(Update, (llegar, vivir.run_if(resource_exists::<Terreno>)).chain())
            .add_systems(PostUpdate, (iluminar_suelo, pintar.after(crate::camara::seguir).before(TransformSystems::Propagate)));
    }
}

/// Al llegar a un mapa se crean sus objetos y se olvida lo anterior.
fn llegar(mut llegadas: MessageReader<Llegada>, terreno: Option<Res<Terreno>>, mut efectos: ResMut<Efectos>, mut commands: Commands, esqueletos: Option<Res<Esqueletos>>) {
    if llegadas.read().last().is_none() {
        return;
    }
    let Some(t) = terreno else { return };
    let (g, e) = (guiones(), &mut *efectos);
    for (_, (grupo, _)) in e.grupos.drain() {
        commands.entity(grupo).despawn();
    }
    e.particulas.clear();
    e.estelas.clear();
    e.hojas.clear();
    // Las que son de un mapa cambian con el: se vuelven a leer.
    let (antes, ahora) = (e.mundo, mundo_de(&t.lugar.mapas));
    e.texturas.retain(|t, _| [antes, ahora].iter().all(|m| g.textura(*m, *t).is_some_and(|(_, suya)| !suya)));
    e.mundo = ahora;
    poner(&mut e.memoria.globales, g.globales.mundo, [f32::from(e.mundo)]);
    let o = g.de_objeto;
    let (mundo, mut luces) = (e.mundo, vec![]);
    let mut nuevas = vec![];
    for x in &t.mapa.objetos {
        let Some([mover, ver, crear]) = g.objeto(mundo, x.tipo) else { continue };
        // Los que solo cambian como se dibujan los lleva `pasadas`.
        if ![mover, ver].into_iter().flatten().any(|p| p.suelta) {
            continue;
        }
        let [px, py, pz] = x.pos;
        let mut yo = vec![0.0; g.tamano_objeto];
        let c = Cosa {
            tipo: x.tipo,
            casilla: Vec2::new(px, py) / CASILLA,
            lugar: Transform { translation: pos(px, py, pz), rotation: rot(x.angulo), scale: Vec3::splat(x.escala * U) },
            esqueleto: esqueletos.as_ref().and_then(|e| e.0.get(&x.tipo).cloned()),
        };
        // Lo que deja `CreateObject`.
        poner(&mut yo, o.vive, [1.0]);
        poner(&mut yo, o.tipo, [f32::from(x.tipo)]);
        poner(&mut yo, o.escala, [x.escala]);
        poner(&mut yo, o.alfa, [1.0]);
        poner(&mut yo, o.velocidad, [0.16]);
        poner(&mut yo, o.malla_oculta, [-1.0]);
        poner(&mut yo, o.mezcla, [-1.0]);
        poner(&mut yo, o.brillo, [1.0]);
        poner(&mut yo, o.pos, x.pos);
        poner(&mut yo, o.angulo, x.angulo);
        if let Some(crear) = crear {
            let [a, b, d] = x.angulo;
            let mut escena = Escena { velos: vec![], paso: 1.0, segundos: 0.0, mapa: &t.mapa, quien: Quien::Nadie, texturas: &e.texturas, nacen: vec![], rayos: vec![], brillos: vec![], luces: &mut luces, dibujos: vec![], mezcla: SUMA };
            crear.correr(&mut escena, &mut e.memoria, &mut yo, None, &[px, py, pz, a, b, d, x.escala]);
        }
        nuevas.push((c, yo));
    }
    (e.cosas, e.suyas) = nuevas.into_iter().unzip();
}

/// Los esqueletos de los objetos cuyos efectos salen de un hueso.
#[derive(Resource, Default)]
pub struct Esqueletos(pub HashMap<u8, Arc<Esqueleto>>);

/// Hasta donde trabajan los objetos desde el heroe, en casillas.
const LEJOS: f32 = 26.0;

/// Un fotograma de todos los objetos, las particulas y el clima.
fn vivir(
    tiempo: Res<Time>,
    terreno: Res<Terreno>,
    heroe: Query<&Transform, With<Heroe>>,
    camara: Single<(&Camera, &GlobalTransform), With<CamaraMapa>>,
    criaturas: Query<(Entity, &Criatura, &Actor, &Gesto, &Huesos, &GlobalTransform)>,
    lugares: Query<&GlobalTransform>,
    catalogos: Res<Catalogos>,
    mut animados: ResMut<Animados>,
    mut puntos: ResMut<Puntos>,
    mut efectos: ResMut<Efectos>,
    mut luces: ResMut<LucesVivas>,
    mut imagenes: ResMut<Assets<Image>>,
) {
    let (g, e) = (guiones(), &mut *efectos);
    let paso = (tiempo.delta_secs() * 25.0).clamp(0.0, 1.0);
    // Dos horas caben sin perder milesimas.
    e.reloj = (e.reloj + tiempo.delta_secs()) % 7200.0;
    let (camara, ojo) = *camara;
    let centro = heroe.iter().next().map_or(ojo.translation() - crate::camara::MIRA.normalize() * 13.0, |h| h.translation);
    let yo = en_mu(centro);
    let [hx, hy, _] = yo;
    let casilla = Vec2::new(hx, hy) / CASILLA;
    let c = g.globales;
    let pisa = match (usize::try_from(casilla.x as i32), usize::try_from(casilla.y as i32)) {
        (Ok(x), Ok(y)) => terreno.mapa.capa1(x, y),
        _ => 0,
    };
    poner(&mut e.memoria.heroe, g.de_objeto.pos, yo);
    let pulso = leer(&e.memoria.globales, c.pulso);
    for (i, v) in [(c.reloj, e.reloj * 1000.0), (c.paso, paso), (c.suelo, f32::from(pisa)), (c.pulso, if pulso > 40.0 { 0.0 } else { pulso + paso })] {
        poner(&mut e.memoria.globales, i, [v]);
    }
    poner(&mut e.memoria.globales, c.camara, en_mu(ojo.translation()));

    let mut escena = Escena {
        velos: vec![],
        paso,
        segundos: tiempo.elapsed_secs_wrapped(),
        mapa: &terreno.mapa,
        quien: Quien::Nadie,
        texturas: &e.texturas,
        nacen: vec![], rayos: vec![],
        brillos: vec![],
        luces: &mut luces.0,
        dibujos: vec![],
        mezcla: SUMA,
    };
    // Los objetos: lo que hacen siempre y lo que sueltan cuando se ven.
    let mut nacidas: Vec<(Nace, Option<Dueno>)> = vec![];
    let mut rayos: Vec<(NaceEstela, Option<Dueno>)> = vec![];
    for (i, (cosa, suyo)) in e.cosas.iter().zip(&mut e.suyas).enumerate() {
        if cosa.casilla.distance_squared(casilla) > LEJOS * LEJOS {
            poner(suyo, g.de_objeto.se_ve, [0.0]);
            continue;
        }
        let Some([mover, ver, _]) = g.objeto(e.mundo, cosa.tipo) else { continue };
        let se_ve = camara.world_to_ndc(ojo, cosa.lugar.translation).is_some_and(|p| p.x.abs() < 1.25 && p.y.abs() < 1.4);
        poner(suyo, g.de_objeto.se_ve, [f32::from(u8::from(se_ve))]);
        escena.quien = Quien::Cosa(cosa);
        if let Some(p) = mover {
            p.correr(&mut escena, &mut e.memoria, suyo, None, &[]);
        }
        if let Some(p) = ver.filter(|_| se_ve) {
            p.correr(&mut escena, &mut e.memoria, suyo, None, &[]);
        }
        escena.quien = Quien::Nadie;
        nacidas.extend(escena.nacen.drain(..).map(|n| (n, n.con_dueno.then_some(Dueno::Cosa(i)))));
        rayos.extend(escena.rayos.drain(..).map(|n| (n, n.con_dueno.then_some(Dueno::Cosa(i)))));
    }

    // Los monstruos y los vendedores.
    let donde = |h: Entity| lugares.get(h).ok().copied();
    let o = g.de_objeto;
    e.criaturas.retain(|c, _| criaturas.contains(*c) || animados.sitios.contains_key(c));
    for (a, sitio) in &animados.sitios {
        let suyo = e.criaturas.entry(*a).or_insert_with(|| g.objeto_nuevo());
        poner(suyo, o.pos, *sitio);
        poner(suyo, o.ojo, *sitio);
        poner(suyo, o.luz, [1.0; 3]);
    }
    rayos.extend(animados.estelas.drain(..).map(|(a, n)| (n, Some(Dueno::Criatura(a)))));
    escena.brillos.append(&mut animados.brillos);
    for (entidad, c, actor, gesto, huesos, lugar) in &criaturas {
        let Some(programa) = g.monstruo(e.mundo, c.numero) else { continue };
        let p = lugar.translation();
        let se_ve = camara.world_to_ndc(ojo, p).is_some_and(|p| p.x.abs() < 1.2 && p.y.abs() < 1.3);
        if !se_ve {
            continue;
        }
        let monstruo = catalogos.monstruos.de(c.numero);
        let suyo = e.criaturas.entry(entidad).or_insert_with(|| {
            let mut v = vec![0.0; g.tamano_objeto];
            for (i, x) in [(o.vive, 1.0), (o.alfa, 1.0), (o.malla_oculta, -1.0), (o.mezcla, -1.0), (o.brillo, 1.0), (o.se_ve, 1.0), (o.escala, monstruo.map_or(1.0, |m| m.escala))] {
                poner(&mut v, i, [x]);
            }
            // Visto en el original: las llamas del Lich Maldito llevan toda la luz.
            poner(&mut v, o.luz, [1.0; 3]);
            v
        });
        poner(suyo, o.pos, en_mu(p));
        poner(suyo, o.angulo, [0.0, 0.0, monstruo.and_then(|m| m.mira).unwrap_or(actor.giro)]);
        poner(suyo, o.accion, [gesto.accion as f32]);
        poner(suyo, o.fotograma, [huesos.cuadro()]);
        escena.quien = Quien::Criatura(huesos, &donde);
        programa.correr(&mut escena, &mut e.memoria, suyo, None, &[]);
        escena.quien = Quien::Nadie;
        nacidas.extend(escena.nacen.drain(..).map(|n| (n, n.con_dueno.then_some(Dueno::Criatura(entidad)))));
        rayos.extend(escena.rayos.drain(..).map(|n| (n, n.con_dueno.then_some(Dueno::Criatura(entidad)))));
    }

    // Las particulas que ya estaban.
    let f = g.de_particula;
    for p in &mut e.particulas {
        let vida = leer(&p.yo, f.vida).max(0.0);
        poner(&mut p.yo, f.vida, [vida]);
        if let [_, Some(mover), _] = g.particula(p.tipo) {
            let dueno = de_dueno(p.dueno, &mut e.suyas, &mut e.criaturas);
            mover.correr(&mut escena, &mut e.memoria, &mut p.yo, dueno, &[]);
        }
        nacidas.extend(escena.nacen.drain(..).map(|n| (n, n.con_dueno.then_some(p.dueno).flatten())));
        rayos.extend(escena.rayos.drain(..).map(|n| (n, n.con_dueno.then_some(p.dueno).flatten())));
    }
    e.particulas.retain(|p| leer(&p.yo, f.vive) != 0.0);

    // Las estelas que ya estaban.
    let s = g.de_estela;
    for (i, p) in e.estelas.iter_mut().enumerate() {
        let dueno = de_dueno(p.dueno, &mut e.suyas, &mut e.criaturas);
        if p.dueno.is_some() && dueno.is_none() {
            poner(&mut p.yo, s.vive, [0.0]);
            continue;
        }
        escena.quien = match p.dueno {
            Some(Dueno::Criatura(c)) => criaturas.get(c).map_or(Quien::Nadie, |c| Quien::Criatura(c.4, &donde)),
            Some(Dueno::Cosa(i)) => e.cosas.get(i).map_or(Quien::Nadie, Quien::Cosa),
            None => Quien::Nadie,
        };
        if let Some([_, Some(mover)]) = g.estela(p.tipo) {
            mover.correr(&mut escena, &mut e.memoria, &mut p.yo, dueno, &[i as f32]);
        }
        escena.quien = Quien::Nadie;
        nacidas.extend(escena.nacen.drain(..).map(|n| (n, n.con_dueno.then_some(p.dueno).flatten())));
        rayos.extend(escena.rayos.drain(..).map(|n| (n, n.con_dueno.then_some(p.dueno).flatten())));
    }
    e.estelas.retain(|p| leer(&p.yo, s.vive) != 0.0);
    for (n, dueno) in rayos {
        let Some([Some(crear), _]) = g.estela(n.tipo) else { continue };
        if e.estelas.len() >= ESTELAS {
            break;
        }
        let mut p = Estela { tipo: n.tipo, yo: vec![0.0; g.tamano_estela], dueno };
        poner(&mut p.yo, s.tipo, [n.tipo as f32]);
        let ([x, y, z], [dx, dy, dz], [a, b, c]) = (n.pos, n.destino, n.angulo);
        let de = de_dueno(dueno, &mut e.suyas, &mut e.criaturas);
        crear.correr(&mut escena, &mut e.memoria, &mut p.yo, de, &[x, y, z, dx, dy, dz, a, b, c, n.sub as f32, n.escala, n.clave as f32, e.estelas.len() as f32]);
        nacidas.extend(escena.nacen.drain(..).map(|n| (n, n.con_dueno.then_some(dueno).flatten())));
        escena.rayos.clear();
        e.estelas.push(p);
    }

    clima(g, e.mundo, paso, &mut e.memoria, &mut e.hojas, &mut escena);
    nacidas.extend(escena.nacen.drain(..).map(|n| (n, None)));

    // Las que nacen pueden traer otras consigo.
    let mut i = 0;
    while let Some((n, dueno)) = nacidas.get(i).copied() {
        i += 1;
        if e.particulas.len() >= MUCHAS {
            break;
        }
        let [Some(crear), ..] = g.particula(n.tipo) else { continue };
        let mut p = Particula { tipo: n.tipo, yo: vec![0.0; g.tamano_particula], dueno };
        poner(&mut p.yo, f.tipo, [n.tipo as f32]);
        let ([x, y, z], [a, b, c], [r, v, l]) = (n.pos, n.angulo, n.luz);
        let de = de_dueno(dueno, &mut e.suyas, &mut e.criaturas);
        crear.correr(&mut escena, &mut e.memoria, &mut p.yo, de, &[x, y, z, a, b, c, r, v, l, n.sub as f32, n.escala, 0.0]);
        nacidas.extend(escena.nacen.drain(..).map(|n| (n, n.con_dueno.then_some(dueno).flatten())));
        e.particulas.push(p);
    }
    if let Some(p) = g.velo(e.mundo) {
        p.correr(&mut escena, &mut e.memoria, &mut [], None, &[]);
    }
    (e.brillos, e.velos) = (escena.brillos, escena.velos);

    // Las texturas que se van a necesitar.
    let mut tipos: Vec<i32> = e.particulas.iter().map(|p| leer(&p.yo, f.textura) as i32).chain(e.brillos.iter().map(|b| b.tipo)).chain(e.estelas.iter().map(|p| leer(&p.yo, s.textura) as i32)).collect();
    tipos.extend(e.hojas.iter().map(|h| leer(h, f.tipo) as i32));
    tipos.extend(e.velos.iter().map(|v| v.0));
    puntos.mover(paso);
    if !puntos.0.is_empty() {
        tipos.push(g.tipos.cifras);
    }
    tipos.sort_unstable();
    tipos.dedup();
    for t in tipos {
        e.textura(t, terreno.lugar.carpeta, &mut imagenes);
    }
}

/// `MoveLeaves`: la lluvia, la nieve y las hojas que rodean al heroe.
fn clima(g: &Guiones, mundo: u16, paso: f32, m: &mut Memoria, hojas: &mut Vec<Vec<f32>>, escena: &mut Escena) {
    let Some([crear, mover]) = g.clima(mundo) else { return };
    let (c, f) = (g.globales, g.de_particula);
    let cuantas = match mundo {
        // La plaza del diablo.
        9 => HOJAS,
        30 => 40,
        _ => 80,
    };
    let meta: f32 = if matches!(mundo, 10 | 18..=23 | 53) { 100.0 } else { 0.0 };
    let lluvia = leer(&m.globales, c.lluvia);
    let lugar = (leer(&m.globales, c.lluvia_lugar) + 20.0 * paso) % 2000.0;
    // El seno se corta antes de multiplicar: la lluvia cae siempre recta y a la misma velocidad.
    for (i, v) in [(c.lluvia, if lluvia > meta { lluvia - paso } else if lluvia < meta { lluvia + paso } else { lluvia }), (c.lluvia_lugar, lugar), (c.lluvia_rapidez, 30.0), (c.lluvia_angulo, 0.0)] {
        poner(&mut m.globales, i, [v]);
    }
    hojas.resize_with(cuantas, || vec![0.0; g.tamano_particula]);
    for (i, h) in hojas.iter_mut().enumerate() {
        let viva = leer(h, f.vive) != 0.0;
        if !viva {
            // El giro que tenia la anterior se queda, como en el original.
            poner(h, f.vive, [1.0]);
        }
        if let Some(p) = if viva { mover } else { crear } {
            p.correr(escena, m, h, None, &[i as f32]);
        }
    }
}

/// Las esquinas de un cuadro, en los ejes del motor.
struct Cuadros {
    /// Desde donde se cuentan, para no perder precision y para que el motor los ordene bien.
    origen: Vec3,
    pos: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    color: Vec<[f32; 4]>,
}

impl Cuadros {
    fn nuevo(origen: Vec3) -> Self {
        Self { origen, pos: vec![], uv: vec![], color: vec![] }
    }

    fn cuadro(&mut self, pos: [Vec3; 4], uv: [[f32; 2]; 4], color: [f32; 4]) {
        self.pos.extend(pos.map(|p| (p - self.origen).to_array()));
        self.uv.extend(uv);
        self.color.extend([color; 4]);
    }

    fn malla(self) -> Mesh {
        let n = u32::try_from(self.pos.len() / 4).unwrap_or(0);
        let indices = (0..n).flat_map(|i| [0, 1, 2, 0, 2, 3].map(|k| i * 4 + k)).collect();
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0_f32, 1.0, 0.0]; self.pos.len()])
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.color)
            .with_inserted_indices(Indices::U32(indices))
    }
}

/// `RenderSprite`: el cuadro mira a la camara y gira sobre si mismo.
fn de_cara(d: &Dibujo, t: &Dibujada, derecha: Vec3, arriba: Vec3) -> ([Vec3; 4], [[f32; 2]; 4], [f32; 4]) {
    let [x, y, z] = d.pos;
    let (centro, [w, h], (s, c)) = (pos(x, y, z), d.lado.map(|l| l * 0.5 * U), d.giro.to_radians().sin_cos());
    let esquina = |x: f32, y: f32| centro + derecha * (x * c - y * s) + arriba * (x * s + y * c);
    let [u, v, du, dv] = d.uv;
    let [r, g, b] = d.luz.map(|l| l.clamp(0.0, 1.0));
    // Con transparencia, la luz roja dice ademas cuanto se ve.
    let a = if t.suma { 1.0 } else { r };
    ([esquina(-w, -h), esquina(w, -h), esquina(w, h), esquina(-w, h)], [[u, v + dv], [u + du, v + dv], [u + du, v], [u, v]], [r, g, b, a])
}

/// Dibuja todo lo que vive: una malla por textura y mezcla, que se rehace en cada fotograma.
fn pintar(
    terreno: Option<Res<Terreno>>,
    camara: Single<(&Transform, &Projection), (With<CamaraMapa>, Without<Grupo>)>,
    mut commands: Commands,
    mut efectos: ResMut<Efectos>,
    mut mallas: ResMut<Assets<Mesh>>,
    mut materiales: ResMut<Assets<Chispero>>,
    puntos: Res<Puntos>,
    mut vistas: Query<(&mut Visibility, &mut Transform), With<Grupo>>,
) {
    let (g, e) = (guiones(), &mut *efectos);
    let (camara, lente) = *camara;
    let (derecha, arriba, ojo) = (*camara.right(), *camara.up(), camara.translation);
    let origen = ojo + camara.forward() * 13.0;
    let mut juntos: HashMap<(i32, u8), Cuadros> = HashMap::new();
    if let Some(t) = terreno {
        let mut sin_luces = vec![];
        let mut escena = Escena { velos: vec![], paso: 0.0, segundos: 0.0, mapa: &t.mapa, quien: Quien::Nadie, texturas: &e.texturas, nacen: vec![], rayos: vec![], brillos: vec![], luces: &mut sin_luces, dibujos: vec![], mezcla: SUMA };
        let f = g.de_particula;
        for (i, p) in e.particulas.iter_mut().enumerate() {
            let Some(d) = e.texturas.get(&(leer(&p.yo, f.textura) as i32)).and_then(Option::as_ref) else { continue };
            let (escala, [w, h]) = (leer(&p.yo, f.escala), d.tamano);
            escena.mezcla = if d.suma { SUMA } else { RECORTE };
            if let [_, _, Some(pintar)] = g.particula(p.tipo) {
                let dueno = de_dueno(p.dueno, &mut e.suyas, &mut e.criaturas);
                pintar.correr(&mut escena, &mut e.memoria, &mut p.yo, dueno, &[i as f32, w * escala, h * escala]);
            }
        }
        // `RenderSprites`: los resplandores de este fotograma.
        for b in &e.brillos {
            let Some(t) = e.texturas.get(&b.tipo).and_then(Option::as_ref) else { continue };
            let mezcla = match b.sub {
                1 => RESTA,
                2 => RECORTE,
                3 => SUAVE,
                _ => SUMA,
            };
            escena.dibujos.push((Dibujo { textura: b.tipo, pos: b.pos, lado: t.tamano.map(|l| l * b.escala), luz: b.luz, giro: b.giro, uv: [0.0, 0.0, 1.0, 1.0] }, mezcla));
        }
        let dibujos = std::mem::take(&mut escena.dibujos);
        for (d, mezcla) in dibujos {
            let Some(t) = e.texturas.get(&d.textura).and_then(Option::as_ref) else { continue };
            let (p, uv, c) = de_cara(&d, t, derecha, arriba);
            juntos.entry((d.textura, mezcla)).or_insert_with(|| Cuadros::nuevo(origen)).cuadro(p, uv, c);
        }
        hojear(g, e, (derecha, arriba, origen), &mut juntos);
        for p in &puntos.0 {
            cifrar(g, p, (derecha, arriba, origen), &mut juntos);
        }
        for p in &e.estelas {
            estelar(g, p, e.reloj, origen, &mut juntos);
        }
        // `RenderBitmapUV`: lo que tapa la pantalla entera, pegado a la camara.
        if let Projection::Perspective(l) = lente {
            let cerca = l.near * 1.5;
            let alto = arriba * (l.fov * 0.5).tan() * cerca;
            let ancho = derecha * (l.fov * 0.5).tan() * l.aspect_ratio * cerca;
            let centro = ojo + camara.forward() * cerca;
            for Velo(textura, [u, v, du, dv], [r, g, b], mezcla) in &e.velos {
                // Las esquinas de la izquierda no llegan a los bordes de la textura: asi los deja el original.
                let uv = [[u + 0.0, v + dv * 0.75], [u + du, v + dv], [u + du, *v], [u + 0.0, v + dv * 0.25]];
                let destino = juntos.entry((*textura, mezcla + VELO)).or_insert_with(|| Cuadros::nuevo(centro));
                destino.cuadro([centro - ancho - alto, centro + ancho - alto, centro + ancho + alto, centro - ancho + alto], uv, [*r, *g, *b, 1.0]);
            }
        }
    }
    for (clave, (entidad, _)) in &e.grupos {
        if !juntos.contains_key(clave) && let Ok((mut v, _)) = vistas.get_mut(*entidad) {
            v.set_if_neq(Visibility::Hidden);
        }
    }
    for (clave, cuadros) in juntos {
        let lugar = Transform::from_translation(cuadros.origen);
        let malla = cuadros.malla();
        if let Some((entidad, h)) = e.grupos.get(&clave) {
            let _ = mallas.insert(h, malla);
            if let Ok((mut v, mut t)) = vistas.get_mut(*entidad) {
                v.set_if_neq(Visibility::Visible);
                *t = lugar;
            }
            continue;
        }
        let Some(t) = e.texturas.get(&clave.0).and_then(Option::as_ref) else { continue };
        let h = mallas.add(malla);
        let material = materiales.add(Chispero { textura: t.imagen.clone(), mezcla: if clave.1 >= DELANTE { clave.1 } else { clave.1 % VELO }, al_final: clave.1 >= VELO });
        let grupo = commands.spawn((Grupo, Mesh3d(h.clone()), MeshMaterial3d(material), lugar, NoFrustumCulling, NotShadowCaster)).id();
        e.grupos.insert(clave, (grupo, h));
    }
}

/// `RenderNumberPoints`: cada cifra es un trozo de una imagen, en fila hacia la derecha de la pantalla.
fn cifrar(g: &Guiones, p: &Punto, (derecha, arriba, origen): (Vec3, Vec3, Vec3), juntos: &mut HashMap<(i32, u8), Cuadros>) {
    let destino = juntos.entry((g.tipos.cifras, DELANTE + RECORTE)).or_insert_with(|| Cuadros::nuevo(origen));
    let [r, gr, b] = p.color.map(|c| c.clamp(0.0, 1.0));
    let color = [r, gr, b, (p.sube * 0.4).clamp(0.0, 1.0)];
    let mut poner = |x: f32, y: f32, [w, h]: [f32; 2], [u, v, u2, v2]: [f32; 4]| {
        let [_, _, z] = p.pos;
        let (c, d, a) = (pos(x, y, z), derecha * (w * 0.5 * U), arriba * (h * 0.5 * U));
        destino.cuadro([c - d - a, c + d - a, c + d + a, c - d + a], [[u, v2], [u2, v2], [u2, v], [u, v]], color);
    };
    let [x, y, _] = p.pos;
    let Some(valor) = p.valor else {
        poner(x, y, [45.0, 20.0], [0.0, 17.0 / 32.0, 32.0 / 256.0, 1.0]);
        return;
    };
    let texto = valor.to_string();
    let n = texto.len() as f32;
    let (x, y) = (x - n * 5.0 - n * p.escala * 0.125, y - n * p.escala * 0.125);
    for (i, c) in texto.chars().filter_map(|c| c.to_digit(10)).enumerate() {
        let (i, u) = (i as f32 * p.escala * 0.5, c as f32 / 16.0);
        poner(x + i, y + i, [p.escala; 2], [u, 0.0, u + 1.0 / 16.0, 0.5]);
    }
}

/// `DescribeJoint`: una cola son tramos seguidos, con una cara tumbada y otra de pie.
fn estelar(g: &Guiones, p: &Estela, reloj: f32, origen: Vec3, juntos: &mut HashMap<(i32, u8), Cuadros>) {
    let es = |t: i32| p.tipo == t;
    let (s, yo) = (g.de_estela, &p.yo);
    let (sub, tramos, tope, caras) = (leer(yo, s.sub) as i32, leer(yo, s.tramos), leer(yo, s.tope), leer(yo, s.caras) as i32);
    if tramos <= 0.0 || caras == 0 {
        return;
    }
    let (rayo, fuerza, llama) = (es(g.tipos.rayo) || es(g.tipos.rayo_alto), es(g.tipos.fuerza), es(g.tipos.llamarada) && (matches!(sub, 0..=4) || matches!(sub, 11..=13)));
    let repite = leer(yo, s.repite) != 0.0;
    let al_reves = leer(yo, s.al_reves) as i32;
    let mezcla = match leer(yo, s.mezcla) as i32 {
        2 => RECORTE,
        3 => RESTA,
        4 => SUAVE,
        _ => SUMA,
    };
    let textura = leer(yo, s.textura) as i32;
    let corre = reloj.fract();
    let luz = tres(yo, s.luz);
    let esquina = |j: usize, k: usize| tres(yo, s.cola + j * TRAMO + k * 3);
    // Un tramo que aun no tiene sitio no se dibuja (`IsValidTailQuad`).
    let vale = |j: usize| (Vec3::from(esquina(j, 0)) + Vec3::from(esquina(j, 1))).length_squared() >= 4.0;
    let destino = juntos.entry((textura, mezcla)).or_insert_with(|| Cuadros::nuevo(origen));
    for j in 0..tramos as usize {
        if !vale(j) || !vale(j + 1) {
            continue;
        }
        let n = j as f32;
        let partes = |j: f32| {
            let mut u = if repite {
                (tramos - j) / 16.0
            } else if al_reves == 3 {
                1.0 - j / (tope - 1.0)
            } else {
                (tramos - j) / (tope - 1.0)
            };
            if rayo {
                u = u * 2.0 - corre;
            }
            if llama {
                u = (tramos - j) / ((tope - 1.0) / 2.0).floor().max(1.0) - corre;
            }
            if repite { u * 2.0 - corre * 2.0 } else { u }
        };
        let (mut u1, mut u2) = (partes(n), partes(n + 1.0));
        let cuanto = |c: f32| luz.map(|l| (l * c).clamp(0.0, 1.0));
        let [r, g, b] = if fuerza && sub == 0 {
            [(tope - n) / tope * 2.0 * luz[0]; 3].map(|l| l.clamp(0.0, 1.0))
        } else if es(g.tipos.rayo_alto) && sub == 0 {
            // Una luz que baja por el rayo: lo que ya paso se queda encendido.
            let punta = luz[2];
            let v = if punta as usize == j { punta - n } else if (punta as usize) < j { 0.0 } else { 0.7 };
            [v; 3]
        } else if llama {
            cuanto((tramos - 1.0 - n) / tope * 2.0)
        } else if fuerza && sub == 1 {
            cuanto((1.0 - (tramos - n) / tramos) * 2.0)
        } else {
            cuanto(1.0)
        };
        let (mut v1, mut v2) = (0.0, 1.0);
        match al_reves {
            1 => (v1, v2) = (1.0, 0.0),
            2 => (u1, u2) = (1.0 - u1, 1.0 - u2),
            _ => {}
        }
        let punto = |j: usize, k: usize| {
            let [x, y, z] = esquina(j, k);
            pos(x, y, z)
        };
        let color = [r, g, b, 1.0];
        if caras & 1 != 0 && !(fuerza && sub == 0) {
            destino.cuadro([punto(j, 2), punto(j, 3), punto(j + 1, 3), punto(j + 1, 2)], [[u1, v2], [u1, v1], [u2, v1], [u2, v2]], color);
        }
        if caras & 2 != 0 || (fuerza && sub == 0) {
            if rayo {
                u1 += corre * 2.0;
                u2 += corre * 2.0;
            }
            destino.cuadro([punto(j, 0), punto(j, 1), punto(j + 1, 1), punto(j + 1, 0)], [[u1, v1], [u1, v2], [u2, v2], [u2, v1]], color);
        }
    }
}

/// La malla de una textura y una mezcla.
#[derive(Component)]
struct Grupo;

/// `RenderLeaves`: copos de cara a la camara, y hojas y gotas que son un cuadrito girado.
fn hojear(g: &Guiones, e: &Efectos, (derecha, arriba, origen): (Vec3, Vec3, Vec3), juntos: &mut HashMap<(i32, u8), Cuadros>) {
    let f = g.de_particula;
    let caos = matches!(e.mundo, 18..=23 | 53);
    let copos = matches!(e.mundo, 2 | 57 | 58 | 62);
    let mezcla = if copos || matches!(e.mundo, 7 | 10 | 30 | 42 | 63 | 66 | 69..=71 | 79) { SUMA } else { RECORTE };
    let (gota, chispa) = (g.tipos.gota, g.tipos.chispa);
    for h in e.hojas.iter().filter(|h| leer(h, f.vive) != 0.0) {
        let tipo = leer(h, f.tipo) as i32;
        let Some(t) = e.texturas.get(&tipo).and_then(Option::as_ref) else { continue };
        let (lugar, escala, luz) = (tres(h, f.pos), leer(h, f.escala), tres(h, f.luz));
        let destino = juntos.entry((tipo, mezcla)).or_insert_with(|| Cuadros::nuevo(origen));
        if copos {
            let d = Dibujo { textura: tipo, pos: lugar, lado: [escala; 2], luz, giro: 0.0, uv: [0.0, 0.0, 1.0, 1.0] };
            let (p, uv, c) = de_cara(&d, t, derecha, arriba);
            destino.cuadro(p, uv, c);
            continue;
        }
        let (ancho, alto) = if caos {
            (leer(h, f.fuerza), leer(h, f.fuerza + 1))
        } else if tipo == gota {
            (1.0, 20.0)
        } else if tipo == chispa {
            (escala * 2.0, escala * 4.0)
        } else {
            (3.0, 3.0)
        };
        let m = matriz(tres(h, f.angulo));
        let [x, y, z] = lugar;
        let esquina = |a: f32, b: f32| {
            let [dx, dy, dz] = rotar([a, a, b], &m);
            pos(x + dx, y + dy, z + dz)
        };
        destino.cuadro([esquina(-ancho, -alto), esquina(ancho, -alto), esquina(ancho, alto), esquina(-ancho, alto)], [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]], [1.0; 4]);
    }
}

/// Que esqueletos hacen falta en un mapa.
pub fn con_huesos(mundo: u16, tipo: u8) -> bool {
    let usa = |p: Option<&Guion>| p.is_some_and(|p| p.con_huesos);
    guiones().objeto(mundo, tipo).is_some_and(|p| p.into_iter().any(usa))
}

/// Lee el esqueleto de un modelo del mapa.
pub fn esqueleto(ruta: &Path, velocidad: f32) -> Option<Esqueleto> {
    let figura = Figura::leer(ruta).inspect_err(|e| warn!("{e}")).ok()?;
    let fotogramas = figura.acciones.first().map_or(1, |a| u32::try_from(a.claves + 1).unwrap_or(1));
    Some(Esqueleto { figura, fotogramas: if velocidad > 0.0 { fotogramas } else { 1 }, velocidad })
}
