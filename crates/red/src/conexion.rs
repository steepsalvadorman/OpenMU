//! La conexion con un servidor: un hilo lee, otro escribe y el juego nunca espera a la red.

use crate::cifrado::{self, DEL_CLIENTE, DEL_SERVIDOR};
use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TryRecvError, TrySendError, sync_channel};
use std::time::Duration;

const ESPERA: Duration = Duration::from_secs(10);
/// Mensajes sin atender. Si el juego se atasca, se deja de leer en vez de llenar la memoria.
const COLA: usize = 4096;

#[derive(Debug)]
pub enum Error {
    /// La red fallo o el servidor cerro.
    Red(std::io::Error),
    /// El servidor envio algo que no es del protocolo.
    Protocolo(String),
    Cerrada,
    /// El servidor no contesto a tiempo.
    Tiempo,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Red(e) => write!(f, "fallo de red: {e}"),
            Self::Protocolo(m) => write!(f, "mensaje no valido del servidor: {m}"),
            Self::Cerrada => f.write_str("el servidor cerro la conexion"),
            Self::Tiempo => f.write_str("el servidor no responde"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Red(e)
    }
}

pub struct Conexion {
    enviar: SyncSender<Vec<u8>>,
    recibir: Receiver<Result<Vec<u8>, Error>>,
    socket: TcpStream,
}

impl Conexion {
    /// Espera a conectar, como mucho diez segundos por direccion. `cifrada` es para los servidores de juego.
    pub fn abrir(servidor: &str, puerto: u16, cifrada: bool) -> Result<Self, Error> {
        let mut ultimo = Error::Tiempo;
        // `localhost` puede dar primero una direccion IPv6 donde el servidor no escucha.
        for direccion in (servidor, puerto).to_socket_addrs()? {
            match TcpStream::connect_timeout(&direccion, ESPERA) {
                Ok(s) => return Self::sobre(s, cifrada),
                Err(e) => ultimo = e.into(),
            }
        }
        Err(ultimo)
    }

    fn sobre(socket: TcpStream, cifrada: bool) -> Result<Self, Error> {
        socket.set_nodelay(true)?;
        socket.set_write_timeout(Some(ESPERA))?;
        let (enviar, salida) = sync_channel::<Vec<u8>>(COLA);
        let (entrada, recibir) = sync_channel(COLA);
        let (mut lee, mut escribe) = (socket.try_clone()?, socket.try_clone()?);
        std::thread::Builder::new().name("red: leer".into()).spawn(move || {
            let mut contador = 0;
            loop {
                let m = leer(&mut lee, cifrada, &mut contador);
                let fin = m.is_err();
                if entrada.send(m).is_err() || fin {
                    return;
                }
            }
        })?;
        std::thread::Builder::new().name("red: escribir".into()).spawn(move || {
            let mut contador = 0_u8;
            for mut p in salida {
                if cifrada {
                    cifrado::xor32(&mut p);
                    if matches!(p.first(), Some(0xC3 | 0xC4)) {
                        let Some(c) = cifrado::cifrar(&p, contador, &DEL_CLIENTE) else { continue };
                        p = c;
                        contador = contador.wrapping_add(1);
                    }
                }
                if escribe.write_all(&p).is_err() {
                    // El hilo que lee avisa al juego.
                    let _ = escribe.shutdown(Shutdown::Both);
                    return;
                }
            }
        })?;
        Ok(Self { enviar, recibir, socket })
    }

    /// Deja el mensaje en la cola de salida. Un mensaje vacio es uno que no cabia en su cabecera.
    pub fn enviar(&self, p: Vec<u8>) -> Result<(), Error> {
        if p.is_empty() {
            return Err(Error::Protocolo("el mensaje es demasiado largo".into()));
        }
        self.enviar.try_send(p).map_err(|e| match e {
            TrySendError::Full(_) => Error::Tiempo,
            TrySendError::Disconnected(_) => Error::Cerrada,
        })
    }

    /// El siguiente mensaje, si ya ha llegado alguno.
    pub fn recibir(&self) -> Option<Result<Vec<u8>, Error>> {
        match self.recibir.try_recv() {
            Ok(m) => Some(m),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(Error::Cerrada)),
        }
    }

    /// Espera al primer mensaje que `elegir` reconozca; los demas se descartan.
    pub fn esperar<T>(&self, elegir: impl Fn(&[u8]) -> Option<T>) -> Result<T, Error> {
        let limite = std::time::Instant::now() + ESPERA;
        loop {
            let resto = limite.saturating_duration_since(std::time::Instant::now());
            match self.recibir.recv_timeout(resto) {
                Ok(m) => {
                    if let Some(t) = elegir(&m?) {
                        return Ok(t);
                    }
                }
                Err(RecvTimeoutError::Timeout) => return Err(Error::Tiempo),
                Err(RecvTimeoutError::Disconnected) => return Err(Error::Cerrada),
            }
        }
    }
}

impl Drop for Conexion {
    fn drop(&mut self) {
        // Despierta al hilo que lee; el que escribe termina al cerrarse su cola.
        let _ = self.socket.shutdown(Shutdown::Both);
    }
}

fn leer(r: &mut impl Read, cifrada: bool, contador: &mut u8) -> Result<Vec<u8>, Error> {
    let mut tipo = [0; 1];
    r.read_exact(&mut tipo).map_err(|e| if e.kind() == std::io::ErrorKind::UnexpectedEof { Error::Cerrada } else { e.into() })?;
    let [tipo] = tipo;
    let (cabecera, largo) = match tipo {
        0xC1 | 0xC3 => {
            let mut l = [0; 1];
            r.read_exact(&mut l)?;
            (2, usize::from(u8::from_be_bytes(l)))
        }
        0xC2 | 0xC4 => {
            let mut l = [0; 2];
            r.read_exact(&mut l)?;
            (3, usize::from(u16::from_be_bytes(l)))
        }
        _ => return Err(Error::Protocolo(format!("tipo {tipo:02X}"))),
    };
    if largo <= cabecera {
        return Err(Error::Protocolo(format!("tamano {largo}")));
    }
    let mut p = Vec::with_capacity(largo);
    p.push(tipo);
    if cabecera == 3 {
        p.push((largo >> 8) as u8);
    }
    p.push(largo as u8);
    let falta = (largo - cabecera) as u64;
    if r.take(falta).read_to_end(&mut p)? as u64 != falta {
        return Err(Error::Cerrada);
    }
    if cifrada && matches!(tipo, 0xC3 | 0xC4) {
        p = cifrado::descifrar(&p, *contador, &DEL_SERVIDOR).map_err(|e| Error::Protocolo(format!("{e:?}")))?;
        *contador = contador.wrapping_add(1);
    }
    Ok(p)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_basura_de_la_red_es_un_error() {
        let mut semilla = 7_u64;
        for _ in 0..200_000 {
            let mut azar = || {
                semilla = semilla.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                (semilla >> 33) as u8
            };
            let largo = azar() % 60;
            let mut p: Vec<u8> = (0..largo).map(|_| azar()).collect();
            if let [tipo, tamano, ..] = p.as_mut_slice() {
                *tipo = 0xC1 + (*tipo & 3);
                *tamano = if *tipo & 1 == 1 { *tamano % 60 } else { 0 };
            }
            let mut contador = 0;
            let _ = leer(&mut p.as_slice(), true, &mut contador);
        }
    }

    #[test]
    fn lee_mensajes_seguidos() {
        let datos = [0xC1, 4, 0xF1, 1, 0xC2, 0, 5, 9, 8];
        let mut r = datos.as_slice();
        assert_eq!(leer(&mut r, true, &mut 0).ok(), Some(vec![0xC1, 4, 0xF1, 1]));
        assert_eq!(leer(&mut r, true, &mut 0).ok(), Some(vec![0xC2, 0, 5, 9, 8]));
        assert!(matches!(leer(&mut r, true, &mut 0), Err(Error::Cerrada)));
        assert!(matches!(leer(&mut [0xC1, 9, 1].as_slice(), true, &mut 0), Err(Error::Cerrada)));
        assert!(matches!(leer(&mut [0xC1, 2, 1].as_slice(), true, &mut 0), Err(Error::Protocolo(_))));
    }
}
