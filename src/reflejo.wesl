import bevy_pbr::{
    render::{
        mesh_functions,
        forward_io::{VertexOutput, FragmentOutput},
        mesh_view_bindings::{globals, view},
        pbr_fragment::pbr_input_from_standard_material,
        pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
        pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
    },
};

struct DatosReflejo {
    // Como se mueve la imagen: el numero de `RENDER_CHROME` del original, 8 aceite y 9 quieto.
    modo: u32,
    // 1 si fuera de la imagen sigue su borde; si no, se repite.
    recorta: u32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> reflejo: DatosReflejo;

// Las cuentas de `BMD::RenderMesh`, con la normal en los ejes del MU.
fn lugar(n: vec3<f32>, t: f32) -> vec2<f32> {
    let onda = fract(t * 0.1);
    let onda2 = fract(t * 0.2) * 1.2 - 0.4;
    let luz = vec3<f32>(cos(t), sin(t * 2.0), 1.0);
    let d = dot(n, luz);
    switch reflejo.modo {
        case 1u: { return vec2(n.z * 0.5 + onda, n.y * 0.5 + onda * 2.0); }
        case 2u: { return vec2((n.z + n.x) * 0.8 + onda2 * 2.0, n.y + n.x + onda2 * 3.0); }
        case 3u: {
            let e = dot(n, vec3<f32>(0.0, -0.1, -0.8));
            return vec2(e, 1.0 - e);
        }
        case 4u: { return vec2(d + n.y * 0.5 + luz.y * 3.0, 1.0 - d - n.z * 0.5 - onda * 3.0); }
        case 5u: { return vec2(d + n.y * 3.0 + luz.y * 5.0, 1.0 - d - n.z * 2.5 - onda); }
        case 6u: { return vec2((n.z + n.x) * 0.8 + onda2 * 2.0); }
        case 7u: { return vec2((n.z + n.x) * 0.8 + t * 0.06); }
        case 8u: { return n.xy; }
        case 9u: { return vec2(n.z * 0.5 + 0.2, n.y * 0.5 + 0.5); }
        default: { return vec2(0.0); }
    }
}

@fragment
fn fragment(vertice: VertexOutput, @builtin(front_facing) de_frente: bool) -> FragmentOutput {
    var in = vertice;
    let m = normalize(in.world_normal);
    // Los iconos usan una camara sin perspectiva que ya mira los ejes del MU.
    let n = select(vec3(m.x, -m.z, m.y), m, view.clip_from_view[3][3] == 1.0);
    var uv = lugar(n, globals.time);
    if reflejo.recorta == 1u {
        uv = clamp(uv, vec2(0.0), vec2(1.0));
    }
@if(VERTEX_UVS_A)
    // Lo que oscurece lleva su imagen quieta.
    in.uv = select(uv, in.uv, reflejo.modo == 10u);
    var p = pbr_input_from_standard_material(in, de_frente);
    p.material.base_color = alpha_discard(p.material.flags, p.material.alpha_cutoff, p.material.base_color);
    var out: FragmentOutput;
    if (p.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = apply_pbr_lighting(p);
    } else {
        out.color = p.material.base_color;
    }
    out.color = main_pass_post_lighting_processing(p, out.color);
    let tinte = mesh_functions::get_tag(in.instance_index);
    if (tinte & 0x4000000u) != 0u {
        out.color *= unpack4x8unorm(tinte).r;
    }
    if reflejo.modo == 10u {
        out.color = vec4(1.0 - clamp(out.color.rgb, vec3(0.0), vec3(1.0)), 1.0);
    }
    return out;
}
