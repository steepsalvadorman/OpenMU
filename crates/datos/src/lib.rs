//! Lectura de los datos del MU.
//!
//! Todo archivo se trata como no fiable: el tamano se limita antes de leer, cada acceso comprueba sus limites y un
//! archivo roto devuelve un [`Error`], nunca cierra el programa. Aqui no hay codigo `unsafe`.

mod archivo;
pub mod catalogo;
pub mod mapa;
pub mod modelo;
pub mod reglas;
pub mod textura;

pub use archivo::Error;
pub use mapa::Mapa;
pub use modelo::Modelo;
pub use textura::Textura;
