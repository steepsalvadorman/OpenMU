import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::globals,
    view_transformations::position_world_to_clip,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> fuerza: f32;

@vertex
fn vertex(entrada: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(entrada, entrada.instance_index);
    let mundo = mesh_functions::get_world_from_local(entrada.instance_index);
    var p = mesh_functions::mesh_position_local_to_world(mundo, vec4<f32>(v.position, 1.0));
    // La coordenada v vale 0 en la punta y 1 en el suelo: solo se mueve la punta.
    let punta = 1.0 - v.uv.y;
    let fase = globals.time * 1.6 + p.x * 0.45 + p.z * 0.6;
    p.x += punta * fuerza * sin(fase);
    p.z += punta * fuerza * 0.6 * cos(fase * 0.8);
    out.world_position = p;
    out.position = position_world_to_clip(p.xyz);
    out.world_normal = vec3<f32>(0.0, 1.0, 0.0);
    out.uv = v.uv;
@if(VERTEX_COLORS)
    out.color = v.color;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = entrada.instance_index;
    return out;
}
