//! Las marcas del mapa grande: personajes del servidor y puertas, con su nombre en cada idioma.

use crate::archivo::{Error, leer};
use std::path::Path;

const MARCAS: usize = 100;
const LARGO: usize = 116;
const CLAVE: [u8; 3] = [0xFC, 0xCF, 0xAB];

#[derive(Debug, Clone, PartialEq)]
pub struct Marca {
    /// Una puerta a otro mapa; si no, un personaje.
    pub puerta: bool,
    pub casilla: (i32, i32),
    /// En grados.
    pub giro: f32,
    pub nombre: String,
}

/// Lee `Minimap_WorldN_xxx.bmd`. Las marcas acaban en la primera vacia.
pub fn marcas(ruta: &Path) -> Result<Vec<Marca>, Error> {
    let b = leer(ruta, 1 << 20)?;
    if b.len() < MARCAS * LARGO {
        return Err(Error::corrupto(ruta, "incompleto".to_owned()));
    }
    let mut l = vec![];
    for trozo in b.as_chunks::<LARGO>().0.iter().take(MARCAS) {
        let claro: Vec<u8> = trozo.iter().zip(CLAVE.iter().cycle()).map(|(a, b)| a ^ b).collect();
        let entero = |i: usize| claro.get(i..i + 4).and_then(|b| b.try_into().ok()).map_or(0, i32::from_le_bytes);
        let clase = claro.first().copied().unwrap_or_default();
        if clase == 0 {
            break;
        }
        let nombre = claro.get(16..).unwrap_or_default().split(|c| *c == 0).next().unwrap_or_default();
        if matches!(clase, 1 | 2) {
            l.push(Marca { puerta: clase == 2, casilla: (entero(4), entero(8)), giro: entero(12) as f32, nombre: String::from_utf8_lossy(nombre).into_owned() });
        }
    }
    Ok(l)
}
