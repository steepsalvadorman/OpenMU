//! Apertura de archivos con limite de tamano, y lectura de numeros con comprobacion de limites.

use std::{
    collections::HashMap,
    ffi::OsString,
    fmt,
    fs::File,
    io::Read,
    path::{Component, Path, PathBuf},
    sync::{Arc, LazyLock, Mutex, PoisonError},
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

type Nombres = HashMap<String, OsString>;

/// Lo que hay en una carpeta, por su nombre en minusculas. Los datos del juego no cambian mientras se usa.
fn nombres(dir: &Path) -> Arc<Nombres> {
    static LEIDAS: LazyLock<Mutex<HashMap<PathBuf, Arc<Nombres>>>> = LazyLock::new(Mutex::default);
    let mut leidas = LEIDAS.lock().unwrap_or_else(PoisonError::into_inner);
    leidas
        .entry(dir.to_owned())
        .or_insert_with(|| {
            let hay = std::fs::read_dir(dir).into_iter().flatten().flatten();
            Arc::new(hay.map(|e| (e.file_name().to_string_lossy().to_lowercase(), e.file_name())).collect())
        })
        .clone()
}

/// Un archivo con su nombre de verdad. Los datos vienen de Windows, donde `Fire01.jpg` y `fire01.JPG` son el mismo; en Linux
/// hay que buscar como esta escrito.
pub fn hallar(ruta: &Path) -> Option<PathBuf> {
    if ruta.is_file() {
        return Some(ruta.to_owned());
    }
    if cfg!(windows) {
        return None;
    }
    let mut real = PathBuf::new();
    for c in ruta.components() {
        let Component::Normal(n) = c else {
            real.push(c);
            continue;
        };
        let directo = real.join(n);
        real = if directo.exists() { directo } else { real.join(nombres(&real).get(&n.to_string_lossy().to_lowercase())?) };
    }
    real.is_file().then_some(real)
}

/// Lo mismo para un nombre dentro de la carpeta de datos, con `/` como lo piden los recursos del motor.
pub fn hallar_en(datos: &Path, nombre: &str) -> Option<String> {
    let real = hallar(&datos.join(nombre))?;
    Some(real.strip_prefix(datos).ok()?.to_string_lossy().replace('\\', "/"))
}

/// Lee un archivo entero, si no pasa de `limite` bytes.
pub(crate) fn leer(ruta: &Path, limite: u64) -> Result<Vec<u8>, Error> {
    let archivo = File::open(hallar(ruta).as_deref().unwrap_or(ruta)).map_err(|e| match e.kind() {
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

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn halla_un_archivo_aunque_cambien_las_mayusculas() {
        let dir = std::env::temp_dir().join(format!("mu-hallar-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Effect")).unwrap_or_default();
        std::fs::write(dir.join("Effect/Fire01.JPG"), b"x").unwrap_or_default();
        assert!(hallar(&dir.join("effect/fire01.jpg")).is_some());
        assert!(hallar_en(&dir, "Effect/../effect/FIRE01.jpg").is_some());
        assert_eq!(leer(&dir.join("EFFECT/fire01.jpg"), 9).unwrap_or_default(), b"x");
        assert!(hallar(&dir.join("effect/fire02.jpg")).is_none());
        std::fs::remove_dir_all(dir).unwrap_or_default();
    }
}
