//! Que suena en cada momento: las tablas de `Audio` y `Monsters/Sounds.json`. Los archivos pueden no estar.

use crate::archivo::{Error, tabla};
use crate::objetos::sin_data;
use serde::Deserialize;
use std::{collections::HashMap, path::Path};

/// Cuando suena un monstruo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Momento {
    Quieto,
    Ataque,
    Muerte,
}

#[derive(Debug, Default)]
pub struct Sonidos {
    /// El archivo de cada sonido y cuantas veces puede sonar a la vez.
    archivos: HashMap<String, (String, u8)>,
    monstruos: HashMap<String, HashMap<Momento, Vec<String>>>,
}

impl Sonidos {
    pub fn cargar(datos: &Path) -> Result<Self, Error> {
        #[derive(Deserialize)]
        struct Archivos {
            sounds: Vec<Sonido>,
        }
        #[derive(Deserialize)]
        struct Sonido {
            id: String,
            file: String,
            channels: Option<u8>,
        }
        #[derive(Deserialize)]
        struct Conjuntos {
            #[serde(rename = "soundSets")]
            sets: Vec<Conjunto>,
        }
        #[derive(Deserialize)]
        struct Conjunto {
            name: String,
            #[serde(rename = "soundEvents", default)]
            eventos: Vec<Evento>,
        }
        #[derive(Deserialize)]
        struct Evento {
            #[serde(default)]
            on: Vec<String>,
            #[serde(default)]
            sounds: Vec<serde_json::Value>,
        }
        let a: Archivos = tabla(&datos.join("Audio/SoundFiles.json"))?;
        let c: Conjuntos = tabla(&datos.join("Monsters/Sounds.json"))?;
        let mut monstruos = HashMap::new();
        for s in c.sets {
            let mut m: HashMap<Momento, Vec<String>> = HashMap::new();
            for e in s.eventos {
                let sonidos: Vec<String> = e.sounds.iter().filter_map(|s| Some(sin_data(s.as_str()?).to_owned())).collect();
                for o in &e.on {
                    let momento = match o.as_str() {
                        "stand" | "walk" => Momento::Quieto,
                        "attack" => Momento::Ataque,
                        "death" => Momento::Muerte,
                        _ => continue,
                    };
                    m.entry(momento).or_insert_with(|| sonidos.clone());
                }
            }
            monstruos.insert(s.name, m);
        }
        let archivos = a.sounds.into_iter().map(|s| (s.id, (sin_data(&s.file).to_owned(), s.channels.unwrap_or(1).max(1)))).collect();
        Ok(Self { archivos, monstruos })
    }

    /// El archivo de un sonido, respecto a la carpeta de datos, y cuantos caben a la vez.
    pub fn archivo(&self, id: &str) -> Option<(&str, u8)> {
        self.archivos.get(id).map(|(a, n)| (a.as_str(), *n))
    }

    pub fn monstruo(&self, conjunto: &str, m: Momento) -> &[String] {
        self.monstruos.get(conjunto).and_then(|c| c.get(&m)).map_or(&[], Vec::as_slice)
    }

    pub fn cuantos(&self) -> (usize, usize) {
        (self.archivos.len(), self.monstruos.len())
    }
}

/// El paso del heroe segun el mapa y el suelo.
pub fn paso(mapa: u16, suelo: u8, segura: bool) -> &'static str {
    match mapa {
        2 if matches!(suelo, 0..=2 | 4..=9) => "SOUND_HUMAN_WALK_SNOW",
        0 | 3 if suelo == 0 => "SOUND_HUMAN_WALK_GRASS",
        7 | 24..=29 | 36 | 67 if !segura => "SOUND_HUMAN_WALK_SWIM",
        57 | 58 | 62 | 65 => "SOUND_HUMAN_WALK_SNOW",
        _ => "SOUND_HUMAN_WALK_GROUND",
    }
}

/// El ruido de fondo de un mapa.
pub fn ambiente(mapa: u16, suelo: u8) -> Option<&'static str> {
    Some(match mapa {
        0 if suelo != 4 => "SOUND_WIND01",
        1 => "SOUND_DUNGEON01",
        2 if suelo != 3 && suelo < 10 => "SOUND_WIND01",
        3 | 58 | 79 => "SOUND_WIND01",
        4 => "SOUND_TOWER01",
        7 => "SOUND_WATER01",
        8 => "SOUND_DESERT01",
        10 => "SOUND_HEAVEN01",
        80 => "SOUND_KARUTAN_DESERT_ENV",
        _ => return None,
    })
}

/// La musica de un lugar. `None` deja la que sonaba si sigue en el mismo mapa.
pub fn musica(mapa: u16, suelo: u8, segura: bool, (x, y): (i32, i32)) -> Option<&'static str> {
    Some(match mapa {
        0 if segura && suelo == 4 => "Pub.mp3",
        0 if segura => "main_theme.mp3",
        2 if segura && (205..=214).contains(&x) && (13..=31).contains(&y) => "Church.mp3",
        2 if segura => "Devias.mp3",
        3 if segura => "Noria.mp3",
        1 | 5 => "Dungeon.mp3",
        4 => "lost_tower_a.mp3",
        7 => "atlans.mp3",
        8 => "tarkan.mp3",
        10 => "icarus.mp3",
        24..=29 | 36 => "kalima.mp3",
        30 => "castle.mp3",
        31 => "huntingground.mp3",
        33 => "Aida.mp3",
        34 => "crywolf1st.mp3",
        37 => "kanturu_1st.mp3",
        38 => "kanturu_2nd.mp3",
        39 => "KanturuTower.mp3",
        41 => "BalgasBarrack.mp3",
        42 => "BalgasRefuge.mp3",
        45..=50 => "cursedtemplewait.mp3",
        51 => "elbeland.mp3",
        56 => "SwampOfCalmness.mp3",
        57 => "Raklion.mp3",
        58 => "Raklion_Hatchery.mp3",
        62 => "Santa_Village.mp3",
        63 => "PK_Field.mp3",
        64 => "DuelArena.mp3",
        65..=68 | 79 => "iDoppelganger.mp3",
        69..=72 => "ImperialGuardianFort.mp3",
        80 => "Karutan_A.mp3",
        81 => "Karutan_B.mp3",
        _ => return None,
    })
}
