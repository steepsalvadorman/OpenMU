//! Las habilidades: `Skills/Skills.json` del cliente y la forma de usarlas que dice el servidor.

use crate::archivo::{Error, tabla};
use serde::Deserialize;
use std::{collections::{BTreeMap, HashMap}, path::Path};

/// A quien se dirige una habilidad.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Uso {
    /// A un objetivo.
    Objetivo,
    /// A un lugar del mapa.
    Lugar,
    /// A uno mismo.
    Propio,
    /// Actua sola.
    Pasiva,
}

#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Habilidad {
    pub number: u16,
    #[serde(rename = "displayName")]
    nombres: BTreeMap<String, String>,
    #[serde(default)]
    pub mana: u32,
    #[serde(default)]
    pub damage: u32,
    #[serde(default)]
    pub ability_gauge: u32,
    #[serde(default)]
    pub distance: u32,
    /// El elemento que suben las opciones de maestria de los conjuntos.
    #[serde(default, rename = "masteryType")]
    pub elemento: String,
    #[serde(skip, default = "sin_uso")]
    pub uso: Option<Uso>,
}

fn sin_uso() -> Option<Uso> {
    None
}

impl Habilidad {
    pub fn nombre(&self, idioma: &str) -> &str {
        self.nombres.get(idioma).or_else(|| self.nombres.get("en")).map_or("", String::as_str)
    }
}

#[derive(Debug, Default)]
pub struct Habilidades(HashMap<u16, Habilidad>);

impl Habilidades {
    pub fn cargar(datos: &Path) -> Result<Self, Error> {
        #[derive(Deserialize)]
        struct Archivo {
            skills: Vec<Habilidad>,
        }
        #[derive(Deserialize)]
        struct Regla {
            tipo: String,
            a: String,
        }
        // Va dentro del programa y una prueba la lee entera.
        let reglas: HashMap<u16, Regla> = serde_json::from_str(include_str!("../reglas/habilidades.json")).unwrap_or_default();
        let a: Archivo = tabla(&datos.join("Skills/Skills.json"))?;
        let uso = |n: u16| {
            let r = reglas.get(&n)?;
            Some(match (r.tipo.as_str(), r.a.as_str()) {
                ("PassiveBoost", _) => Uso::Pasiva,
                ("Buff" | "Regeneration" | "SummonMonster", _) | (_, "ImplicitPlayer" | "ImplicitParty") => Uso::Propio,
                ("AreaSkillAutomaticHits" | "AreaSkillExplicitHits" | "AreaSkillExplicitTarget", _) => Uso::Lugar,
                _ => Uso::Objetivo,
            })
        };
        Ok(Self(a.skills.into_iter().map(|h| (h.number, Habilidad { uso: uso(h.number), ..h })).collect()))
    }

    pub fn de(&self, numero: u16) -> Option<&Habilidad> {
        self.0.get(&numero)
    }

    /// La habilidad de la que sale una mejorada del nivel maestro, que lleva su nombre y algo mas.
    pub fn base(&self, numero: u16) -> u16 {
        let Some(nombre) = self.0.get(&numero).filter(|_| numero >= 300).map(|h| h.nombre("en")) else { return numero };
        let larga = self.0.values().filter(|h| h.number < 300 && !h.nombre("en").is_empty() && nombre.starts_with(h.nombre("en"))).max_by_key(|h| h.nombre("en").len());
        larga.map_or(numero, |h| h.number)
    }

    pub fn todas(&self) -> impl Iterator<Item = &Habilidad> {
        self.0.values()
    }
}
