//! Los datos y sucesos que usa una pantalla: `cargo run -p mu-rml --example datos -- carpeta pantalla...`.
#![allow(clippy::print_stdout)]

fn main() -> Result<(), mu_rml::Error> {
    let mut args = std::env::args().skip(1);
    let carpeta = std::path::PathBuf::from(args.next().unwrap_or_default());
    for n in args {
        let p = mu_rml::Pantalla::cargar(&carpeta, &n, "legacy")?;
        println!("{n}: {}", p.nombres().join(" "));
    }
    Ok(())
}
