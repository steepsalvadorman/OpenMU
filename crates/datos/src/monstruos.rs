//! Monstruos y NPC: `Monsters/Monsters.json` y sus modelos de `Monsters/Models.json`.

use crate::{archivo::{Error, tabla}, estilos::{Malla, Mallas}, objetos::sin_data};
use serde::Deserialize;
use std::{collections::{BTreeMap, HashMap}, path::Path};

/// Los nombres de las acciones de un monstruo, en el orden de sus modelos.
const ACCIONES: [&str; 12] =
    ["stop1", "stop2", "walk", "attack1", "attack2", "shock", "die", "appear", "attack3", "attack4", "run", "attack5"];
/// Velocidad de las siete primeras cuando el modelo no dice otra, en fotogramas por paso del original.
const VELOCIDADES: [f32; 7] = [0.25, 0.2, 0.34, 0.33, 0.33, 0.5, 0.55];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Clase {
    Monster,
    Npc,
    Trap,
    #[serde(other)]
    Otro,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum Equipado {
    Objeto {
        group: u8,
        number: u16,
        #[serde(default)]
        level: u8,
        #[serde(default)]
        excellent: u8,
    },
    /// Una pieza propia de ese NPC, por el nombre que le da el original.
    Parte { part: String },
    /// Algo que este programa aun no entiende.
    Otro(serde_json::Value),
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Equipo {
    /// Mano derecha e izquierda.
    pub weapons: Vec<Option<Equipado>>,
    pub helm: Option<Equipado>,
    pub armor: Option<Equipado>,
    pub pants: Option<Equipado>,
    pub gloves: Option<Equipado>,
    pub boots: Option<Equipado>,
}

/// Que modelo usa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cuerpo {
    /// El esqueleto del jugador, con la ropa de su equipo.
    Jugador,
    /// Un archivo, respecto a la carpeta de datos.
    Archivo(String),
    Ninguno,
}

#[derive(Debug, Clone)]
pub struct Monstruo {
    nombres: BTreeMap<String, String>,
    pub clase: Clase,
    pub cuerpo: Cuerpo,
    pub escala: f32,
    /// Textura, sin extension, de la malla que no se dibuja.
    pub malla_oculta: Option<String>,
    /// Sus mallas solo dejan ver los efectos.
    pub invisible: bool,
    pub equipo: Equipo,
    /// Se dibuja con toda la luz, como si no hubiera suelo.
    pub pleno: bool,
    /// Lleva el color de los asesinos.
    pub asesino: bool,
    /// Aparece ya envenenado.
    pub envenenado: bool,
    /// De que hueso cuelga el arma de cada mano.
    pub manos: [Option<String>; 2],
    /// Los archivos de las piezas que forman su cuerpo.
    pub piezas: Vec<String>,
    /// Hasta donde llega su caja, en unidades del MU: su nombre va por encima.
    pub caja: f32,
    /// El aspecto de esqueleto que sustituye al cuerpo de un jugador.
    pub disfraz: Option<String>,
    /// El conjunto de sonidos que le toca.
    pub sonidos: Option<String>,
    pub estilo: Option<String>,
    /// La imagen que cambia la de su primera malla: los duendes comparten modelo.
    pub piel: Option<String>,
    /// Hacia donde mira siempre, en grados.
    pub mira: Option<f32>,
    pub altura: f32,
    /// Un vendedor que ademas repara.
    pub repara: bool,
    /// Las mallas que suman luz en vez de tapar, y cuanta (`BlendMesh` y `BlendMeshLight`).
    pub brilla: Option<Mallas>,
    pub brillo: f32,
    pub sin_sombra: bool,
    velocidades: [f32; 12],
}

impl Monstruo {
    /// El nombre con que se pide su figura: la del archivo, o una propia si dibuja sus mallas de otra manera.
    pub fn figura(&self, numero: u16) -> Option<String> {
        let Cuerpo::Archivo(a) = &self.cuerpo else { return None };
        Some(if self.brilla.is_some() || self.estilo.is_some() || self.piel.is_some() { format!("{a}#{numero}") } else { a.clone() })
    }

    pub fn nombre(&self, idioma: &str) -> &str {
        self.nombres.get(idioma).or_else(|| self.nombres.get("en")).map_or("", String::as_str)
    }

    pub fn velocidad(&self, accion: usize) -> f32 {
        self.velocidades.get(accion).copied().unwrap_or(0.25)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entrada {
    name: BTreeMap<String, String>,
    kind: Clase,
    model: Option<String>,
    scale: Option<serde_json::Value>,
    hidden_mesh: Option<serde_json::Value>,
    #[serde(default)]
    equipment: Equipo,
    sub_type: Option<serde_json::Value>,
    render_style: Option<serde_json::Value>,
    #[serde(default)]
    spawn_buffs: Vec<String>,
    light: Option<bool>,
    pk_color: Option<String>,
    sound_set: Option<String>,
    facing: Option<serde_json::Value>,
    height_offset: Option<f32>,
    #[serde(default)]
    repair_shop: bool,
    glow_mesh: Option<serde_json::Value>,
    glow_light: Option<f32>,
    shadow: Option<bool>,
    numbers: Vec<Numero>,
}

#[derive(Deserialize)]
struct Numero {
    number: u16,
    scale: Option<serde_json::Value>,
    equipment: Option<Equipo>,
}

#[derive(Deserialize)]
struct ModeloMonstruo {
    slot: String,
    file: String,
    #[serde(default)]
    animations: BTreeMap<String, serde_json::Value>,
    #[serde(default, rename = "textureNames")]
    pieles: BTreeMap<String, String>,
    #[serde(rename = "renderStyle")]
    estilo: Option<String>,
    /// Las cabezas, torsos y piernas que se le pueden poner.
    #[serde(default)]
    parts: Vec<ParteModelo>,
    #[serde(rename = "boundingBox")]
    caja: Option<Caja>,
    #[serde(rename = "linkBones")]
    manos: Option<Vec<String>>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ParteModelo {
    slot: String,
    file: String,
}

#[derive(Deserialize)]
struct Caja {
    max: [f32; 3],
}

#[derive(Debug, Default)]
pub struct Monstruos(HashMap<u16, Monstruo>, HashMap<String, String>);

fn texto(v: Option<&serde_json::Value>) -> Option<String> {
    v.and_then(|v| v.as_str()).map(str::to_owned)
}

fn numero(v: Option<&serde_json::Value>) -> Option<f32> {
    v.and_then(serde_json::Value::as_f64).map(|v| v as f32).filter(|v| v.is_finite())
}

impl Monstruos {
    pub fn cargar(datos: &Path) -> Result<Self, Error> {
        #[derive(Deserialize)]
        struct Lista {
            monsters: Vec<Entrada>,
        }
        #[derive(Deserialize)]
        struct Modelos {
            models: Vec<ModeloMonstruo>,
        }
        let modelos: Modelos = tabla(&datos.join("Monsters/Models.json"))?;
        let modelos: HashMap<String, ModeloMonstruo> = modelos.models.into_iter().map(|m| (m.slot.clone(), m)).collect();
        let lista: Lista = tabla(&datos.join("Monsters/Monsters.json"))?;
        let partes: HashMap<&str, &str> = modelos.values().flat_map(|m| &m.parts).map(|p| (p.slot.as_str(), p.file.as_str())).collect();
        let mut t = HashMap::new();
        for e in lista.monsters {
            let modelo = e.model.as_ref().and_then(|m| modelos.get(m));
            let cuerpo = match (e.model.as_deref(), modelo) {
                (Some("player"), _) => Cuerpo::Jugador,
                (_, Some(m)) => Cuerpo::Archivo(sin_data(&m.file).to_owned()),
                _ => Cuerpo::Ninguno,
            };
            let mut velocidades = [0.25; 12];
            for (i, v) in velocidades.iter_mut().enumerate() {
                let propia = ACCIONES.get(i).and_then(|n| modelo?.animations.get(*n));
                let propia = propia.and_then(|a| numero(Some(a)).or_else(|| numero(a.get("speed"))));
                *v = propia.or_else(|| VELOCIDADES.get(i).copied()).unwrap_or(0.25).clamp(0.0, 10.0);
            }
            for n in e.numbers {
                let equipo = n.equipment.unwrap_or_else(|| e.equipment.clone());
                let piezas = [&equipo.helm, &equipo.armor, &equipo.pants, &equipo.gloves, &equipo.boots]
                    .into_iter()
                    .filter_map(|p| match p {
                        Some(Equipado::Parte { part }) => partes.get(part.as_str()).map(|f| sin_data(f).to_owned()),
                        _ => None,
                    })
                    .collect();
                let escala = numero(n.scale.as_ref()).or_else(|| numero(e.scale.as_ref())).unwrap_or(0.9);
                t.insert(n.number, Monstruo {
                    nombres: e.name.clone(),
                    clase: e.kind,
                    cuerpo: cuerpo.clone(),
                    escala: escala.clamp(0.01, 20.0),
                    malla_oculta: texto(e.hidden_mesh.as_ref()),
                    invisible: e.hidden_mesh.as_ref().and_then(serde_json::Value::as_i64) == Some(-2),
                    equipo,
                    pleno: e.light == Some(false),
                    asesino: e.pk_color.as_deref() == Some("murderer2"),
                    envenenado: e.spawn_buffs.iter().any(|b| b == "poison"),
                    // Los que no dicen nada, del hueso que hace ese papel en su modelo.
                    manos: match modelo.and_then(|m| m.manos.as_ref()) {
                        Some(h) => [h.first().cloned(), h.get(1).cloned()],
                        None if modelo.is_some() => ["weapon.right", "weapon.left"].map(|p| Some(p.to_owned())),
                        None => [None, None],
                    },
                    piezas,
                    caja: modelo.and_then(|m| m.caja.as_ref()).map_or(if cuerpo == Cuerpo::Jugador { 120.0 } else { 150.0 }, |c| c.max[2]),
                    disfraz: texto(e.sub_type.as_ref()),
                    estilo: texto(e.render_style.as_ref()),
                    piel: modelo.and_then(|m| m.pieles.get("0").cloned()),
                    sonidos: e.sound_set.clone(),
                    mira: numero(e.facing.as_ref()),
                    altura: e.height_offset.unwrap_or_default(),
                    repara: e.repair_shop,
                    brilla: e.glow_mesh.as_ref().and_then(|v| match v.as_i64() {
                        Some(-2) => Some(Mallas::Todas),
                        _ => Malla::leer(v).map(|m| Mallas::Solo(vec![m])),
                    }),
                    brillo: e.glow_light.unwrap_or(1.0),
                    sin_sombra: e.shadow == Some(false) || e.light == Some(false),
                    velocidades,
                });
            }
        }
        let estilos = modelos.into_values().filter_map(|m| Some((sin_data(&m.file).to_owned(), m.estilo?))).collect();
        Ok(Self(t, estilos))
    }

    pub fn de(&self, numero: u16) -> Option<&Monstruo> {
        self.0.get(&numero)
    }

    /// Cada archivo de modelo con estilo propio.
    pub fn con_estilo(&self) -> impl Iterator<Item = (&str, &str)> {
        self.1.iter().map(|(a, e)| (a.as_str(), e.as_str()))
    }

    /// El estilo que pone un modelo, lo lleve quien lo lleve.
    pub fn estilo_de(&self, archivo: &str) -> Option<&str> {
        self.1.get(archivo).map(String::as_str)
    }

    pub fn todos(&self) -> impl Iterator<Item = (u16, &Monstruo)> {
        self.0.iter().map(|(n, m)| (*n, m))
    }
}
