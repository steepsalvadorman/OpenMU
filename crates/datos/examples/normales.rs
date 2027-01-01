//! Las normales distintas de un modelo de mapa: `normales archivo.glb`.
#![allow(clippy::unwrap_used)]

fn main() {
    let a = std::env::args().nth(1).unwrap();
    let m = mu_datos::Modelo::leer(std::path::Path::new(&a)).unwrap();
    for p in m.piezas {
        let mut n: Vec<String> = p.normales.iter().map(|n| format!("{:.2} {:.2} {:.2}", n[0], n[1], n[2])).collect();
        n.sort();
        n.dedup();
        println!("malla {} fotogramas {} normales {n:?}", p.numero_malla, m.fotogramas);
    }
}
