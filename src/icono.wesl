import bevy_ui_render::ui_vertex_output::UiVertexOutput;

@group(1) @binding(0) var imagen: texture_2d<f32>;
@group(1) @binding(1) var muestra: sampler;
@group(1) @binding(2) var<uniform> tinte: vec4<f32>;

// Con un tinte sin opacidad todo se suma. Lo que solo suma luz no deja opacidad en la imagen: aqui se suma a lo que haya debajo.
@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let c = textureSample(imagen, muestra, in.uv);
    return vec4(guardado(c.rgb), clamp(c.a, 0.0, 1.0)) * tinte;
}

// Propio de este juego: la interfaz se mezcla con los colores tal como se guardan, como en el original.
fn guardado(c: vec3<f32>) -> vec3<f32> {
    let l = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(1.055 * pow(l, vec3<f32>(1.0 / 2.4)) - 0.055, l * 12.92, l <= vec3<f32>(0.0031308));
}
