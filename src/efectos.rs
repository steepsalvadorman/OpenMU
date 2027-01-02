//! Las particulas, el clima y lo que hace cada objeto del mapa, con los programas del original (`mu_datos::guiones`).
//!
//! Se simula en los ejes del MU, al ritmo de sus 25 fotogramas por segundo repartidos entre los nuestros, y cada
//! fotograma se dibuja todo de una vez: una malla por textura y forma de mezclarse.

use crate::{actores::{Actor, Bestia, Catalogos, Criatura, Estados, Heroe, Jugador, Nuevo}, camara::CamaraMapa, ejes::*, figuras::{Colgante, Figurante, Gesto, Huesos}, guion::Orden, hechizos::{Hechizo, Parte}, mascotas::Mascota, mapas::{Llegada, LuzSuelo, Terreno}, pasadas::{self, Imagen}, preparar::{buscar, en_medios, lamina}};
use bevy::{
    math::Affine3A,
    asset::{RenderAssetUsages, embedded_asset},
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, BlendComponent, BlendFactor, BlendOperation, BlendState, CompareFunction, Face, RenderPipelineDescriptor, SpecializedMeshPipelineError},
    shader::ShaderRef,
};
use mu_datos::{catalogo::{ENTRADA, PERSONAJES}, objetos::Arma, Figura, Mapa, Textura, guiones::{Aro, Brillo, Calca, De, Dibujo, Guion, Guiones, Juego, Memoria, Nace, NaceEfecto, NaceEstela, NaceRastro, Pasada, TRAMO, guiones, matriz, rotar}, mapa::CASILLA, textura::Marcas};
use mu_red::{Aspecto, Puesto};
use std::{collections::{HashMap, HashSet, VecDeque}, path::{Path, PathBuf}, sync::Arc};

/// La luz que se suma al suelo durante este fotograma: lugar en casillas, color y radio. Se vacia al usarla.
#[derive(Resource, Default)]
pub struct LucesVivas(pub Vec<(Vec2, Vec3, i32)>);

/// Cuanto cabecea la camara ahora, en grados (`EarthQuake`).
#[derive(Resource, Default)]
pub struct Temblor(pub f32);

/// Lo que piden los animales del ambiente, que se mueven por su cuenta: donde esta cada uno, sus estelas y sus brillos.
#[derive(Resource, Default)]
pub struct Animados {
    pub sitios: HashMap<Entity, [f32; 3]>,
    pub estelas: Vec<(Entity, NaceEstela)>,
    pub brillos: Vec<Brillo>,
}

/// Lo que piden las demas partes del juego, con su dueno: los golpes, las habilidades, las ordenes de un guion.
#[derive(Resource, Default)]
pub struct Sueltos {
    pub efectos: Vec<(NaceEfecto, Option<Entity>)>,
    pub particulas: Vec<(Nace, Option<Entity>)>,
    pub estelas: Vec<(NaceEstela, Option<Entity>)>,
    /// Los efectos que van de alguien a otro.
    pub apuntados: Vec<(NaceEfecto, Entity, Entity)>,
    /// Los gestos que hace cada uno al atacar: cual y cuantos fotogramas por segundo.
    pub gestos: Vec<(Entity, usize, f32)>,
    /// Los gestos que se piden por su numero, con la velocidad que les da el juego.
    pub acciones: Vec<(Entity, usize)>,
    /// Hasta donde ha cargado alguien su Nova.
    pub cargas: Vec<(Entity, u8)>,
    /// Las mejoras y los males que se ponen y se quitan.
    pub mejoras: Vec<(Entity, u8, bool)>,
    /// Lo que se pinta en el suelo durante este fotograma, sumando su luz.
    pub calcas: Vec<Calca>,
}

/// Las ordenes `efecto`, `particula` y `junta`, con el tipo y la variante: nacen en el heroe, como `spawn-effect`.
fn ordenes(mut recibidas: MessageReader<Orden>, heroe: Query<(Entity, &GlobalTransform, &Actor), With<Heroe>>, mut sueltos: ResMut<Sueltos>) {
    for o in recibidas.read().filter(|o| matches!(o.nombre.as_str(), "efecto" | "particula" | "junta")) {
        let Ok((yo, lugar, actor)) = heroe.single() else { continue };
        let mut n = o.resto.split_whitespace().filter_map(|n| n.parse().ok());
        let (Some(tipo), sub) = (n.next(), n.next().unwrap_or(0)) else { continue };
        let (pos, angulo, luz) = (en_mu(lugar.translation()), [0.0, 0.0, actor.giro], [1.0; 3]);
        match o.nombre.as_str() {
            "efecto" => sueltos.efectos.push((NaceEfecto { tipo, sub, pos, angulo, luz, escala: 0.0, de: De::Yo, clave: -1.0, indice: 0, clase: 0, blanco: -1 }, Some(yo))),
            "particula" => sueltos.particulas.push((Nace { tipo, sub, pos, angulo, luz, escala: 1.0, de: De::Yo }, Some(yo))),
            _ => sueltos.estelas.push((NaceEstela { tipo, sub, pos, destino: pos, angulo, escala: 10.0, clave: -1, de: De::Yo, color: None }, Some(yo))),
        }
    }
}

/// `vivos` cuenta lo que hay de cada clase, para las pruebas.
fn contar(mut recibidas: MessageReader<Orden>, e: Res<Efectos>, temblor: Res<Temblor>) {
    for _ in recibidas.read().filter(|o| o.nombre == "vivos") {
        let mut cada: std::collections::BTreeMap<i32, usize> = default();
        e.efectos.iter().filter(|x| !x.acabado).for_each(|x| *cada.entry(x.tipo).or_default() += 1);
        crate::guion::decir(&serde_json::json!({"efectos": e.efectos.len(), "particulas": e.particulas.len(), "estelas": e.estelas.len(), "rastros": e.rastros.len(), "temblor": temblor.0, "cada": cada}));
    }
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
/// Lo que no se mezcla con nada y tapa lo de detras.
pub const SOLIDO: u8 = 2;
pub const RECORTE: u8 = 3;
pub const SUMA: u8 = 4;
const RESTA: u8 = 5;
const SUAVE: u8 = 6;
/// Se suma a la mezcla de lo que tapa la pantalla, para que vaya en su propia malla.
const VELO: u8 = 16;
/// Lo que se dibuja delante de todo, aunque haya algo en medio: las cifras.
const DELANTE: u8 = 32;
/// Lo tendido sobre el suelo: fuera de su textura no hay nada.
const CALCA: u8 = 64;
/// Lo que forma parte de un cuerpo, como las capas: va con el, antes que las luces, y tapa lo de detras si no es luz.
pub const ESCRIBE: u8 = 128;

/// Un cuadro con su textura y el color de cada vertice, mezclado como pida.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
#[bind_group_data(Mezcla)]
pub struct Chispero {
    #[texture(0)]
    #[sampler(1)]
    pub textura: Handle<Image>,
    pub mezcla: u8,
    pub al_final: bool,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Mezcla(u8);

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
        if self.al_final {
            20_000.0
        } else if self.mezcla & ESCRIBE != 0 {
            if self.mezcla % VELO == SUMA { 1_000.0 } else { 900.0 }
        } else if self.mezcla == SOLIDO {
            5_000.0
        } else {
            10_000.0
        }
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(_: &MaterialPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, clave: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = (clave.bind_group_data.0 % VELO == SOLIDO).then_some(Face::Back);
        if let Some(p) = &mut d.depth_stencil {
            p.bias = default();
            if clave.bind_group_data.0 & DELANTE != 0 {
                p.depth_compare = Some(CompareFunction::Always);
            }
            if clave.bind_group_data.0 == SOLIDO || clave.bind_group_data.0 & ESCRIBE != 0 && clave.bind_group_data.0 % VELO != SUMA {
                p.depth_write_enabled = Some(true);
            }
        }
        let mezcla = clave.bind_group_data.0 % VELO;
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
            if clave.bind_group_data.0 & CALCA != 0 {
                f.shader_defs.push("CALCA".into());
            }
        }
        Ok(())
    }
}

/// Un objeto del mapa que hace algo.
struct Cosa {
    tipo: i32,
    casilla: Vec2,
    lugar: Transform,
    esqueleto: Option<Arc<Esqueleto>>,
    /// Los que no estan en el archivo del mapa se dibujan aqui.
    aparte: bool,
}

/// Los huesos de un modelo del mapa y como se mueven.
pub struct Esqueleto {
    pub figura: Figura,
    /// Los fotogramas y cuantos pasan por segundo, igual que en el sombreador.
    pub fotogramas: u32,
    pub velocidad: f32,
}

/// De quien es una particula.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Dueno {
    /// Un objeto del mapa, por su orden.
    Cosa(usize),
    Criatura(Entity),
    /// Un efecto, por su numero.
    Efecto(u32),
}

/// Lo que un programa puede saber de lo que lleva puesto un jugador.
fn vestir(g: &Guiones, c: &mut [f32], a: &Aspecto, objetos: &mu_datos::Objetos) {
    let q = g.de_persona;
    let si = |v: bool| f32::from(u8::from(v));
    let modelo = |p: Option<&Puesto>| p.map_or(-1.0, |p| (g.tipos.objeto + i32::from(p.grupo) * 512 + i32::from(p.numero)) as f32);
    let nivel = |p: Option<&Puesto>| p.map_or(0, |p| crate::vestuario::lustre(p).nivel);
    poner(c, q.clase, [f32::from(g.clase(a.clase))]);
    poner(c, q.hueso_arma, [33.0, 42.0]);
    let [derecha, izquierda] = a.armas;
    let tipo = |p: Option<Puesto>| p.map(|p| objetos.arma(p.grupo, p.numero));
    let dos = derecha.and_then(|p| objetos.objeto(p.grupo, p.numero)).is_some_and(|o| o.dos_manos);
    for (i, v) in [(q.dos_manos, dos), (q.arco, tipo(izquierda) == Some(Arma::Bow)), (q.ballesta, tipo(derecha) == Some(Arma::Crossbow))] {
        poner(c, i, [si(v)]);
    }
    poner(c, q.alas, [modelo(a.alas.as_ref())]);
    poner(c, q.montura, [modelo(a.mascota.as_ref())]);
    for (i, p) in a.armas.iter().enumerate() {
        poner(c, q.arma + i, [modelo(p.as_ref())]);
        poner(c, q.nivel_arma + i, [f32::from(nivel(p.as_ref()))]);
    }
    for (i, p) in a.ropa.iter().enumerate() {
        poner(c, q.ropa + 1 + i, [modelo(p.as_ref())]);
        poner(c, q.nivel_ropa + 1 + i, [f32::from(nivel(p.as_ref()))]);
    }
}

/// El nivel de un conjunto entero (`FullSetOf`): cada prenda con su numero y su nivel, del casco a las botas. El gladiador
/// no lleva casco; los guantes del luchador solo le faltan a uno mismo.
fn conjunto(clase: crate::vestuario::Clase, propio: bool, prendas: [Option<(u16, u8)>; 5]) -> Option<u8> {
    use crate::vestuario::Clase;
    let [.., botas] = prendas;
    let (numero, _) = botas?;
    let todas = prendas.iter().enumerate().filter(|(i, _)| !(*i == 0 && clase == Clase::Gladiador || *i == 3 && propio && clase == Clase::Luchador));
    let niveles: Option<Vec<u8>> = todas.map(|(_, p)| p.filter(|(n, l)| *n == numero && *l >= 9).map(|p| p.1)).collect();
    niveles?.into_iter().min()
}

/// Una habilidad en marcha: lo que guarda `CHARACTER` de su ataque.
struct Golpe {
    persona: Vec<f32>,
    habilidad: u16,
    blanco: Option<Entity>,
}

impl Golpe {
    /// Lo que dejan `ReceiveMagic` y `ReceiveMagicContinue` antes de mirar que habilidad es.
    fn nuevo(g: &Guiones, h: &Hechizo, jugador: Option<&Jugador>, criatura: Option<&Criatura>, segura: bool, objetos: &mu_datos::Objetos, antes: Option<&Self>) -> Self {
        let (q, mut c) = (g.de_persona, vec![0.0; g.tamano_persona]);
        let si = |v: bool| f32::from(u8::from(v));
        let [cx, cy] = q.casilla;
        let (Vec2 { x, y }, Vec2 { x: tx, y: ty }) = (h.a / CASILLA, h.a);
        for (i, v) in [(q.ultimo, -1.0), (q.exito, si(h.exito)), (q.herido, si(h.exito)), (q.blanco, if h.blanco.is_some() { 1.0 } else { -1.0 }), (cx, x.floor()), (cy, y.floor()), (q.destino, tx), (q.destino + 1, ty), (q.segura, si(segura)), (q.a_si_mismo, si(h.blanco == Some(h.quien))), (q.hueso_arma, 33.0), (q.hueso_arma + 1, 42.0), (q.arma, -1.0), (q.arma + 1, -1.0), (q.montura, -1.0), (q.alas, -1.0), (q.golpes, antes.map_or(0.0, |a| leer(&a.persona, q.golpes)))] {
            poner(&mut c, i, [v]);
        }
        if let Some(j) = jugador {
            vestir(g, &mut c, &j.aspecto, objetos);
        }
        poner(&mut c, q.monstruo, [criatura.map_or(-1.0, |c| f32::from(c.numero))]);
        Self { persona: c, habilidad: h.habilidad, blanco: h.blanco }
    }
}

/// Lo que deja un arma al moverse (`BLUR` y `OBJECT_BLUR`): una cinta entre dos puntas que se apaga por el final.
struct Rastro {
    dueno: Option<Dueno>,
    objeto: bool,
    sub: i32,
    tipo: i32,
    luz: [f32; 3],
    oscuro: bool,
    vida: i32,
    puntas: VecDeque<[[f32; 3]; 2]>,
    /// Los tramos de este fotograma de los de antes: cada fotograma del juego cambia los suyos.
    nuevos: usize,
    fresco: bool,
}

impl Rastro {
    fn poner(&mut self, r: &NaceRastro) {
        if !self.fresco {
            self.fresco = true;
            self.puntas.drain(..self.nuevos.min(self.puntas.len()));
            self.nuevos = 0;
        }
        (self.tipo, self.luz) = (r.tipo, r.luz);
        self.puntas.push_front(r.puntas);
        self.puntas.truncate(if self.objeto { 599 } else { 29 });
        self.nuevos = (self.nuevos + 1).min(self.puntas.len());
    }

    /// Pasa uno de los fotogramas de antes. Dice si sigue vivo.
    fn pasar(&mut self) -> bool {
        self.nuevos = 0;
        self.vida -= 1;
        self.puntas.pop_back();
        if self.vida > 0 {
            return true;
        }
        self.puntas.pop_back();
        !self.objeto && !self.puntas.is_empty()
    }

    fn textura(&self) -> i32 {
        let t = guiones().tipos;
        match self.tipo {
            3 => t.rastro_ancho,
            4 => t.rastro,
            5 if self.objeto => t.lava,
            5 => t.rastro + 3,
            n => t.rastro + n,
        }
    }

    fn dibujar(&self, destino: &mut Cuadros) {
        let n = self.puntas.len() as f32;
        for (j, (a, b)) in self.puntas.iter().zip(self.puntas.iter().skip(1)).enumerate() {
            let ([a1, a2], [b1, b2], j) = (*a, *b, j as f32);
            let color = |j: f32| {
                let l = if self.oscuro { 1.0 } else { (n - j) / n };
                let [r, g, b] = self.luz.map(|c| (c * l).clamp(0.0, 1.0));
                [r, g, b, 1.0]
            };
            let (i, u, v) = (destino.siguiente(), j / n, (j + 1.0) / n);
            for (p, uv, c) in [(a1, [u, 1.0], color(j)), (a2, [u, 0.0], color(j)), (b2, [v, 0.0], color(j + 1.0)), (b1, [v, 1.0], color(j + 1.0))] {
                let [x, y, z] = p;
                destino.punto(pos(x, y, z), uv, c);
            }
            destino.indices.extend([0, 1, 2, 0, 2, 3].map(|k| i + k));
        }
    }
}

/// Un efecto con modelo propio, o que solo suelta otros.
struct Efecto {
    /// Van creciendo: siempre estan en orden.
    numero: u32,
    tipo: i32,
    yo: Vec<f32>,
    dueno: Option<Dueno>,
    /// A quien apunta la habilidad que lo creo.
    blanco: Option<Entity>,
    forma: Option<Arc<Forma>>,
    /// Aun no se ha movido.
    nuevo: bool,
    /// Ya acabo, pero algo que solto sigue mirando donde estaba, como en el original.
    acabado: bool,
}

/// Un modelo que se dibuja aqui: sus puntos se colocan en cada fotograma.
struct Forma {
    figura: Figura,
    mallas: Vec<pasadas::Malla>,
    /// La textura de cada malla, entre las que se leen aqui.
    texturas: Vec<i32>,
}

impl Forma {
    /// El instante de su animacion, como lo guarda el original.
    fn momento(&self, yo: &[f32]) -> Option<(usize, f32)> {
        let o = guiones().de_objeto;
        let accion = leer(yo, o.accion) as usize;
        // La 255 quiere decir que ya termino.
        let (accion, fin) = if accion < self.figura.acciones.len() { (accion, false) } else { (0, true) };
        let a = self.figura.acciones.get(accion)?;
        Some((accion, if fin { a.claves as f32 - 0.01 } else { leer(yo, o.fotograma) }))
    }
}

/// Donde esta y como de grande es lo que guarda una memoria.
fn colocado(yo: &[f32]) -> Transform {
    let o = guiones().de_objeto;
    let [x, y, z] = tres(yo, o.pos);
    Transform { translation: pos(x, y, z), rotation: rot(tres(yo, o.angulo)), scale: Vec3::splat(leer(yo, o.escala) * U) }
}

struct Particula {
    tipo: i32,
    yo: Vec<f32>,
    dueno: Option<Dueno>,
    /// Aun no se ha movido.
    nueva: bool,
}

/// Un rayo o una estela: la cola que deja algo al moverse.
struct Estela {
    tipo: i32,
    yo: Vec<f32>,
    dueno: Option<Dueno>,
    blanco: Option<Entity>,
}

/// Una textura de efecto, ya leida.
#[derive(Clone)]
pub struct Dibujada {
    pub imagen: Handle<Image>,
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
    golpes: HashMap<Entity, Golpe>,
    /// Lo que guarda cada jugador de un fotograma a otro.
    personas: HashMap<Entity, Vec<f32>>,
    particulas: Vec<Particula>,
    estelas: Vec<Estela>,
    efectos: Vec<Efecto>,
    rastros: Vec<Rastro>,
    latido: f32,
    /// Los que naceran en el proximo fotograma, cuando este leido su modelo.
    /// Con su dueno y, si no es el de su golpe, a quien apuntan.
    pendientes: Vec<(NaceEfecto, Option<Dueno>, Option<Entity>)>,
    /// El numero del proximo.
    siguiente: u32,
    formas: HashMap<i32, Option<Arc<Forma>>>,
    /// Las texturas que no tienen numero en el original, por su archivo.
    sueltas: HashMap<PathBuf, i32>,
    hojas: Vec<Vec<f32>>,
    texturas: HashMap<i32, Option<Dibujada>>,
    brillos: Vec<Brillo>,
    velos: Vec<Velo>,
    calcas: Vec<(Calca, u8)>,
    aros: Vec<(Aro, u8)>,
    retratos: Vec<Retrato>,
    reloj: f32,
    grupos: HashMap<(i32, u8), (Entity, Handle<Mesh>)>,
}

/// Cuantas particulas caben, como en el original.
const MUCHAS: usize = 3000;
const HOJAS: usize = 200;
const ESTELAS: usize = 500;
const EFECTOS: usize = 500;
const RASTROS: usize = 1000;
/// El hueso de la mano derecha de un jugador.
const MANO: usize = 33;
/// La mejora de los maestros del juego y la que esconde a quien la lleva.
const MAESTRO: u8 = 28;
const OCULTO: u8 = 18;
/// Desde aqui se numeran las texturas que el original no numera.
const SUELTAS: i32 = 1 << 24;

/// Quien ejecuta un programa, para saber donde estan sus huesos.
#[derive(Clone, Copy)]
enum Quien<'a> {
    Nadie,
    Cosa(&'a Cosa),
    Criatura(&'a Huesos, &'a dyn Fn(Entity) -> Option<GlobalTransform>),
    Efecto(&'a Forma, Transform, Option<(usize, f32)>),
}

/// Lo que se puede preguntar sobre lo que hay alrededor.
#[derive(Default)]
struct Entorno {
    /// Clase, dueno y variante de cada efecto vivo.
    vivos: Vec<(i32, Option<Dueno>, i32)>,
    gente: Vec<(Entity, [f32; 3])>,
    estelas: Vec<(i32, Option<Dueno>, i32)>,
}

/// Una textura que cubre la pantalla: cual, que trozo, de que color y como se mezcla.
struct Velo(i32, [f32; 4], [f32; 3], u8);

/// Lo que un programa puede preguntar y pedir mientras se ejecuta.
struct Escena<'a> {
    paso: f32,
    segundos: f32,
    mapa: &'a Mapa,
    quien: Quien<'a>,
    /// Los huesos del dueno, si no son los mismos.
    suyos: Quien<'a>,
    /// Quien ejecuta y su dueno.
    yo: Option<Dueno>,
    dueno: Option<Dueno>,
    /// A quien apunta: sus huesos y quien es.
    apuntado: (Quien<'a>, Option<Dueno>),
    texturas: &'a HashMap<i32, Option<Dibujada>>,
    luces: &'a mut Vec<(Vec2, Vec3, i32)>,
    suelo: Option<&'a [[f32; 4]]>,
    entorno: Entorno,
    /// Si alguien lleva una mejora o un mal.
    lleva: Option<&'a dyn Fn(Entity, u8) -> bool>,
    nacen: Vec<(Nace, Option<Dueno>)>,
    rayos: Vec<(NaceEstela, Option<Dueno>)>,
    efectos: Vec<(NaceEfecto, Option<Dueno>)>,
    borran: Vec<(i32, Option<Option<Dueno>>, i32)>,
    borran_estelas: Vec<(i32, Option<Option<Dueno>>, i32)>,
    borran_particulas: Vec<i32>,
    puestos: Vec<(i32, [f32; 3], [f32; 3])>,
    gestos: Vec<(Option<Dueno>, i32)>,
    rastros: Vec<(NaceRastro, Option<Dueno>)>,
    borran_rastros: Vec<(Option<Dueno>, i32)>,
    /// Cuelga de la mano de su dueno, donde este en cada pose.
    empunado: bool,
    /// Sus huesos en otro fotograma.
    pose: Option<Vec<Affine3A>>,
    /// Lo que pasa de la animacion de quien ejecuta en cada fotograma.
    ritmo: f32,
    brillos: Vec<Brillo>,
    velos: Vec<Velo>,
    dibujos: Vec<(Dibujo, u8)>,
    calcas: Vec<(Calca, u8)>,
    aros: Vec<(Aro, u8)>,
    pasadas: Vec<Pasada>,
    mezcla: u8,
}

impl<'a> Escena<'a> {
    fn nueva(paso: f32, segundos: f32, mapa: &'a Mapa, texturas: &'a HashMap<i32, Option<Dibujada>>, luces: &'a mut Vec<(Vec2, Vec3, i32)>) -> Self {
        Self {
            paso,
            segundos,
            mapa,
            quien: Quien::Nadie,
            suyos: Quien::Nadie,
            yo: None,
            dueno: None,
            apuntado: (Quien::Nadie, None),
            texturas,
            luces,
            suelo: None,
            entorno: Entorno::default(),
            lleva: None,
            nacen: vec![],
            rayos: vec![],
            efectos: vec![],
            borran: vec![],
            borran_estelas: vec![],
            borran_particulas: vec![],
            puestos: vec![],
            gestos: vec![],
            rastros: vec![],
            borran_rastros: vec![],
            empunado: false,
            pose: None,
            ritmo: 0.0,
            brillos: vec![],
            velos: vec![],
            dibujos: vec![],
            calcas: vec![],
            aros: vec![],
            pasadas: vec![],
            mezcla: SUMA,
        }
    }

    /// Quien va a ejecutar lo siguiente: sus huesos, los de su dueno, y quienes son.
    fn turno(&mut self, quien: Quien<'a>, suyos: Quien<'a>, yo: Option<Dueno>, dueno: Option<Dueno>) {
        (self.quien, self.suyos, self.yo, self.dueno) = (quien, suyos, yo, dueno);
        self.apuntado = (Quien::Nadie, None);
        self.pose = None;
        self.empunado = false;
    }

    fn de(&self, de: De) -> Option<Dueno> {
        match de {
            De::Nadie => None,
            De::Yo => self.yo,
            De::Dueno | De::Cualquiera => self.dueno,
            De::Blanco => self.apuntado.1,
        }
    }

    fn cuerpo_de(&self, de: De) -> Quien<'a> {
        if de == De::Blanco { self.apuntado.0 } else { self.los_de(de == De::Dueno) }
    }

    fn los_de(&self, del_dueno: bool) -> Quien<'a> {
        if del_dueno && !matches!(self.suyos, Quien::Nadie) { self.suyos } else { self.quien }
    }
}

impl Juego for Escena<'_> {
    fn paso(&self) -> f32 {
        self.paso
    }
    fn particula(&mut self, p: Nace) {
        let d = self.de(p.de);
        self.nacen.push((p, d));
    }
    fn estela(&mut self, e: NaceEstela) {
        let d = self.de(e.de);
        self.rayos.push((e, d));
    }
    fn efecto(&mut self, e: NaceEfecto) {
        let d = self.de(e.de);
        self.efectos.push((e, d));
    }
    fn borra(&mut self, tipo: i32, de: De, sub: i32) {
        let d = (de != De::Cualquiera).then(|| self.de(de));
        self.borran.push((tipo, d, sub));
    }
    fn busca(&self, tipo: i32, de: De, sub: i32) -> bool {
        let d = self.de(de);
        self.entorno.vivos.iter().any(|(t, suyo, s)| *t == tipo && *suyo == d && (sub == -1 || *s == sub))
    }
    fn borra_estela(&mut self, tipo: i32, de: De, sub: i32) {
        let d = (de != De::Cualquiera).then(|| self.de(de));
        self.borran_estelas.push((tipo, d, sub));
    }
    fn busca_estela(&self, tipo: i32, de: De, sub: i32) -> bool {
        let d = self.de(de);
        self.entorno.estelas.iter().any(|(t, suyo, s)| *t == tipo && *suyo == d && (sub == -1 || *s == sub))
    }
    fn borra_particulas(&mut self, tipo: i32) {
        self.borran_particulas.push(tipo);
    }
    fn cerca(&self, [x, y, _]: [f32; 3], radio: f32) -> bool {
        self.entorno.gente.iter().any(|(e, [a, b, _])| self.dueno != Some(Dueno::Criatura(*e)) && (x - a).powi(2) + (y - b).powi(2) <= radio * radio)
    }
    fn estado(&self, n: i32, de: De) -> bool {
        let Some(Dueno::Criatura(quien)) = self.de(de) else { return false };
        self.lleva.is_some_and(|lleva| u8::try_from(n).is_ok_and(|n| lleva(quien, n)))
    }
    fn accion(&mut self, n: i32, de: De) {
        let d = self.de(de);
        self.gestos.push((d, n));
    }
    fn alumbra(&self, x: f32, y: f32) -> [f32; 3] {
        let Some(suelo) = self.suelo else { return [1.0; 3] };
        let (x, y) = ((x / CASILLA).clamp(0.0, 254.9), (y / CASILLA).clamp(0.0, 254.9));
        let (i, j, fx, fy) = (x as usize, y as usize, x.fract(), y.fract());
        let en = |i: usize, j: usize| suelo.get(j * 256 + i).copied().unwrap_or([0.0; 4]);
        let (a, b, c, d) = (en(i, j), en(i + 1, j), en(i, j + 1), en(i + 1, j + 1));
        let mezcla = |k: usize| {
            let de = |v: [f32; 4]| v.get(k).copied().unwrap_or(0.0);
            (de(a) * (1.0 - fx) + de(b) * fx) * (1.0 - fy) + (de(c) * (1.0 - fx) + de(d) * fx) * fy
        };
        [mezcla(0), mezcla(1), mezcla(2)]
    }
    fn claves_de(&self, de: De, accion: i32) -> f32 {
        match self.cuerpo_de(de) {
            Quien::Criatura(h, _) => usize::try_from(accion).map_or(1.0, |a| h.claves_de(a) as f32),
            _ => self.claves(accion),
        }
    }
    fn claves(&self, accion: i32) -> f32 {
        let Quien::Efecto(f, ..) = self.quien else { return 1.0 };
        usize::try_from(accion).ok().and_then(|a| f.figura.acciones.get(a)).map_or(1.0, |a| a.claves as f32)
    }
    fn calca(&mut self, c: Calca) {
        self.calcas.push((c, self.mezcla));
    }
    fn aro(&mut self, a: Aro) {
        self.aros.push((a, self.mezcla));
    }
    fn pasada(&mut self, p: Pasada) {
        self.pasadas.push(p);
    }
    fn objeto(&mut self, tipo: i32, pos: [f32; 3], angulo: [f32; 3]) {
        self.puestos.push((tipo, pos, angulo));
    }
    fn malla_llamada(&self, nombre: &str) -> i32 {
        let Quien::Efecto(f, ..) = self.quien else { return -1 };
        f.mallas.iter().zip(&f.figura.mallas).find(|(m, g)| m.nombre.eq_ignore_ascii_case(nombre) || g.material.eq_ignore_ascii_case(nombre)).map_or(-1, |(m, _)| i32::from(m.numero))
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
    fn hueso(&self, n: i32, p: [f32; 3], de: De) -> Option<[f32; 3]> {
        let n = usize::try_from(n).ok()?;
        let donde = match self.cuerpo_de(de) {
            Quien::Nadie => return None,
            Quien::Efecto(f, lugar, momento) => lugar.transform_point(f.figura.esqueleto(momento).get(n)?.transform_point3(p.into())),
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
    fn pose(&mut self, cuadro: f32, del_dueno: bool) {
        let mano = self.pose.as_ref().and_then(|p| p.get(MANO)).filter(|_| self.empunado && !del_dueno).copied();
        self.pose = match self.los_de(del_dueno) {
            _ if cuadro < 0.0 => None,
            Quien::Criatura(h, donde) => {
                let (cuerpo, huesos) = h.en_pose(cuadro);
                donde(cuerpo).map(|g| huesos.into_iter().map(|m| g.affine() * Affine3A::from_mat4(m)).collect())
            }
            Quien::Efecto(f, lugar, Some((accion, _))) => {
                let g = mano.map_or_else(|| GlobalTransform::from(lugar).affine(), |m| m * sin_giro());
                Some(f.figura.esqueleto(Some((accion, cuadro))).into_iter().map(|m| g * Affine3A::from_mat4(m)).collect())
            }
            _ => None,
        };
    }
    fn hueso_en_pose(&self, n: i32, p: [f32; 3]) -> Option<[f32; 3]> {
        let Some(pose) = &self.pose else { return self.hueso(n, p, De::Yo) };
        Some(en_mu(pose.get(usize::try_from(n).ok()?)?.transform_point3(p.into())))
    }
    fn ritmo(&self) -> f32 {
        self.ritmo
    }
    fn rastro(&mut self, r: NaceRastro) {
        let d = self.de(r.de);
        self.rastros.push((r, d));
    }
    fn borra_rastros(&mut self, de: De, sub: i32) {
        let d = self.de(de);
        self.borran_rastros.push((d, sub));
    }
    fn hueso_llamado(&self, nombre: &str) -> i32 {
        let n = match self.quien {
            Quien::Nadie => None,
            Quien::Cosa(c) => c.esqueleto.as_ref().and_then(|e| e.figura.huesos.iter().position(|h| h.nombre == nombre)),
            Quien::Criatura(h, _) => h.llamada(nombre),
            Quien::Efecto(f, ..) => f.figura.huesos.iter().position(|h| h.nombre == nombre),
        };
        // Como `FindBoneOrRoot`: el que no esta es el primero.
        n.and_then(|n| i32::try_from(n).ok()).unwrap_or(0)
    }
    fn cuantos_huesos(&self, de: De) -> i32 {
        let n = match self.cuerpo_de(de) {
            Quien::Nadie => 1,
            Quien::Cosa(c) => c.esqueleto.as_ref().map_or(1, |e| e.figura.huesos.len()),
            Quien::Criatura(h, _) => h.cuantas(),
            Quien::Efecto(f, ..) => f.figura.huesos.len(),
        };
        i32::try_from(n).unwrap_or(1)
    }
    fn tamano(&self, textura: i32) -> [f32; 2] {
        self.texturas.get(&textura).and_then(Option::as_ref).map_or([64.0; 2], |t| t.tamano)
    }
}

/// Un lugar del motor en los ejes del MU.
pub fn en_mu(v: Vec3) -> [f32; 3] {
    [v.x / U, -v.z / U, v.y / U]
}

/// La memoria del dueno de una particula, si sigue ahi.
fn de_dueno<'a>(d: Option<Dueno>, suyas: &'a mut [Vec<f32>], criaturas: &'a mut HashMap<Entity, Vec<f32>>, efectos: &'a mut [Efecto]) -> Option<&'a mut [f32]> {
    match d? {
        Dueno::Efecto(n) => efectos.binary_search_by_key(&n, |e| e.numero).ok().and_then(|i| efectos.get_mut(i)).map(|e| &mut e.yo),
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
            golpes: HashMap::new(),
            personas: HashMap::new(),
            particulas: vec![],
            estelas: vec![],
            efectos: vec![],
            rastros: vec![],
            latido: 0.0,
            pendientes: vec![],
            siguiente: 1,
            formas: HashMap::new(),
            sueltas: HashMap::new(),
            hojas: vec![],
            texturas: HashMap::new(),
            brillos: vec![],
            velos: vec![],
            calcas: vec![],
            aros: vec![],
            retratos: vec![],
            reloj: 0.0,
            grupos: HashMap::new(),
        }
    }

    /// El modelo de una clase de efecto; se lee la primera vez que hace falta.
    fn forma(&mut self, tipo: i32, imagenes: &mut Assets<Image>) -> Option<Arc<Forma>> {
        if let Some(f) = self.formas.get(&tipo) {
            return f.clone();
        }
        let leida = guiones().modelo(tipo).and_then(|n| {
            let ruta = mu_datos::hallar(&self.datos.join(n))?;
            let figura = Figura::leer(&ruta).inspect_err(|e| warn!("{e}")).ok()?;
            let dir = ruta.parent()?;
            let mallas = figura.mallas.iter().map(|m| pasadas::Malla {
                numero: m.numero,
                textura: m.numero_textura,
                nombre: m.nombre_textura.split('.').next().unwrap_or_default().to_owned(),
                marcas: Marcas::de(&m.nombre_textura),
            });
            let mallas = mallas.collect();
            let texturas = figura.mallas.iter().map(|m| self.buscar(dir, m.textura.as_deref(), &m.nombre_textura).map_or(-1, |t| self.suelta(&t, imagenes)));
            Some(Arc::new(Forma { texturas: texturas.collect(), mallas, figura }))
        });
        self.formas.insert(tipo, leida.clone());
        leida
    }

    /// La imagen de una malla: la que nombra el modelo o, si no dice donde esta, la primera que se llame igual.
    fn buscar(&self, dir: &Path, junto: Option<&str>, nombre: &str) -> Option<PathBuf> {
        if let Some(t) = junto.and_then(|t| mu_datos::hallar(&dir.join(t))) {
            return Some(t);
        }
        let nombre = nombre.split('.').next().filter(|n| !n.is_empty())?;
        let otras = ["Skill", "Effect", "Item", "Monster", "NPC", "Object31", "Object1", "Object8", "Object11"].map(|d| self.datos.join(d));
        std::iter::once(dir.to_owned()).chain(otras).find_map(|d| buscar(&d, nombre, &["jpg", "png", "tga"]))
    }

    /// El numero de una textura que solo se conoce por su archivo.
    fn suelta(&mut self, ruta: &Path, imagenes: &mut Assets<Image>) -> i32 {
        if let Some(n) = self.sueltas.get(ruta) {
            return *n;
        }
        let n = SUELTAS + i32::try_from(self.sueltas.len()).unwrap_or_default();
        self.sueltas.insert(ruta.to_owned(), n);
        let leida = abrir(ruta, imagenes);
        self.texturas.insert(n, leida);
        n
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
            abrir(&ruta, imagenes)
        });
        self.texturas.insert(tipo, leida);
    }
}

pub fn abrir(ruta: &Path, imagenes: &mut Assets<Image>) -> Option<Dibujada> {
    let ruta = mu_datos::hallar(ruta)?;
    let t = Textura::leer(&ruta).inspect_err(|e| warn!("{e}")).ok()?;
    let tamano = [t.ancho as f32, t.alto as f32];
    let suma = ruta.extension().is_some_and(|e| e.eq_ignore_ascii_case("jpg"));
    Some(Dibujada { imagen: imagenes.add(lamina(t)), tamano, suma })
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
            .init_resource::<Temblor>()
            .init_resource::<Sueltos>()
            .init_resource::<Puntos>()
            .add_systems(Update, (ordenes, contar, llegar, vivir.run_if(resource_exists::<Terreno>).after(crate::combate::gesticular)).chain())
            .add_systems(PostUpdate, (iluminar_suelo, pintar.after(crate::camara::seguir).before(TransformSystems::Propagate)));
    }
}

/// Al llegar a un mapa se crean sus objetos y se olvida lo anterior.
fn llegar(mut llegadas: MessageReader<Llegada>, terreno: Option<Res<Terreno>>, mut efectos: ResMut<Efectos>, mut commands: Commands, esqueletos: Option<Res<Esqueletos>>, mut imagenes: ResMut<Assets<Image>>) {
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
    e.efectos.clear();
    e.rastros.clear();
    e.pendientes.clear();
    e.golpes.clear();
    e.personas.clear();
    // Las que son de un mapa cambian con el: se vuelven a leer.
    let (antes, ahora) = (e.mundo, mundo_de(&t.lugar.mapas));
    e.texturas.retain(|t, _| *t >= SUELTAS || [antes, ahora].iter().all(|m| g.textura(*m, *t).is_some_and(|(_, suya)| !suya)));
    e.mundo = ahora;
    poner(&mut e.memoria.globales, g.globales.mundo, [f32::from(e.mundo)]);
    let o = g.de_objeto;
    let (mundo, mut luces) = (e.mundo, vec![]);
    let mut escena = Escena::nueva(1.0, 0.0, &t.mapa, &e.texturas, &mut luces);
    if let Some(p) = g.puestos(mundo) {
        p.correr(&mut escena, &mut e.memoria, &mut [], None, &[]);
    }
    let aparte = std::mem::take(&mut escena.puestos).into_iter().map(|(tipo, pos, angulo)| (tipo, pos, angulo, 1.0, true));
    let todos = t.mapa.objetos.iter().map(|x| (i32::from(x.tipo), x.pos, x.angulo, x.escala, false)).chain(aparte);
    let mut nuevas = vec![];
    for (tipo, lugar, angulo, escala, aparte) in todos {
        let programas = g.objeto(mundo, tipo).unwrap_or_default();
        let [mover, ver, crear] = programas;
        // Los que solo cambian como se dibujan los lleva `pasadas`.
        if !aparte && ![mover, ver].into_iter().flatten().any(|p| p.suelta) {
            continue;
        }
        let [px, py, pz] = lugar;
        let mut yo = g.objeto_nuevo();
        // Lo que deja `CreateObject`.
        poner(&mut yo, o.tipo, [tipo as f32]);
        poner(&mut yo, o.escala, [escala]);
        poner(&mut yo, o.pos, lugar);
        poner(&mut yo, o.angulo, angulo);
        let c = Cosa {
            tipo,
            casilla: Vec2::new(px, py) / CASILLA,
            lugar: colocado(&yo),
            esqueleto: u8::try_from(tipo).ok().zip(esqueletos.as_ref()).and_then(|(t, e)| e.0.get(&t).cloned()),
            aparte,
        };
        if let Some(crear) = crear {
            let [a, b, d] = angulo;
            crear.correr(&mut escena, &mut e.memoria, &mut yo, None, &[px, py, pz, a, b, d, escala]);
        }
        nuevas.push((c, yo));
    }
    e.pendientes = escena.efectos.drain(..).map(|(n, d)| (n, d, None)).collect();
    (e.cosas, e.suyas) = nuevas.into_iter().unzip();
    for tipo in e.cosas.iter().filter(|c| c.aparte).map(|c| c.tipo).collect::<Vec<_>>() {
        e.forma(tipo, &mut imagenes);
    }
}

/// Los esqueletos de los objetos cuyos efectos salen de un hueso.
#[derive(Resource, Default)]
pub struct Esqueletos(pub HashMap<u8, Arc<Esqueleto>>);

/// Hasta donde trabajan los objetos desde el heroe, en casillas.
const LEJOS: f32 = 26.0;

/// Un modelo que cuelga de un hueso no lleva el giro con que el suyo pasa a los ejes del motor.
fn sin_giro() -> Affine3A {
    Affine3A::from_rotation_x(std::f32::consts::FRAC_PI_2)
}

/// De quien es una montura, que cuelga de el, o una mascota, que va suelta.
fn jinete_de(padre: Option<&ChildOf>, m: Option<&Mascota>) -> Option<Entity> {
    m.map(|m| m.dueno).or(padre.map(ChildOf::parent))
}

/// Un fotograma de todos los objetos, las particulas y el clima.
fn vivir(
    tiempo: Res<Time>,
    terreno: Res<Terreno>,
    heroe: Query<&Transform, With<Heroe>>,
    camara: Single<(&Camera, &GlobalTransform), With<CamaraMapa>>,
    (lugares, colgantes, bestias): (Query<&GlobalTransform>, Query<(&Colgante, &Huesos)>, Query<(Entity, Option<&ChildOf>, &Figurante, &Gesto, &Huesos, Option<&Mascota>, &GlobalTransform), With<Bestia>>),
    todos: Query<(Entity, &Actor, Option<&Criatura>, Option<(&Gesto, &Huesos)>, &GlobalTransform)>,
    (estados, nuevos, famas): (Query<&Estados>, Query<(), With<Nuevo>>, Query<&crate::nombres::Fama>),
    luz: Option<Res<LuzSuelo>>,
    (catalogos, ajustes): (Res<Catalogos>, Res<crate::ajustes::Ajustes>),
    (mut animados, mut sueltos): (ResMut<Animados>, ResMut<Sueltos>),
    (mut hechizos, ficha): (MessageReader<Hechizo>, Res<crate::combate::Ficha>),
    (jugadores, bolsa): (Query<(&Jugador, Has<Heroe>)>, Res<crate::bolsa::Bolsa>),
    (mut puntos, mut temblor): (ResMut<Puntos>, ResMut<Temblor>),
    mut efectos: ResMut<Efectos>,
    mut luces: ResMut<LucesVivas>,
    mut imagenes: ResMut<Assets<Image>>,
) {
    let (g, e) = (guiones(), &mut *efectos);
    let paso = (tiempo.delta_secs() * 25.0).clamp(0.0, 1.0);
    // Dos horas caben sin perder milesimas.
    e.reloj = (e.reloj + tiempo.delta_secs()) % 7200.0;
    let (camara, ojo) = *camara;
    // En los escenarios de antes del mundo no hay heroe, y se ve hasta el cielo del fondo.
    let escenario = [ENTRADA, PERSONAJES].contains(&terreno.lugar.carpeta);
    let lejos = if escenario { 120.0 } else { LEJOS };
    let centro = heroe.iter().next().map_or(ojo.translation() - if escenario { Vec3::ZERO } else { crate::camara::MIRA.normalize() * 13.0 }, |h| h.translation);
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
    for (i, v) in [(c.reloj, e.reloj * 1000.0), (c.paso, paso), (c.suelo, f32::from(pisa)), (c.ataque, f32::from(ficha.velocidad)), (c.magia, f32::from(ficha.velocidad_magica)), (c.pulso, if pulso > 40.0 { 0.0 } else { pulso + paso })] {
        poner(&mut e.memoria.globales, i, [v]);
    }
    poner(&mut e.memoria.globales, c.camara, en_mu(ojo.translation()));
    e.latido += paso;
    let tic = e.latido >= 1.0;
    if tic {
        e.latido -= 1.0;
    }
    poner(&mut e.memoria.globales, c.tic, [f32::from(u8::from(tic))]);
    // Cada fotograma de los de antes lo calma, y los efectos lo avivan.
    if tic {
        let t = leer(&e.memoria.globales, c.terremoto);
        temblor.0 = t;
        poner(&mut e.memoria.globales, c.terremoto, [t * 0.2]);
    }

    // Los efectos que nacen: su modelo se lee antes de empezar.
    let mut cuerpos: Vec<(u32, Option<Arc<Forma>>)> = e.efectos.iter().map(|x| (x.numero, x.forma.clone())).collect();
    let mut nacientes = std::mem::take(&mut e.pendientes);
    nacientes.extend(sueltos.efectos.drain(..).map(|(n, d)| (n, d.map(Dueno::Criatura), None)));
    nacientes.extend(sueltos.apuntados.drain(..).map(|(n, d, b)| (n, Some(Dueno::Criatura(d)), Some(b))));
    nacientes.truncate(EFECTOS.saturating_sub(e.efectos.len()));
    for (n, ..) in &nacientes {
        cuerpos.push((e.siguiente, e.forma(n.tipo, &mut imagenes)));
        e.siguiente = e.siguiente.wrapping_add(1).max(1);
    }

    let o = g.de_objeto;
    let donde = |h: Entity| lugares.get(h).ok().copied();
    // Los huesos de quien este a la vista, sea persona, monstruo o montura.
    let cuerpo_de = |e: Entity| todos.get(e).ok().and_then(|t| t.3).map(|c| c.1).or_else(|| bestias.get(e).ok().map(|b| b.4));
    let se_ve = |p: Vec3, x: f32, y: f32| camara.world_to_ndc(ojo, p).is_some_and(|p| p.x.abs() < x && p.y.abs() < y);
    let lleva = |q: Entity, n: u8| estados.get(q).is_ok_and(|e| e.0.contains(&n));
    let mut escena = Escena::nueva(paso, tiempo.elapsed_secs_wrapped(), &terreno.mapa, &e.texturas, &mut luces.0);
    escena.suelo = luz.as_ref().map(|l| &*l.base);
    escena.entorno.vivos = e.efectos.iter().filter(|x| !x.acabado).map(|x| (x.tipo, x.dueno, leer(&x.yo, o.sub) as i32)).collect();
    escena.entorno.estelas = e.estelas.iter().map(|x| (x.tipo, x.dueno, leer(&x.yo, g.de_estela.sub) as i32)).collect();
    escena.lleva = Some(&lleva);
    escena.entorno.gente = todos.iter().map(|(a, .., t)| (a, en_mu(t.translation()))).collect();
    // De quien son los huesos de un dueno.
    let huesos_de = |d: Option<Dueno>, efectos: &[Efecto]| -> Option<(usize, Transform, Option<(usize, f32)>)> {
        let Dueno::Efecto(n) = d? else { return None };
        let (i, x) = (cuerpos.binary_search_by_key(&n, |c| c.0).ok()?, efectos.binary_search_by_key(&n, |x| x.numero).ok()?);
        let yo = &efectos.get(x)?.yo;
        Some((i, colocado(yo), cuerpos.get(i)?.1.as_ref()?.momento(yo)))
    };

    // Los objetos: lo que hacen siempre y lo que sueltan cuando se ven.
    for (i, (cosa, suyo)) in e.cosas.iter().zip(&mut e.suyas).enumerate() {
        if cosa.casilla.distance_squared(casilla) > lejos * lejos {
            poner(suyo, o.se_ve, [0.0]);
            continue;
        }
        let Some([mover, ver, _]) = g.objeto(e.mundo, cosa.tipo) else { continue };
        let visto = se_ve(cosa.lugar.translation, 1.25, 1.4);
        poner(suyo, o.se_ve, [f32::from(u8::from(visto))]);
        escena.turno(Quien::Cosa(cosa), Quien::Nadie, Some(Dueno::Cosa(i)), Some(Dueno::Cosa(i)));
        for p in mover.into_iter().chain(ver.filter(|_| visto)) {
            p.correr(&mut escena, &mut e.memoria, suyo, None, &[]);
        }
    }

    // Los monstruos y los vendedores.
    e.criaturas.retain(|c, _| todos.contains(*c) || bestias.contains(*c) || animados.sitios.contains_key(c));
    for (a, sitio) in &animados.sitios {
        let suyo = e.criaturas.entry(*a).or_insert_with(|| g.objeto_nuevo());
        poner(suyo, o.pos, *sitio);
        poner(suyo, o.ojo, *sitio);
        poner(suyo, o.luz, [1.0; 3]);
    }
    escena.rayos.extend(animados.estelas.drain(..).map(|(a, n)| (n, Some(Dueno::Criatura(a)))));
    escena.brillos.append(&mut animados.brillos);
    escena.rayos.extend(sueltos.estelas.drain(..).map(|(n, d)| (n, d.map(Dueno::Criatura))));
    escena.nacen.extend(sueltos.particulas.drain(..).map(|(n, d)| (n, d.map(Dueno::Criatura))));
    // Las habilidades que empiezan.
    let mut empiezan: HashMap<Entity, Vec<Parte>> = HashMap::new();
    for h in hechizos.read() {
        let Ok((_, actor, criatura, cuerpo, _)) = todos.get(h.quien) else { continue };
        empiezan.entry(h.quien).or_default().push(h.parte);
        // Lo que crea un golpe del luchador no lo vuelve a empezar.
        if let Some(x) = e.golpes.get_mut(&h.quien).filter(|x| h.parte == Parte::Efecto && x.habilidad == h.habilidad) {
            x.blanco = h.blanco;
            continue;
        }
        let mut golpe = Golpe::nuevo(g, h, jugadores.get(h.quien).ok().map(|j| j.0), criatura, actor.estado.segura, &catalogos.objetos, e.golpes.get(&h.quien));
        // Los monstruos llevan las armas donde dice su modelo.
        if let Some((m, (_, huesos))) = criatura.and_then(|c| catalogos.monstruos.de(c.numero)).zip(cuerpo) {
            for (i, mano) in m.manos.iter().enumerate() {
                if let Some(n) = mano.as_deref().and_then(|m| huesos.union(m)) {
                    poner(&mut golpe.persona, g.de_persona.hueso_arma + i, [n as f32]);
                }
            }
        }
        e.golpes.insert(h.quien, golpe);
    }
    e.golpes.retain(|q, _| todos.contains(*q));
    // Las armas, las alas y los adornos que sueltan algo.
    let armados: Vec<(&Colgante, &Huesos)> = colgantes.iter().filter(|(c, _)| g.prenda(c.tipo).iter().any(Option::is_some)).collect();
    // De quien cuelga algo ahora mismo.
    let duenos: HashSet<Entity> = nacientes.iter().map(|n| n.1).chain(nacientes.iter().map(|n| n.2.map(Dueno::Criatura))).chain(e.efectos.iter().map(|x| x.dueno)).chain(e.particulas.iter().map(|x| x.dueno)).chain(e.estelas.iter().map(|x| x.dueno)).chain(escena.nacen.iter().map(|n| n.1)).chain(escena.rayos.iter().map(|n| n.1))
        .filter_map(|d| if let Some(Dueno::Criatura(c)) = d { Some(c) } else { None })
        .chain(sueltos.mejoras.iter().map(|m| m.0))
        .chain(sueltos.cargas.iter().map(|c| c.0))
        .chain(armados.iter().map(|(c, _)| c.dueno))
        .chain(bestias.iter().filter_map(|b| jinete_de(b.1, b.5)))
        .chain(e.golpes.iter().filter(|(q, x)| empiezan.contains_key(*q) || leer(&x.persona, g.de_persona.ataque) >= 1.0).flat_map(|(q, g)| [Some(*q), g.blanco]).flatten())
        .collect();
    for (entidad, actor, criatura, cuerpo, lugar) in &todos {
        let numero = criatura.map(|c| c.numero);
        let programa = match numero {
            Some(n) => g.monstruo(e.mundo, n),
            None => g.jugador(),
        };
        let p = lugar.translation();
        let visto = se_ve(p, 1.2, 1.3);
        let estrena = !e.criaturas.contains_key(&entidad) && cuerpo.is_some();
        let nace = estrena && nuevos.contains(entidad);
        let [cuelga, surge] = numero.filter(|_| estrena).map_or([None; 2], |n| g.aparece(n));
        let aparece: Vec<_> = cuelga.into_iter().chain(surge.filter(|_| nace)).collect();
        let invocado = nace && criatura.is_some_and(|c| c.dueno.is_some());
        if !duenos.contains(&entidad) && aparece.is_empty() && !invocado && (programa.is_none() || !visto) {
            continue;
        }
        let monstruo = numero.and_then(|n| catalogos.monstruos.de(n));
        let suyo = e.criaturas.entry(entidad).or_insert_with(|| {
            let mut v = g.objeto_nuevo();
            poner(&mut v, o.tipo, [g.especie(numero) as f32]);
            poner(&mut v, o.velocidad, [0.0]);
            poner(&mut v, o.escala, [monstruo.map_or(if criatura.is_some() { 1.0 } else { 0.9 }, |m| m.escala)]);
            // Visto en el original: las llamas del Lich Maldito llevan toda la luz.
            poner(&mut v, o.luz, [1.0; 3]);
            v
        });
        poner(suyo, o.pos, en_mu(p));
        poner(suyo, o.angulo, [0.0, 0.0, monstruo.and_then(|m| m.mira).unwrap_or(actor.giro)]);
        poner(suyo, o.se_ve, [f32::from(u8::from(visto))]);
        let Some((gesto, huesos)) = cuerpo else { continue };
        poner(suyo, o.accion, [gesto.accion as f32]);
        poner(suyo, o.fotograma, [huesos.cuadro_de(gesto.accion)]);
        if invocado {
            let (pos, angulo) = (tres(suyo, o.pos), tres(suyo, o.angulo));
            e.pendientes.push((NaceEfecto { tipo: g.tipos.circulo, sub: 0, pos, angulo, luz: [1.0; 3], escala: 0.0, de: De::Yo, clave: -1.0, indice: 0, clase: 0, blanco: -1 }, Some(Dueno::Criatura(entidad)), None));
            escena.nacen.push((Nace { tipo: g.tipos.invocacion, sub: 2, pos, angulo, luz: [1.0; 3], escala: 1.0, de: De::Yo }, Some(Dueno::Criatura(entidad))));
        }
        // Lo que lleva puesto un jugador.
        if let Ok((j, heroe)) = jugadores.get(entidad) {
            let persona = e.personas.entry(entidad).or_insert_with(|| vec![0.0; g.tamano_persona]);
            vestir(g, persona, &j.aspecto, &catalogos.objetos);
            // De uno mismo se sabe el nivel exacto.
            let prendas = std::array::from_fn(|i| {
                if heroe {
                    let o = bolsa.mochila.get(&(i as u8 + 2))?;
                    return Some((o.numero, o.nivel));
                }
                let p = j.aspecto.ropa.get(i)?.as_ref()?;
                Some((p.numero, crate::vestuario::lustre(p).nivel))
            });
            let q = g.de_persona;
            let nivel = conjunto(crate::vestuario::clase(j.aspecto.clase).0, heroe, prendas);
            poner(persona, q.completo, [f32::from(u8::from(nivel.is_some()))]);
            poner(persona, q.nivel_conjunto, [f32::from(nivel.unwrap_or(0))]);
            poner(persona, q.segura, [f32::from(u8::from(actor.estado.segura))]);
            poner(persona, q.turno, [f32::from((actor.id.wrapping_mul(37) % 256) as u8)]);
            poner(persona, q.lanzada, [e.golpes.get(&entidad).map_or(0.0, |g| f32::from(g.habilidad))]);
            if let Some(Some(b)) = j.aspecto.ropa.last() {
                poner(persona, q.color_conjunto, catalogos.objetos.color(b.grupo, b.numero));
            }
            std::mem::swap(&mut e.memoria.persona, persona);
        }
        escena.ritmo = gesto.velocidad / 25.0;
        for programa in programa.filter(|_| visto).into_iter().chain(aparece) {
            escena.turno(Quien::Criatura(huesos, &donde), Quien::Nadie, Some(Dueno::Criatura(entidad)), Some(Dueno::Criatura(entidad)));
            programa.correr(&mut escena, &mut e.memoria, suyo, None, &[]);
        }
        if let Some(persona) = e.personas.get_mut(&entidad) {
            std::mem::swap(&mut e.memoria.persona, persona);
        }
    }
    e.personas.retain(|q, _| todos.contains(*q));
    for (prenda, suyos) in armados {
        let Some(yo) = e.criaturas.get_mut(&prenda.dueno).filter(|x| leer(x, o.se_ve) != 0.0) else { continue };
        let Ok((_, _, criatura, Some((_, huesos)), _)) = todos.get(prenda.dueno) else { continue };
        let persona = e.personas.entry(prenda.dueno).or_insert_with(|| vec![0.0; g.tamano_persona]);
        let q = g.de_persona;
        if let Some((m, hueso, nivel)) = prenda.mano {
            poner(persona, q.mano, [m as f32]);
            poner(persona, q.hueso_arma + m, [hueso as f32]);
            poner(persona, q.nivel_arma + m, [f32::from(nivel)]);
        }
        // Las armas de un asesino no brillan.
        let asesino = criatura.and_then(|c| catalogos.monstruos.de(c.numero)).is_some_and(|m| m.asesino);
        let fama = if asesino { 6 } else if heroe.contains(prenda.dueno) { ficha.estado } else { famas.get(prenda.dueno).map_or(0, |f| f.0) };
        poner(persona, q.fama, [f32::from(fama)]);
        std::mem::swap(&mut e.memoria.persona, persona);
        let d = Some(Dueno::Criatura(prenda.dueno));
        escena.turno(Quien::Criatura(huesos, &donde), Quien::Criatura(suyos, &donde), d, d);
        let [puesta, brilla] = g.prenda(prenda.tipo);
        for p in puesta.into_iter().chain(brilla.filter(|_| prenda.mano.is_some())) {
            p.correr(&mut escena, &mut e.memoria, yo, None, &[]);
        }
        std::mem::swap(&mut e.memoria.persona, persona);
    }

    // Las monturas y las mascotas: su jinete es su dueno.
    for (bestia, padre, figura, gesto, huesos, mascota, lugar) in &bestias {
        let (Some((tipo, p)), Some(jinete)) = (g.montura(&figura.esqueleto), jinete_de(padre, mascota)) else { continue };
        let Some(mut suyo) = e.criaturas.get_mut(&jinete).filter(|x| leer(x, o.se_ve) != 0.0).map(std::mem::take) else { continue };
        let yo = e.criaturas.entry(bestia).or_insert_with(|| g.objeto_nuevo());
        poner(yo, o.tipo, [tipo as f32]);
        poner(yo, o.vive, [1.0]);
        poner(yo, o.se_ve, [1.0]);
        poner(yo, o.luz, [1.0; 3]);
        if let Some(m) = mascota {
            // Las que recogen cosas preguntan que estan haciendo.
            if figura.esqueleto.starts_with("Item/") {
                poner(yo, o.sub, [m.tarea()]);
            }
            poner(yo, o.escala, [lugar.scale().x / U]);
            poner(yo, o.pos, en_mu(lugar.translation()));
            poner(yo, o.angulo, [0.0, 0.0, m.giro]);
        } else {
            poner(yo, o.escala, [1.0]);
            poner(yo, o.pos, tres(&suyo, o.pos));
            poner(yo, o.angulo, tres(&suyo, o.angulo));
        }
        poner(yo, o.accion, [gesto.accion as f32]);
        poner(yo, o.fotograma, [huesos.cuadro()]);
        escena.turno(Quien::Criatura(huesos, &donde), Quien::Nadie, Some(Dueno::Criatura(bestia)), Some(Dueno::Criatura(jinete)));
        p.correr(&mut escena, &mut e.memoria, yo, Some(&mut suyo), &[]);
        e.criaturas.insert(jinete, suyo);
    }

    for (q, n) in sueltos.cargas.drain(..) {
        if let Some(suyo) = e.criaturas.get_mut(&q) {
            poner(suyo, o.carga, [f32::from(n)]);
        }
    }

    // Las mejoras que se ponen y se quitan.
    for (q, n, pone) in std::mem::take(&mut sueltos.mejoras) {
        let Some(suyo) = e.criaturas.get_mut(&q) else { continue };
        let cuerpo = cuerpo_de(q).map_or(Quien::Nadie, |c| Quien::Criatura(c, &donde));
        let [al_poner, al_quitar] = g.mejora(n);
        if let Some(p) = if pone { al_poner } else { al_quitar } {
            escena.turno(cuerpo, Quien::Nadie, Some(Dueno::Criatura(q)), Some(Dueno::Criatura(q)));
            p.correr(&mut escena, &mut e.memoria, suyo, None, &[]);
        }
    }

    // Las habilidades en marcha: el paquete, lo que dura el ataque y el golpe (`MoveCharacter`).
    // Lo que va en la mano de alguien.
    let en_mano = |tipo: i32, d: Option<Dueno>| {
        let Some(Dueno::Criatura(q)) = d.filter(|_| tipo == g.tipos.empunado) else { return None };
        Some(GlobalTransform::from(donde(cuerpo_de(q)?.junta(MANO)?)?.affine() * sin_giro()).compute_transform())
    };
    let huesos_persona = |p: Entity| cuerpo_de(p).map_or(Quien::Nadie, |c| Quien::Criatura(c, &donde));
    for (q, golpe) in &mut e.golpes {
        let partes = empiezan.get(q);
        if partes.is_none() && leer(&golpe.persona, g.de_persona.ataque) < 1.0 {
            continue;
        }
        let Some([dirigida, suelta, dura, da]) = g.habilidad(golpe.habilidad) else { continue };
        let Some(mut yo) = e.criaturas.get_mut(q).map(std::mem::take) else { continue };
        poner(&mut yo, o.apunta, [if golpe.blanco.is_some() { 0.0 } else { -1.0 }]);
        // Sobre si mismo trabaja con una copia.
        let mut otro = golpe.blanco.and_then(|b| if b == *q { Some(yo.clone()) } else { e.criaturas.get_mut(&b).map(std::mem::take) });
        escena.turno(huesos_persona(*q), golpe.blanco.map_or(Quien::Nadie, huesos_persona), Some(Dueno::Criatura(*q)), golpe.blanco.map(Dueno::Criatura));
        std::mem::swap(&mut e.memoria.persona, &mut golpe.persona);
        let a = g.de_persona.ataque;
        let mut corre = |p: Option<&Guion>, m: &mut Memoria, yo: &mut Vec<f32>| {
            if let Some(p) = p {
                p.correr(&mut escena, m, yo, otro.as_deref_mut(), &[]);
            }
        };
        for parte in partes.into_iter().flatten() {
            let [gesto, crea, eco] = g.luchador(golpe.habilidad).unwrap_or_default();
            let suya = match parte {
                Parte::Entera => None,
                Parte::Gesto => Some(gesto),
                Parte::Efecto => Some(crea),
                Parte::Eco => Some(eco),
            };
            // Algunas solo tienen la forma suelta, aunque se apunte a alguien.
            if let Some(p) = suya {
                corre(p, &mut e.memoria, &mut yo);
            } else if golpe.blanco.is_some() && dirigida.is_some() {
                corre(dirigida, &mut e.memoria, &mut yo);
            } else {
                poner(&mut e.memoria.persona, a, [1.0]);
                corre(suelta, &mut e.memoria, &mut yo);
            }
        }
        if leer(&e.memoria.persona, a) >= 1.0 {
            poner(&mut e.memoria.globales, c.limite, [15.0]);
            corre(dura, &mut e.memoria, &mut yo);
            let lleva = leer(&e.memoria.persona, a) + paso;
            poner(&mut e.memoria.persona, a, [lleva]);
            if lleva.floor() >= leer(&e.memoria.globales, c.limite) {
                corre(da, &mut e.memoria, &mut yo);
                poner(&mut e.memoria.persona, a, [0.0]);
            }
        }
        std::mem::swap(&mut e.memoria.persona, &mut golpe.persona);
        if let Some((b, otro)) = golpe.blanco.filter(|b| b != q).zip(otro) {
            e.criaturas.insert(b, otro);
        }
        e.criaturas.insert(*q, yo);
    }
    for (d, n) in std::mem::take(&mut escena.gestos) {
        let Some(Dueno::Criatura(quien)) = d else { continue };
        let Ok(n) = usize::try_from(n) else { continue };
        // Los que llevan el cuerpo de un jugador usan sus gestos.
        let m = todos.get(quien).ok().and_then(|t| t.2).and_then(|c| catalogos.monstruos.de(c.numero)).filter(|m| m.cuerpo != mu_datos::monstruos::Cuerpo::Jugador);
        let rapidez = m.map_or_else(|| leer(&e.memoria.globales, c.gestos + n), |m| m.velocidad(n));
        sueltos.gestos.push((quien, n, rapidez * 25.0));
    }

    for (quien, n) in std::mem::take(&mut sueltos.acciones) {
        sueltos.gestos.push((quien, n, leer(&e.memoria.globales, c.gestos + n) * 25.0));
    }

    // Los efectos que ya estaban, y los que nacen.
    let quien = |d: Option<Dueno>, efectos: &[Efecto]| match d {
        Some(Dueno::Criatura(c)) => cuerpo_de(c).map_or(Quien::Nadie, |c| Quien::Criatura(c, &donde)),
        Some(Dueno::Cosa(i)) => e.cosas.get(i).map_or(Quien::Nadie, Quien::Cosa),
        Some(Dueno::Efecto(_)) => huesos_de(d, efectos).and_then(|(i, t, m)| Some(Quien::Efecto(cuerpos.get(i)?.1.as_ref()?, t, m))).unwrap_or(Quien::Nadie),
        None => Quien::Nadie,
    };
    // A quien apunta lo que nace de alguien: lo mismo que el golpe de quien lo lanzo.
    let blanco_de = |d: Option<Dueno>, golpes: &HashMap<Entity, Golpe>, efectos: &[Efecto]| match d? {
        Dueno::Criatura(c) => golpes.get(&c)?.blanco,
        Dueno::Efecto(n) => efectos.get(efectos.binary_search_by_key(&n, |x| x.numero).ok()?)?.blanco,
        Dueno::Cosa(_) => None,
    };
    let copiar = |b: Option<Entity>, criaturas: &HashMap<Entity, Vec<f32>>, m: &mut Memoria| {
        m.blanco.clear();
        if let Some(c) = b.and_then(|b| criaturas.get(&b)) {
            m.blanco.extend(c);
        }
    };
    let apunta = |b: Option<Entity>| (b.and_then(cuerpo_de).map_or(Quien::Nadie, |c| Quien::Criatura(c, &donde)), b.map(Dueno::Criatura));
    let estaban = e.efectos.len();
    for ((n, dueno, apuntado), (numero, forma)) in nacientes.iter().zip(cuerpos.iter().skip(estaban)) {
        let mut yo = vec![0.0; g.tamano_objeto];
        poner(&mut yo, o.vive, [1.0]);
        poner(&mut yo, o.tipo, [n.tipo as f32]);
        let suyos = quien(*dueno, &e.efectos);
        let suya = forma.as_ref().map_or(Quien::Nadie, |f| Quien::Efecto(f, Transform::IDENTITY, None));
        escena.turno(suya, suyos, Some(Dueno::Efecto(*numero)), *dueno);
        let blanco = apuntado.or_else(|| blanco_de(*dueno, &e.golpes, &e.efectos));
        escena.apuntado = apunta(blanco);
        copiar(blanco, &e.criaturas, &mut e.memoria);
        if let Some([Some(crear), ..]) = g.efecto(n.tipo) {
            let de = de_dueno(*dueno, &mut e.suyas, &mut e.criaturas, &mut e.efectos);
            crear.correr(&mut escena, &mut e.memoria, &mut yo, de, &n.entrada());
        }
        e.efectos.push(Efecto { numero: *numero, tipo: n.tipo, yo, dueno: *dueno, blanco, forma: forma.clone(), nuevo: true, acabado: false });
    }
    for (i, (numero, forma)) in cuerpos.iter().enumerate() {
        let Some(x) = e.efectos.get_mut(i).filter(|x| !x.acabado) else { continue };
        let (tipo, dueno, blanco, mut nuevo, mut yo) = (x.tipo, x.dueno, x.blanco, x.nuevo, std::mem::take(&mut x.yo));
        copiar(blanco, &e.criaturas, &mut e.memoria);
        let Some([_, mover, ver, _]) = g.efecto(tipo) else { continue };
        let perdido = dueno.is_some() && de_dueno(dueno, &mut e.suyas, &mut e.criaturas, &mut e.efectos).is_none_or(|d| d.is_empty());
        if perdido {
            continue;
        }
        let suyos = quien(dueno, &e.efectos);
        // El ritmo por el que preguntan es el del gesto de su dueno.
        escena.ritmo = if let Some(Dueno::Criatura(c)) = dueno { todos.get(c).ok().and_then(|t| t.3).map_or(0.0, |t| t.0.velocidad / 25.0) } else { 0.0 };
        let sitio = |yo: &[f32]| forma.as_ref().map_or(Quien::Nadie, |f| Quien::Efecto(f, en_mano(tipo, dueno).unwrap_or_else(|| colocado(yo)), f.momento(yo)));
        // Uno recien nacido no se mueve hasta el fotograma siguiente.
        if let Some(p) = mover.filter(|_| i < estaban) {
            // Lo que hace al empezar depende de que su primer paso dure un fotograma entero de los de antes.
            let suyo = if std::mem::take(&mut nuevo) { 1.0 } else { paso };
            escena.paso = suyo;
            poner(&mut e.memoria.globales, c.paso, [suyo]);
            // Algunos dan dos pasos de una vez.
            for _ in 0..2 {
                poner(&mut e.memoria.globales, c.otra, [0.0]);
                escena.turno(sitio(&yo), suyos, Some(Dueno::Efecto(*numero)), dueno);
                escena.apuntado = apunta(blanco);
                escena.empunado = tipo == g.tipos.empunado;
                let de = de_dueno(dueno, &mut e.suyas, &mut e.criaturas, &mut e.efectos);
                p.correr(&mut escena, &mut e.memoria, &mut yo, de, &[i as f32]);
                if leer(&e.memoria.globales, c.otra) == 0.0 || leer(&yo, o.vive) == 0.0 {
                    break;
                }
            }
        }
        escena.paso = paso;
        poner(&mut e.memoria.globales, c.paso, [paso]);
        let visto = se_ve(colocado(&yo).translation, 1.5, 1.6);
        poner(&mut yo, o.se_ve, [f32::from(u8::from(visto))]);
        if let Some(p) = ver.filter(|_| visto && leer(&yo, o.vive) != 0.0) {
            escena.turno(sitio(&yo), suyos, Some(Dueno::Efecto(*numero)), dueno);
            let de = de_dueno(dueno, &mut e.suyas, &mut e.criaturas, &mut e.efectos);
            p.correr(&mut escena, &mut e.memoria, &mut yo, de, &[]);
        }
        if let Some(x) = e.efectos.get_mut(i) {
            (x.yo, x.nuevo) = (yo, nuevo);
        }
    }

    // Las particulas que ya estaban.
    let f = g.de_particula;
    for p in &mut e.particulas {
        let vida = leer(&p.yo, f.vida).max(0.0);
        poner(&mut p.yo, f.vida, [vida]);
        if let [_, Some(mover), _] = g.particula(p.tipo) {
            escena.turno(Quien::Nadie, Quien::Nadie, p.dueno, p.dueno);
            // Las que nacen transparentes mueren si su primer paso es corto: dura un fotograma entero de los de antes.
            let suyo = if std::mem::take(&mut p.nueva) { 1.0 } else { paso };
            escena.paso = suyo;
            poner(&mut e.memoria.globales, c.paso, [suyo]);
            let dueno = de_dueno(p.dueno, &mut e.suyas, &mut e.criaturas, &mut e.efectos);
            mover.correr(&mut escena, &mut e.memoria, &mut p.yo, dueno, &[]);
        }
    }
    escena.paso = paso;
    poner(&mut e.memoria.globales, c.paso, [paso]);
    e.particulas.retain(|p| leer(&p.yo, f.vive) != 0.0);

    // Las estelas que ya estaban.
    let s = g.de_estela;
    for (i, p) in e.estelas.iter_mut().enumerate() {
        let suyos = quien(p.dueno, &e.efectos);
        copiar(p.blanco, &e.criaturas, &mut e.memoria);
        let dueno = de_dueno(p.dueno, &mut e.suyas, &mut e.criaturas, &mut e.efectos);
        if p.dueno.is_some() && dueno.is_none() {
            poner(&mut p.yo, s.vive, [0.0]);
            continue;
        }
        escena.turno(suyos, suyos, p.dueno, p.dueno);
        escena.apuntado = apunta(p.blanco);
        if let Some([_, Some(mover)]) = g.estela(p.tipo) {
            mover.correr(&mut escena, &mut e.memoria, &mut p.yo, dueno, &[i as f32]);
        }
    }
    let borran = std::mem::take(&mut escena.borran_estelas);
    e.estelas.retain(|p| {
        let sub = leer(&p.yo, s.sub) as i32;
        leer(&p.yo, s.vive) != 0.0 && !borran.iter().any(|(t, d, n)| *t == p.tipo && d.is_none_or(|d| d == p.dueno) && (*n == -1 || *n == sub))
    });
    let borran = std::mem::take(&mut escena.borran_particulas);
    e.particulas.retain(|p| !borran.contains(&p.tipo));
    // Las que nacen de otra no traen mas.
    for (n, dueno) in std::mem::take(&mut escena.rayos) {
        let Some([Some(crear), _]) = g.estela(n.tipo) else { continue };
        if e.estelas.len() >= ESTELAS {
            break;
        }
        let mut p = Estela { tipo: n.tipo, yo: vec![0.0; g.tamano_estela], dueno, blanco: blanco_de(dueno, &e.golpes, &e.efectos) };
        poner(&mut p.yo, s.tipo, [n.tipo as f32]);
        let ([x, y, z], [dx, dy, dz], [a, b, c]) = (n.pos, n.destino, n.angulo);
        let suyos = quien(dueno, &e.efectos);
        escena.turno(suyos, suyos, dueno, dueno);
        escena.apuntado = apunta(p.blanco);
        copiar(p.blanco, &e.criaturas, &mut e.memoria);
        let de = de_dueno(dueno, &mut e.suyas, &mut e.criaturas, &mut e.efectos);
        crear.correr(&mut escena, &mut e.memoria, &mut p.yo, de, &[x, y, z, dx, dy, dz, a, b, c, n.sub as f32, n.escala, n.clave as f32, e.estelas.len() as f32]);
        if let Some(c) = n.color {
            poner(&mut p.yo, s.luz, c);
        }
        escena.rayos.clear();
        e.estelas.push(p);
    }

    escena.turno(Quien::Nadie, Quien::Nadie, None, None);
    clima(g, e.mundo, paso, &mut e.memoria, &mut e.hojas, &mut escena);

    // Las que nacen pueden traer otras consigo.
    let mut i = 0;
    while let Some((n, dueno)) = escena.nacen.get(i).copied() {
        i += 1;
        if e.particulas.len() >= MUCHAS || ajustes.sin_particulas {
            break;
        }
        let [Some(crear), ..] = g.particula(n.tipo) else { continue };
        let mut p = Particula { tipo: n.tipo, yo: vec![0.0; g.tamano_particula], dueno, nueva: true };
        poner(&mut p.yo, f.tipo, [n.tipo as f32]);
        let ([x, y, z], [a, b, c], [r, v, l]) = (n.pos, n.angulo, n.luz);
        escena.turno(Quien::Nadie, Quien::Nadie, dueno, dueno);
        let de = de_dueno(dueno, &mut e.suyas, &mut e.criaturas, &mut e.efectos);
        crear.correr(&mut escena, &mut e.memoria, &mut p.yo, de, &[x, y, z, a, b, c, r, v, l, n.sub as f32, n.escala, 0.0]);
        e.particulas.push(p);
    }
    if let Some(p) = g.velo(e.mundo) {
        p.correr(&mut escena, &mut e.memoria, &mut [], None, &[]);
    }
    // Los rastros.
    if tic {
        e.rastros.retain_mut(Rastro::pasar);
    }
    e.rastros.iter_mut().for_each(|r| r.fresco = false);
    for (d, sub) in std::mem::take(&mut escena.borran_rastros) {
        e.rastros.retain(|r| !(r.objeto && r.dueno == d && (sub <= 0 || r.sub == sub)));
    }
    for (n, d) in std::mem::take(&mut escena.rastros) {
        let suyo = e.rastros.iter().position(|r| r.objeto == n.objeto && r.dueno == d && (n.sub <= 0 || r.sub == n.sub));
        if suyo.is_none() {
            if e.rastros.len() >= RASTROS {
                continue;
            }
            let vida = if n.vida > -1 { n.vida } else if n.corto { 15 } else { 30 };
            e.rastros.push(Rastro { dueno: d, objeto: n.objeto, sub: n.sub, tipo: n.tipo, luz: n.luz, oscuro: n.oscuro, vida, puntas: VecDeque::new(), nuevos: 0, fresco: true });
        }
        if let Some(r) = suyo.map_or(e.rastros.len().checked_sub(1), Some).and_then(|i| e.rastros.get_mut(i)) {
            r.poner(&n);
        }
    }

    let Escena { brillos, velos, efectos, borran, .. } = escena;
    (e.brillos, e.velos) = (brillos, velos);
    e.pendientes.extend(efectos.into_iter().map(|(n, d)| (n, d, None)));
    // Uno que acaba se queda mientras algo suyo lo tenga por dueno.
    let usados: HashSet<u32> = e.efectos.iter().map(|x| x.dueno).chain(e.pendientes.iter().map(|x| x.1)).chain(e.particulas.iter().map(|x| x.dueno)).chain(e.estelas.iter().map(|x| x.dueno))
        .filter_map(|d| if let Some(Dueno::Efecto(n)) = d { Some(n) } else { None })
        .collect();
    e.efectos.retain_mut(|x| {
        let sub = leer(&x.yo, o.sub) as i32;
        if !x.acabado && (leer(&x.yo, o.vive) == 0.0 || borran.iter().any(|(t, d, s)| *t == x.tipo && d.is_none_or(|d| d == x.dueno) && (*s == -1 || *s == sub))) {
            x.acabado = true;
            poner(&mut x.yo, o.vive, [0.0]);
            poner(&mut x.yo, o.se_ve, [0.0]);
        }
        !x.acabado || usados.contains(&x.numero)
    });

    // Donde va el emblema de los maestros del juego (`CSParts`): sobre la cabeza, vuelto como ellos.
    let insignias: Vec<Vec<f32>> = todos.iter().filter(|t| jugadores.contains(t.0) && lleva(t.0, MAESTRO) && !lleva(t.0, OCULTO)).filter_map(|(_, actor, _, cuerpo, _)| {
        let p = donde(cuerpo?.1.junta(20)?)?.transform_point(Vec3::new(70.0, -5.0, 0.0));
        let mut yo = g.objeto_nuevo();
        poner(&mut yo, o.pos, en_mu(p));
        poner(&mut yo, o.angulo, [0.0, 0.0, actor.giro]);
        poner(&mut yo, o.escala, [1.0]);
        Some(yo)
    }).collect();
    if !insignias.is_empty() {
        e.forma(g.tipos.insignia, &mut imagenes);
    }

    // Como se dibuja cada uno de los que se ven (`RenderEffects` y `RenderEffectShadows`).
    let mut nada = vec![];
    let mut escena = Escena::nueva(paso, 0.0, &terreno.mapa, &e.texturas, &mut nada);
    escena.suelo = luz.as_ref().map(|l| &*l.base);
    let mut pedidos = vec![];
    for i in 0..e.efectos.len() {
        let Some(x) = e.efectos.get_mut(i).filter(|x| leer(&x.yo, o.se_ve) != 0.0) else { continue };
        let Some([.., Some(p)]) = g.efecto(x.tipo) else { continue };
        let (tipo, dueno, forma, mut yo) = (x.tipo, x.dueno, x.forma.clone(), std::mem::take(&mut x.yo));
        for (i, v) in [(c.corre, -1.0), (c.sombreada, 1.0)] {
            poner(&mut e.memoria.globales, i, [v]);
        }
        let de = de_dueno(dueno, &mut e.suyas, &mut e.criaturas, &mut e.efectos);
        p.correr(&mut escena, &mut e.memoria, &mut yo, de, &[]);
        let hechas = std::mem::take(&mut escena.pasadas);
        if let Some(f) = forma.filter(|_| !hechas.is_empty()) {
            pedidos.push((f.clone(), en_mano(tipo, dueno).unwrap_or_else(|| colocado(&yo)), f.momento(&yo), hechas));
        }
        if let Some(x) = e.efectos.get_mut(i) {
            x.yo = yo;
        }
    }
    // Los objetos que el original coloca por su cuenta se dibujan sin mas.
    for (cosa, yo) in e.cosas.iter().zip(&e.suyas).filter(|(c, yo)| c.aparte && leer(yo, o.se_ve) != 0.0 && leer(yo, o.malla_oculta) != -2.0) {
        let Some(Some(f)) = e.formas.get(&cosa.tipo) else { continue };
        let [x, y, _] = tres(yo, o.pos);
        let p = Pasada { malla: -1, banderas: 2, alfa: leer(yo, o.alfa), brilla: leer(yo, o.mezcla) as i32, fuerza: leer(yo, o.brillo), mueve: o.mueve.map(|i| leer(yo, i)), oculta: leer(yo, o.malla_oculta) as i32, textura: -1, luz: Some(escena.alumbra(x, y)), corre: -1, sombreada: true };
        let claves = f.figura.acciones.first().map_or(1, |a| a.claves) as f32;
        pedidos.push((f.clone(), colocado(yo), Some((0, e.reloj * 25.0 * leer(yo, o.velocidad) % claves)), vec![p]));
    }
    for yo in insignias {
        let Some(Some(f)) = e.formas.get(&g.tipos.insignia) else { continue };
        let p = Pasada { malla: -1, banderas: 2, alfa: 1.0, brilla: -1, fuerza: 1.0, mueve: [0.0; 2], oculta: -1, textura: -1, luz: Some([1.0; 3]), corre: -1, sombreada: true };
        let claves = f.figura.acciones.first().map_or(1, |a| a.claves) as f32;
        // Primero tal cual, y encima su reflejo naranja.
        pedidos.push((f.clone(), colocado(&yo), Some((0, e.reloj * 12.5 % claves)), vec![p, Pasada { banderas: 0x44, luz: Some([1.0, 0.5, 0.0]), ..p }]));
    }
    let Escena { calcas, aros, .. } = escena;
    (e.calcas, e.aros) = (calcas, aros);
    e.calcas.extend(sueltos.calcas.drain(..).map(|c| (c, SUMA)));
    let mut numeradas = vec![];
    e.retratos.clear();
    for (forma, lugar, momento, hechas) in pedidos {
        let mut mallas = vec![];
        for p in &hechas {
            for (i, (m, suya)) in forma.mallas.iter().zip(&forma.texturas).enumerate() {
                let Some(h) = pasadas::resolver(p, m) else { continue };
                let textura = match h.imagen {
                    Imagen::Suya => *suya,
                    Imagen::Otra(t) => {
                        numeradas.push(t);
                        t
                    }
                    Imagen::Archivo(a) => {
                        let ruta = e.datos.join(a);
                        e.suelta(&ruta, &mut imagenes)
                    }
                };
                mallas.push((i, textura, h, p.sombreada));
            }
        }
        e.retratos.push(Retrato { forma, lugar, momento, mallas });
    }

    // Las texturas que se van a necesitar.
    let mut tipos: Vec<i32> = e.particulas.iter().map(|p| leer(&p.yo, f.textura) as i32).chain(e.brillos.iter().map(|b| b.tipo)).chain(e.estelas.iter().map(|p| leer(&p.yo, s.textura) as i32)).collect();
    tipos.extend(e.hojas.iter().map(|h| leer(h, f.tipo) as i32));
    tipos.extend(e.velos.iter().map(|v| v.0));
    tipos.extend(e.rastros.iter().map(Rastro::textura));
    tipos.extend(numeradas.into_iter().chain(e.calcas.iter().map(|c| c.0.textura)).chain(e.aros.iter().map(|a| a.0.textura)));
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
    indices: Vec<u32>,
}

impl Cuadros {
    fn nuevo(origen: Vec3) -> Self {
        Self { origen, pos: vec![], uv: vec![], color: vec![], indices: vec![] }
    }

    fn cuadro(&mut self, pos: [Vec3; 4], uv: [[f32; 2]; 4], color: [f32; 4]) {
        let n = self.siguiente();
        self.indices.extend([0, 1, 2, 0, 2, 3].map(|k| n + k));
        self.pos.extend(pos.map(|p| (p - self.origen).to_array()));
        self.uv.extend(uv);
        self.color.extend([color; 4]);
    }

    fn siguiente(&self) -> u32 {
        u32::try_from(self.pos.len()).unwrap_or(0)
    }

    fn punto(&mut self, pos: Vec3, uv: [f32; 2], color: [f32; 4]) {
        self.pos.push((pos - self.origen).to_array());
        self.uv.push(uv);
        self.color.push(color);
    }

    fn malla(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0_f32, 1.0, 0.0]; self.pos.len()])
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.color)
            .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// `RenderTerrainAlphaBitmap`: una textura girada que sigue las casillas del suelo.
fn calcar(c: &Calca, mapa: &Mapa, destino: &mut Cuadros) {
    let ([x, y], [ancho, alto]) = (c.lugar.map(|l| l / CASILLA), c.lado);
    let lado = ancho.max(alto);
    if lado <= 0.0 || alto <= 0.0 || lado > 60.0 {
        return;
    }
    let (i, j, n, aspecto) = (x as i32, y as i32, lado as i32 + 1, ancho / alto);
    let (u, v) = (i as f32 - x + 0.5 * lado, j as f32 - y + 0.5 * lado);
    let (s, k) = c.giro.to_radians().sin_cos();
    let [r, g, b] = c.luz.map(|l| l.clamp(0.0, 1.0));
    let esquina = |dx: i32, dy: i32| {
        let (a, b) = ((u + dx as f32) / lado - 0.5, (v + dy as f32) / lado - 0.5);
        let (px, py) = ((i + dx) as f32 * CASILLA, (j + dy) as f32 * CASILLA);
        (pos(px, py, mapa.altura(px, py) + if c.agua { 0.0 } else { 5.0 }), [(a * k - b * s) * aspecto + 0.5, a * s + b * k + 0.5])
    };
    for dy in -n..=n {
        for dx in -n..=n {
            let q = [esquina(dx, dy), esquina(dx + 1, dy), esquina(dx + 1, dy + 1), esquina(dx, dy + 1)];
            let uv = q.map(|q| q.1);
            // Las casillas que no llegan a tocar la textura sobran.
            let fuera = |k: fn([f32; 2]) -> f32| uv.iter().all(|t| k(*t) < 0.0) || uv.iter().all(|t| k(*t) > 1.0);
            if !fuera(|[u, _]| u) && !fuera(|[_, v]| v) {
                destino.cuadro(q.map(|q| q.0), uv, [r, g, b, c.alfa.clamp(0.0, 1.0)]);
            }
        }
    }
}

/// `RenderCircle`: doce cuadros en corro, que arriba pueden apagarse.
fn rodear(a: &Aro, destino: &mut Cuadros) {
    let [x, y, z] = a.pos;
    let punto = |n: u8, radio: f32, alto: f32| {
        // `AngleIMatrix` gira al reves.
        let (s, c) = (f32::from(n) * 30.0 + a.giro).to_radians().sin_cos();
        pos(x + radio * s, y + radio * c, z + alto)
    };
    let l = a.luz_arriba.clamp(0.0, 1.0);
    for n in 0..12_u8 {
        let (u1, u2) = (f32::from(n) / 12.0, f32::from(n + 1) / 12.0);
        let i = destino.siguiente();
        destino.indices.extend([0, 1, 2, 0, 2, 3].map(|k| i + k));
        for (p, uv, l) in [(punto(n, a.abajo, 0.0), [u1, 1.0], 1.0), (punto(n + 1, a.abajo, 0.0), [u2, 1.0], 1.0), (punto(n + 1, a.arriba, a.alto), [u2, 0.0], l), (punto(n, a.arriba, a.alto), [u1, 0.0], l)] {
            let [u, v] = uv;
            destino.punto(p, [u, v + a.v], [l, l, l, 1.0]);
        }
    }
}

/// Un modelo tal como se dibuja en este fotograma: cada malla con su textura y su forma de mezclarse.
struct Retrato {
    forma: Arc<Forma>,
    lugar: Transform,
    momento: Option<(usize, f32)>,
    mallas: Vec<(usize, i32, pasadas::Hecha, bool)>,
}

/// Donde cae la imagen de un reflejo: las mismas cuentas que en `objeto_comun.wesl`.
fn reflejar(modo: u32, [x, y, z]: [f32; 3], t: f32) -> [f32; 2] {
    let (onda, onda2) = ((t * 0.1).fract(), (t * 0.2).fract() * 1.2 - 0.4);
    let (lx, ly) = (t.cos(), (t * 2.0).sin());
    let d = x * lx + y * ly + z;
    match modo {
        1 => [z * 0.5 + onda, y * 0.5 + onda * 2.0],
        2 => [((z + x) * 0.8 + onda2 * 2.0).clamp(0.0, 1.0), (y + x + onda2 * 3.0).clamp(0.0, 1.0)],
        3 => {
            let e = y * -0.1 + z * -0.8;
            [e, 1.0 - e]
        }
        4 => [d + y * 0.5 + ly * 3.0, 1.0 - d - z * 0.5 - onda * 3.0],
        5 => [d + y * 3.0 + ly * 5.0, 1.0 - d - z * 2.5 - onda],
        6 => [(z + x) * 0.8 + onda2 * 2.0; 2],
        7 => [(z + x) * 0.8 + t * 0.06; 2],
        8 => [x, y],
        _ => [z * 0.5 + 0.2, y * 0.5 + 0.5],
    }
}

/// `BMD::DrawMesh` con los puntos colocados aqui: la luz de cada uno depende de hacia donde mira.
fn retratar(r: &Retrato, reloj: f32, origen: Vec3, juntos: &mut HashMap<(i32, u8), Cuadros>) {
    let huesos = r.forma.figura.matrices(r.momento);
    let escala = r.lugar.scale.x / U;
    let mut puestos: HashMap<usize, Vec<(Vec3, Vec3)>> = HashMap::new();
    for (i, textura, h, sombreada) in &r.mallas {
        let Some(m) = r.forma.figura.mallas.get(*i) else { continue };
        let puntos = puestos.entry(*i).or_insert_with(|| {
            let uno = |(((p, n), de), pesos): (((&[f32; 3], &[f32; 3]), &[u16; 4]), &[f32; 4])| {
                let (mut lugar, mut mira) = (Vec3::ZERO, Vec3::ZERO);
                for (hueso, peso) in de.iter().zip(pesos).filter(|(_, p)| **p > 0.0) {
                    let Some(m) = huesos.get(usize::from(*hueso)) else { continue };
                    lugar += m.transform_point3((*p).into()) * *peso;
                    mira += m.transform_vector3((*n).into()) * *peso;
                }
                (r.lugar.transform_point(lugar), r.lugar.rotation * mira.normalize_or_zero() * escala)
            };
            m.posiciones.iter().zip(&m.normales).zip(&m.huesos).zip(&m.pesos).map(uno).collect()
        });
        let (mezcla, alfa) = if h.resta {
            (RESTA, 1.0)
        } else if h.suma {
            (SUMA, 1.0)
        } else if h.alfa < 0.99 {
            (RECORTE, h.alfa)
        } else {
            (SOLIDO, 1.0)
        };
        let destino = juntos.entry((*textura, mezcla)).or_insert_with(|| Cuadros::nuevo(origen));
        let primero = destino.siguiente();
        destino.indices.extend(m.indices.iter().map(|k| k + primero));
        let [mu, mv] = h.mueve;
        for ((p, n), [u, v]) in puntos.iter().zip(&m.uv) {
            let brillo = if *sombreada && h.luz.is_multiple_of(2) { ((n.x * 1.3 + n.y * 2.0) * 0.8 + 0.4).max(0.2) } else { 1.0 };
            let [cr, cg, cb] = h.color.map(|c| (c * brillo).clamp(0.0, 1.0));
            let uv = if h.reflejo == 0 { [u + mu, v + mv] } else { reflejar(h.reflejo, [n.x, -n.z, n.y], reloj) };
            destino.punto(*p, uv, [cr, cg, cb, alfa]);
        }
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
        let mut escena = Escena::nueva(0.0, 0.0, &t.mapa, &e.texturas, &mut sin_luces);
        let f = g.de_particula;
        for (i, p) in e.particulas.iter_mut().enumerate() {
            let Some(d) = e.texturas.get(&(leer(&p.yo, f.textura) as i32)).and_then(Option::as_ref) else { continue };
            let (escala, [w, h]) = (leer(&p.yo, f.escala), d.tamano);
            escena.mezcla = if d.suma { SUMA } else { RECORTE };
            if let [_, _, Some(pintar)] = g.particula(p.tipo) {
                let dueno = de_dueno(p.dueno, &mut e.suyas, &mut e.criaturas, &mut e.efectos);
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
        for (c, mezcla) in &e.calcas {
            calcar(c, &t.mapa, juntos.entry((c.textura, *mezcla | CALCA)).or_insert_with(|| Cuadros::nuevo(origen)));
        }
        for (a, mezcla) in &e.aros {
            rodear(a, juntos.entry((a.textura, *mezcla)).or_insert_with(|| Cuadros::nuevo(origen)));
        }
        for r in &e.retratos {
            retratar(r, e.reloj, origen, &mut juntos);
        }
        hojear(g, e, (derecha, arriba, origen), &mut juntos);
        for p in &puntos.0 {
            cifrar(g, p, (derecha, arriba, origen), &mut juntos);
        }
        for r in e.rastros.iter().filter(|r| r.puntas.len() >= 2) {
            r.dibujar(juntos.entry((r.textura(), if r.oscuro { RESTA } else { SUMA })).or_insert_with(|| Cuadros::nuevo(origen)));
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
        let material = materiales.add(Chispero { textura: t.imagen.clone(), mezcla: clave.1 & !VELO, al_final: clave.1 & (VELO | DELANTE) != 0 });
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
