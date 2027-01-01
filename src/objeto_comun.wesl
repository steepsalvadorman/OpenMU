import bevy_pbr::render::{mesh_functions, mesh_view_bindings::globals};

// Objetos de mapa: animacion con las posiciones ya calculadas, textura que corre y luz del suelo.
struct DatosObjeto {
    // Cuanto se desplaza la textura.
    mueve: vec2<f32>,
    // Fotogramas de la animacion; el ultimo es igual al primero. 1 si no se mueve.
    fotogramas: u32,
    vertices: u32,
    // Fotogramas por segundo.
    velocidad: f32,
    // 1 si los ejemplares mas grandes se mueven mas despacio.
    por_escala: f32,
    // Como se mueve la imagen segun hacia donde mira cada punto; 0 si no es un reflejo.
    reflejo: u32,
    ancho: u32,
    // Como tiembla lo que suma luz: dos extremos al azar, o amplitud, centro y velocidad de una onda.
    brillo: vec3<f32>,
    // La luz propia. El cuarto: 0 con la del suelo segun hacia donde mira, 1 con ella sin mas; 2 y 3, lo mismo con luz blanca.
    color: vec4<f32>,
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

// El original deja que la escala del objeto alargue sus normales: los grandes reciben mas luz.
fn normal_larga(ejemplar: u32, normal: vec3<f32>) -> vec3<f32> {
    return normalize(normal) * length(mesh_functions::get_world_from_local(ejemplar)[0].xyz) * 100.0;
}

// La luz del suelo bajo el objeto, segun hacia donde mira el punto: las mismas cuentas que en `luz_mu.wesl`.
fn luz_de(ejemplar: u32, normal: vec3<f32>) -> vec3<f32> {
    let p = mesh_functions::get_world_from_local(ejemplar)[3].xyz;
    var l = objeto.color.rgb;
    if objeto.color.w < 1.5 {
        // El color del cuerpo se guarda en un byte: no pasa de uno.
        l = min(l * textureSampleLevel(luz_suelo, luz_muestra, (vec2<f32>(p.x, -p.z) + 0.5) / 256.0, 0.0).rgb, vec3<f32>(1.0));
    }
    // El temblor al azar, distinto en cada ejemplar.
    let azar = fract(sin(dot(p.xz, vec2<f32>(12.9898, 4.1414)) + floor(globals.time * 25.0) * 78.233) * 43758.547);
    l *= mix(objeto.brillo.x, objeto.brillo.y, azar);
    if objeto.color.w == 1.0 || objeto.color.w == 3.0 {
        return clamp(l, vec3<f32>(0.0), vec3<f32>(1.0));
    }
    let n = normal_larga(ejemplar, normal);
    let brillo = max((n.x * 1.3 + n.y * 2.0) * 0.8 + 0.4, 0.2);
    return min(l * brillo, vec3<f32>(1.0));
}

// Donde cae la imagen de un reflejo (`BMD::DrawMesh`), con la normal en los ejes del MU y el tiempo en segundos.
fn lugar_del_reflejo(ejemplar: u32, normal: vec3<f32>, t: f32) -> vec2<f32> {
    let m = normal_larga(ejemplar, normal);
    let n = vec3<f32>(m.x, -m.z, m.y);
    let onda = fract(t * 0.1);
    let onda2 = fract(t * 0.2) * 1.2 - 0.4;
    let luz = vec3<f32>(cos(t), sin(t * 2.0), 1.0);
    let d = dot(n, luz);
    switch objeto.reflejo {
        case 1u: { return vec2(n.z * 0.5 + onda, n.y * 0.5 + onda * 2.0); }
        case 2u: { return clamp(vec2((n.z + n.x) * 0.8 + onda2 * 2.0, n.y + n.x + onda2 * 3.0), vec2(0.0), vec2(1.0)); }
        case 3u: {
            let e = dot(n, vec3<f32>(0.0, -0.1, -0.8));
            return vec2(e, 1.0 - e);
        }
        case 4u: { return vec2(d + n.y * 0.5 + luz.y * 3.0, 1.0 - d - n.z * 0.5 - onda * 3.0); }
        case 5u: { return vec2(d + n.y * 3.0 + luz.y * 5.0, 1.0 - d - n.z * 2.5 - onda); }
        case 6u: { return vec2((n.z + n.x) * 0.8 + onda2 * 2.0); }
        case 7u: { return vec2((n.z + n.x) * 0.8 + t * 0.06); }
        case 8u: { return n.xy; }
        default: { return vec2(n.z * 0.5 + 0.2, n.y * 0.5 + 0.5); }
    }
}
