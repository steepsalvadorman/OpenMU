import bevy_ui_render::ui_vertex_output::UiVertexOutput;

@group(1) @binding(0) var imagen: texture_2d<f32>;
@group(1) @binding(1) var muestra: sampler;
@group(1) @binding(2) var<uniform> opacidad: f32;

// Lo que solo suma luz no deja opacidad en la imagen: aqui cuenta su brillo.
@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let c = textureSample(imagen, muestra, in.uv);
    let a = clamp(max(c.a, max(c.r, max(c.g, c.b))), 0.0, 1.0);
    return guardado(vec4(c.rgb / max(a, 0.001), a * opacidad));
}

// Propio de este juego: la interfaz se mezcla con los colores tal como se guardan, como en el original.
fn guardado(c: vec4<f32>) -> vec4<f32> {
    let l = clamp(c.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4(select(1.055 * pow(l, vec3<f32>(1.0 / 2.4)) - 0.055, l * 12.92, l <= vec3<f32>(0.0031308)), c.a);
}
