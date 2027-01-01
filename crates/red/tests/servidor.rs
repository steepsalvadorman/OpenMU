//! Contra un servidor de verdad: dos cuentas de prueba entran, se ven y una ve caminar a la otra.
//!
//! Necesita OpenMU encendido: `MU_SERVIDOR=localhost cargo test -p mu-red --test servidor`. Sin esa variable no hace nada.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use mu_red::{Aspecto, Conexion, paquetes::{envio, juego}, sesion};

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
