import bevy_ui_render::ui_vertex_output::UiVertexOutput;

@group(1) @binding(0) var imagen: texture_2d<f32>;
@group(1) @binding(1) var muestra: sampler;
@group(1) @binding(2) var<uniform> opacidad: f32;

// Lo que solo suma luz no deja opacidad en la imagen: aqui cuenta su brillo.
@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let c = textureSample(imagen, muestra, in.uv);
    let a = clamp(max(c.a, max(c.r, max(c.g, c.b))), 0.0, 1.0);
    return vec4(c.rgb / max(a, 0.001), a * opacidad);
}
