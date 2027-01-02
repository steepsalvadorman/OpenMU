//! Viajar entre mapas: se prepara el nuevo en segundo plano y se entrega de una vez.

use crate::idioma::frase;
use crate::{
    efectos::Esqueletos,
    figuras::{Iluminado, MaterialCuerpo},
    preparar::{self, Capa, DatosObjeto, Preparado},
};
use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    input::InputSystems,
    camera::primitives::Aabb,
    light::NotShadowCaster,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline, MeshPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, BlendState, Extent3d, RenderPipelineDescriptor, SpecializedMeshPipelineError, TextureDimension, TextureFormat},
    shader::{ShaderRef, load_shader_library},
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use mu_datos::{Mapa, catalogo::Lugar};
use std::{collections::HashMap, time::Instant};

/// Todos los lugares del juego y cual se pidio.
#[derive(Resource)]
pub struct Lugares {
    pub todos: Vec<Lugar>,
    pub elegido: usize,
}

/// El mapa en el que se esta. No existe mientras se carga otro.
#[derive(Resource)]
pub struct Terreno {
    pub mapa: Mapa,
    pub lugar: Lugar,
}

/// Lo que paso con la ultima carga, para el interfaz y las medidas.
#[derive(Resource, Default)]
pub struct Carga {
    pub error: Option<String>,
    pub milisegundos: f32,
    pub ejemplares: usize,
    /// Sube con cada carga terminada, bien o mal.
    pub numero: u32,
}

/// Pide ir a un lugar de la lista.
#[derive(Message)]
pub struct Viajar(pub usize);

/// La luz pintada en el suelo del mapa, con su altura, para iluminar los cuerpos y tumbar sus sombras.
#[derive(Resource, Clone)]
pub struct LuzSuelo {
    pub imagen: Handle<Image>,
    pub alto: f32,
    /// Sin las luces que se encienden y se apagan.
    pub base: std::sync::Arc<[[f32; 4]]>,
}

/// Ya hay un mapa nuevo en pantalla.
#[derive(Message)]
pub struct Llegada;

/// Todo lo que desaparece al cambiar de mapa.
#[derive(Component)]
struct DelMapa;

#[derive(Resource)]
struct Viaje {
    tarea: Task<Result<Preparado, mu_datos::Error>>,
    lugar: Lugar,
    inicio: Instant,
}

/// Las texturas de suelo que corren, y los cuadros de agua de Atlans.
#[derive(Resource, Default)]
struct SueloVivo {
    corrientes: Vec<(Handle<MaterialCuerpo>, Vec2)>,
    olas: Option<(Handle<MaterialCuerpo>, Vec<Handle<Image>>)>,
}

/// Mueve la parte alta de la hierba con el viento, en la tarjeta grafica.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct Viento {
    #[uniform(100)]
    fuerza: f32,
    #[texture(101, visibility(vertex))]
    #[sampler(102, visibility(vertex))]
    suelo: Handle<Image>,
}

type MaterialHierba = ExtendedMaterial<StandardMaterial, Viento>;

impl MaterialExtension for Viento {
    fn vertex_shader() -> ShaderRef {
        "embedded://mu_rust/hierba.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://mu_rust/pintura.wesl".into()
    }
    fn specialize(_: &MaterialExtensionPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, clave: MaterialExtensionKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        mezclar_recortes(d, clave.mesh_key);
        Ok(())
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

/// Las texturas con transparencia se mezclan con lo de detras y ademas lo tapan, como en el original: el motor solo sabe cortarlas.
pub fn mezclar_recortes(d: &mut RenderPipelineDescriptor, clave: MeshPipelineKey) {
    if clave.contains(MeshPipelineKey::MAY_DISCARD)
        && let Some(f) = &mut d.fragment
    {
        f.targets.iter_mut().flatten().for_each(|t| t.blend = Some(BlendState::ALPHA_BLENDING));
    }
}

/// Anima los objetos y les da la luz del suelo, en la tarjeta grafica.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Objeto {
    #[uniform(100)]
    datos: DatosObjeto,
    #[texture(101, sample_type = "u_int", visibility(vertex))]
    poses: Handle<Image>,
    #[texture(102, visibility(vertex))]
    #[sampler(103, visibility(vertex))]
    luz: Handle<Image>,
}

type MaterialObjeto = ExtendedMaterial<StandardMaterial, Objeto>;

impl MaterialExtension for Objeto {
    fn vertex_shader() -> ShaderRef {
        "embedded://mu_rust/objeto.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://mu_rust/pintura.wesl".into()
    }
    fn specialize(_: &MaterialExtensionPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, clave: MaterialExtensionKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        mezclar_recortes(d, clave.mesh_key);
        Ok(())
    }
    fn prepass_vertex_shader() -> ShaderRef {
        "embedded://mu_rust/objeto_sombra.wesl".into()
    }
}

pub struct MapasPlugin;

impl Plugin for MapasPlugin {
    fn build(&self, app: &mut App) {
        load_shader_library!(app, "objeto_comun.wesl");
        load_shader_library!(app, "recorte.wesl");
        embedded_asset!(app, "pintura.wesl");
        embedded_asset!(app, "objeto.wesl");
        embedded_asset!(app, "objeto_sombra.wesl");
        embedded_asset!(app, "hierba.wesl");
        app.add_plugins((MaterialPlugin::<MaterialHierba>::default(), MaterialPlugin::<MaterialObjeto>::default()))
            .init_resource::<SueloVivo>()
            .init_resource::<Carga>()
            .add_message::<Viajar>()
            .add_message::<Llegada>()
            .add_systems(Startup, |l: Res<Lugares>, mut v: MessageWriter<Viajar>| {
                v.write(Viajar(l.elegido));
            })
            // Antes de `Update`: asi el terreno no aparece ni desaparece mientras los demas sistemas lo usan.
            .add_systems(PreUpdate, (elegir_con_teclas, partir, llegar.run_if(resource_exists::<Viaje>)).chain().after(InputSystems))
            .init_resource::<Tejados>()
            .add_systems(Update, (mover_suelo, latir.run_if(resource_exists::<Vivos>), quitar_tejados.run_if(resource_exists::<Terreno>)));
    }
}

/// Sin servidor, AvPag y RePag recorren los mapas.
fn elegir_con_teclas(teclas: Res<ButtonInput<KeyCode>>, fase: Res<State<crate::mundo::Fase>>, lugares: Res<Lugares>, mut viajar: MessageWriter<Viajar>) {
    if *fase.get() != crate::mundo::Fase::SinConexion {
        return;
    }
    let n = lugares.todos.len().max(1);
    if teclas.just_pressed(KeyCode::PageDown) {
        viajar.write(Viajar((lugares.elegido + 1) % n));
    } else if teclas.just_pressed(KeyCode::PageUp) {
        viajar.write(Viajar((lugares.elegido + n - 1) % n));
    }
}

fn partir(
    mut commands: Commands,
    mut pedidos: MessageReader<Viajar>,
    mut lugares: ResMut<Lugares>,
    datos: Res<crate::Datos>,
    viejos: Query<Entity, With<DelMapa>>,
    mut vivo: ResMut<SueloVivo>,
) {
    // Si se piden varios a la vez, cuenta el ultimo.
    let Some(i) = pedidos.read().last().map(|v| v.0) else { return };
    let Some(lugar) = lugares.todos.get(i).cloned() else { return };
    lugares.elegido = i;
    // Se suelta el mapa anterior antes de cargar: nunca hay dos en memoria.
    for e in &viejos {
        commands.entity(e).despawn();
    }
    *vivo = SueloVivo::default();
    commands.remove_resource::<Terreno>();
    let (ruta, l) = (datos.0.clone(), lugar.clone());
    // Reemplazar un viaje en curso cancela su tarea.
    commands.insert_resource(Viaje {
        tarea: AsyncComputeTaskPool::get().spawn(async move { preparar::preparar(&ruta, &l) }),
        lugar,
        inicio: Instant::now(),
    });
}

/// Los materiales del MU no conocen el sol: su luz es la que esta pintada en el suelo.
pub fn mate() -> StandardMaterial {
    StandardMaterial { unlit: true, cull_mode: None, double_sided: true, ..default() }
}

/// `DisableAlphaBlend` quita las caras de atras; lo que se recorta o se mezcla se ve por los dos lados.
pub fn caras(mezcla: AlphaMode) -> Option<bevy::render::render_resource::Face> {
    matches!(mezcla, AlphaMode::Opaque).then_some(bevy::render::render_resource::Face::Back)
}

pub fn sumar_luz(m: &mut StandardMaterial) {
    m.alpha_mode = AlphaMode::Add;
    m.unlit = true;
    m.fog_enabled = false;
}

fn llegar(
    mut commands: Commands,
    mut viaje: ResMut<Viaje>,
    mut carga: ResMut<Carga>,
    mut vivo: ResMut<SueloVivo>,
    mut llegada: MessageWriter<Llegada>,
    mut mallas: ResMut<Assets<Mesh>>,
    mut imagenes: ResMut<Assets<Image>>,
    mut materiales: ResMut<Assets<MaterialCuerpo>>,
    mut hierbas: ResMut<Assets<MaterialHierba>>,
    mut objetos: ResMut<Assets<MaterialObjeto>>,
) {
    let Some(resultado) = block_on(poll_once(&mut viaje.tarea)) else { return };
    commands.remove_resource::<Viaje>();
    carga.numero += 1;
    carga.error = None;
    carga.ejemplares = 0;
    carga.milisegundos = viaje.inicio.elapsed().as_secs_f32() * 1000.0;
    let p = match resultado {
        Ok(p) => p,
        Err(e) => {
            error!("{}: {e}", viaje.lugar.nombre);
            carga.error = Some(frase!("{}: no se puede abrir", "{}: cannot be opened", viaje.lugar.nombre));
            return;
        }
    };
    for a in &p.avisos {
        warn!("{}: {a}", viaje.lugar.nombre);
    }

    let luz = imagenes.add(preparar::imagen_luz(&p.luces));
    commands.insert_resource(LuzSuelo { imagen: luz.clone(), alto: p.alto, base: p.luces.into() });
    let iluminado = Iluminado::plano(&luz, p.alto);
    let texturas: Vec<Handle<Image>> = p.texturas.into_iter().map(|t| imagenes.add(t)).collect();
    let textura = |i: usize| texturas.get(i).cloned();

    let mut por_suelo: HashMap<(usize, Capa, [u32; 2]), Handle<MaterialCuerpo>> = HashMap::new();
    let mut por_hierba: HashMap<usize, Handle<MaterialHierba>> = HashMap::new();
    for s in p.suelo {
        let malla = Mesh3d(mallas.add(s.malla));
        if s.capa == Capa::Hierba {
            let material = por_hierba.entry(s.textura).or_insert_with(|| {
                hierbas.add(MaterialHierba {
                    base: StandardMaterial {
                        base_color_texture: textura(s.textura),
                        alpha_mode: AlphaMode::Mask(0.25),
                        ..mate()
                    },
                    extension: Viento { fuerza: 0.16, suelo: luz.clone() },
                })
            });
            commands.spawn((DelMapa, crate::ajustes::Hierba, malla, MeshMaterial3d(material.clone()), NotShadowCaster));
            continue;
        }
        let clave = (s.textura, s.capa, s.corre.to_array().map(f32::to_bits));
        let material = por_suelo.entry(clave).or_insert_with(|| {
            let corre = s.corre != Vec2::ZERO;
            let mut m = StandardMaterial {
                base_color_texture: textura(s.textura),
                cull_mode: Some(bevy::render::render_resource::Face::Back),
                double_sided: false,
                ..mate()
            };
            match s.capa {
                Capa::Encima => {
                    m.alpha_mode = AlphaMode::Blend;
                    // Esta en el mismo plano que la capa de abajo.
                    m.depth_bias = 10.0;
                }
                Capa::Recortada => m.alpha_mode = AlphaMode::Mask(0.25),
                Capa::Olas => {
                    sumar_luz(&mut m);
                    m.depth_bias = 20.0;
                }
                Capa::HierbaLuminosa => {
                    sumar_luz(&mut m);
                    m.cull_mode = None;
                }
                Capa::Base | Capa::Hierba => {}
            }
            let h = materiales.add(MaterialCuerpo { base: m, extension: iluminado.clone() });
            if corre {
                vivo.corrientes.push((h.clone(), s.corre));
            }
            if s.capa == Capa::Olas {
                vivo.olas = Some((h.clone(), p.olas.iter().filter_map(|&i| textura(i)).collect()));
            }
            h
        });
        commands.spawn((DelMapa, malla, MeshMaterial3d(material.clone()), NotShadowCaster));
    }

    let sin_poses = imagenes.add(Image::new_fill(
        Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        TextureDimension::D2,
        &[0; 16],
        TextureFormat::Rgba32Uint,
        RenderAssetUsages::RENDER_WORLD,
    ));
    // Las piezas quietas con la misma textura comparten material, y asi se dibujan juntas.
    let mut tejados = Tejados::default();
    let mut compartidos: HashMap<(Option<usize>, bool, bool, bool, u32, [u32; 10]), Handle<MaterialObjeto>> = HashMap::new();
    let mut vivos = Vivos { modelos: p.vivos, materiales: vec![] };
    let piezas: Vec<(Mesh3d, MeshMaterial3d<MaterialObjeto>, Aabb, bool)> = p
        .piezas
        .into_iter()
        .map(|z| {
            // Los tejados van aparte: se apagan solos.
            let quieta = z.poses.is_none() && !z.tejado && z.late.is_none();
            let (m, b, c) = (z.datos.mueve, z.datos.brillo, z.datos.color);
            let clave = (z.textura, z.recorte, z.suma_luz, z.debajo, z.datos.reflejo, [m.x, m.y, b.x, b.y, b.z, c.x, c.y, c.z, c.w, z.alfa].map(f32::to_bits));
            let hecho = compartidos.get(&clave).filter(|_| quieta).cloned();
            let material = hecho.unwrap_or_else(|| {
                let mut base = StandardMaterial {
                    base_color_texture: z.textura.and_then(textura),
                    base_color: Color::linear_rgba(1.0, 1.0, 1.0, z.alfa),
                    depth_bias: if z.debajo { -20.0 } else { 0.0 },
                    alpha_mode: if z.recorte || z.tejado { AlphaMode::Mask(0.25) } else { AlphaMode::Opaque },
                    ..mate()
                };
                if z.suma_luz {
                    sumar_luz(&mut base);
                    // Despues de la capa del suelo que se mezcla, este donde este.
                    base.depth_bias = 500.0;
                }
                base.cull_mode = caras(base.alpha_mode);
                let poses = z.poses.map_or_else(|| sin_poses.clone(), |i| imagenes.add(i));
                let h = objetos.add(MaterialObjeto { base, extension: Objeto { datos: z.datos, poses, luz: luz.clone() } });
                if z.tejado {
                    tejados.0.push(h.clone());
                }
                if let Some(quien) = z.late {
                    vivos.materiales.push((quien, h.clone()));
                }
                if quieta {
                    compartidos.insert(clave, h.clone());
                }
                h
            });
            (Mesh3d(mallas.add(z.malla)), MeshMaterial3d(material), z.caja, z.suma_luz)
        })
        .collect();
    commands.insert_resource(tejados);
    commands.insert_resource(vivos);
    carga.ejemplares = p.ejemplares.len();
    let (con_sombra, sin_sombra): (Vec<_>, Vec<_>) = p
        .ejemplares
        .into_iter()
        .filter_map(|(i, lugar)| piezas.get(i).map(|(m, mat, caja, suma)| (*suma, (DelMapa, m.clone(), mat.clone(), *caja, lugar))))
        .partition(|(suma, _)| !suma);
    commands.spawn_batch(con_sombra.into_iter().map(|(_, e)| e));
    commands.spawn_batch(sin_sombra.into_iter().map(|(_, e)| (e, NotShadowCaster)));

    commands.insert_resource(Esqueletos(p.esqueletos));

    let total = viaje.inicio.elapsed().as_secs_f32() * 1000.0;
    info!("{}: {} piezas en {:.0} ms ({:.0} en el hilo principal)", viaje.lugar.nombre, carga.ejemplares, total, total - carga.milisegundos);
    carga.milisegundos = total;
    commands.insert_resource(Terreno { mapa: p.mapa, lugar: viaje.lugar.clone() });
    llegada.write(Llegada);
}

/// Los modelos que laten o corren, y los materiales que dependen de cada uno: modelo, pasada y malla.
#[derive(Resource)]
struct Vivos {
    modelos: Vec<crate::pasadas::Modelo>,
    materiales: Vec<((usize, usize, u16), Handle<MaterialObjeto>)>,
}

/// Lo que el original calcula en cada fotograma para cada objeto, aqui una vez por modelo.
fn latir(tiempo: Res<Time>, mut vivos: ResMut<Vivos>, mut materiales: ResMut<Assets<MaterialObjeto>>) {
    let t = tiempo.elapsed_secs() % 3600.0;
    let Vivos { modelos, materiales: suyos } = &mut *vivos;
    let pasadas: Vec<_> = modelos.iter_mut().map(|m| m.pasadas(t)).collect();
    for ((modelo, pasada, malla), h) in suyos {
        let hecha = pasadas.get(*modelo).and_then(|p| p.get(*pasada)).zip(modelos.get(*modelo)).and_then(|(p, m)| crate::pasadas::resolver(p, m.mallas().iter().find(|m| m.numero == *malla)?));
        // Lo que esta vez no se dibuja se queda sin luz.
        let Some(hecha) = hecha else { continue };
        let cambia = materiales.get(&*h).is_some_and(|m| hecha.poner(&mut { m.extension.datos }));
        if cambia && let Some(mut m) = materiales.get_mut(&*h) {
            hecha.poner(&mut m.extension.datos);
        }
    }
}

/// Los tejados del mapa, y cuanto se ven.
#[derive(Resource)]
struct Tejados(Vec<Handle<MaterialObjeto>>, f32);

impl Default for Tejados {
    fn default() -> Self {
        Self(vec![], 1.0)
    }
}

/// Si se pisa el suelo de dentro de una casa, en Lorencia o en Devias.
pub fn bajo_techo(t: &Terreno, (x, y): (i32, i32)) -> bool {
    let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else { return false };
    let suelo = t.mapa.capa1(x, y);
    match t.lugar.carpeta {
        1 => suelo == 4,
        3 => suelo == 3 || (suelo >= 10 && suelo != 255),
        _ => false,
    }
}

/// Dentro de una casa su tejado se desvanece (`Alpha`): una decima parte en cada fotograma del original.
fn quitar_tejados(tiempo: Res<Time>, t: Res<Terreno>, heroe: Query<&crate::actores::Actor, With<crate::actores::Heroe>>, mut tejados: ResMut<Tejados>, mut materiales: ResMut<Assets<MaterialObjeto>>) {
    let Ok(h) = heroe.single() else { return };
    let meta = if bajo_techo(&t, h.casilla()) { 0.0 } else { 1.0 };
    let tejados = tejados.bypass_change_detection();
    if (tejados.1 - meta).abs() < 0.001 {
        return;
    }
    tejados.1 = meta + (tejados.1 - meta) * 0.9_f32.powf(tiempo.delta_secs() * 25.0);
    if (tejados.1 - meta).abs() < 0.01 {
        tejados.1 = meta;
    }
    for h in &tejados.0 {
        if let Some(mut m) = materiales.get_mut(h) {
            m.base.base_color.set_alpha(tejados.1);
        }
    }
}

fn mover_suelo(tiempo: Res<Time>, vivo: Res<SueloVivo>, mut materiales: ResMut<Assets<MaterialCuerpo>>) {
    let t = tiempo.elapsed_secs();
    for (h, v) in &vivo.corrientes {
        if let Some(mut m) = materiales.get_mut(h) {
            m.base.uv_transform.translation = Vec2::new((t * v.x).rem_euclid(1.0), (t * 0.6).sin() * 0.015);
        }
    }
    if let Some((h, cuadros)) = &vivo.olas
        && let Some(c) = cuadros.get((t * 25.0) as usize % cuadros.len().max(1))
        && materiales.get(h).is_some_and(|m| m.base.base_color_texture.as_ref() != Some(c))
        && let Some(mut m) = materiales.get_mut(h)
    {
        m.base.base_color_texture = Some(c.clone());
    }
}
