import bevy_pbr::{
    render::{
        forward_io::{VertexOutput, FragmentOutput},
        mesh_view_bindings::view,
        pbr_fragment::pbr_input_from_standard_material,
        pbr_functions::{alpha_discard, main_pass_post_lighting_processing},
    },
};
import mu_rust::luz_mu::{luz_del_suelo, iluminar};

// Un cuerpo del mundo: la luz pintada en el suelo, segun hacia donde mira cada punto (`BMD::RenderMesh`).
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) de_frente: bool) -> FragmentOutput {
    var p = pbr_input_from_standard_material(in, de_frente);
    var color = alpha_discard(p.material.flags, p.material.alpha_cutoff, p.material.base_color);
    // Los iconos, que usan una camara sin perspectiva, van con toda la luz.
    if view.clip_from_view[3][3] != 1.0 {
        color = vec4(color.rgb * iluminar(luz_del_suelo(in.world_position.xyz), in.world_normal), color.a);
    }
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(p, color);
    return out;
}
