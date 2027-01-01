//! El personaje: cinco piezas de armadura, alas y espadas sobre las animaciones originales.

use crate::{ejes::*, mapas::{Llegada, Terreno, sumar_luz}};
use bevy::{
    animation::transition::AnimationTransitions, camera::visibility::NoFrustumCulling, gltf::GltfMaterialName, light::NotShadowCaster, prelude::*,
    window::PrimaryWindow, world_serialization::WorldInstanceReady,
};
use mu_datos::mapa::{CASILLA, ZONA_SEGURA};
use std::time::Duration;

const PIEZAS: [&str; 5] = ["HelmMale46", "ArmorMale46", "PantMale46", "GloveMale46", "BootMale46"];
/// La pieza que lleva las alas y las espadas.
const TORSO: usize = 1;
const ALAS: &str = "Item/wing08.glb";
const ESPADA: &str = "Item/Sword_27.glb";

const HUESO_ALAS: &str = "Bone05";
const HUESO_DERECHA: &str = "knife_gdf";
const HUESO_IZQUIERDA: &str = "hand_bofdgne01";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Accion {
    Quieto,
    Andar,
    Flotar,
    Volar,
}

impl Accion {
    const TODAS: [Self; 4] = [Self::Quieto, Self::Andar, Self::Flotar, Self::Volar];

    /// Numero de la accion del original y su velocidad.
    fn original(self) -> (usize, f32) {
        match self {
            Self::Quieto => (4, 0.26),
            Self::Andar => (17, 0.3),
            Self::Flotar => (11, 0.28),
            Self::Volar => (34, 0.3),
        }
    }
}

#[derive(Component)]
pub struct Heroe {
    /// Posicion en unidades del MU.
    pub pos: Vec2,
    camino: Vec<(i32, i32)>,
    accion: Accion,
    giro: f32,
}

impl Heroe {
    pub fn casilla(&self) -> (i32, i32) {
        ((self.pos.x / CASILLA) as i32, (self.pos.y / CASILLA) as i32)
    }
}

#[derive(Component)]
struct Pieza(usize);

#[derive(Component)]
struct Colgado {
    animacion: Option<(Handle<AnimationGraph>, AnimationNodeIndex)>,
}

/// Como dibuja el original cada malla de las alas y la espada (`Data/Effects/RenderStyles.json`):
/// material, color, si suma luz, y los cuadros de su textura animada (eje y segundos por cuadro).
const ESTILOS: &[(&str, [f32; 3], bool, Option<(Vec2, f32)>)] = &[
    ("wing3chaking_2", [1.0, 0.7, 0.5], false, None),
    ("wing3chaking", [1.0, 1.0, 1.0], true, None),
    ("lightningblast", [0.9, 0.6, 0.3], true, Some((Vec2::X, 0.16))),
    ("gra", [1.0, 0.1, 0.2], true, None),
    ("gold", [1.0, 1.0, 1.0], true, None),
    ("a_2", [1.0, 1.0, 1.0], true, None),
    ("flamestani", [1.0, 1.0, 1.0], true, Some((Vec2::Y, 0.08))),
];

/// Materiales con una textura de cuatro cuadros.
#[derive(Resource, Default)]
struct Cuadros(Vec<(Handle<StandardMaterial>, Vec2, f32)>);

/// Marca los reproductores de animacion del cuerpo.
#[derive(Component)]
struct Cuerpo;

#[derive(Resource)]
struct Animaciones {
    grafo: Handle<AnimationGraph>,
    /// Uno por accion, en el orden de [`Accion::TODAS`].
    nodos: Vec<AnimationNodeIndex>,
}

pub struct PersonajePlugin;

impl Plugin for PersonajePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Cuadros>()
            .add_systems(Startup, crear)
            .add_systems(Update, ((aparecer, elegir_destino, caminar, animar).chain().run_if(resource_exists::<Terreno>), pasar_cuadros));
    }
}

fn crear(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut grafos: ResMut<Assets<AnimationGraph>>,
) {
    let clips = Accion::TODAS
        .map(|a| assets.load(GltfAssetLabel::Animation(a.original().0).from_asset("Player/Player.glb")));
    let (grafo, nodos) = AnimationGraph::from_clips(clips);
    commands.insert_resource(Animaciones { grafo: grafos.add(grafo), nodos });
    commands
        .spawn((
            Heroe { pos: Vec2::ZERO, camino: vec![], accion: Accion::Quieto, giro: 45.0 },
            Transform::from_scale(Vec3::splat(0.9 * U)),
            Visibility::default(),
        ))
        .with_children(|h| {
            for (i, nombre) in PIEZAS.iter().enumerate() {
                h.spawn((
                    Pieza(i),
                    WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(format!("Player/{nombre}.glb")))),
                ))
                .observe(vestir);
            }
        });
}

/// Une cada pieza a las animaciones del jugador, y cuelga las alas y las espadas de sus huesos.
fn vestir(
    lista: On<WorldInstanceReady>,
    mut commands: Commands,
    animaciones: Res<Animaciones>,
    assets: Res<AssetServer>,
    piezas: Query<&Pieza>,
    hijos: Query<&Children>,
    nombres: Query<&Name>,
    mallas: Query<(), With<Mesh3d>>,
    reproductores: Query<(), With<AnimationPlayer>>,
    mut grafos: ResMut<Assets<AnimationGraph>>,
) {
    let Ok(pieza) = piezas.get(lista.entity) else { return };
    // Los huesos estan en los ejes del MU; el modelo colgado trae su propio giro a los del motor, que aqui sobra.
    let colgar = |commands: &mut Commands, hueso: Entity, archivo: &str, t: Transform, clip: Option<(Handle<AnimationGraph>, AnimationNodeIndex)>| {
        commands
            .spawn((
                Colgado { animacion: clip },
                WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(archivo.to_owned()))),
                t.with_rotation(t.rotation * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
                ChildOf(hueso),
            ))
            .observe(preparar_colgado);
    };
    let mano = Transform { translation: Vec3::new(-20.0, 5.0, 40.0), rotation: rot_mu([70.0, 0.0, 90.0]), ..default() };
    for e in hijos.iter_descendants(lista.entity) {
        if reproductores.contains(e) {
            commands.entity(e).insert((
                Cuerpo,
                AnimationGraphHandle(animaciones.grafo.clone()),
                AnimationTransitions::new(),
            ));
        }
        if mallas.contains(e) {
            commands.entity(e).insert(NoFrustumCulling);
        }
        if pieza.0 != TORSO {
            continue;
        }
        match nombres.get(e).map(|n| n.as_str()) {
            Ok(HUESO_ALAS) => {
                let (grafo, nodo) =
                    AnimationGraph::from_clip(assets.load(GltfAssetLabel::Animation(0).from_asset(ALAS)));
                let clip = Some((grafos.add(grafo), nodo));
                colgar(&mut commands, e, ALAS, Transform::from_xyz(0.0, 0.0, 15.0), clip);
            }
            Ok(HUESO_DERECHA) => colgar(&mut commands, e, ESPADA, mano, None),
            Ok(HUESO_IZQUIERDA) => {
                let giro = Transform { translation: Vec3::new(0.0, 10.0, -30.0), rotation: rot_mu([145.0, 0.0, 275.0]), ..default() };
                colgar(&mut commands, e, ESPADA, mano * giro, None);
            }
            _ => {}
        }
    }
}

fn preparar_colgado(
    lista: On<WorldInstanceReady>,
    mut commands: Commands,
    colgados: Query<&Colgado>,
    hijos: Query<&Children>,
    mut reproductores: Query<&mut AnimationPlayer>,
    mallas: Query<(&MeshMaterial3d<StandardMaterial>, &GltfMaterialName)>,
    mut cuadros: ResMut<Cuadros>,
    mut materiales: ResMut<Assets<StandardMaterial>>,
) {
    let Ok(c) = colgados.get(lista.entity) else { return };
    for e in hijos.iter_descendants(lista.entity) {
        if let (Some((grafo, nodo)), Ok(mut r)) = (&c.animacion, reproductores.get_mut(e)) {
            r.play(*nodo).repeat().set_speed(0.25);
            commands.entity(e).insert(AnimationGraphHandle(grafo.clone()));
        }
        let Ok((material, nombre)) = mallas.get(e) else { continue };
        commands.entity(e).insert(NoFrustumCulling);
        let Some((_, [r, g, b], suma, animada)) = ESTILOS.iter().find(|s| s.0 == nombre.0) else { continue };
        if let Some(mut m) = materiales.get_mut(&material.0) {
            m.base_color = Color::srgb(*r, *g, *b);
            if *suma {
                sumar_luz(&mut m);
                commands.entity(e).insert(NotShadowCaster);
            }
        }
        if let Some((eje, segundos)) = animada
            && !cuadros.0.iter().any(|c| c.0 == material.0)
        {
            cuadros.0.push((material.0.clone(), *eje, *segundos));
        }
    }
}

fn pasar_cuadros(tiempo: Res<Time>, cuadros: Res<Cuadros>, mut materiales: ResMut<Assets<StandardMaterial>>) {
    for (material, eje, segundos) in &cuadros.0 {
        let cuadro = (tiempo.elapsed_secs() / segundos) as u32 % 4;
        let mueve = *eje * cuadro as f32 * 0.25;
        if materiales.get(material).is_some_and(|m| m.uv_transform.translation != mueve)
            && let Some(mut m) = materiales.get_mut(material)
        {
            m.uv_transform.translation = mueve;
        }
    }
}

/// Coloca al heroe al llegar a un mapa.
fn aparecer(
    mut llegadas: MessageReader<Llegada>,
    terreno: Res<Terreno>,
    mut opciones: ResMut<crate::Opciones>,
    mut heroe: Single<&mut Heroe>,
) {
    if llegadas.read().last().is_none() {
        return;
    }
    // La casilla y el destino de la linea de ordenes solo valen para el primer mapa.
    let (x, y) = opciones.casilla.take().or_else(|| terreno.mapa.entrada()).unwrap_or((128, 128));
    heroe.pos = (Vec2::new(x as f32, y as f32) + 0.5) * CASILLA;
    heroe.camino = opciones.destino.take().map(|d| terreno.mapa.camino((x, y), d)).unwrap_or_default();
}

/// Clic o boton mantenido: camina hasta la casilla que hay bajo el raton.
fn elegir_destino(
    botones: Res<ButtonInput<MouseButton>>,
    ventana: Single<&Window, With<PrimaryWindow>>,
    camara: Single<(&Camera, &GlobalTransform), With<Camera3d>>,
    terreno: Res<Terreno>,
    mut heroe: Single<&mut Heroe>,
    mut ultimo: Local<Option<(i32, i32)>>,
) {
    if !botones.pressed(MouseButton::Left) {
        *ultimo = None;
        return;
    }
    let Some(raton) = ventana.cursor_position().filter(|c| c.y < ventana.height() * (1.0 - 51.0 / 480.0)) else { return };
    let Ok(rayo) = camara.0.viewport_to_world(camara.1, raton) else { return };
    let toca = (0..600).map(|i| rayo.get_point(i as f32 * 0.1)).find(|p| p.y <= terreno.mapa.altura(p.x / U, -p.z / U) * U);
    let Some(p) = toca else { return };
    let destino = (p.x.floor() as i32, (-p.z).floor() as i32);
    if *ultimo != Some(destino) {
        *ultimo = Some(destino);
        let camino = terreno.mapa.camino(heroe.casilla(), destino);
        if !camino.is_empty() {
            heroe.camino = camino;
        }
    }
}

fn caminar(tiempo: Res<Time>, terreno: Res<Terreno>, heroe: Single<(&mut Heroe, &mut Transform)>) {
    let (mut h, mut t) = heroe.into_inner();
    let mapa = &terreno.mapa;
    let (x, y) = h.casilla();
    let segura = mapa.atributo(x, y) & ZONA_SEGURA != 0;
    let mut resto = tiempo.delta_secs() * if segura { 300.0 } else { 400.0 };
    let anda = !h.camino.is_empty();
    while let Some(&(x, y)) = h.camino.first() {
        let meta = (Vec2::new(x as f32, y as f32) + 0.5) * CASILLA;
        let falta = meta - h.pos;
        let d = falta.length();
        if d > 0.01 {
            // Con giro 0 los modelos del MU miran hacia -y.
            h.giro = falta.x.atan2(-falta.y).to_degrees();
        }
        if d > resto {
            let paso = falta / d * resto;
            h.pos += paso;
            break;
        }
        resto -= d;
        h.pos = meta;
        h.camino.remove(0);
    }
    let accion = match (anda, segura) {
        (false, true) => Accion::Quieto,
        (true, true) => Accion::Andar,
        (false, false) => Accion::Flotar,
        (true, false) => Accion::Volar,
    };
    if h.accion != accion {
        h.accion = accion;
    }
    t.translation = pos(h.pos.x, h.pos.y, mapa.altura(h.pos.x, h.pos.y));
    let giro = Quat::from_rotation_y(h.giro.to_radians());
    t.rotation = t.rotation.slerp(giro, (tiempo.delta_secs() * 12.0).min(1.0));
}

fn animar(
    heroe: Single<&Heroe>,
    animaciones: Res<Animaciones>,
    mut cuerpos: Query<(&mut AnimationPlayer, &mut AnimationTransitions), With<Cuerpo>>,
) {
    let Some(&nodo) = animaciones.nodos.get(heroe.accion as usize) else { return };
    for (mut r, mut t) in &mut cuerpos {
        if t.get_main_animation() != Some(nodo) {
            t.play(&mut r, nodo, Duration::from_millis(180)).repeat().set_speed(heroe.accion.original().1);
        }
    }
}
