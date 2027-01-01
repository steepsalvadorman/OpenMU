//! Las mejoras y los males que lleva un personaje: `Buffs/Buffs.json`.

use crate::{Error, archivo::tabla};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
};

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Estado {
    number: u8,
    kind: String,
    display_name: BTreeMap<String, String>,
    #[serde(default)]
    description: BTreeMap<String, String>,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default = "si")]
    pub show_time: bool,
    /// La habilidad que lo quita a peticion del jugador.
    #[serde(default)]
    pub cancel_skill: Option<u16>,
}

fn si() -> bool {
    true
}

impl Estado {
    pub fn malo(&self) -> bool {
        self.kind == "debuff"
    }

    pub fn nombre(&self, idioma: &str) -> &str {
        en(&self.display_name, idioma)
    }

    pub fn descripcion(&self, idioma: &str) -> &str {
        en(&self.description, idioma)
    }
}

fn en<'a>(textos: &'a BTreeMap<String, String>, idioma: &str) -> &'a str {
    textos.get(idioma).or_else(|| textos.get("en")).map_or("", String::as_str)
}

#[derive(Debug, Default)]
pub struct Estados(HashMap<u8, Estado>);

impl Estados {
    pub fn cargar(datos: &Path) -> Result<Self, Error> {
        #[derive(Deserialize)]
        struct Archivo {
            buffs: Vec<Estado>,
        }
        let a: Archivo = tabla(&datos.join("Buffs/Buffs.json"))?;
        Ok(Self(a.buffs.into_iter().map(|e| (e.number, e)).collect()))
    }

    pub fn de(&self, numero: u8) -> Option<&Estado> {
        self.0.get(&numero)
    }

    pub fn todos(&self) -> impl Iterator<Item = (u8, &Estado)> {
        self.0.iter().map(|(n, e)| (*n, e))
    }
}

/// El recorte del dibujo de un estado en las dos hojas del original.
pub fn recorte(numero: u8) -> String {
    let (hoja, i) = if numero < 81 { (1, numero.saturating_sub(1)) } else { (2, numero - 81) };
    format!("atlas{hoja}-{}", i.min(89))
}
