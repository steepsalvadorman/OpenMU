import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
};
import mu_rust::recorte::recortar;

// La textura con la luz que trae cada vertice, sin nada mas.
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) de_frente: bool) -> FragmentOutput {
    var p = pbr_input_from_standard_material(in, de_frente);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(p, recortar(p.material.flags, p.material.base_color));
    return out;
}
