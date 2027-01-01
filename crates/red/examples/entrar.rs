//! Entra en un servidor con una cuenta y muestra sus personajes: `cargo run -p mu-red --example entrar -- test0 [personaje]`.

use mu_red::{paquetes::{envio, juego}, sesion};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let usuario = args.first().ok_or("falta la cuenta")?;
    let clave = std::env::var("MU_CLAVE").unwrap_or_else(|_| usuario.clone());
    println!("servidores: {:?}", sesion::servidores("localhost", sesion::PUERTO)?);
    let b = sesion::conectar("localhost", sesion::PUERTO, None)?;
    println!("bienvenida: soy el {}", b.yo);
    let c = b.conexion;
    c.enviar(sesion::entrar(usuario, &clave, 1).ok_or("cuenta demasiado larga")?)?;
    let r = c.esperar(|p| juego::LoginResponse::leer(p).map(|r| r.success()))?;
    println!("entrada: {r}");
    c.enviar(envio::request_character_list(0))?;
    c.esperar(|p| {
        let l = juego::CharacterListExtended::leer(p)?;
        for p in l.characters() {
            println!("{} {} nivel {} aspecto {:02X?}", p.slot_index(), p.name(), p.level(), p.appearance());
        }
        Some(())
    })?;
    let Some(personaje) = args.get(1) else { return Ok(()) };
    c.enviar(envio::select_character(personaje))?;
    let fin = std::time::Instant::now() + std::time::Duration::from_secs(4);
    while std::time::Instant::now() < fin {
        match c.recibir() {
            Some(m) => {
                let m = m?;
                if let Some(i) = juego::CharacterInformationExtended::leer(&m) {
                    println!("en el mapa {} ({}, {}), vida {}/{}", i.map_id(), i.x(), i.y(), i.current_health(), i.maximum_health());
                    c.enviar(envio::client_ready_after_map_change())?;
                }
                println!("{:02X?} ({})", m.get(..6.min(m.len())).unwrap_or_default(), m.len());
            }
            None => std::thread::sleep(std::time::Duration::from_millis(10)),
        }
    }
    Ok(())
}
