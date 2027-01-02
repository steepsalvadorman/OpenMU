import bevy_pbr::{
    render::{
        forward_io::{VertexOutput, FragmentOutput},
        mesh_functions,
        mesh_view_bindings::view,
        pbr_fragment::pbr_input_from_standard_material,
        pbr_functions::main_pass_post_lighting_processing,
    },
};
import mu_rust::luz_mu::{luz_del_suelo, iluminar};
import mu_rust::recorte::recortar;

// Un cuerpo del mundo: la luz pintada en el suelo, segun hacia donde mira cada punto (`BMD::RenderMesh`).
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) de_frente: bool) -> FragmentOutput {
    var p = pbr_input_from_standard_material(in, de_frente);
    var color = recortar(p.material.flags, p.material.base_color);
    // Los iconos, que usan una camara sin perspectiva, van con toda la luz.
    if view.clip_from_view[3][3] != 1.0 {
        // Los males de un monstruo cambian la luz que recibe, y algunos lo dibujan dos veces.
        let tinte = mesh_functions::get_tag(in.instance_index);
        if tinte == 0u {
            color = vec4(color.rgb * iluminar(luz_del_suelo(in.world_position.xyz), in.world_normal), color.a);
        } else if (tinte & 0x4000000u) != 0u {
            // Se desvanece (`Velo::Alfa`) o solo suma su luz (`Velo::Suma`).
            let t = unpack4x8unorm(tinte).r;
            if (tinte & 0x1000000u) != 0u {
                // Aparece poco a poco, con su luz de siempre (`Velo::Niebla`).
                color = vec4(color.rgb * iluminar(luz_del_suelo(in.world_position.xyz), in.world_normal), color.a);
            }
            color = select(vec4(color.rgb, color.a * t), vec4(color.rgb * t, color.a), (tinte & 0x8000000u) != 0u);
        } else if (tinte & 0x2000000u) != 0u {
            // La suya ya lo llena: ni el suelo ni hacia donde mira cambian nada.
            color = vec4(color.rgb, color.a);
        } else {
            // Algunos reciben mas luz de la que cabe: la mitad va en la marca.
            let t = unpack4x8unorm(tinte).rgb * select(1.0, 2.0, (tinte & 0x10000000u) != 0u);
            color = vec4(color.rgb * (iluminar(t, in.world_normal) + select(vec3<f32>(0.0), t, (tinte & 0x1000000u) != 0u)), color.a);
        }
    }
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(p, color);
    return out;
}
