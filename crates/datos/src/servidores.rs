//! Como se llaman y de que color son los servidores de la lista (`Local/ServerList.json`).

use crate::archivo::{Error, leer};
use serde::Deserialize;
use std::{collections::BTreeMap, path::Path};

/// Los servidores de cada grupo se numeran seguidos.
pub const POR_GRUPO: u16 = 20;
/// Desde esta ocupacion esta lleno, y desde la otra, desbordado.
const LLENO: u8 = 100;
const DESBORDADO: u8 = 128;
/// Lo que deja un hueco vacio, mientras se quitan los espacios que sobran.
const HUECO: char = '\u{1}';
const HUECO_TEXTO: &str = "\u{1}";

type Frase = BTreeMap<String, String>;

fn en(f: &Frase, idioma: &str) -> String {
    f.get(idioma).or_else(|| f.get("en")).cloned().unwrap_or_default()
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Archivo {
    vip_types: Vec<Vip>,
    button_colors: Vec<Regla>,
    names: Nombres,
    load: Cargas,
    groups: Vec<Grupo>,
}

#[derive(Deserialize, Default)]
struct Vip {
    id: String,
    #[serde(default)]
    name: Frase,
}

/// `vip` es el nombre de una clase, o si tiene alguna.
#[derive(Deserialize)]
struct Regla {
    vip: Option<serde_json::Value>,
    pvp: Option<bool>,
    color: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Nombres {
    pvp: Frase,
    non_pvp: Frase,
    button: Frase,
    login: Frase,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Cargas {
    full: Carga,
    overloaded: Carga,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Carga {
    text: Frase,
}

#[derive(Deserialize, Default)]
struct Grupo {
    id: u16,
    name: String,
    #[serde(default)]
    channels: BTreeMap<String, Canal>,
}

#[derive(Deserialize, Clone)]
#[serde(default)]
struct Canal {
    vip: String,
    pvp: bool,
}

impl Default for Canal {
    fn default() -> Self {
        Self { vip: String::new(), pvp: true }
    }
}

#[derive(Default)]
pub struct Servidores(Archivo);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Color {
    Normal,
    Gris,
    Naranja,
    Plata,
}

impl Servidores {
    pub fn cargar(datos: &Path) -> Result<Self, Error> {
        let ruta = datos.join("Local/ServerList.json");
        Ok(Self(serde_json::from_slice(&leer(&ruta, 1 << 20)?).map_err(|e| Error::corrupto(&ruta, e.to_string()))?))
    }

    /// El grupo de un servidor, por su numero.
    pub fn grupo(&self, numero: u16) -> String {
        let id = numero / POR_GRUPO;
        self.0.groups.iter().find(|g| g.id == id).map_or_else(|| format!("{}", id + 1), |g| g.name.clone())
    }

    fn canal(&self, numero: u16) -> Canal {
        let cual = (numero % POR_GRUPO + 1).to_string();
        self.0.groups.iter().find(|g| g.id == numero / POR_GRUPO).and_then(|g| g.channels.get(&cual)).cloned().unwrap_or_default()
    }

    fn escribir(&self, plantilla: &Frase, numero: u16, idioma: &str) -> String {
        let canal = self.canal(numero);
        let vip = self.0.vip_types.iter().find(|v| v.id == canal.vip).map(|v| en(&v.name, idioma)).unwrap_or_default();
        let pvp = en(if canal.pvp { &self.0.names.pvp } else { &self.0.names.non_pvp }, idioma);
        let mut t = en(plantilla, idioma);
        for (que, valor) in [("{name}", self.grupo(numero)), ("{channel}", (numero % POR_GRUPO + 1).to_string()), ("{vip}", vip), ("{pvp}", pvp), ("{load}", String::new())] {
            t = t.replace(que, if valor.is_empty() { HUECO_TEXTO } else { &valor });
        }
        sin_huecos(t)
    }

    /// Como se llama en la lista.
    pub fn nombre(&self, numero: u16, idioma: &str) -> String {
        self.escribir(&self.0.names.button, numero, idioma)
    }

    /// Como se llama sobre la cuenta y la clave.
    pub fn titulo(&self, numero: u16, idioma: &str) -> String {
        self.escribir(&self.0.names.login, numero, idioma)
    }

    /// El color de la regla que mejor le va: la clase cuenta mas que el combate entre jugadores.
    pub fn color(&self, numero: u16) -> Color {
        let canal = self.canal(numero);
        let encaja = |r: &&Regla| {
            let vip = match &r.vip {
                Some(serde_json::Value::String(v)) => *v == canal.vip,
                Some(serde_json::Value::Bool(b)) => *b != canal.vip.is_empty(),
                _ => true,
            };
            vip && r.pvp.is_none_or(|p| p == canal.pvp)
        };
        let peso = |r: &&Regla| (match &r.vip { Some(serde_json::Value::String(_)) => 4, Some(serde_json::Value::Bool(_)) => 2, _ => 0 }) + u8::from(r.pvp.is_some());
        match self.0.button_colors.iter().filter(encaja).max_by_key(peso).map(|r| r.color.as_str()) {
            Some("gray") => Color::Gris,
            Some("orange") => Color::Naranja,
            Some("silver") => Color::Plata,
            _ => Color::Normal,
        }
    }

    /// Lo que se escribe sobre la barra de uno en el que no se cabe.
    pub fn carga(&self, ocupa: u8, idioma: &str) -> String {
        match ocupa {
            DESBORDADO.. => en(&self.0.load.overloaded.text, idioma),
            LLENO.. => en(&self.0.load.full.text, idioma),
            _ => String::new(),
        }
    }
}

pub fn cabe(ocupa: u8) -> bool {
    ocupa < LLENO
}

/// Quita los huecos, los parentesis que se quedan sin nada y uno de los espacios de al lado.
fn sin_huecos(mut t: String) -> String {
    'otra: loop {
        for (abre, cierra) in [('(', ')'), ('[', ']')] {
            for (i, _) in t.match_indices(abre) {
                let dentro = t.get(i + 1..).and_then(|r| r.split_once(cierra)).map(|d| d.0);
                if let Some(d) = dentro.filter(|d| d.contains(HUECO) && d.chars().all(|c| c == ' ' || c == HUECO)) {
                    let fin = i + 1 + d.len() + 1;
                    t.replace_range(i..fin, HUECO_TEXTO);
                    continue 'otra;
                }
            }
        }
        break;
    }
    let mut hecho = String::new();
    let mut letras = t.chars().peekable();
    while let Some(c) = letras.next() {
        if c != HUECO {
            hecho.push(c);
        } else if hecho.ends_with(' ') {
            hecho.pop();
        } else {
            letras.next_if_eq(&' ');
        }
    }
    hecho
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn lista() -> Servidores {
        let t = r#"{"vipTypes":[{"id":"gold","name":{"en":"Gold","es":"Oro"}}],
            "buttonColors":[{"vip":"gold","color":"orange"},{"vip":false,"pvp":true,"color":"gray"}],
            "names":{"pvp":{"en":"PvP"},"nonPvp":{"en":"Non-PvP","es":"no PvP"},
                     "button":{"en":"{name}-{channel} ({vip} {pvp}) {load}","es":"{name}-{channel} ({pvp} {vip}) {load}"},"login":{"en":"[{name}-{channel} ({vip})]"}},
            "load":{"full":{"text":{"en":"(Full)"}},"overloaded":{"text":{"en":"Overloaded"}}},
            "groups":[{"id":0,"name":"Uno","channels":{"1":{"vip":"gold","pvp":false},"6":{"pvp":false}}}]}"#;
        Servidores(serde_json::from_str(t).unwrap_or_default())
    }

    #[test]
    fn escribe_los_nombres_como_el_original() {
        let l = lista();
        assert_eq!(l.nombre(0, "es"), "Uno-1 (no PvP Oro)");
        assert_eq!(l.nombre(0, "en"), "Uno-1 (Gold Non-PvP)");
        assert_eq!(l.nombre(5, "es"), "Uno-6 (no PvP)");
        assert_eq!(l.titulo(5, "es"), "[Uno-6]");
        assert_eq!(l.nombre(21, "en"), "2-2 (PvP)");
    }

    #[test]
    fn la_clase_da_el_color() {
        let l = lista();
        assert_eq!([0, 5, 6].map(|n| l.color(n)), [Color::Naranja, Color::Normal, Color::Gris]);
        assert_eq!([0, 99, 100, 200].map(|n| l.carga(n, "es")), ["", "", "(Full)", "Overloaded"]);
    }
}
