import bevy_render::globals::Globals;
import bevy_pbr::{
    prepass::io::{Vertex, VertexOutput, decompress_vertex},
    render::{mesh_functions, view_transformations::position_world_to_clip},
};
import mu_rust::objeto_comun::{objeto, pose_de};

@group(0) @binding(1) var<uniform> globals: Globals;

@vertex
fn vertex(entrada: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let ejemplar = entrada.instance_index;
    let v = decompress_vertex(entrada, ejemplar);
    var posicion = v.position;
@if(VERTEX_UVS_B)
    posicion = pose_de(u32(v.uv_b.x), ejemplar, globals.time).posicion;
    let mundo = mesh_functions::get_world_from_local(ejemplar);
    out.world_position = mesh_functions::mesh_position_local_to_world(mundo, vec4<f32>(posicion, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}
@if(VERTEX_UVS_A)
    out.uv = v.uv + fract(objeto.corre * globals.time);
@if(VERTEX_UVS_B)
    out.uv_b = v.uv_b;
@if(VERTEX_COLORS)
    out.color = vec4<f32>(1.0);
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = ejemplar;
    return out;
}
