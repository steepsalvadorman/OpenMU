import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::globals,
    view_transformations::position_world_to_clip,
};
import mu_rust::objeto_comun::{objeto, pose_de, luz_de, lugar_del_reflejo};

@vertex
fn vertex(entrada: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let ejemplar = entrada.instance_index;
    let v = decompress_vertex(entrada, ejemplar);
    var posicion = v.position;
    var normal = v.normal;
@if(VERTEX_UVS_B) {
    let pose = pose_de(u32(v.uv_b.x), ejemplar, globals.time);
    posicion = pose.posicion;
    normal = pose.normal;
}
    let mundo = mesh_functions::get_world_from_local(ejemplar);
    out.world_position = mesh_functions::mesh_position_local_to_world(mundo, vec4<f32>(posicion, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(normal, ejemplar);
    out.uv = v.uv + objeto.mueve;
    if objeto.reflejo != 0u {
        out.uv = lugar_del_reflejo(ejemplar, out.world_normal, globals.time);
    }
@if(VERTEX_UVS_B)
    out.uv_b = v.uv_b;
@if(VERTEX_COLORS)
    out.color = vec4<f32>(luz_de(ejemplar, out.world_normal), 1.0);
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = ejemplar;
    return out;
}
