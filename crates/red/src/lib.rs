//! El protocolo del MU, tal como lo habla el cliente original con OpenMU.
//!
//! Lo que llega de la red no es fiable: cada lectura comprueba sus limites y un mensaje roto es un error o se ignora,
//! nunca cierra el programa. Aqui no hay codigo `unsafe`.

pub mod aspecto;
mod campos;
pub mod cifrado;
pub mod conexion;
pub mod objeto;
pub mod paquetes;
pub mod sesion;

pub use aspecto::{Aspecto, Puesto};
pub use objeto::Objeto;
pub use conexion::{Conexion, Error};
