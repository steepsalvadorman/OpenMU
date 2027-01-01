//! El estilo con que queda un elemento: `cargo run -p mu-rml --example estilo -- carpeta pantalla id`.
#![allow(clippy::print_stdout)]

fn main() -> Result<(), mu_rml::Error> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [carpeta, pantalla, id] = a.as_slice() else { return Err(mu_rml::Error("faltan argumentos".into())) };
    let p = mu_rml::Pantalla::cargar(carpeta.as_ref(), pantalla, "legacy")?;
    let (c, _) = p.montar(&mu_rml::Valor::Nulo);
    println!("{:#?}", c.buscar(id).map(|c| &c.estilo));
    Ok(())
}
