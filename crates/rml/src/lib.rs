//! Interprete de las pantallas originales, escritas en RML y RCSS (parecidos a HTML y CSS).
//!
//! [`Pantalla::cargar`] lee una pantalla con sus estilos y [`Pantalla::montar`] la llena con los datos de un modelo: el
//! resultado es un arbol de [`Caja`] con sus estilos ya resueltos, listo para dibujar.

mod arbol;
mod documento;
mod expresion;
mod hoja;

pub use arbol::{Caja, Contenido, Estilo, Pantalla, recortes_usados};
pub use documento::Elemento;
pub use expresion::{Valor, evaluar};
pub use hoja::{Hoja, Recorte};

#[derive(Debug)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}
