//! Las mezclas: que receta sale de lo que hay puesto, cual se le parece mas y que le falta (`MixMgr.cpp`).
//!
//! La probabilidad y el precio los dice el servidor; aqui solo se sabe lo que ensena la ventana.

use super::{Consulta, Detalles, Ejemplar, frase, opcion_380, rellena, tipo};
use crate::{archivo::{Error, tabla}, objetos::Objeto};
use serde::Deserialize;
use std::{collections::HashMap, path::Path};

/// Los textos que las recetas citan por su numero.
const TEXTOS: &[(u16, &str)] = &[
    (588, "InCaseYouFailOn"),
    (589, "PleaseNoteThat"),
    (590, "TheLevelOfItemsDecreases"),
    (600, "ItemLevelsMustBeIdenticalToCombineItemsAreOfTheSameLevel"),
    (603, "CreateATicketOfDevilSquare"),
    (604, "Create10Item"),
    (605, "Create11Item"),
    (606, "DuringCreationOf1015Items"),
    (607, "NoticeThatThereIsAPossibility"),
    (608, "ThatYouMayLoseTheItems"),
    (610, "NoticeThatWhenYouFailToCombineTheItems"),
    (611, "YouCanLoseTheItems"),
    (612, "CreateDinorant"),
    (613, "CreateFruit"),
    (614, "CreateWings"),
    (615, "CreateCloakOfInvisibility"),
    (665, "_12ItemCreation"),
    (666, "_13ItemCreation"),
    (736, "ChaosWeaponCombination"),
    (1172, "CreateCloakItem"),
    (1187, "DarkHorse"),
    (1212, "Resurrection"),
    (1214, "DarkRaven"),
    (1412, "Create"),
    (1413, "PotionOfBless"),
    (1414, "PotionOfSoul"),
    (1415, "LifeStone"),
    (1550, "Improve"),
    (1640, "Store1640"),
    (1666, "CondorSFeather"),
    (1667, "_3rdWing"),
    (1863, "Destroy"),
    (1864, "Protect"),
    (1921, "FragmentOfHorn"),
    (1922, "BrokenHorn"),
    (1923, "FenrirSHorn"),
    (2038, "SDPotion"),
    (2061, "Refine"),
    (2062, "Restore"),
    (2194, "Add380ItemOption"),
    (2203, "RefineGemstone"),
    (2222, "ItemWillDisappearWhenFailed"),
    (2261, "YouCanAchieveSpecialItemsWithCombinations"),
    (2263, "ItemsExceptChaosCard"),
    (2265, "ChaosCardCombination"),
    (2267, "CanTExecuteCombination"),
    (2336, "EquipmentItem"),
    (2396, "ScrollOfBlood"),
    (2560, "CherryBlossomsBranchesAssembly"),
    (2664, "SeedExtraction"),
    (2665, "SeedSphereAssembly"),
    (2669, "SeedSphereApplication"),
    (2670, "SeedSphereDestruction"),
    (2791, "CompleteSecromicon"),
    (2881, "GoldenBox"),
    (2882, "SilverBox"),
    (3086, "_14ItemCreation"),
    (3087, "_15ItemCreation"),
];

/// Las clases de mezcla, en el orden de sus numeros.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "camelCase")]
pub enum Clase {
    #[default]
    GoblinNormal,
    GoblinChaosItem,
    GoblinAdd380,
    CastleSenior,
    Trainer,
    Osbourne,
    Jerridon,
    Elpis,
    ChaosCard,
    CherryBlossom,
    ExtractSeed,
    SeedSphere,
    AttachSocket,
    DetachSocket,
}

/// Algo que pide una receta, con sus margenes.
#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
struct Pide {
    item_min: u16,
    item_max: u16,
    level_min: u8,
    level_max: u8,
    option_min: u8,
    option_max: u8,
    durability_min: u8,
    durability_max: u8,
    count_min: i32,
    count_max: i32,
    special: Vec<String>,
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Receta {
    mix_type: Clase,
    pub id: u16,
    name: Vec<u16>,
    description: Vec<u16>,
    advice: Vec<u16>,
    /// Lo que ocupara el resultado en la mochila, o -1.
    pub width: i8,
    pub height: i8,
    pub required_level: u16,
    zen_type: String,
    mix_option: String,
    charm_option: String,
    chaos_charm_option: String,
    sources: Vec<Pide>,
}

/// Lo que se sabe de un monton de objetos iguales puestos en la mezcla.
#[derive(Clone, Debug, PartialEq)]
struct Monton {
    tipo: u16,
    nivel: u8,
    opcion: u8,
    durabilidad: u8,
    marcas: u8,
    cuenta: i32,
    junta: bool,
    con_380: bool,
    fenrir: bool,
    mejorable: bool,
    engarces: Vec<u8>,
}

const EXCELENTE: u8 = 1;
const DE_380: u8 = 2;
const DE_CONJUNTO: u8 = 4;
const ARMONIA: u8 = 8;
const ENGARCES: u8 = 16;
const AMULETO: u16 = 14 * 512 + 53;
const AMULETO_DEL_CAOS: u16 = 14 * 512 + 96;
const JOYA_DEL_CAOS: u16 = 12 * 512 + 15;
const ALA: u16 = 12 * 512;

fn marca(n: &str) -> u8 {
    match n {
        "excellent" => EXCELENTE,
        "add380" => DE_380,
        "set" => DE_CONJUNTO,
        "harmony" => ARMONIA,
        "socket" => ENGARCES,
        _ => 0,
    }
}

impl Pide {
    fn marcas(&self) -> u8 {
        self.special.iter().fold(0, |m, n| m | marca(n))
    }

    fn admite(&self, m: &Monton) -> bool {
        let marcas = self.marcas();
        (self.item_min..=self.item_max).contains(&m.tipo)
            && (self.level_min..=self.level_max).contains(&m.nivel)
            && (self.option_min..=self.option_max).contains(&m.opcion)
            && (self.durability_min..=self.durability_max).contains(&m.durabilidad)
            && marcas & m.marcas == marcas
    }
}

impl Monton {
    /// Las esferas de un grupo van en las armas y las del otro en las armaduras.
    fn esfera(&self) -> Option<bool> {
        (ALA + 100..ALA + 130).contains(&self.tipo).then_some(self.tipo % 2 == 0)
    }

    fn sobra_en(&self, r: &Receta) -> bool {
        !((self.tipo == AMULETO && r.charm_option == "A") || (self.tipo == AMULETO_DEL_CAOS && r.chaos_charm_option == "A"))
    }
}

impl Receta {
    fn vale(&self, p: &Pide, m: &Monton) -> bool {
        p.admite(m) && !(self.mix_option == "H" && m.esfera() == Some(false)) && !(self.mix_option == "I" && m.esfera() == Some(true))
    }

    /// Si lo puesto es justo lo que pide. Dice tambien que objeto hace de primero.
    fn cuadra(&self, puesto: &[Monton]) -> Option<Option<usize>> {
        let mut quedan: Vec<i32> = puesto.iter().map(|m| m.cuenta).collect();
        let (mut hay, mut primero) = (false, None);
        for (j, p) in self.sources.iter().enumerate() {
            if p.count_min != 0 {
                hay = false;
            }
            let mut lleva = 0;
            for (i, (m, q)) in puesto.iter().zip(&mut quedan).enumerate() {
                if *q > 0 && p.count_max >= lleva + *q && self.vale(p, m) {
                    let n = (*q).min(p.count_max);
                    lleva += n;
                    *q -= n;
                    hay = true;
                    if j == 0 {
                        primero = Some(i);
                    }
                }
            }
            if !hay || p.count_min > lleva {
                return None;
            }
        }
        puesto.iter().zip(&quedan).all(|(m, q)| *q <= 0 || !m.sobra_en(self)).then_some(primero)
    }

    /// Cuanto se parece lo puesto a la receta, y lo que falta de cada cosa.
    fn parecido(&self, puesto: &[Monton]) -> (i32, Vec<i32>) {
        let mut quedan: Vec<i32> = puesto.iter().map(|m| m.cuenta).collect();
        let mut falta: Vec<i32> = self.sources.iter().map(|p| p.count_max).collect();
        let mut puntos = 0;
        for (j, (p, f)) in self.sources.iter().zip(&mut falta).enumerate() {
            for (m, q) in puesto.iter().zip(&mut quedan) {
                if *q <= 0 || !self.vale(p, m) {
                    continue;
                }
                puntos += match j {
                    _ if m.tipo == JOYA_DEL_CAOS || p.count_max < *q => 1,
                    0 => 10,
                    1 => 5,
                    _ => 3,
                };
                if *f > 0 {
                    *f -= *q;
                    *q -= p.count_max;
                }
            }
        }
        if puesto.iter().zip(&quedan).any(|(m, q)| *q > 0 && m.sobra_en(self)) {
            return (0, falta);
        }
        (puntos, falta)
    }

    fn textos(&self, l: &[u16], idioma: &str) -> Vec<String> {
        l.iter().filter(|n| **n > 0).map(|n| texto(*n, idioma).to_owned()).collect()
    }

    pub fn nombre(&self, idioma: &str) -> String {
        self.textos(&self.name, idioma).join(" ")
    }

    pub fn descripcion(&self, idioma: &str) -> Vec<String> {
        self.textos(&self.description, idioma)
    }

    /// La mezcla de la pocion para el asedio: su precio es de cada una.
    pub fn es_pocion(&self) -> bool {
        self.zen_type == "C"
    }
}

fn texto(n: u16, idioma: &str) -> &'static str {
    TEXTOS.iter().find(|t| t.0 == n).map_or("", |t| frase(t.1, idioma))
}

/// Como va cada cosa que pide una receta, con los nombres del original.
pub type Fuente = (String, &'static str);

/// Lo que se ensena de una mezcla.
#[derive(Debug, Default, Clone)]
pub struct Estado {
    /// El numero de la receta que sale, sus nombres y lo que avisa.
    pub sale: Option<(u16, Vec<String>, Vec<String>)>,
    /// La que mas se le parece, lo que pide y su consejo.
    pub parece: Option<(String, Vec<Fuente>, Vec<String>)>,
    /// El primer objeto tiene estos engarces.
    pub engarces: Vec<u8>,
}

#[derive(Debug, Default)]
pub struct Mezclas {
    recetas: HashMap<Clase, Vec<Receta>>,
}

/// La semilla de una esfera ya montada.
pub fn semilla(e: &Ejemplar) -> Option<u8> {
    let i = e.numero.checked_sub(100).filter(|i| e.grupo == 12 && *i < 30)?;
    let primera = [0, 10, 16, 21, 29, 34].get(usize::from(i % 6))?;
    Some(primera + e.nivel)
}

/// Si un engarce lleva ya esa semilla.
pub fn lleva(engarce: u8, semilla: u8) -> bool {
    super::engarce(engarce).is_some_and(|(n, _)| n == semilla)
}

/// Si en un engarce no hay nada.
pub fn vacio(engarce: u8) -> bool {
    super::engarce(engarce).is_none()
}

impl Mezclas {
    pub fn cargar(datos: &Path) -> Result<Self, Error> {
        #[derive(Deserialize)]
        struct Archivo {
            recipes: Vec<Receta>,
        }
        let a: Archivo = tabla(&datos.join("Mix/MixRecipes.json"))?;
        let mut recetas: HashMap<Clase, Vec<Receta>> = HashMap::new();
        for r in a.recipes {
            recetas.entry(r.mix_type).or_default().push(r);
        }
        Ok(Self { recetas })
    }

    pub fn de(&self, clase: Clase, id: u16) -> Option<&Receta> {
        self.recetas.get(&clase)?.iter().find(|r| r.id == id)
    }

    /// Junta los iguales, como los cuenta el original.
    fn contar(d: &Detalles, puesto: &[Ejemplar], c: Consulta) -> Vec<Monton> {
        let mut l: Vec<Monton> = vec![];
        for (e, t) in puesto.iter().filter_map(|e| Some((e, c.objetos.objeto(e.grupo, e.numero)?))) {
            let m = monton(d, e, t);
            match l.iter_mut().find(|x| x.tipo == m.tipo && x.nivel == m.nivel && (x.junta || x.durabilidad == m.durabilidad) && x.opcion == m.opcion && x.marcas == m.marcas) {
                Some(x) => x.cuenta += m.cuenta,
                None => l.push(m),
            }
        }
        l
    }

    /// Si un objeto sirve para alguna receta de la ventana.
    pub fn admite(&self, clase: Clase, d: &Detalles, puesto: &[Ejemplar], e: &Ejemplar, c: Consulta) -> bool {
        let Some(t) = c.objetos.objeto(e.grupo, e.numero) else { return false };
        if t.es("luckyItem") && clase != Clase::Jerridon {
            return false;
        }
        let hay = Self::contar(d, puesto, c);
        let amuletos: i32 = hay.iter().filter(|m| m.tipo == AMULETO).map(|m| m.cuenta).sum();
        let m = monton(d, e, t);
        let recetas = self.recetas.get(&clase).map_or(&[][..], Vec::as_slice);
        let sale = recetas.iter().find(|r| r.cuadra(&hay).is_some());
        if m.tipo == AMULETO && sale.is_none_or(|r| r.charm_option == "A") && amuletos + m.cuenta <= 10 {
            return true;
        }
        if m.tipo == AMULETO_DEL_CAOS && sale.is_none_or(|r| r.charm_option == "A") && !hay.iter().any(|m| m.tipo == AMULETO_DEL_CAOS) {
            return true;
        }
        recetas.iter().filter(|r| amuletos == 0 || r.charm_option == "A").any(|r| {
            r.sources.iter().any(|p| p.admite(&m))
                && match r.mix_option.as_str() {
                    "B" => !matches!((e.grupo, e.numero), (2 | 4, 6) | (5, 7)),
                    "C" => !m.con_380,
                    "D" => !m.fenrir,
                    "E" => m.mejorable,
                    "G" => refina(e),
                    _ => true,
                }
        })
    }

    pub fn estado(&self, clase: Clase, d: &Detalles, puesto: &[Ejemplar], c: Consulta) -> Estado {
        let recetas = self.recetas.get(&clase).map_or(&[][..], Vec::as_slice);
        let hay = Self::contar(d, puesto, c);
        let mut r = Estado::default();
        let sale = recetas.iter().find_map(|r| Some((r, r.cuadra(&hay)?.and_then(|i| hay.get(i)))));
        if let Some((s, primero)) = sale {
            r.engarces = primero.map_or(vec![], |m| m.engarces.clone());
            let mut nombres = if s.mix_option == "C" { primero.map_or(vec![], |m| d.de_380(m.tipo, c.idioma)) } else { vec![s.nombre(c.idioma)] };
            if nombres.is_empty() {
                nombres.push(frase("Add380ItemOption", c.idioma).to_owned());
            }
            r.sale = Some((s.id, nombres, s.descripcion(c.idioma)));
        }
        let parece = match recetas {
            // Con una sola receta se ensena aunque no haya nada puesto.
            [unica] if hay.is_empty() => Some((unica, unica.sources.iter().map(|p| p.count_max).collect())),
            _ => {
                let mut mejor: Option<(i32, &Receta, Vec<i32>)> = None;
                for x in recetas {
                    let (mut puntos, falta) = x.parecido(&hay);
                    if puntos == 1 && recetas.len() > 1 {
                        puntos = 0;
                    }
                    let record = mejor.as_ref().map_or(0, |m| m.0);
                    if puntos > record || (puntos == record && puntos > 0 && sale.is_some_and(|s| std::ptr::eq(s.0, x))) {
                        mejor = Some((puntos, x, falta));
                    }
                }
                mejor.map(|(_, x, falta)| (x, falta))
            }
        };
        r.parece = parece.map(|(x, falta): (&Receta, Vec<i32>)| {
            let nombre = if x.mix_option == "C" { frase("Add380ItemOption", c.idioma).to_owned() } else { x.nombre(c.idioma) };
            let fuentes = x.sources.iter().zip(falta).map(|(p, f)| (d.nombre_de_fuente(p, c), como_va(p, f, hay.is_empty()))).collect();
            (nombre, fuentes, x.textos(&x.advice, c.idioma))
        });
        r
    }
}

fn como_va(p: &Pide, falta: i32, vacio: bool) -> &'static str {
    match () {
        () if !vacio && falta == 0 => "ready",
        () if !vacio && falta < p.count_max => if p.count_min <= 1 { "ready" } else { "partial" },
        () if p.count_min == 0 => "partial",
        () => "missing",
    }
}

fn monton(d: &Detalles, e: &Ejemplar, t: &Objeto) -> Monton {
    let ala = matches!(t.wing_tier.as_str(), "first" | "second" | "third");
    let mut marcas = 0;
    let mut pon = |si: bool, m: u8| if si { marcas |= m };
    pon(e.excelentes > 0 && !ala, EXCELENTE);
    pon(d.requisitos(e, t).0 >= 380, DE_380);
    pon(e.antiguo.is_some(), DE_CONJUNTO);
    pon(e.armonia.is_some(), ARMONIA);
    if !e.engarces.is_empty() {
        marcas = (marcas | ENGARCES) ^ DE_380;
    }
    let junta = t.mix_stackable;
    Monton {
        tipo: u16::from(e.grupo) * 512 + e.numero,
        nivel: e.nivel,
        opcion: e.opcion.map_or(0, |o| o.1 * 4),
        durabilidad: e.durabilidad,
        marcas,
        cuenta: if junta { e.durabilidad.into() } else { 1 },
        junta,
        con_380: e.guardian,
        fenrir: (e.grupo, e.numero) == (13, 37) && e.excelentes != 0,
        mejorable: e.grupo < 12 || ala,
        engarces: e.engarces.clone(),
    }
}

/// Los objetos mas sencillos no sirven para hacer piedras de refinar.
fn refina(e: &Ejemplar) -> bool {
    let sencillo = match e.grupo {
        0 => matches!(e.numero, 0 | 1 | 2 | 4),
        1 | 2 | 5 => e.numero <= 2,
        3 => matches!(e.numero, 1 | 2 | 3 | 5 | 6),
        4 => matches!(e.numero, 0..=3 | 8..=11),
        6 => matches!(e.numero, 0..=4 | 6 | 7 | 9 | 10),
        7..=11 => matches!(e.numero, 0 | 2 | 4..=8 | 10..=12),
        _ => false,
    };
    !sencillo || e.nivel >= 4
}

impl Detalles {
    /// Los engarces de un objeto, como los cuenta la lista para elegir uno.
    pub fn lista_de_engarces(&self, l: &[u8], c: Consulta) -> Vec<String> {
        l.iter().zip(1..).map(|(s, i)| {
            let t = super::engarce(*s).and_then(|(n, g)| {
                let m = self.engarces.get(usize::from(n)).filter(|m| !m.nombre_en("en").is_empty())?;
                Some(format!("{}({} {})", super::elemento(m.elemento, c.idioma), m.nombre_en(c.idioma), m.mas(self.valor_de_engarce(n, g, c))))
            });
            format!("{i}: {}", t.unwrap_or_else(|| frase("NoItemApplication", c.idioma).to_owned()))
        }).collect()
    }

    /// Las dos lineas de la opcion de nivel 380 de un objeto.
    fn de_380(&self, t: u16, idioma: &str) -> Vec<String> {
        self.nivel_380.get(tipo((t / 512) as u8, t % 512)).into_iter().flatten().filter_map(|(n, x)| opcion_380(*n, *x, idioma)).collect()
    }

    /// Lo que pide una receta, con sus palabras.
    fn nombre_de_fuente(&self, p: &Pide, c: Consulta) -> String {
        let i = c.idioma;
        let (min, max) = (p.item_min, p.item_max);
        let de = |t: u16, nivel: u8| {
            let e = Ejemplar { grupo: (t / 512) as u8, numero: t % 512, nivel, ..Ejemplar::default() };
            self.nombre(&e, c).map_or(String::new(), |n| n.0)
        };
        let todo = |a: u8, b: u8| a == 0 && b == 255;
        let mut n;
        if min == max && (p.level_min == p.level_max || todo(p.level_min, p.level_max)) && (p.option_min == p.option_max || todo(p.option_min, p.option_max)) {
            n = de(min, p.level_min);
            if p.durability_min == p.durability_max {
                n += &format!("({})", p.durability_min);
            }
        } else {
            let esferas = |a: u16, b: u16| (min, max) == (ALA + a, ALA + b);
            n = match (min, max) {
                _ if p.marcas() & DE_380 != 0 => frase("_380LevelItem", i).to_owned(),
                (0, 6143 | 7167) => frase("EquipmentItem", i).to_owned(),
                (0, 3071) => frase("WeaponItem", i).to_owned(),
                (3072, 6143) => frase("DefenseItem", i).to_owned(),
                _ if esferas(0, 2) || esferas(41, 41) => frase("BasicWing", i).to_owned(),
                _ if esferas(3, 6) || esferas(42, 42) => frase("_2ndWing", i).to_owned(),
                (1030, 1030) | (2054, 2054) | (2567, 2567) => frase("ChaosWeapon", i).to_owned(),
                _ if esferas(60, 65) => frase("Seed", i).to_owned(),
                _ if esferas(70, 74) => frase("Sphere", i).to_owned(),
                _ if esferas(100, 129) => frase("SeedSphere", i).to_owned(),
                _ if esferas(100, 128) => format!("{} ({})", frase("SeedSphere", i), frase("FireIceLightning", i)),
                _ if esferas(101, 129) => format!("{} ({})", frase("SeedSphere", i), frase("WaterWindEarth", i)),
                // Aqui el nivel se dice despues.
                _ => de(min, 0),
            };
            if p.durability_min == p.durability_max {
                n += &format!("({})", p.durability_min);
            }
            n += &margen(p.level_min, p.level_max, ["MixLevel", "MixLevelAtMost", "MixLevelAtLeast", "MixLevelRange"], i);
            n += &margen(p.option_min, p.option_max, ["MixOption", "MixOptionAtMost", "MixOptionAtLeast", "MixOptionRange"], i);
        }
        n += &if (p.count_min, p.count_max) == (0, 255) {
            format!(" ({})", frase("RateIncrease", i))
        } else {
            margen(p.count_min as u8, p.count_max as u8, ["MixCount", "MixCountAtMost", "MixCountAtLeast", "MixCountRange"], i)
        };
        let marcas = p.marcas();
        // Si hay varias, el original se queda con la ultima.
        let delante = [(ENGARCES, "Socket"), (ARMONIA, "Improve"), (DE_CONJUNTO, "Set"), (EXCELENTE, "Excellent")].into_iter().find(|(m, _)| marcas & m != 0);
        delante.map_or(n.clone(), |(_, t)| format!("{} {n}", frase(t, i)))
    }
}

/// Un margen con las palabras para uno solo, hasta, desde y entre. Nada si vale todo.
fn margen(min: u8, max: u8, [uno, hasta, desde, entre]: [&str; 4], idioma: &str) -> String {
    let t = match (min, max) {
        (0, 255) => return String::new(),
        _ if min == max => rellena(uno, idioma, &[&min]),
        (0, _) => rellena(hasta, idioma, &[&max]),
        (_, 255) => rellena(desde, idioma, &[&min]),
        _ => rellena(entre, idioma, &[&min, &max]),
    };
    format!(" {t}")
}
