//! Lectura de los datos del MU.
//!
//! Todo archivo se trata como no fiable: el tamano se limita antes de leer, cada acceso comprueba sus limites y un
//! archivo roto devuelve un [`Error`], nunca cierra el programa. Aqui no hay codigo `unsafe`.

mod archivo;
pub mod brillo;
pub mod catalogo;
pub mod detalle;
pub mod estados;
pub mod estilos;
pub mod figura;
pub mod guiones;
pub mod habilidades;
pub mod mapa;
pub mod minimapa;
pub mod misiones;
pub mod modelo;
pub mod monstruos;
pub mod objetos;
pub mod recorrido;
pub mod reglas;
pub mod servidores;
pub mod sonidos;
pub mod tela;
pub mod textura;

pub use archivo::{Error, hallar, hallar_en};
pub use detalle::Detalles;
pub use estilos::Estilos;
pub use figura::Figura;
pub use mapa::Mapa;
pub use modelo::Modelo;
pub use monstruos::Monstruos;
pub use objetos::Objetos;
pub use textura::Textura;
