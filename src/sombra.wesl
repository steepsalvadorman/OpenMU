import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_functions,
    skinning,
    view_transformations::position_world_to_clip,
};
import mu_rust::luz_mu::altura;

// La sombra del original (`CalcShadowPosition`): el cuerpo tumbado en el suelo hacia un lado, cinco unidades por encima.
@vertex
fn vertex(entrada: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(entrada, entrada.instance_index);
@if(SKINNED)
    let mundo = skinning::skin_model(v.joint_indices, v.joint_weights, entrada.instance_index);
@else
    let mundo = mesh_functions::get_world_from_local(entrada.instance_index);
    var p = mesh_functions::mesh_position_local_to_world(mundo, vec4<f32>(v.position, 1.0));
    let sobre = max(p.y - altura(p.xyz), 0.0);
    p.x += sobre * 20.0 / (sobre - 40.0);
    p.y = altura(p.xyz) + 0.05;
    out.world_position = p;
    out.position = position_world_to_clip(p.xyz);
    out.world_normal = vec3<f32>(0.0, 1.0, 0.0);
@if(VERTEX_UVS_A)
    out.uv = v.uv;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = entrada.instance_index;
    return out;
}
