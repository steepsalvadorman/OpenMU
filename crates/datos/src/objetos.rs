//! Los objetos del juego: `Items/Group*.json` y sus modelos de `Items/Models`.

use crate::{archivo::{Error, tabla}, brillo::{Brillo, Brillos, Encima, Lustre}};
use serde::Deserialize;
use std::{collections::{BTreeMap, HashMap}, path::Path};

const GRUPOS: [&str; 16] = [
    "Sword", "Axe", "Mace", "Spear", "Bow", "Staff", "Shield", "Helm", "Armor", "Pants", "Gloves", "Boots", "Wing", "Helper", "Potion", "Etc",
];

#[derive(Deserialize, Debug, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Arma {
    Sword,
    Axe,
    Mace,
    Spear,
    Bow,
    Crossbow,
    Staff,
    Shield,
    Glove,
    Book,
    #[default]
    #[serde(other)]
    Otra,
}

/// Un texto: el nombre de uno compartido (`@asi`), uno igual en todos los idiomas, o uno por idioma.
#[derive(Deserialize, Debug, Clone)]
#[serde(untagged)]
pub enum Texto {
    Igual(String),
    Idiomas(BTreeMap<String, String>),
}

/// Un color que cuenta solo si se cumplen sus condiciones.
#[derive(Deserialize, Debug, Clone, Default)]
#[serde(default)]
pub struct Tinte {
    pub when: Vec<String>,
    pub color: String,
}

/// Una linea del detalle de un objeto.
#[derive(Deserialize, Debug, Clone, Default)]
#[serde(default)]
pub struct Renglon {
    pub id: String,
    pub section: String,
    pub text: Option<Texto>,
    pub when: Vec<String>,
    pub color: Option<String>,
    pub colors: Vec<Tinte>,
    pub bold: bool,
    pub values: BTreeMap<String, String>,
    /// El primer nivel y el ultimo con los que se ve.
    pub levels: Option<[u8; 2]>,
    pub after: String,
    #[serde(rename = "forEachClass")]
    pub por_clase: bool,
}

/// Las lineas que un objeto quita de su detalle.
#[derive(Deserialize, Debug, Clone, Default)]
#[serde(default)]
pub struct Cambios {
    pub hide: Vec<String>,
}

/// Como se ve el nombre de un objeto en el suelo, entre estos niveles.
#[derive(Deserialize, Debug, Clone, Default)]
#[serde(default)]
pub struct Rotulo {
    pub style: String,
    pub levels: Option<[u8; 2]>,
}

/// Un numero de una mascota, segun su nivel y los atributos de quien la lleva.
#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FormulaMascota {
    pub add: i64,
    pub per_pet_level: i64,
    pub pet_level_divisor: Option<i64>,
    pub strength_divisor: i64,
    pub command_divisor: i64,
    pub minimum_percent: i64,
}

impl FormulaMascota {
    pub fn calcular(&self, nivel: i64, fuerza: i64, mando: i64, minimo: i64) -> i64 {
        let parte = |v: i64, d: i64| if d > 0 { v / d } else { 0 };
        let v = self.add + parte(nivel * self.per_pet_level, self.pet_level_divisor.unwrap_or(1)) + parte(fuerza, self.strength_divisor) + parte(mando, self.command_divisor) + minimo * self.minimum_percent / 100;
        v.clamp(0, 65535)
    }
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Objeto {
    pub number: u16,
    #[serde(rename = "name")]
    pub(crate) nombres: BTreeMap<String, String>,
    pub width: u8,
    pub height: u8,
    pub slot: String,
    #[serde(rename = "weaponKind")]
    pub arma: Arma,
    #[serde(rename = "twoHanded")]
    pub dos_manos: bool,
    pub tags: Vec<String>,
    pub level: u16,
    pub durability: u16,
    pub damage_min: u16,
    pub damage_max: u16,
    pub defense: u16,
    /// Lo que hace falta para llevarlo: fuerza, destreza, vitalidad, energia y mando.
    pub requirements: BTreeMap<String, u32>,
    pub class_requirements: BTreeMap<String, u8>,
    /// Lo que hace falta en cada nivel, en los pocos objetos que no siguen la formula.
    pub requirements_by_level: BTreeMap<String, Vec<i64>>,
    pub magic_defense: u16,
    pub block_rate: u16,
    pub attack_speed: u16,
    pub walk_speed: u16,
    pub magic_power: u16,
    pub magic_durability: u16,
    pub resistances: BTreeMap<String, u8>,
    /// El atributo que sube su bonus antiguo: fuerza, agilidad, energia o vitalidad, desde 1.
    pub attack_type: u8,
    pub skill: Option<u16>,
    pub maximum_sockets: u8,
    /// Las opciones que puede llevar.
    pub options: Vec<String>,
    pub stat_profile: String,
    pub excellent_bonus: u16,
    pub excellent_raises_level: Option<bool>,
    pub wing_tier: String,
    /// El color de su nombre en el suelo, si no sigue la regla comun.
    pub ground_labels: Vec<Rotulo>,
    /// El precio fijo, y el numero del que sale el de las pociones.
    pub buy_price: u32,
    pub sell_value: u32,
    pub sellable: Option<bool>,
    pub repairable: Option<bool>,
    pub tradable: Option<bool>,
    /// Varios cuentan como un monton en una mezcla.
    pub mix_stackable: bool,
    pub storable: Option<bool>,
    pub droppable: Option<bool>,
    pub droppable_while_rented: Option<bool>,
    pub personal_shop_sellable: Option<bool>,
    pub personal_shop_sellable_while_rented: Option<bool>,
    pub sellable_when_rental_expired: bool,
    /// Las cuentas de las dos mascotas del senor oscuro.
    pub pet_stats: BTreeMap<String, FormulaMascota>,
    pub description: Vec<Renglon>,
    pub name_lines: Vec<Renglon>,
    pub level_values: BTreeMap<String, Vec<Texto>>,
    pub tooltip_layout: Option<String>,
    pub tooltip_layout_changes: Cambios,
}

impl Objeto {
    pub fn nombre(&self, idioma: &str) -> &str {
        self.nombres.get(idioma).or_else(|| self.nombres.get("en")).map_or("", String::as_str)
    }

    pub fn es(&self, marca: &str) -> bool {
        self.tags.iter().any(|t| t == marca)
    }
}

/// Como se coloca en el inventario y en el suelo.
#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Colocacion {
    pub anchor: Option<[f32; 2]>,
    /// Dos valores, o tres si tambien se acerca.
    pub offset: Vec<f32>,
    pub rotation: Option<[f32; 3]>,
    pub scale: Option<f32>,
    /// Lo que sube el modelo: las ropas estan a la altura del cuerpo que las lleva.
    pub body_height: f32,
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ModeloObjeto {
    number: u16,
    name: String,
    model: Option<String>,
    file: Option<String>,
    pub render_style: Option<String>,
    /// Los valores que pone el objeto en su estilo.
    pub render_style_values: serde_json::Map<String, serde_json::Value>,
    pub effect: Option<String>,
    pub effect_values: serde_json::Map<String, serde_json::Value>,
    pub inventory: Colocacion,
    pub ground: Colocacion,
    glow: Brillo,
}

impl ModeloObjeto {
    /// El archivo, respecto a la carpeta de datos.
    pub fn archivo(&self) -> Option<&str> {
        self.file.as_deref().map(sin_data)
    }
}

/// Las rutas de las tablas empiezan en la carpeta que contiene `Data`.
pub(crate) fn sin_data(r: &str) -> &str {
    r.strip_prefix("Data/").unwrap_or(r)
}

#[derive(Debug, Default)]
pub struct Objetos {
    objetos: HashMap<(u8, u16), Objeto>,
    modelos: HashMap<(u8, u16), ModeloObjeto>,
    /// Los que cambian de modelo con su nivel, y las armaduras que en el inventario tienen otro.
    variantes: HashMap<(u8, u16, u8), ModeloObjeto>,
    armaduras: HashMap<u16, ModeloObjeto>,
    brillos: Brillos,
}

impl Objetos {
    pub fn cargar(datos: &Path) -> Result<Self, Error> {
        #[derive(Deserialize)]
        struct Items {
            items: Vec<Objeto>,
        }
        #[derive(Deserialize)]
        struct Models {
            models: Vec<ModeloObjeto>,
        }
        let comunes: Models = tabla(&datos.join("Items/Models/SharedModels.json"))?;
        let mut t = Self { brillos: Brillos::cargar(datos)?, ..Self::default() };
        for (g, nombre) in (0_u8..).zip(GRUPOS) {
            let archivo = format!("Group{g:02}_{nombre}.json");
            let items: Items = tabla(&datos.join("Items").join(&archivo))?;
            t.objetos.extend(items.items.into_iter().map(|o| ((g, o.number), o)));
            let modelos: Models = tabla(&datos.join("Items/Models").join(&archivo))?;
            for mut m in modelos.models {
                if let Some(c) = m.model.as_ref().and_then(|n| comunes.models.iter().find(|c| c.name == *n)) {
                    m.file = m.file.or_else(|| c.file.clone());
                    m.render_style = m.render_style.or_else(|| c.render_style.clone());
                }
                t.modelos.insert((g, m.number), m);
            }
        }
        t.variar();
        Ok(t)
    }

    /// Los objetos de evento que a cada nivel son otra cosa (`ItemDisplay.cpp`).
    fn variar(&mut self) {
        /// El archivo, el giro y el tamano en el inventario, y el giro y el tamano en el suelo, si no son los de siempre.
        type Forma = (&'static str, Option<[f32; 3]>, Option<f32>, Option<[f32; 3]>, Option<f32>);
        const CAJA2: Forma = ("MagicBox02", None, None, Some([90.0, 0.0, -45.0]), None);
        const CAJA3: Forma = ("MagicBox03", Some([270.0, 180.0, 0.0]), None, Some([90.0, 0.0, -45.0]), None);
        const CAJA5: Forma = ("MagicBox05", Some([270.0, 90.0, 0.0]), Some(0.0039), None, None);
        const CAJA6: Forma = ("MagicBox06", None, Some(0.0015), Some([270.0, 0.0, 45.0]), None);
        const CAJA7: Forma = ("MagicBox07", None, Some(0.0019), Some([270.0, 0.0, 45.0]), None);
        const CAJA8: Forma = ("MagicBox08", None, Some(0.001), Some([0.0, 0.0, -45.0]), Some(0.2));
        const RENA: Forma = ("EventBloodCastle03", Some([-90.0, -20.0, -20.0]), Some(0.0015), Some([115.0, 75.0, 8.0]), Some(0.4));
        const SENOR: Forma = ("RingOfLordEvent00", Some([255.0, 160.0, 0.0]), Some(0.0028), None, None);
        // Grupo, numero, niveles, forma, sitio en el hueco y nivel con que brilla.
        #[rustfmt::skip]
        let todas: [(u8, u16, std::ops::RangeInclusive<u8>, Forma, Option<[f32; 2]>, fn(u8) -> u8); 19] = [
            (14, 11, 1..=1, CAJA2, None, |_| 0),
            (14, 11, 2..=2, CAJA3, None, |_| 0),
            (14, 11, 3..=3, CAJA5, Some([0.5, 0.5]), |_| 9),
            (14, 11, 5..=5, CAJA6, None, |_| 0),
            (14, 11, 6..=6, CAJA7, None, |_| 8),
            (14, 11, 8..=12, CAJA8, None, |n| (n - 8) * 2 + 1),
            (14, 11, 13..=13, CAJA5, Some([0.5, 0.5]), |_| 13),
            (14, 11, 14..=15, CAJA3, Some([0.5, 0.8]), |_| 0),
            (13, 14, 1..=1, ("DarkLordSleeve", Some([-90.0, 0.0, 0.0]), Some(0.002), Some([0.0, 0.0, 45.0]), Some(0.5)), Some([0.55, 0.85]), |_| 0),
            (14, 9, 1..=1, ("Beer02", Some([270.0, 0.0, 0.0]), None, Some([0.0, 0.0, 45.0]), None), Some([0.5, 0.8]), |_| 0),
            (14, 21, 1..=2, RENA, Some([0.4, 0.8]), |n| n - 1),
            (14, 32, 1..=1, ("p03box", Some([0.0, -10.0, 0.0]), Some(0.002), Some([0.0, 0.0, 90.0]), Some(0.7)), None, |n| n),
            (14, 33, 1..=1, ("obox02", Some([0.0, -10.0, 0.0]), Some(0.002), Some([0.0, 0.0, 90.0]), Some(0.7)), None, |n| n),
            (14, 34, 1..=1, ("blue01", Some([0.0, -10.0, 0.0]), Some(0.002), Some([0.0, 0.0, 90.0]), Some(0.7)), None, |n| n),
            (14, 23, 1..=1, ("QuestItem3rd00", Some([250.0, 140.0, 0.0]), Some(0.0012), Some([160.0, -183.0, 198.0]), Some(0.38)), None, |_| 0),
            (14, 24, 1..=1, ("QuestItem3rd01", None, None, Some([160.0, -183.0, 198.0]), Some(0.54)), Some([0.5, 0.8]), |_| 0),
            (13, 20, 0..=0, ("MagicRing00", Some([270.0, 0.0, 0.0]), Some(0.0023), None, None), Some([0.5, 0.65]), |_| 8),
            (13, 20, 1..=3, SENOR, Some([0.5, 0.8]), |n| n + 7),
            (13, 11, 1..=1, ("LifestoneItem", None, None, None, None), Some([0.5, 0.5]), |n| n),
        ];
        for (g, n, niveles, (archivo, giro, escala, suelo, tamano), sitio, brilla) in todas {
            let normal = self.modelos.get(&(g, n));
            let anchor = sitio.or_else(|| normal?.inventory.anchor);
            let offset = match n {
                32 => vec![0.0, 0.08, 0.0],
                33 | 34 => vec![0.0, 0.06, 0.0],
                _ => vec![],
            };
            for nivel in niveles {
                let m = ModeloObjeto {
                    number: n,
                    file: Some(format!("Item/{archivo}.glb")),
                    inventory: Colocacion { anchor, offset: offset.clone(), rotation: giro, scale: escala, body_height: 0.0 },
                    ground: Colocacion { rotation: suelo, scale: tamano, ..Colocacion::default() },
                    glow: Brillo::a_nivel(brilla(nivel)),
                    ..ModeloObjeto::default()
                };
                self.variantes.insert((g, n, nivel), m);
            }
        }
        // El arma de arcangel de la mision es una de las tres, pequena.
        for (nivel, arma, sitio, escala) in [(0, (5, 10), [0.5, 0.5], 0.001), (1, (0, 19), [0.7, 0.8], 0.001), (2, (4, 18), [0.7, 0.7], 0.0015)] {
            if let Some(mut m) = self.modelos.get(&arma).cloned() {
                (m.inventory.anchor, m.inventory.scale, m.glow) = (Some(sitio), Some(escala), Brillo::a_nivel(0));
                self.variantes.insert((13, 19, nivel), m);
            }
        }
        for (n, archivo) in [(59, "Armor_inventory60"), (60, "ArmorMale61_inventory"), (61, "ArmorMale62_inventory"), (73, "ArmorMale74_inven")] {
            if let Some(mut m) = self.modelos.get(&(8, n)).cloned() {
                m.file = Some(format!("Player/{archivo}.glb"));
                self.armaduras.insert(n, m);
            }
        }
    }

    /// El modelo de un objeto a su nivel; en el inventario, algunas armaduras usan otro.
    pub fn modelo_de(&self, l: Lustre, inventario: bool) -> Option<&ModeloObjeto> {
        let armadura = self.armaduras.get(&l.numero).filter(|_| inventario && l.grupo == 8);
        armadura.or_else(|| self.variantes.get(&(l.grupo, l.numero, l.nivel))).or_else(|| self.modelo(l.grupo, l.numero))
    }

    pub fn objeto(&self, grupo: u8, numero: u16) -> Option<&Objeto> {
        self.objetos.get(&(grupo, numero))
    }

    pub fn modelo(&self, grupo: u8, numero: u16) -> Option<&ModeloObjeto> {
        self.modelos.get(&(grupo, numero))
    }

    /// La malla que no se dibuja, que en algunos objetos depende del nivel.
    pub fn oculta(&self, l: Lustre) -> Option<&str> {
        let v = &self.modelo(l.grupo, l.numero)?.effect_values;
        v.get("hiddenMesh").or_else(|| v.get(&format!("hiddenMeshAtLevel{}", l.nivel)))?.as_str()
    }

    /// Cada archivo de modelo con efecto propio.
    pub fn con_efecto(&self) -> impl Iterator<Item = (&str, &str, &ModeloObjeto)> {
        self.modelos.values().filter_map(|m| Some((m.archivo()?, m.effect.as_deref()?, m)))
    }

    /// Lo que cambia en su dibujo por su nivel y sus opciones. `None` si se dibuja tal cual.
    pub fn encima(&self, l: Lustre) -> Option<Encima> {
        self.brillos.de(&self.modelo_de(l, false)?.glow, l)
    }

    /// El color con que brilla un objeto de nivel alto.
    pub fn color(&self, grupo: u8, numero: u16) -> [f32; 3] {
        self.modelo(grupo, numero).map_or([1.0; 3], |m| self.brillos.principal(&m.glow))
    }

    pub fn arma(&self, grupo: u8, numero: u16) -> Arma {
        self.objeto(grupo, numero).map_or(Arma::Otra, |o| o.arma)
    }

    /// Cada archivo de modelo con estilo propio. Si varios objetos lo comparten, cuenta el de numero mas bajo.
    pub fn con_estilo(&self) -> impl Iterator<Item = (&str, &ModeloObjeto)> {
        let mut l: Vec<_> = self.modelos.iter().filter(|(_, m)| m.render_style.is_some()).collect();
        l.sort_by_key(|(k, _)| std::cmp::Reverse(**k));
        l.into_iter().filter_map(|(_, m)| Some((m.archivo()?, m)))
    }

    pub fn todos(&self) -> impl Iterator<Item = (u8, &Objeto)> {
        self.objetos.iter().map(|((g, _), o)| (*g, o))
    }
}
