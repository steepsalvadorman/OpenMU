// La luz del original: la que esta pintada en el suelo, sin sol.
// La imagen lleva en el alfa la altura del terreno, en partes de `alto`.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> alto: f32;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var suelo: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var muestra: sampler;

fn del_suelo(p: vec3<f32>) -> vec4<f32> {
    return textureSampleLevel(suelo, muestra, (vec2<f32>(p.x, -p.z) + 0.5) / 256.0, 0.0);
}

fn luz_del_suelo(p: vec3<f32>) -> vec3<f32> {
    return del_suelo(p).rgb;
}

fn altura(p: vec3<f32>) -> f32 {
    return del_suelo(p).a * alto;
}

// El original multiplica sobre el color sRGB y corta en uno; en lineal es lo mismo elevado a 2,2.
fn iluminar(luz: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let n = normalize(normal);
    let brillo = max((n.x * 1.3 + n.y * 2.0) * 0.8 + 0.4, 0.2);
    return min(luz * pow(brillo, 2.2), vec3<f32>(1.0));
}
