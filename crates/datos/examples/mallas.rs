//! Las mallas de un modelo de mapa: `mallas archivo.glb`.
#![allow(clippy::unwrap_used)]

fn main() {
    let a = std::env::args().nth(1).unwrap();
    let m = mu_datos::Modelo::leer(std::path::Path::new(&a)).unwrap();
    for p in m.piezas {
        println!("malla {} textura {} {:?} recorte {} vertices {}", p.numero_malla, p.numero_textura, p.textura, p.recorte, p.posiciones.len());
    }
}
