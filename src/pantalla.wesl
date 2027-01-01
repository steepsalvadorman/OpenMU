import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

@group(0) @binding(0) var dibujo: texture_2d<f32>;
@group(0) @binding(1) var muestra: sampler;

// El mundo se dibuja con los colores tal como se guardan, para sumar y mezclar como el original. Al acabar se pasan a los del motor.
@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let c = textureSampleLevel(dibujo, muestra, in.uv, 0.0);
    let s = clamp(c.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let lineal = select(pow((s + 0.055) / 1.055, vec3<f32>(2.4)), s / 12.92, s <= vec3<f32>(0.04045));
    return vec4(lineal, clamp(c.a, 0.0, 1.0));
}
