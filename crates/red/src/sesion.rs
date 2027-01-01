//! Los pasos del cliente original para llegar al mundo: servidor de conexion, servidor de juego, cuenta y personaje.

use crate::cifrado::xor3;
use crate::paquetes::{conexion, envio, juego};
use crate::{Conexion, Error};

/// Con esta version el servidor usa los mensajes ampliados, los del cliente de codigo abierto.
const VERSION: &[u8; 5] = b"20404";
const SERIE: &[u8; 16] = b"k1Pk2jcET48mxL3b";
pub const PUERTO: u16 = 44406;

/// Pregunta al servidor de conexion que servidores de juego hay: su numero y su ocupacion en tanto por ciento.
pub fn servidores(servidor: &str, puerto: u16) -> Result<Vec<(u16, u8)>, Error> {
    let c = saludo(servidor, puerto)?;
    lista(&c)
}

fn saludo(servidor: &str, puerto: u16) -> Result<Conexion, Error> {
    let c = Conexion::abrir(servidor, puerto, false)?;
    c.esperar(|p| conexion::Hello::leer(p).map(|_| ()))?;
    Ok(c)
}

fn lista(c: &Conexion) -> Result<Vec<(u16, u8)>, Error> {
    c.enviar(conexion::server_list_request())?;
    c.esperar(|p| {
        conexion::ServerListResponse::leer(p).map(|l| l.servers().map(|s| (s.server_id(), s.load_percentage())).collect())
    })
}

/// Conecta con un servidor de juego; sin numero, con el primero de la lista. Espera a que de la bienvenida.
pub fn conectar(servidor: &str, puerto: u16, numero: Option<u16>) -> Result<Bienvenida, Error> {
    let c = saludo(servidor, puerto)?;
    let numero = match numero {
        Some(n) => n,
        None => lista(&c)?.first().map(|s| s.0).ok_or_else(|| Error::Protocolo("no hay servidores de juego".into()))?,
    };
    c.enviar(conexion::connection_info_request(numero))?;
    let (direccion, puerto) = c.esperar(|p| conexion::ConnectionInfo::leer(p).map(|i| (i.ip_address(), i.port())))?;
    let conexion = Conexion::abrir(&direccion, puerto, true)?;
    let yo = conexion.esperar(|p| juego::GameServerEntered::leer(p).filter(|m| m.success()).map(|m| m.player_id()))?;
    Ok(Bienvenida { conexion, yo, servidor: numero })
}

pub struct Bienvenida {
    pub conexion: Conexion,
    /// El numero con el que el servidor nombrara a este jugador.
    pub yo: u16,
    /// El numero del servidor de juego en la lista.
    pub servidor: u16,
}

/// El mensaje para entrar con una cuenta. `None` si no caben: 10 bytes de usuario y 20 de clave.
pub fn entrar(usuario: &str, clave: &str, reloj: u32) -> Option<Vec<u8>> {
    let (mut u, mut c) = ([0; 10], [0; 20]);
    u.get_mut(..usuario.len())?.copy_from_slice(usuario.as_bytes());
    c.get_mut(..clave.len())?.copy_from_slice(clave.as_bytes());
    xor3(&mut u);
    xor3(&mut c);
    Some(envio::login_long_password(&u, &c, reloj, VERSION, SERIE))
}

/// Las ocho direcciones del protocolo, en su orden.
pub const PASOS: [(i32, i32); 8] = [(-1, -1), (0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0)];
/// Pasos que caben en un mensaje.
pub const MAXIMO_PASOS: usize = 14;

/// La direccion de un paso entre dos casillas vecinas.
pub fn direccion(de: (i32, i32), a: (i32, i32)) -> Option<u8> {
    PASOS.iter().position(|p| *p == (a.0 - de.0, a.1 - de.1)).and_then(|d| u8::try_from(d).ok())
}

/// Camina desde `origen` por casillas vecinas. Devuelve el mensaje y cuantas casillas incluye.
pub fn caminar(origen: (u8, u8), camino: &[(i32, i32)]) -> (Vec<u8>, usize) {
    let mut antes = (i32::from(origen.0), i32::from(origen.1));
    let mut pasos = vec![];
    for &c in camino.iter().take(MAXIMO_PASOS) {
        let Some(d) = direccion(antes, c) else { break };
        pasos.push(d);
        antes = c;
    }
    let juntos: Vec<u8> = pasos.chunks(2).map(|p| p.first().unwrap_or(&0) << 4 | p.get(1).unwrap_or(&0)).collect();
    let giro = pasos.last().copied().unwrap_or_default();
    (envio::walk_request(origen.0, origen.1, pasos.len() as u8, giro, &juntos), pasos.len())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn camina_como_el_original() {
        // Tres pasos: (1,0), (1,1) y (0,-1) son las direcciones 3, 4 y 1.
        let (m, n) = caminar((10, 20), &[(11, 20), (12, 21), (12, 20)]);
        assert_eq!((m, n), (vec![0xC1, 8, 0xD4, 10, 20, 0x13, 0x34, 0x10], 3));
        // Un salto de mas de una casilla corta el camino.
        assert_eq!(caminar((10, 20), &[(11, 20), (15, 20)]).1, 1);
    }

    #[test]
    fn una_cuenta_demasiado_larga_no_se_envia() {
        assert!(entrar("0123456789", &"x".repeat(20), 0).is_some());
        assert!(entrar("0123456789a", "x", 0).is_none());
        assert!(entrar("x", &"x".repeat(21), 0).is_none());
    }
}
