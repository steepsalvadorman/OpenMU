//! Contra un servidor de verdad: dos cuentas de prueba entran, se ven y una ve caminar a la otra.
//!
//! Necesita OpenMU encendido: `MU_SERVIDOR=localhost cargo test -p mu-red --test servidor`. Sin esa variable no hace nada.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use mu_red::{Aspecto, Conexion, Objeto, paquetes::{envio, juego}, sesion};

fn entrar(servidor: &str, cuenta: &str) -> (Conexion, String) {
    let b = sesion::conectar(servidor, sesion::PUERTO, None).unwrap();
    let c = b.conexion;
    c.enviar(sesion::entrar(cuenta, cuenta, 1).unwrap()).unwrap();
    assert_eq!(c.esperar(|p| juego::LoginResponse::leer(p).map(|r| r.success())).unwrap(), 1, "{cuenta}");
    c.enviar(envio::request_character_list(0)).unwrap();
    let nombres: Vec<String> = c
        .esperar(|p| {
            let l = juego::CharacterListExtended::leer(p)?;
            Some(l.characters().map(|c| { assert!(Aspecto::leer(c.appearance()).is_some()); c.name() }).collect())
        })
        .unwrap();
    (c, nombres[0].clone())
}

/// Entra en el mapa y devuelve donde esta.
fn jugar(c: &Conexion, nombre: &str) -> (u16, u8, u8) {
    c.enviar(envio::select_character(nombre)).unwrap();
    let donde = c.esperar(|p| juego::CharacterInformationExtended::leer(p).map(|i| (i.map_id(), i.x(), i.y()))).unwrap();
    c.enviar(envio::client_ready_after_map_change()).unwrap();
    donde
}

#[test]
fn dos_jugadores_se_ven_y_caminan() {
    let Ok(servidor) = std::env::var("MU_SERVIDOR") else {
        println!("sin MU_SERVIDOR: no se prueba");
        return;
    };
    assert!(!sesion::servidores(&servidor, sesion::PUERTO).unwrap().is_empty());

    // Una clave mala no entra.
    let b = sesion::conectar(&servidor, sesion::PUERTO, None).unwrap();
    b.conexion.enviar(sesion::entrar("test2", "no es esta", 1).unwrap()).unwrap();
    assert_eq!(b.conexion.esperar(|p| juego::LoginResponse::leer(p).map(|r| r.success())).unwrap(), 0);
    drop(b);

    let (a, nombre_a) = entrar(&servidor, "test2");
    let (mapa_a, xa, ya) = jugar(&a, &nombre_a);
    let (b, nombre_b) = entrar(&servidor, "test3");
    // Un nombre que ya existe se rechaza.
    b.enviar(envio::create_character(&nombre_b, 4)).unwrap();
    b.esperar(|p| juego::CharacterCreationFailed::leer(p).map(|_| ())).unwrap();
    let (mapa_b, xb, yb) = jugar(&b, &nombre_b);
    assert_eq!((mapa_a, mapa_b), (0, 0), "las cuentas de prueba empiezan en Lorencia");

    // La primera camina hasta estar cerca. El servidor acepta cada paso del camino que busca el cliente.
    let datos = std::env::var("MU_DATA").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../../../MuMain/src/bin/Data").into());
    let mapa = mu_datos::Mapa::cargar(datos.as_ref(), 1, 160).unwrap();
    let mut en = (i32::from(xa), i32::from(ya));
    // La segunda puede aparecer en cualquier momento del paseo.
    let vista = std::cell::Cell::new(None);
    let mirar = |p: &[u8]| {
        if let Some(j) = juego::AddCharacterToScopeExtended::leer(p).filter(|j| j.name() == nombre_b) {
            vista.set(Some((j.id() & 0x7FFF, j.current_position_x(), j.current_position_y())));
        }
        vista.get()
    };
    let camino = mapa.camino(en, (i32::from(xb), i32::from(yb)));
    for tramo in camino.get(..camino.len().saturating_sub(3)).unwrap_or_default().chunks(sesion::MAXIMO_PASOS) {
        let (m, n) = sesion::caminar((en.0 as u8, en.1 as u8), tramo);
        assert_eq!(n, tramo.len());
        a.enviar(m).unwrap();
        en = tramo[n - 1];
        let (x, y) = a
            .esperar(|p| {
                mirar(p);
                let w = juego::ObjectWalkedExtended::leer(p).filter(|w| w.object_id() & 0x7FFF == 0x200);
                let m = juego::ObjectMoved::leer(p).filter(|m| m.object_id() & 0x7FFF == 0x200);
                w.map(|w| (w.target_x(), w.target_y())).or(m.map(|m| (m.position_x(), m.position_y())))
            })
            .unwrap();
        assert_eq!((i32::from(x), i32::from(y)), en, "el servidor rechazo el camino");
        std::thread::sleep(std::time::Duration::from_millis(450 * n as u64));
    }
    let (id, x, y) = vista.get().unwrap_or_else(|| a.esperar(mirar).unwrap());
    assert_eq!((x, y), (xb, yb));

    b.enviar(envio::ping(1, 0, 0)).unwrap();
    // Algun paso de los ocho esta libre.
    let meta = sesion::PASOS.iter().find_map(|(dx, dy)| {
        let meta = (i32::from(xb) + dx, i32::from(yb) + dy);
        b.enviar(sesion::caminar((xb, yb), &[meta]).0).unwrap();
        b.esperar(|p| {
            let yo = |id: u16| id & 0x7FFF == 0x200;
            let anda = juego::ObjectWalkedExtended::leer(p).filter(|w| yo(w.object_id())).map(|_| true);
            anda.or_else(|| juego::ObjectMoved::leer(p).filter(|m| yo(m.object_id())).map(|_| false))
        })
        .unwrap()
        .then_some(meta)
    });
    let meta = meta.expect("ningun paso libre");
    let visto = a
        .esperar(|p| {
            let w = juego::ObjectWalkedExtended::leer(p).filter(|w| w.object_id() & 0x7FFF == id)?;
            Some((i32::from(w.target_x()), i32::from(w.target_y())))
        })
        .unwrap();
    assert_eq!(visto, meta);

    drop(b);
    a.esperar(|p| juego::MapObjectOutOfScope::leer(p)?.objects().any(|o| o.id() & 0x7FFF == id).then_some(())).unwrap();
}

#[test]
fn la_mochila_el_suelo_el_chat_y_los_viajes() {
    let Ok(servidor) = std::env::var("MU_SERVIDOR") else {
        println!("sin MU_SERVIDOR: no se prueba");
        return;
    };
    let (c, nombre) = entrar(&servidor, "test6");
    c.enviar(envio::select_character(&nombre)).unwrap();
    // La ficha y la mochila llegan en cualquier orden.
    let (ficha, bolsa) = (std::cell::Cell::new(None), std::cell::RefCell::new(None));
    c.esperar(|p| {
        if let Some(i) = juego::CharacterInformationExtended::leer(p) {
            ficha.set(Some((i.x(), i.y(), i.current_health(), i.maximum_health(), i.money())));
        }
        if let Some(l) = juego::CharacterInventory::leer(p) {
            let objetos = Objeto::lista(l.items(), l.item_count());
            assert_eq!(objetos.len(), usize::from(l.item_count()), "algun objeto no se entendio");
            *bolsa.borrow_mut() = Some(objetos);
        }
        (ficha.get().is_some() && bolsa.borrow().is_some()).then_some(())
    })
    .unwrap();
    let (x, y, vida, tope, zen) = ficha.get().unwrap();
    let bolsa = bolsa.into_inner().unwrap();
    assert!(vida > 0 && vida <= tope);
    c.enviar(envio::client_ready_after_map_change()).unwrap();

    // Mueve una joya a un hueco libre y la devuelve a su sitio.
    let (hueco, joya) = bolsa.iter().find(|(h, o)| *h >= 12 && (o.grupo, o.numero) == (14, 13)).expect("sin Joya de Bendicion").clone();
    // La ultima fila suele estar vacia; lo ocupado se rechaza sin danos.
    let libre = (12..76).rev().find(|l| bolsa.iter().all(|(h, _)| h != l)).unwrap();
    for (de, a) in [(hueco, libre), (libre, hueco)] {
        c.enviar(envio::item_move_request_extended(0, de, 0, a)).unwrap();
        let movido = c
            .esperar(|p| {
                // El mensaje de fallo comparte codigo: su almacen es 255.
                let m = juego::ItemMoved::leer(p)?;
                Some((m.target_storage_type() != 0xFF).then(|| (m.target_slot(), Objeto::leer(m.item_data()).map(|o| o.0))))
            })
            .unwrap()
            .expect("el servidor rechazo el movimiento");
        assert_eq!(movido, (a, Some(joya.clone())));
    }

    // La tira y la recoge.
    c.enviar(envio::drop_item_request(x, y, hueco)).unwrap();
    let id = c
        .esperar(|p| {
            let d = juego::ItemsDropped::leer(p)?;
            Objeto::suelo(d.items(), d.item_count()).into_iter().find(|s| s.3.grupo == 14 && s.3.numero == 13).map(|s| s.0)
        })
        .unwrap();
    c.enviar(envio::pickup_item_request(id)).unwrap();
    let recogida = c
        .esperar(|p| juego::ItemAddedToInventory::leer(p).filter(|a| a.inventory_slot() < 0xFD).and_then(|a| Objeto::leer(a.item_data())))
        .unwrap();
    assert_eq!(recogida.0, joya);

    // Lo que se dice vuelve con el nombre de quien lo dijo, tildes incluidas.
    c.enviar(envio::public_chat_message(&nombre, "¿qué tal, señor?")).unwrap();
    let dicho = c.esperar(|p| juego::ChatMessage::leer(p).map(|m| (m.sender(), m.message()))).unwrap();
    assert_eq!(dicho, (nombre, "¿qué tal, señor?".to_owned()));

    // Viaja a Noria y vuelve a Lorencia, pagando.
    for (destino, mapa) in [(3, 3), (2, 0)] {
        c.enviar(envio::warp_command_request(0, destino)).unwrap();
        let llegada = c.esperar(|p| juego::MapChangedExtended::leer(p).map(|m| m.map_number())).unwrap();
        assert_eq!(llegada, mapa);
        c.enviar(envio::client_ready_after_map_change()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(600));
    }
    assert!(zen >= 4000, "las cuentas de prueba tienen zen de sobra");
}
