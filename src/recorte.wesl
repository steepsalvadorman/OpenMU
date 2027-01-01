import bevy_pbr::render::pbr_types::{STANDARD_MATERIAL_FLAGS_ALPHA_MODE_RESERVED_BITS, STANDARD_MATERIAL_FLAGS_ALPHA_MODE_MASK};

// Lo casi transparente no se dibuja, ni tapa lo de detras; lo demas se mezcla con su opacidad.
fn recortar(marcas: u32, color: vec4<f32>) -> vec4<f32> {
    if (marcas & STANDARD_MATERIAL_FLAGS_ALPHA_MODE_RESERVED_BITS) != STANDARD_MATERIAL_FLAGS_ALPHA_MODE_MASK {
        return color;
    }
    if color.a <= 0.25 {
        discard;
    }
    return color;
}
