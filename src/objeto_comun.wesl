import bevy_pbr::render::{mesh_functions, mesh_view_bindings::globals};

// Objetos de mapa: animacion con las posiciones ya calculadas, textura que corre y luz del suelo.
struct DatosObjeto {
    corre: vec2<f32>,
    // Fotogramas de la animacion; el ultimo es igual al primero. 1 si no se mueve.
    fotogramas: u32,
    vertices: u32,
    // Fotogramas por segundo.
    velocidad: f32,
    // 1 si los ejemplares mas grandes se mueven mas despacio.
    por_escala: f32,
    // 1 si cuenta hacia donde mira cada punto, y 2 en lo que solo suma luz.
    luz: f32,
    ancho: u32,
    // Como tiembla lo que suma luz: dos extremos al azar, o amplitud, centro y velocidad de una onda.
    brillo: vec3<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> objeto: DatosObjeto;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var poses: texture_2d<u32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var luz_suelo: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var luz_muestra: sampler;

struct Pose {
    posicion: vec3<f32>,
    normal: vec3<f32>,
}

fn leer_pose(vertice: u32, fotograma: u32) -> Pose {
    let i = fotograma * objeto.vertices + vertice;
    let d = textureLoad(poses, vec2<u32>(i % objeto.ancho, i / objeto.ancho), 0);
    let o = unpack2x16snorm(d.w);
    var n = vec3<f32>(o, 1.0 - abs(o.x) - abs(o.y));
    if n.z < 0.0 {
        n = vec3<f32>((1.0 - abs(n.yx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), n.xy >= vec2<f32>(0.0)), n.z);
    }
    return Pose(bitcast<vec3<f32>>(d.xyz), n);
}

// La pose de un vertice, mezclando los dos fotogramas mas cercanos. Cada ejemplar empieza en un momento distinto.
fn pose_de(vertice: u32, ejemplar: u32, tiempo: f32) -> Pose {
    let m = mesh_functions::get_world_from_local(ejemplar);
    let ciclo = f32(objeto.fotogramas - 1u);
    let escala = length(m[0].xyz) * 100.0;
    let velocidad = objeto.velocidad / mix(1.0, max(escala, 0.05), objeto.por_escala);
    let fase = fract(dot(m[3].xz, vec2<f32>(0.3719, 0.6131))) * ciclo;
    // Se reduce antes de multiplicar, para no perder precision tras horas de juego.
    let t = (fract(tiempo * velocidad / ciclo) * ciclo + fase) % ciclo;
    let k = u32(t);
    let a = leer_pose(vertice, k);
    let b = leer_pose(vertice, min(k + 1u, objeto.fotogramas - 1u));
    return Pose(mix(a.posicion, b.posicion, fract(t)), normalize(mix(a.normal, b.normal, fract(t))));
}

// La luz del suelo bajo el objeto, segun hacia donde mira el punto: las mismas cuentas que en `luz_mu.wesl`.
fn luz_de(ejemplar: u32, normal: vec3<f32>) -> vec3<f32> {
    let p = mesh_functions::get_world_from_local(ejemplar)[3].xyz;
    let l = textureSampleLevel(luz_suelo, luz_muestra, (vec2<f32>(p.x, -p.z) + 0.5) / 256.0, 0.0).rgb;
    if objeto.luz > 1.5 {
        let b = objeto.brillo;
        let azar = fract(sin(dot(p.xz, vec2<f32>(12.9898, 4.1414)) + floor(globals.time * 25.0) * 78.233) * 43758.547);
        let fuerza = select(mix(b.x, b.y, azar), sin(globals.time * b.z) * b.x + b.y, b.z > 0.0);
        return clamp(l * fuerza, vec3<f32>(0.0), vec3<f32>(1.0));
    }
    let n = normalize(normal);
    let brillo = max((n.x * 1.3 + n.y * 2.0) * 0.8 + 0.4, 0.2);
    return min(l * brillo, vec3<f32>(1.0));
}
