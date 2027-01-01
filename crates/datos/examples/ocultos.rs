//! Los objetos de un mapa que solo marcan el lugar de un efecto: `ocultos mundo carpeta`.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use mu_datos::{guiones::guiones, reglas};

fn main() {
    let a: Vec<u16> = std::env::args().skip(1).map(|a| a.parse().unwrap()).collect();
    let por_guion: Vec<u8> = (0..160).filter(|t| guiones().se_esconde(a[0], *t)).collect();
    let por_regla: Vec<u8> = (0..160).filter(|t| reglas::de(a[1], *t).oculto).collect();
    println!("por guion {por_guion:?}\npor regla {por_regla:?}");
}
