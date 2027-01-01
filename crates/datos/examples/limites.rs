//! Las esquinas de un modelo en reposo y en el primer fotograma de su primera accion: `cargo run -p mu-datos --example limites -- archivo.glb...`.
#![allow(clippy::print_stdout)]
use glam::Vec3;

fn main() -> Result<(), mu_datos::Error> {
    for a in std::env::args().skip(1) {
        let f = mu_datos::Figura::leer(a.as_ref())?;
        println!("{a}: {} huesos, claves {:?}", f.huesos.len(), f.acciones.iter().map(|a| a.claves).collect::<Vec<_>>());
        for (m, malla) in [None, Some((0, 0.0))].iter().flat_map(|p| f.mallas.iter().map(|malla| (f.matrices(*p), malla))) {
            let puntos = malla.posiciones.iter().zip(&malla.huesos).zip(&malla.pesos).map(|((p, h), w)| {
                h.iter().zip(w).filter_map(|(h, w)| Some(m.get(usize::from(*h))?.transform_point3(Vec3::from(*p)) * *w)).sum::<Vec3>()
            });
            let (a, b) = puntos.fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
            println!("{} {a} {b}", malla.nombre_textura);
        }
    }
    Ok(())
}
