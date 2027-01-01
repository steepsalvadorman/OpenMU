//! Apertura de archivos con limite de tamano, y lectura de numeros con comprobacion de limites.

use std::{
    fmt,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

#[derive(Debug)]
pub enum Error {
    /// El archivo no existe.
    Falta(PathBuf),
    Lectura(PathBuf, std::io::Error),
    /// El contenido no tiene la forma esperada.
    Corrupto(PathBuf, String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Falta(r) => write!(f, "{}: no existe", r.display()),
            Self::Lectura(r, e) => write!(f, "{}: {e}", r.display()),
            Self::Corrupto(r, m) => write!(f, "{}: {m}", r.display()),
        }
    }
}

impl std::error::Error for Error {}

impl Error {
    pub(crate) fn corrupto(ruta: &Path, motivo: impl Into<String>) -> Self {
        Self::Corrupto(ruta.to_owned(), motivo.into())
    }
}

/// Lee un archivo entero, si no pasa de `limite` bytes.
pub(crate) fn leer(ruta: &Path, limite: u64) -> Result<Vec<u8>, Error> {
    let archivo = File::open(ruta).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => Error::Falta(ruta.to_owned()),
        _ => Error::Lectura(ruta.to_owned(), e),
    })?;
    let mut datos = Vec::new();
    // Se lee como mucho un byte de mas: el tamano que dice el sistema puede cambiar mientras tanto.
    archivo.take(limite + 1).read_to_end(&mut datos).map_err(|e| Error::Lectura(ruta.to_owned(), e))?;
    if datos.len() as u64 > limite {
        return Err(Error::corrupto(ruta, format!("pasa de {limite} bytes")));
    }
    Ok(datos)
}

fn trozo<const N: usize>(b: &[u8], en: usize) -> Option<[u8; N]> {
    b.get(en..en.checked_add(N)?)?.try_into().ok()
}

pub(crate) fn i16_en(b: &[u8], en: usize) -> Option<i16> {
    trozo(b, en).map(i16::from_le_bytes)
}

pub(crate) fn u32_en(b: &[u8], en: usize) -> Option<u32> {
    trozo(b, en).map(u32::from_le_bytes)
}

/// Un decimal normal: los infinitos y los no numeros cuentan como error.
pub(crate) fn f32_en(b: &[u8], en: usize) -> Option<f32> {
    trozo(b, en).map(f32::from_le_bytes).filter(|f| f.is_finite())
}

/// Lee una tabla JSON del cliente.
pub(crate) fn tabla<T: serde::de::DeserializeOwned>(ruta: &Path) -> Result<T, Error> {
    serde_json::from_slice(&leer(ruta, 8 << 20)?).map_err(|e| Error::corrupto(ruta, e.to_string()))
}
