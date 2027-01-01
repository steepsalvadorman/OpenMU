// La luz del original: la que esta pintada en el suelo, sin sol.
// La imagen lleva en el alfa la altura del terreno, en partes de `datos.x`.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> datos: vec2<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var suelo: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var muestra: sampler;

fn del_suelo(p: vec3<f32>) -> vec4<f32> {
    return textureSampleLevel(suelo, muestra, (vec2<f32>(p.x, -p.z) + 0.5) / 256.0, 0.0);
}

fn luz_del_suelo(p: vec3<f32>) -> vec3<f32> {
    if datos.y > 1.5 {
        return vec3<f32>(1.0);
    }
    return min(del_suelo(p).rgb, vec3<f32>(1.0));
}

fn altura(p: vec3<f32>) -> f32 {
    return del_suelo(p).a * datos.x;
}

// La luz no pasa de uno.
fn iluminar(luz: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    if datos.y == 1.0 || datos.y == 3.0 {
        return min(luz, vec3<f32>(1.0));
    }
    let n = normalize(normal);
    let brillo = max((n.x * 1.3 + n.y * 2.0) * 0.8 + 0.4, 0.2);
    return min(luz * brillo, vec3<f32>(1.0));
}
