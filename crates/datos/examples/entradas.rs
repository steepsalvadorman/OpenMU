//! Escribe por cada mapa: carpeta, numero del servidor y casilla de entrada.
#![allow(clippy::print_stdout)]

fn main() -> Result<(), mu_datos::Error> {
    let datos = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_default());
    for l in mu_datos::catalogo::lugares(&datos, "es")? {
        let entrada = mu_datos::Mapa::cargar(&datos, l.carpeta, l.tipos_objeto).ok().and_then(|m| m.entrada());
        if let (Some((x, y)), Some(m)) = (entrada, l.mapas.first()) {
            println!("{} {m} {x} {y}", l.carpeta);
        }
    }
    Ok(())
}
