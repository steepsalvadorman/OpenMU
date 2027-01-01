//! La lista de mapas de `Maps/Maps.json`, una entrada por carpeta de archivos.

use crate::archivo::{Error, leer};
use serde::Deserialize;
use std::{collections::BTreeMap, path::Path};

#[derive(Deserialize)]
struct Archivo {
    maps: Vec<Entrada>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entrada {
    maps: Vec<u8>,
    name: BTreeMap<String, String>,
    files_folder: Option<u16>,
    object_types: Option<u16>,
    ext_tiles: Option<u8>,
    #[serde(default)]
    tile_layout: Disposicion,
}

#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Disposicion {
    /// `ExtTile01` es la textura 14.
    #[default]
    Classic,
    /// `AlphaTile01` es la textura 14 y `ExtTile01` la 15.
    AlphaTileFirst,
}

/// Una carpeta `World<n>` con sus archivos.
#[derive(Clone, Debug)]
pub struct Lugar {
    pub carpeta: u16,
    /// Los numeros con los que el servidor llama a este lugar.
    pub mapas: Vec<u8>,
    pub nombre: String,
    pub tipos_objeto: u16,
    pub ext_tiles: u8,
    pub disposicion: Disposicion,
}

/// Los lugares por orden de carpeta. Varios mapas del servidor pueden compartir uno.
pub fn lugares(datos: &Path, idioma: &str) -> Result<Vec<Lugar>, Error> {
    let ruta = datos.join("Maps/Maps.json");
    let archivo: Archivo =
        serde_json::from_slice(&leer(&ruta, 1 << 20)?).map_err(|e| Error::corrupto(&ruta, e.to_string()))?;
    let mut lugares: BTreeMap<u16, Lugar> = BTreeMap::new();
    for e in archivo.maps {
        let nombre = e.name.get(idioma).or_else(|| e.name.get("en")).cloned().unwrap_or_default();
        // Alguna traduccion empieza en minuscula.
        let nombre: String = nombre.chars().enumerate().flat_map(|(i, c)| if i == 0 { c.to_uppercase().collect() } else { vec![c] }).collect();
        for m in e.maps {
            let carpeta = e.files_folder.unwrap_or(u16::from(m) + 1);
            lugares
                .entry(carpeta)
                .or_insert_with(|| Lugar {
                    carpeta,
                    mapas: vec![],
                    nombre: nombre.clone(),
                    tipos_objeto: e.object_types.unwrap_or(160).min(256),
                    ext_tiles: e.ext_tiles.unwrap_or(16).min(84),
                    disposicion: e.tile_layout,
                })
                .mapas
                .push(m);
        }
    }
    Ok(lugares.into_values().collect())
}
