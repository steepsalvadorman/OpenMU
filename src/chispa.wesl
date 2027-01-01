import bevy_pbr::render::forward_io::VertexOutput;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var textura: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var muestra: sampler;

// La textura por el color del vertice; como se mezcla lo decide el material.
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    var c = textureSample(textura, muestra, in.uv) * in.color;
@if(CALCA)
    if any(in.uv < vec2<f32>(0.0)) || any(in.uv > vec2<f32>(1.0)) {
        discard;
    }
@if(RECORTA)
    if c.a <= 0.25 {
        discard;
    }
    return c;
}
