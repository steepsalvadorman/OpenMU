//! Lo que se cuenta de un objeto al senalarlo, con las tablas y las reglas del cliente original: `Items/Tooltips`, `Items/Options`,
//! `Items/Stats` y los archivos de conjuntos, engarces, armonia y nivel 380.

use crate::{
    archivo::{Error, leer, tabla},
    habilidades::Habilidades,
    objetos::{Objeto, Objetos, Renglon, Texto, Tinte},
};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::{collections::{BTreeMap, HashMap}, path::Path};

/// Los objetos de un grupo en los archivos binarios.
const POR_GRUPO: usize = 512;
const TIPOS: usize = 16 * POR_GRUPO;
const CONJUNTOS: usize = 64;
/// Las opciones de engarce de cada tabla, y lo que separa dos grados de esfera en el byte del servidor.
const ENGARCES: u8 = 50;
/// Desde esta opcion de conjunto, solo cuentan para la clase que dice el conjunto.
const MAESTRIA: u8 = 29;
const MAXIMO: i64 = 65535;
const CLASES: [&str; 7] = ["darkWizard", "darkKnight", "fairyElf", "magicGladiator", "darkLord", "summoner", "rageFighter"];
const ATRIBUTOS: [&str; 5] = ["strength", "dexterity", "vitality", "energy", "leadership"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tono {
    #[default]
    Blanco,
    Azul,
    Gris,
    Rojo,
    Amarillo,
    Verde,
    Morado,
    Malva,
    Violeta,
    Naranja,
    FondoRojo,
    FondoAzul,
    FondoAmarillo,
    FondoVerde,
}

impl Tono {
    fn de(nombre: &str) -> Self {
        match nombre {
            "blue" => Self::Azul,
            "gray" => Self::Gris,
            "red" => Self::Rojo,
            "yellow" => Self::Amarillo,
            "green" => Self::Verde,
            "purple" => Self::Morado,
            "redPurple" => Self::Malva,
            "violet" => Self::Violeta,
            "orange" => Self::Naranja,
            "darkRed" => Self::FondoRojo,
            "darkBlue" => Self::FondoAzul,
            "darkYellow" => Self::FondoAmarillo,
            "greenBlue" => Self::FondoVerde,
            _ => Self::Blanco,
        }
    }
}

/// Una linea ya escrita. Sin texto, es un espacio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Linea {
    pub texto: String,
    pub tono: Tono,
    pub negrita: bool,
}

/// Un objeto concreto.
#[derive(Debug, Clone, Default)]
pub struct Ejemplar {
    pub grupo: u8,
    pub numero: u16,
    pub nivel: u8,
    pub durabilidad: u8,
    pub suerte: bool,
    pub habilidad: bool,
    /// El numero de su opcion normal y su grado.
    pub opcion: Option<(u8, u8)>,
    pub excelentes: u8,
    /// Cual de sus conjuntos antiguos, desde 1, y el grado de su bonus.
    pub antiguo: Option<(u8, u8)>,
    /// La opcion de armonia y su nivel.
    pub armonia: Option<(u8, u8)>,
    pub guardian: bool,
    pub bono_engarces: Option<u8>,
    pub engarces: Vec<u8>,
    pub caduca: bool,
    pub caducado: bool,
}

/// Lo que cuenta de quien mira el objeto.
#[derive(Debug, Clone, Default)]
pub struct Portador {
    /// Mago, caballero, elfa, gladiador, senor, invocadora y luchador.
    pub clase: usize,
    /// De 1 a 3.
    pub grado: u8,
    /// Con los niveles de maestro.
    pub nivel: u32,
    /// Fuerza, agilidad, vitalidad, energia y mando.
    pub atributos: [u32; 5],
    pub vida: u32,
    pub mana: u32,
    /// Lo que lleva puesto de conjuntos antiguos: grupo, numero y cual de los dos.
    pub puesto: Vec<(u8, u16, u8)>,
}

/// Lo que se necesita para describir, ademas de las tablas de detalle.
#[derive(Clone, Copy)]
pub struct Consulta<'a> {
    pub objetos: &'a Objetos,
    pub habilidades: &'a Habilidades,
    /// El nombre de un monstruo.
    pub monstruo: &'a dyn Fn(u16) -> Option<String>,
    pub idioma: &'a str,
    pub de: &'a Portador,
    /// Si lo lleva puesto: solo asi se encienden las opciones de su conjunto.
    pub puesto: bool,
}

#[derive(Deserialize, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
struct Formato {
    name: String,
    base: Option<String>,
    hide: Vec<String>,
    lines: Vec<Renglon>,
}

#[derive(Deserialize, Debug, Default)]
struct Avisos {
    texts: BTreeMap<String, Texto>,
    #[serde(default)]
    layouts: Vec<Formato>,
}

#[derive(Deserialize, Debug)]
#[serde(untagged)]
enum Valores {
    Uno(i64),
    Lista(Vec<i64>),
}

impl Default for Valores {
    fn default() -> Self {
        Self::Uno(0)
    }
}

#[derive(Deserialize, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
struct Termino {
    attribute: String,
    times: i64,
    divisor: i64,
}

#[derive(Deserialize, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
struct Cuanto {
    values: Valores,
    level_type: String,
    per: Vec<Termino>,
}

#[derive(Deserialize, Debug)]
#[serde(untagged)]
enum Claves {
    Una(String),
    Varias(Vec<String>),
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct Opcion {
    #[serde(default)]
    number: u8,
    percent: Option<Cuanto>,
    add: Option<Cuanto>,
    add_final: Option<Cuanto>,
    text: Claves,
}

#[derive(Deserialize, Debug)]
struct Definicion {
    name: String,
    #[serde(rename = "type")]
    tipo: String,
    options: Vec<Opcion>,
}

#[derive(Deserialize, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
struct Escala {
    name: String,
    values: Valores,
    per_level: i64,
}

#[derive(Deserialize, Debug, Default)]
struct Suelo {
    #[serde(default)]
    excellent: i64,
    #[serde(default)]
    ancient: i64,
}

#[derive(Deserialize, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
struct Formulas {
    drop_level_bonus: Suelo,
    tables: Vec<Escala>,
    default: Map<String, Value>,
    profiles: Vec<Map<String, Value>>,
}

/// Lo que da un conjunto antiguo.
#[derive(Debug, Default)]
struct Conjunto {
    nombre: HashMap<&'static str, String>,
    piezas: u8,
    sirve: bool,
    /// Opcion y valor de cada pieza de mas.
    normales: Vec<[(u8, u8); 2]>,
    extras: Vec<(u8, u8)>,
    completas: Vec<(u8, u8)>,
    clases: [u8; 7],
}

/// Un engarce, un bono de engarces o una opcion de armonia.
#[derive(Debug, Default, Clone)]
struct Mejora {
    nombre: HashMap<&'static str, String>,
    elemento: u8,
    tipo: u8,
    valores: Vec<i64>,
}

#[derive(Debug, Default)]
pub struct Detalles {
    avisos: Avisos,
    textos: BTreeMap<String, Texto>,
    opciones: HashMap<String, Definicion>,
    formulas: Formulas,
    /// Valores y duracion de la mejora que da un objeto al usarlo.
    mejoras: HashMap<(u8, u16), ([i64; 2], i64)>,
    de_conjunto: Vec<[u8; 2]>,
    conjuntos: Vec<Conjunto>,
    engarces: Vec<Mejora>,
    bonos: Vec<Mejora>,
    armonia: Vec<Mejora>,
    nivel_380: Vec<[(u8, u16); 2]>,
}

fn descifrar(b: &[u8]) -> Vec<u8> {
    const CLAVE: [u8; 3] = [0xFC, 0xCF, 0xAB];
    b.iter().zip(CLAVE.iter().cycle()).map(|(a, c)| a ^ c).collect()
}

/// Un archivo de fichas del mismo tamano, cada una cifrada desde su principio.
fn fichas(ruta: &Path, tamano: usize, cuantas: usize, cada_una: bool) -> Result<Vec<Vec<u8>>, Error> {
    let b = leer(ruta, 1 << 20)?;
    let util = b.get(..tamano * cuantas).ok_or_else(|| Error::corrupto(ruta, format!("no llega a {cuantas} fichas de {tamano} bytes")))?;
    if cada_una {
        return Ok(util.chunks_exact(tamano).map(descifrar).collect());
    }
    Ok(descifrar(util).chunks_exact(tamano).map(<[u8]>::to_vec).collect())
}

/// Un texto que acaba en cero. Los conjuntos vienen en UTF-8 y los engarces en la codificacion antigua de Windows.
fn cadena(b: &[u8]) -> String {
    let b = b.split(|c| *c == 0).next().unwrap_or_default();
    std::str::from_utf8(b).map_or_else(|_| b.iter().copied().map(char::from).collect(), str::to_owned).trim().to_owned()
}

fn entero(b: &[u8], en: usize) -> i64 {
    b.get(en..en + 4).and_then(|t| t.try_into().ok()).map_or(0, |t| i32::from_le_bytes(t).into())
}

fn octeto(b: &[u8], en: usize) -> u8 {
    b.get(en).copied().unwrap_or_default()
}

fn limitar(v: i64) -> i64 {
    v.clamp(0, MAXIMO)
}

impl Valores {
    /// El valor de un grado, desde 1. Por encima de una lista cuenta el ultimo.
    fn grado(&self, n: i64) -> i64 {
        self.nivel(n.saturating_sub(1))
    }

    fn nivel(&self, n: i64) -> i64 {
        match self {
            Self::Uno(v) => *v,
            Self::Lista(l) => usize::try_from(n).ok().and_then(|n| l.get(n)).or(l.last()).copied().unwrap_or_default(),
        }
    }
}

impl Texto {
    fn en(&self, idioma: &str) -> &str {
        match self {
            Self::Igual(t) => t,
            Self::Idiomas(m) => m.get(idioma).or_else(|| m.get("en")).map_or("", String::as_str),
        }
    }
}

/// Lo que se calcula de un objeto para contarlo.
#[derive(Default)]
struct Cuentas {
    numeros: HashMap<&'static str, i64>,
    estados: HashMap<&'static str, bool>,
    clase: String,
    clase_sirve: bool,
}

fn faltan(v: i64, tiene: i64) -> i64 {
    (v - tiene).max(0)
}

/// Un texto en el idioma pedido.
fn segun<'a>(idioma: &str, es: &'a str, en: &'a str) -> &'a str {
    if idioma == "es" { es } else { en }
}

/// El nombre de una clase en el grado pedido. Si se lo salta, el siguiente.
fn nombre_de_clase(clase: usize, grado: u8, idioma: &str) -> Option<&'static str> {
    const ES: [[&str; 3]; 7] = [
        ["Mago Oscuro", "Maestro de Almas", "Gran Maestro"],
        ["Caballero Oscuro", "Caballero de Espada", "Maestro de Espada"],
        ["Elfa", "Elfa Musa", "Alta Elfa"],
        ["Gladiador Mágico", "", "Maestro de Duelos"],
        ["Señor Oscuro", "", "Señor Emperador"],
        ["Invocadora", "Invocadora Sangrienta", "Maestra Dimensional"],
        ["Luchador", "", "Maestro del Puño"],
    ];
    const EN: [[&str; 3]; 7] = [
        ["Dark Wizard", "Soul Master", "Grand Master"],
        ["Dark Knight", "Blade Knight", "Blade Master"],
        ["Fairy Elf", "Muse Elf", "High Elf"],
        ["Magic Gladiator", "", "Duel Master"],
        ["Dark Lord", "", "Lord Emperor"],
        ["Summoner", "Bloody Summoner", "Dimension Master"],
        ["Rage Fighter", "", "Fist Master"],
    ];
    let t = if idioma == "es" { &ES } else { &EN };
    t.get(clase)?.iter().skip(usize::from(grado.max(1)) - 1).copied().find(|n| !n.is_empty())
}

fn elemento(n: u8, idioma: &str) -> &'static str {
    const NOMBRES: [[&str; 2]; 7] =
        [["Fuego", "Fire"], ["Agua", "Water"], ["Hielo", "Ice"], ["Viento", "Wind"], ["Rayo", "Lightning"], ["Tierra", "Earth"], ["Único", "Unique"]];
    let [es, en] = NOMBRES.get(usize::from(n).wrapping_sub(1)).copied().unwrap_or_default();
    segun(idioma, es, en)
}

/// Lo que dice una opcion de conjunto antiguo. `None` si el juego no la usa.
fn opcion_de_conjunto(n: u8, v: u8, idioma: &str) -> Option<String> {
    let (es, en) = match n {
        0 => ("Aumenta la fuerza +#", "Increase strength +#"),
        1 => ("Aumenta la agilidad +#", "Increase agility +#"),
        2 => ("Aumenta la energía +#", "Increase energy +#"),
        3 => ("Aumenta la vitalidad +#", "Increase stamina +#"),
        4 => ("Aumenta el mando +#", "Increase command +#"),
        5 => ("Aumenta el daño mínimo +#", "Increase min. damage +#"),
        6 => ("Aumenta el daño máximo +#", "Increase max. damage +#"),
        7 => ("Aumenta el daño mágico +#%", "Increase wizardry dmg. +#%"),
        8 => ("Aumenta el daño +#", "Increase damage +#"),
        9 => ("Aumenta el acierto +#", "Increase damage success rate +#"),
        10 => ("Aumenta la defensa +#", "Increase defensive skill +#"),
        11 => ("Aumenta la vida máxima +#", "Increase max. life +#"),
        12 => ("Aumenta el maná máximo +#", "Increase max. mana +#"),
        13 => ("Aumenta el AG máximo +#", "Increase max. AG +#"),
        14 => ("Aumenta la recuperación de AG +#", "Increase AG increase rate +#"),
        15 => ("Aumenta la probabilidad de daño crítico #%", "Increase critical damage rate #%"),
        16 => ("Aumenta el daño crítico +#", "Increase critical damage +#"),
        17 => ("Aumenta la probabilidad de daño excelente #%", "Increase excellent damage rate #%"),
        18 => ("Aumenta el daño excelente +#", "Increase excellent damage +#"),
        19 => ("Aumenta el daño de las habilidades +#", "Increase skill attacking rate +#"),
        20 => ("Probabilidad de daño doble #%", "Double damage rate #%"),
        21 => ("Ignora la defensa del enemigo #%", "Ignore enemies defensive skill #%"),
        22 => ("Aumenta la defensa con escudo #%", "Increase defensive skill when using shield weapons #%"),
        23 => ("Aumenta el daño con armas de dos manos +#%", "Increase damage when using two handed weapons +#%"),
        29 => ("Aumenta el daño de las habilidades de hielo +#", "Ice attribute skill increase damage +#"),
        30 => ("Aumenta el daño de las habilidades de veneno +#", "Poison attribute skill increase damage +#"),
        31 => ("Aumenta el daño de las habilidades de rayo +#", "Lightning attribute skill increase damage +#"),
        32 => ("Aumenta el daño de las habilidades de fuego +#", "Fire attribute skill increase damage +#"),
        33 => ("Aumenta el daño de las habilidades de tierra +#", "Earth attribute skill increase damage +#"),
        34 => ("Aumenta el daño de las habilidades de viento +#", "Wind attribute skill increase damage +#"),
        35 => ("Aumenta el daño de las habilidades de agua +#", "Water attribute skill increase damage +#"),
        _ => return None,
    };
    Some(segun(idioma, es, en).replace('#', &v.to_string()))
}

fn opcion_380(n: u8, v: u16, idioma: &str) -> Option<String> {
    let (es, en) = match n {
        1 => ("Aumenta el acierto +#", "Attack success rate increase +#"),
        2 => ("Daño adicional +#", "Additional damage +#"),
        3 => ("Aumenta la tasa de defensa +#", "Defense success rate increase +#"),
        4 => ("Defensa +#", "Defensive skill +#"),
        5 => ("Aumenta la vida máxima +#", "Max HP increase +#"),
        6 => ("Aumenta el SD máximo +#", "Max SD increase +#"),
        7 => ("Recuperación automática de SD", "SD auto recovery"),
        8 => ("Aumenta la recuperación de SD +#%", "SD recovery rate increase +#%"),
        _ => return None,
    };
    Some(segun(idioma, es, en).replace('#', &v.to_string()))
}

impl Detalles {
    pub fn cargar(datos: &Path) -> Result<Self, Error> {
        #[derive(Deserialize)]
        struct Opciones {
            definitions: Vec<Definicion>,
        }
        #[derive(Deserialize)]
        struct Mejoras {
            buffs: Vec<Value>,
        }
        let items = datos.join("Items");
        let textos: Avisos = tabla(&items.join("Tooltips/OptionTexts.json"))?;
        let mut d = Self {
            avisos: tabla(&items.join("Tooltips/Tooltip.json"))?,
            textos: textos.texts,
            formulas: tabla(&items.join("Stats/ItemStats.json"))?,
            ..Self::default()
        };
        for f in ["Ancient", "Excellent", "Luck", "Option", "Wings"] {
            let o: Opciones = tabla(&items.join(format!("Options/{f}.json")))?;
            d.opciones.extend(o.definitions.into_iter().map(|o| (o.name.clone(), o)));
        }
        let m: Mejoras = tabla(&datos.join("Buffs/Buffs.json"))?;
        for b in &m.buffs {
            let n = |r: &str| b.pointer(r).and_then(Value::as_i64);
            let valor = |i: usize| ["add", "percent", "addFinal"].iter().find_map(|k| n(&format!("/powerUps/{i}/{k}/values"))).unwrap_or_default();
            if let (Some(Ok(g)), Some(Ok(k))) = (n("/item/group").map(u8::try_from), n("/item/number").map(u16::try_from)) {
                d.mejoras.entry((g, k)).or_insert(([valor(0), valor(1)], n("/duration/values").unwrap_or_default()));
            }
        }
        d.binarios(&datos.join("Local"))?;
        Ok(d)
    }

    fn binarios(&mut self, local: &Path) -> Result<(), Error> {
        self.de_conjunto = fichas(&local.join("ItemSetType.bmd"), 4, TIPOS, true)?.iter().map(|b| [octeto(b, 0), octeto(b, 1)]).collect();
        self.nivel_380 = fichas(&local.join("ItemAddOption.bmd"), 16, TIPOS, false)?
            .iter()
            .map(|b| [0, 4].map(|i| (octeto(b, i), u16::from_le_bytes([octeto(b, i + 2), octeto(b, i + 3)]))))
            .collect();
        for (idioma, carpeta, fin) in [("en", "Eng", "eng"), ("es", "Spn", "spn")] {
            let l = local.join(carpeta);
            // Todo sale del primero; de los demas idiomas, solo los nombres.
            let primero = idioma == "en";
            for (i, b) in fichas(&l.join(format!("ItemSetOption_{fin}.bmd")), 110, CONJUNTOS, true)?.iter().enumerate() {
                if primero {
                    let par = |o: usize, v: usize| (octeto(b, o), octeto(b, v));
                    self.conjuntos.push(Conjunto {
                        piezas: self.de_conjunto.iter().flatten().filter(|n| usize::from(**n) == i).count().try_into().unwrap_or(u8::MAX),
                        sirve: octeto(b, 92) < 255,
                        normales: (0..6).map(|k| [0, 1].map(|n| par(64 + k * 2 + n, 76 + k * 2 + n))).collect(),
                        extras: (0..2).map(|k| par(88 + k, 90 + k)).collect(),
                        completas: (0..5).map(|k| par(93 + k, 98 + k)).collect(),
                        clases: std::array::from_fn(|k| octeto(b, 103 + k)),
                        nombre: HashMap::new(),
                    });
                }
                if let Some(c) = self.conjuntos.get_mut(i) {
                    c.nombre.insert(idioma, cadena(b.get(..64).unwrap_or_default()).trim_end_matches(',').to_owned());
                }
            }
            let todos = fichas(&l.join(format!("SocketItem_{fin}.bmd")), 104, usize::from(ENGARCES) * 3, true)?;
            for (tabla, desde) in [(&mut self.engarces, 0), (&mut self.bonos, usize::from(ENGARCES))] {
                for (i, b) in todos.iter().skip(desde).take(ENGARCES.into()).enumerate() {
                    if primero {
                        let elemento = entero(b, 4).try_into().unwrap_or_default();
                        tabla.push(Mejora { elemento, tipo: octeto(b, 72), valores: (0..5).map(|k| entero(b, 76 + k * 4)).collect(), nombre: HashMap::new() });
                    }
                    if let Some(m) = tabla.get_mut(i) {
                        m.nombre.insert(idioma, cadena(b.get(8..72).unwrap_or_default()));
                    }
                }
            }
            for (i, b) in fichas(&l.join(format!("JewelOfHarmonyOption_{fin}.bmd")), 180, 30, false)?.iter().enumerate() {
                if primero {
                    self.armonia.push(Mejora { valores: (0..14).map(|k| entero(b, 68 + k * 4)).collect(), ..Mejora::default() });
                }
                if let Some(m) = self.armonia.get_mut(i) {
                    m.nombre.insert(idioma, cadena(b.get(4..64).unwrap_or_default()));
                }
            }
        }
        Ok(())
    }

    /// Cada conjunto antiguo que puede ser un objeto, con su numero de orden desde 1.
    pub fn conjuntos_de(&self, grupo: u8, numero: u16) -> impl Iterator<Item = u8> {
        let l = self.de_conjunto.get(tipo(grupo, numero)).copied().unwrap_or_default();
        (1..).zip(l).filter(|(_, n)| !matches!(n, 0 | 255)).map(|(i, _)| i)
    }

    fn conjunto(&self, grupo: u8, numero: u16, cual: u8) -> Option<(u8, &Conjunto)> {
        let n = *self.de_conjunto.get(tipo(grupo, numero))?.get(usize::from(cual).checked_sub(1)?)?;
        (!matches!(n, 0 | 255)).then_some(())?;
        Some((n, self.conjuntos.get(usize::from(n))?))
    }

    /// Las definiciones de un tipo que enlaza el objeto.
    fn enlaces<'a>(&'a self, t: &'a Objeto, tipo: &'a str) -> impl Iterator<Item = &'a Definicion> {
        t.options.iter().filter_map(|n| self.opciones.get(n)).filter(move |d| d.tipo == tipo)
    }

    fn excelente(&self, e: &Ejemplar, t: &Objeto) -> bool {
        self.enlaces(t, "excellent").any(|d| d.options.iter().any(|o| toca(e.excelentes, o.number)))
    }

    /// El grado de la opcion normal, si el objeto tiene una con ese numero.
    fn grado_de_opcion(&self, e: &Ejemplar, t: &Objeto) -> i64 {
        let Some((n, grado)) = e.opcion.filter(|o| o.1 > 0) else { return 0 };
        let o = self.enlaces(t, "option").flat_map(|d| &d.options).find(|o| o.number == n);
        o.map_or(0, |o| match o.cuanto().map(|c| &c.values) {
            Some(Valores::Lista(l)) => i64::from(grado).min(l.len().try_into().unwrap_or(i64::MAX)),
            _ => grado.into(),
        })
    }

    /// El nombre del objeto, con su conjunto, sus excelentes y su nivel, y su color.
    pub fn nombre(&self, e: &Ejemplar, c: Consulta) -> Option<(String, Tono)> {
        let t = c.objetos.objeto(e.grupo, e.numero)?;
        Some(self.nombrar(e, t, &self.cuentas(e, t, c), c))
    }

    fn nombrar(&self, e: &Ejemplar, t: &Objeto, v: &Cuentas, c: Consulta) -> (String, Tono) {
        let excelente = self.excelente(e, t);
        let mut n = t.nombre(c.idioma).to_owned();
        if let Some((_, s)) = e.antiguo.and_then(|a| self.conjunto(e.grupo, e.numero, a.0)) {
            let s = s.nombre.get(c.idioma).or_else(|| s.nombre.get("en")).map_or("", String::as_str);
            // En espanol el conjunto va detras: Casco de Guerrero.
            n = if c.idioma == "es" { format!("{n} {s}") } else { format!("{s} {n}") };
        }
        if excelente {
            n = if c.idioma == "es" { format!("{n} Excelente") } else { format!("Excellent {n}") };
        }
        if e.nivel > 0 {
            n = format!("{n} +{}", e.nivel);
        }
        let mut tono = if e.antiguo.is_some() {
            Tono::FondoVerde
        } else if t.maximum_sockets > 0 {
            Tono::Violeta
        } else if excelente {
            Tono::Verde
        } else if e.nivel >= 7 {
            Tono::Amarillo
        } else if estado(v, "hasOptions") {
            Tono::Azul
        } else {
            Tono::Blanco
        };
        if let Some(r) = t.name_lines.iter().find(|r| self.toca_linea(r, e, t, v, c)) {
            if let Some(x) = r.text.as_ref().map(|x| self.rellenar(x, r, Some(t), e, v, c)).filter(|x| !x.is_empty()) {
                n = x;
            }
            tono = self.tono(&r.colors, r.color.as_deref().map_or(tono, Tono::de), t, v, c);
        }
        (n, tono)
    }

    /// Todo lo que se cuenta de un objeto, en el orden del juego.
    pub fn lineas(&self, e: &Ejemplar, c: Consulta) -> Vec<Linea> {
        let Some(t) = c.objetos.objeto(e.grupo, e.numero) else { return vec![] };
        let v = self.cuentas(e, t, c);
        let mut l = Salida::default();
        for r in self.formato(t) {
            if r.section.is_empty() {
                self.renglon(&mut l, r, None, e, t, &v, c);
                continue;
            }
            match r.section.as_str() {
                "name" => {
                    let (n, tono) = self.nombrar(e, t, &v, c);
                    l.pon(n, tono, true);
                }
                "itemCases" => self.semilla(&mut l, e, t, c),
                "description" => {}
                "options" => {
                    self.de_opciones(&mut l, e, t, c);
                }
                _ => {}
            }
            // La descripcion va antes que los numeros de durabilidad; lo que dice ir detras de las opciones, al final.
            let parte = match r.section.as_str() {
                "description" => "",
                "afterOptions" => "options",
                _ => continue,
            };
            for d in t.description.iter().filter(|d| d.after == parte) {
                self.renglon(&mut l, d, Some(t), e, t, &v, c);
            }
            if parte == "options" {
                fenrir(&mut l, e, c);
            }
        }
        self.de_conjunto(&mut l, e, c);
        self.de_engarces(&mut l, e, c);
        l.fin()
    }

    fn formato<'a>(&'a self, t: &'a Objeto) -> Vec<&'a Renglon> {
        let mut oculto: Vec<&str> = t.tooltip_layout_changes.hide.iter().map(String::as_str).collect();
        let mut nombre = t.tooltip_layout.as_deref().unwrap_or("default");
        // Cada formato puede partir de otro; no hay mas que unos pocos.
        for _ in 0..8 {
            let Some(f) = self.avisos.layouts.iter().find(|f| f.name == nombre) else { break };
            oculto.extend(f.hide.iter().map(String::as_str));
            let Some(b) = f.base.as_deref() else {
                return f.lines.iter().filter(|r| r.id.is_empty() || !oculto.contains(&r.id.as_str())).collect();
            };
            nombre = b;
        }
        vec![]
    }

    #[allow(clippy::too_many_arguments)]
    fn renglon(&self, l: &mut Salida, r: &Renglon, de: Option<&Objeto>, e: &Ejemplar, t: &Objeto, v: &Cuentas, c: Consulta) {
        if r.por_clase {
            for (i, clave) in CLASES.iter().enumerate() {
                let pide = t.class_requirements.get(*clave).copied().unwrap_or_default();
                let Some(n) = nombre_de_clase(i, pide, c.idioma).filter(|_| pide > 0) else { continue };
                let v = Cuentas { numeros: v.numeros.clone(), estados: v.estados.clone(), clase: n.to_owned(), clase_sirve: i == c.de.clase && pide <= c.de.grado };
                let uno = Renglon { por_clase: false, ..r.clone() };
                self.renglon(l, &uno, de, e, t, &v, c);
            }
            return;
        }
        if !self.toca_linea(r, e, t, v, c) {
            return;
        }
        let texto = r.text.as_ref().map(|x| self.rellenar(x, r, de, e, v, c)).unwrap_or_default();
        let tono = self.tono(&r.colors, r.color.as_deref().map_or(Tono::Blanco, Tono::de), t, v, c);
        for parte in texto.split('\n') {
            l.pon(parte, tono, r.bold);
        }
    }

    fn toca_linea(&self, r: &Renglon, e: &Ejemplar, t: &Objeto, v: &Cuentas, c: Consulta) -> bool {
        r.levels.is_none_or(|[a, b]| (a..=b).contains(&e.nivel)) && self.se_cumplen(&r.when, t, v, c)
    }

    fn tono(&self, reglas: &[Tinte], base: Tono, t: &Objeto, v: &Cuentas, c: Consulta) -> Tono {
        reglas.iter().find(|r| self.se_cumplen(&r.when, t, v, c)).map_or(base, |r| Tono::de(&r.color))
    }

    fn se_cumplen(&self, l: &[String], t: &Objeto, v: &Cuentas, c: Consulta) -> bool {
        l.iter().all(|x| {
            let (x, no) = x.strip_prefix('!').map_or((x.as_str(), false), |x| (x, true));
            no != se_cumple(x, t, v, c)
        })
    }

    /// Un texto con sus huecos rellenos. Si uno no se conoce, el resto queda como esta escrito.
    fn rellenar(&self, x: &Texto, r: &Renglon, de: Option<&Objeto>, e: &Ejemplar, v: &Cuentas, c: Consulta) -> String {
        let mut x = x.en(c.idioma);
        if let Some(t) = x.strip_prefix('@') {
            x = self.avisos.texts.get(t).map_or("", |t| t.en(c.idioma));
        }
        let mut s = String::new();
        while let Some((antes, resto)) = x.split_once('{') {
            s.push_str(antes);
            let valor = resto.split_once('}').and_then(|(n, sigue)| Some((self.hueco(r.values.get(n).map_or(n, String::as_str), de, e, v, c)?, sigue)));
            let Some((valor, sigue)) = valor else {
                s.push('{');
                x = resto;
                break;
            };
            s.push_str(&valor);
            x = sigue;
        }
        s + x
    }

    fn hueco(&self, n: &str, de: Option<&Objeto>, e: &Ejemplar, v: &Cuentas, c: Consulta) -> Option<String> {
        if let Some((clase, dato)) = n.split_once(':') {
            let numero = || dato.parse::<u16>().ok();
            return match clase {
                "table" => self.formulas.tables.iter().any(|t| t.name == dato).then(|| self.escala_en(dato, e.nivel.into()).to_string()),
                "skillName" => c.habilidades.de(numero()?).map(|h| h.nombre(c.idioma).to_owned()),
                "skillMana" => c.habilidades.de(numero()?).map(|h| h.mana.to_string()),
                "monsterName" => (c.monstruo)(numero()?),
                _ => None,
            };
        }
        if let Some(t) = de.and_then(|t| t.level_values.get(n)) {
            return t.get(usize::from(e.nivel)).map(|t| match t {
                Texto::Igual(s) if s.starts_with('@') => self.avisos.texts.get(s.trim_start_matches('@')).map_or("", |t| t.en(c.idioma)).to_owned(),
                t => t.en(c.idioma).to_owned(),
            });
        }
        match n {
            "name" => Some(c.objetos.objeto(e.grupo, e.numero)?.nombre(c.idioma).to_owned()),
            "className" => Some(v.clase.clone()),
            // El servidor no dice la fecha en este mensaje.
            "expireDate" => Some(String::new()),
            "addOptionDuration" => Some(duracion(self.mejoras.get(&(e.grupo, e.numero)).map_or(0, |m| m.1))),
            _ => v.numeros.get(n).map(i64::to_string),
        }
    }

    fn escala_en(&self, n: &str, nivel: i64) -> i64 {
        self.formulas.tables.iter().find(|t| t.name == n).map_or(0, |t| t.values.nivel(nivel) + t.per_level * nivel)
    }

    /// Una formula del perfil del objeto, o la comun.
    fn formula(&self, t: &Objeto, grupo: &str, dato: &str) -> Option<&Value> {
        let perfil = self.formulas.profiles.iter().find(|p| p.get("name").and_then(Value::as_str) == Some(t.stat_profile.as_str()));
        let de = |m: &'_ Map<String, Value>| m.get(grupo).and_then(|g| g.get(dato)).is_some();
        let m = perfil.filter(|m| de(m)).unwrap_or(&self.formulas.default);
        m.get(grupo)?.get(dato)
    }

    /// Un valor del objeto con lo que suman su nivel, sus excelentes y su conjunto.
    fn sumar(&self, e: &Ejemplar, t: &Objeto, que: &str, base: u16, base_excelente: u16, fijo: bool) -> i64 {
        let base = i64::from(base);
        if base == 0 {
            return 0;
        }
        let n = |v: &Value, k: &str| v.get(k).and_then(Value::as_i64).unwrap_or_default();
        let parte = |v: &Value, caida: i64| if n(v, "dropLevelDivisor") > 0 { caida / n(v, "dropLevelDivisor") } else { 0 };
        let caida = i64::from(t.level);
        let antiguo = e.antiguo.is_some();
        let nivel = self.formula(t, que, "table").and_then(Value::as_str).map_or(0, |x| self.escala_en(x, e.nivel.into()));
        let mut excelente = 0;
        if let Some(x) = self.formula(t, que, "excellent").filter(|x| x.is_object() && caida > 0 && (antiguo || self.excelente(e, t))) {
            excelente = if fijo && t.excellent_bonus != 0 {
                t.excellent_bonus.into()
            } else {
                i64::from(base_excelente) * n(x, "times") / caida + n(x, "add") + parte(x, caida)
            };
        }
        let mut de_conjunto = 0;
        if let Some(x) = self.formula(t, que, "ancient").filter(|x| x.is_object() && antiguo) {
            let caida = caida + self.formulas.drop_level_bonus.ancient;
            let detras = x.get("afterLevelBonus").and_then(Value::as_bool).unwrap_or_default();
            let v = base + excelente + if detras { nivel } else { 0 };
            de_conjunto = if caida > 0 { v * n(x, "times") / caida } else { 0 } + n(x, "add") + parte(x, caida);
        }
        limitar(base + excelente + de_conjunto + nivel)
    }

    /// Nivel, y despues fuerza, agilidad, vitalidad, energia y mando que pide.
    fn requisitos(&self, e: &Ejemplar, t: &Objeto) -> (i64, [i64; 5]) {
        let nivel = i64::from(e.nivel);
        let suelto = |k: &str| self.formula(t, "requirements", k).and_then(Value::as_i64).unwrap_or_default();
        let por_nivel = |k: &str| t.requirements_by_level.get(k).map(|l| l.get(usize::from(e.nivel)).copied().unwrap_or_default());
        let base = |k: &str| t.requirements.get(k).copied().map_or(0, i64::from);
        let mut pide = por_nivel("level").unwrap_or_else(|| if base("level") > 0 { limitar(base("level") + suelto("levelPerItemLevel") * nivel) } else { 0 });
        if pide > 0 && self.excelente(e, t) && t.excellent_raises_level != Some(false) {
            pide = limitar(pide + suelto("excellentLevelAdd"));
        }
        let s = &self.formulas.drop_level_bonus;
        let caida = i64::from(t.level) + if e.excelentes > 0 { s.excellent } else if e.antiguo.is_some() { s.ancient } else { 0 };
        let mut l = ATRIBUTOS.map(|k| {
            if let Some(v) = por_nivel(k) {
                return v;
            }
            let b = base(k);
            match self.formula(t, "requirements", k) {
                Some(f) if f.is_object() && b > 0 => {
                    let n = |k: &str| f.get(k).and_then(Value::as_i64).unwrap_or_default();
                    limitar(n("add") + b * (caida + nivel * n("levelWeight")) * n("percent") / 100)
                }
                _ => b,
            }
        });
        let [fuerza, ..] = &mut l;
        *fuerza = limitar(*fuerza + suelto("strengthPerOptionLevel") * self.grado_de_opcion(e, t));
        (pide, l)
    }

    /// La opcion de armonia de un objeto y su valor.
    fn armonia(&self, e: &Ejemplar, t: &Objeto) -> Option<(usize, &Mejora, i64)> {
        let (n, nivel) = e.armonia.filter(|a| a.0 > 0 && t.maximum_sockets == 0)?;
        let (clase, hay) = match e.grupo {
            0..=4 => (0, 10),
            5 => (1, 8),
            6..=11 => (2, 8),
            _ => return None,
        };
        let m = self.armonia.get(clase * 10 + usize::from(n) - 1).filter(|_| n <= hay)?;
        Some((clase, m, m.valores.get(usize::from(nivel)).copied().unwrap_or_default()))
    }

    fn cuentas(&self, e: &Ejemplar, t: &Objeto, c: Consulta) -> Cuentas {
        let (nivel, excelente) = (i64::from(e.nivel), self.excelente(e, t));
        let mut v = Cuentas::default();
        let libro = e.grupo == 15;
        let (mut minimo, mut maximo) = (0, 0);
        let (mut suma_min, mut suma_max, mut suma_defensa) = (0, 0, 0);
        // Menos fuerza y menos agilidad.
        let mut menos = [0_i64; 2];
        if let Some((clase, _, x)) = self.armonia(e, t).filter(|_| e.armonia.is_some_and(|a| e.nivel >= a.1)) {
            match (clase, e.armonia.map_or(0, |a| a.0)) {
                (0, 1) => suma_min = x,
                (0, 2) => suma_max = x,
                (0, 5) => (suma_min, suma_max) = (x, x),
                (0, 3) | (1, 2) => menos = [x, 0],
                (0, 4) | (1, 3) => menos = [0, x],
                (2, 1) => suma_defensa = x,
                _ => {}
            }
        }
        for s in &e.engarces {
            match engarce(*s) {
                Some((38, g)) => menos = [menos[0] + self.valor_de_engarce(38, g, c), menos[1]],
                Some((39, g)) => menos = [menos[0], menos[1] + self.valor_de_engarce(39, g, c)],
                _ => {}
            }
        }
        let bajo = self.sumar(e, t, "damage", t.damage_min, t.damage_min, true);
        if bajo > 0 {
            maximo = self.sumar(e, t, "damage", t.damage_max, t.damage_min, true) + suma_max;
            minimo = (bajo + suma_min).min(maximo);
        }
        let mut poder = 0;
        if t.magic_power > 0 {
            let mas = self.formula(t, "magicPower", "perLevelAfterHalving").and_then(Value::as_i64).unwrap_or_default();
            poder = limitar(self.sumar(e, t, "magicPower", t.magic_power, t.magic_power, true) / 2 + mas * nivel);
        }
        let (pide, atributos) = self.requisitos(e, t);
        let mut numeros = vec![
            ("damageMin", minimo),
            ("damageMax", maximo),
            ("defense", self.sumar(e, t, "defense", t.defense, t.defense, false) + suma_defensa),
            ("magicDefense", self.sumar(e, t, "magicDefense", t.magic_defense, t.magic_defense, false)),
            ("blockRate", self.sumar(e, t, "blockRate", t.block_rate, t.block_rate, false).min(255)),
            ("attackSpeed", t.attack_speed.into()),
            ("walkSpeed", t.walk_speed.into()),
            ("magicPower", poder),
            ("durability", e.durabilidad.into()),
            ("maxDurability", maxima(e, t, excelente)),
            ("requiredLevel", pide),
            ("missingLevel", faltan(pide, c.de.nivel.into())),
            ("heroLevel", c.de.nivel.into()),
            ("level", nivel),
            ("levelPlusOne", nivel + 1),
            ("excellentFlags", (e.excelentes & 63).into()),
            ("bundleCount", (nivel + 1) * 10),
        ];
        const PIDE: [(&str, &str); 5] = [
            ("requiredStrength", "missingStrength"),
            ("requiredDexterity", "missingDexterity"),
            ("requiredVitality", "missingVitality"),
            ("requiredEnergy", "missingEnergy"),
            ("requiredLeadership", "missingLeadership"),
        ];
        for (((p, f), x), (i, tiene)) in PIDE.into_iter().zip(atributos).zip(c.de.atributos.into_iter().enumerate()) {
            let x = x - menos.get(i).copied().unwrap_or_default();
            numeros.extend([(p, x), (f, faltan(x, tiene.into()))]);
        }
        const RESISTE: [(&str, &str); 7] = [
            ("ice", "iceResistance"),
            ("poison", "poisonResistance"),
            ("lightning", "lightningResistance"),
            ("fire", "fireResistance"),
            ("earth", "earthResistance"),
            ("wind", "windResistance"),
            ("water", "waterResistance"),
        ];
        numeros.extend(RESISTE.map(|(k, n)| (n, if t.resistances.get(k).is_some_and(|r| *r > 0) { nivel + 1 } else { 0 })));
        let ([a, b], _) = self.mejoras.get(&(e.grupo, e.numero)).copied().unwrap_or_default();
        numeros.extend([("addOptionValue1", a), ("addOptionValue2", b)]);
        v.numeros = numeros.into_iter().collect();
        let opciones = self.opciones_de(e, t, c);
        let con_durabilidad = ((t.durability > 0 || t.magic_durability > 0) && e.grupo != 12 && e.grupo < 14)
            || (e.grupo == 12 && matches!(e.numero, 0..=6 | 36..=43 | 49 | 50));
        v.estados = [
            ("hasDamage", bajo > 0),
            ("skillBook", libro),
            ("twoHanded", t.dos_manos),
            ("excellent", excelente),
            ("ancient", e.antiguo.is_some()),
            ("damageHarmonyBonus", suma_min != 0 || suma_max != 0),
            ("defenseHarmonyBonus", suma_defensa != 0),
            ("armour", (7..=11).contains(&e.grupo)),
            ("strengthReduced", menos[0] != 0),
            ("dexterityReduced", menos[1] != 0),
            ("strengthRequired", atributos[0] != 0),
            ("dexterityRequired", atributos[1] != 0),
            ("wizardryWeapon", e.grupo == 5 || t.es("magicSword")),
            ("hasDurability", con_durabilidad),
            ("timed", e.caduca),
            ("hasOptions", !opciones.is_empty() || (e.habilidad && t.skill.is_some())),
            ("socketItem", t.maximum_sockets > 0),
            ("upperTierWings", matches!(t.wing_tier.as_str(), "second" | "third")),
            ("skillLuckOrOption", e.habilidad || e.suerte || e.opcion.is_some_and(|o| o.1 > 0)),
            ("setItem", e.antiguo.is_some_and(|a| self.conjunto(e.grupo, e.numero, a.0).is_some())),
            ("allClasses", CLASES.iter().all(|k| t.class_requirements.get(*k) == Some(&1))),
            ("boots", e.grupo == 11),
            ("gloves", e.grupo == 10),
            ("expired", e.caducado),
            ("hasExpireDate", false),
        ]
        .into_iter()
        .collect();
        v
    }

    /// Cada opcion de alas, suerte, normal y excelente, con su valor.
    fn opciones_de<'a>(&'a self, e: &Ejemplar, t: &'a Objeto, c: Consulta) -> Vec<(&'a str, &'a Opcion, i64)> {
        let mut l = vec![];
        for tipo in ["wing", "luck", "option", "excellent"] {
            for d in self.enlaces(t, tipo) {
                let mut suyas: Vec<_> = d.options.iter().filter(|o| match tipo {
                    "luck" => e.suerte,
                    "option" => e.opcion.is_some_and(|(n, g)| g > 0 && n == o.number),
                    _ => toca(e.excelentes, o.number),
                }).collect();
                suyas.sort_by_key(|o| o.number);
                l.extend(suyas.into_iter().map(|o| (tipo, o, o.valor(e, if tipo == "option" { e.opcion.map_or(0, |o| o.1) } else { 1 }, c))));
            }
        }
        l
    }

    fn escribir(&self, l: &mut Salida, o: &Opcion, valor: i64, idioma: &str) {
        let divisor = o.cuanto().and_then(|c| c.per.iter().find(|p| p.divisor > 0)).map_or(0, |p| p.divisor);
        let claves = match &o.text {
            Claves::Una(t) => std::slice::from_ref(t),
            Claves::Varias(l) => l.as_slice(),
        };
        for t in claves.iter().filter_map(|t| self.textos.get(t)) {
            l.pon(t.en(idioma).replace("{value}", &valor.to_string()).replace("{divisor}", &divisor.to_string()), Tono::Azul, false);
        }
    }

    /// Nivel 380, armonia, bonus antiguo, habilidad y las demas opciones.
    fn de_opciones(&self, l: &mut Salida, e: &Ejemplar, t: &Objeto, c: Consulta) {
        if e.guardian {
            l.espacio();
            for (n, x) in self.nivel_380.get(tipo(e.grupo, e.numero)).into_iter().flatten() {
                if let Some(x) = opcion_380(*n, *x, c.idioma) {
                    l.pon(x, Tono::Malva, true);
                }
            }
            l.espacio();
        }
        if let Some(((clase, m, x), (n, nivel))) = self.armonia(e, t).zip(e.armonia) {
            l.espacio();
            let por_ciento = if (clase, n) == (2, 7) { "%" } else { "" };
            l.pon(format!("{} +{x}{por_ciento}", m.nombre_en(c.idioma)), if e.nivel >= nivel { Tono::Amarillo } else { Tono::Gris }, true);
            l.espacio();
        }
        if let Some((_, grado)) = e.antiguo.filter(|a| a.1 > 0) {
            let d = ["ancientBonusStrength", "ancientBonusAgility", "ancientBonusEnergy", "ancientBonusVitality"].get(usize::from(t.attack_type).wrapping_sub(1));
            if let Some(o) = d.and_then(|d| self.opciones.get(*d)).and_then(|d| d.options.first()) {
                self.escribir(l, o, o.valor(e, grado, c), c.idioma);
            }
        }
        let todas = self.opciones_de(e, t, c);
        for (_, o, x) in todas.iter().filter(|o| o.0 == "wing") {
            self.escribir(l, o, *x, c.idioma);
        }
        if let Some(h) = t.skill.filter(|_| e.habilidad).and_then(|s| c.habilidades.de(s)) {
            l.pon(format!("{} {} ({}: {})", segun(c.idioma, "Habilidad", "Skill:"), h.nombre(c.idioma), segun(c.idioma, "maná", "mana"), h.mana), Tono::Azul, false);
        }
        for (_, o, x) in todas.iter().filter(|o| o.0 != "wing" && o.0 != "excellent") {
            self.escribir(l, o, *x, c.idioma);
        }
        // Las tres opciones fijas del Dinorant vienen en el grado de la opcion.
        if (e.grupo, e.numero) == (13, 3) {
            let n = e.opcion.map_or(0, |o| o.1);
            for (bit, es, en) in [
                (1, "Absorbe un 5% más de daño", "Absorbs 5% additional damage"),
                (2, "Aumenta el AG máximo +50", "Increase max. AG +50"),
                (4, "Aumenta la velocidad de ataque +5", "Increase attacking speed +5"),
            ] {
                if n & bit != 0 {
                    l.pon(segun(c.idioma, es, en), Tono::Azul, false);
                }
            }
        }
        for (_, o, x) in todas.iter().filter(|o| o.0 == "excellent") {
            self.escribir(l, o, *x, c.idioma);
        }
    }

    /// Las opciones del conjunto: encendidas las que ya cuentan.
    fn de_conjunto(&self, l: &mut Salida, e: &Ejemplar, c: Consulta) {
        let Some((n, s)) = e.antiguo.and_then(|a| self.conjunto(e.grupo, e.numero, a.0)).filter(|s| s.1.sirve) else { return };
        let puestas = c.de.puesto.iter().filter(|(g, k, a)| self.conjunto(*g, *k, *a).is_some_and(|x| x.0 == n)).count();
        let completo = puestas >= usize::from(s.piezas);
        l.espacio();
        l.pon(segun(c.idioma, "Opciones del conjunto", "Set item option info"), Tono::Amarillo, false);
        l.espacio();
        let clase = s.clases.get(c.de.clase).copied().unwrap_or_default();
        let mut una = |(o, v): (u8, u8), pide: usize, tono: Tono| {
            if v == 0 || (o >= MAESTRIA && (clase == 0 || c.de.grado < clase)) {
                return;
            }
            if let Some(x) = opcion_de_conjunto(o, v, c.idioma) {
                l.pon(x, if c.puesto && (completo || puestas >= pide) { tono } else { Tono::Gris }, false);
            }
        };
        for (i, par) in s.normales.iter().take(usize::from(s.piezas).saturating_sub(1)).enumerate() {
            par.iter().for_each(|o| una(*o, i + 2, Tono::Azul));
        }
        s.extras.iter().for_each(|o| una(*o, 2, Tono::Verde));
        s.completas.iter().for_each(|o| una(*o, usize::MAX, Tono::Amarillo));
    }

    fn valor_de_engarce(&self, n: u8, grado: u8, c: Consulta) -> i64 {
        self.engarces.get(usize::from(n)).map_or(0, |m| m.calcular(m.valores.get(usize::from(grado)).copied().unwrap_or_default(), c))
    }

    fn de_engarces(&self, l: &mut Salida, e: &Ejemplar, c: Consulta) {
        if e.engarces.is_empty() {
            return;
        }
        l.espacio();
        l.pon(segun(c.idioma, "Opciones de los engarces", "Socket item option info"), Tono::Morado, false);
        l.espacio();
        for (i, s) in (1..).zip(&e.engarces) {
            let (texto, tono) = match engarce(*s).and_then(|(n, g)| Some((self.engarces.get(usize::from(n)).filter(|m| !m.nombre_en("en").is_empty())?, n, g))) {
                Some((m, n, g)) => (format!("{} ({} {})", elemento(m.elemento, c.idioma), m.nombre_en(c.idioma), m.mas(self.valor_de_engarce(n, g, c))), Tono::Azul),
                None => (segun(c.idioma, "vacío", "No item application").to_owned(), Tono::Gris),
            };
            l.pon(format!("{} {i}: {texto}", segun(c.idioma, "Engarce", "Socket")), tono, false);
        }
        if let Some((m, x)) = e.bono_engarces.and_then(|b| self.bonos.get(usize::from(b))).and_then(|m| Some((m, *m.valores.first().filter(|v| **v > 0)?))) {
            l.espacio();
            l.pon(segun(c.idioma, "Bono de los engarces", "Bonus socket option"), Tono::Morado, false);
            l.espacio();
            l.pon(format!("{} {}", m.nombre_en(c.idioma), m.mas(m.calcular(x, c))), Tono::Azul, false);
        }
    }

    /// Lo que dicen las semillas, las esferas y las semillas ya montadas en una esfera.
    fn semilla(&self, l: &mut Salida, e: &Ejemplar, t: &Objeto, c: Consulta) {
        const PRIMERA: [u8; 6] = [0, 10, 16, 21, 29, 34];
        let de = |e: u8| segun(c.idioma, "Elemento: ", "Element: ").to_owned() + elemento(e, c.idioma);
        let (clase, grado) = match e.numero {
            60..=65 if t.es("socketSeed") => (e.numero - 60, None),
            70..=74 if t.es("socketSphere") => {
                l.pon(format!("{} {}", segun(c.idioma, "Nivel", "Level"), e.numero - 69), Tono::Blanco, false);
                return;
            }
            100..=129 if t.es("socketSeedSphere") => ((e.numero - 100) % 6, u8::try_from((e.numero - 100) / 6).ok()),
            _ => return,
        };
        let clase = u8::try_from(clase).unwrap_or_default();
        l.pon(de(clase + 1), Tono::Blanco, false);
        l.espacio();
        let n = PRIMERA.get(usize::from(clase)).copied().unwrap_or_default() + e.nivel;
        if let Some(m) = self.engarces.get(usize::from(n)) {
            let mas = grado.map_or(String::new(), |g| format!(" {}", m.mas(self.valor_de_engarce(n, g, c))));
            l.pon(format!("{}{mas}", m.nombre_en(c.idioma)), Tono::Azul, false);
        }
    }
}

impl Mejora {
    fn nombre_en(&self, idioma: &str) -> &str {
        self.nombre.get(idioma).filter(|n| !n.is_empty()).or_else(|| self.nombre.get("en")).map_or("", String::as_str)
    }

    /// El valor de un engarce: fijo, o una parte del nivel, de la vida o del mana.
    fn calcular(&self, v: i64, c: Consulta) -> i64 {
        match self.tipo {
            1 | 2 => v,
            3 => i64::from(c.de.nivel).checked_div(v).unwrap_or_default(),
            4 => i64::from(c.de.vida).checked_div(v).unwrap_or_default(),
            5 => i64::from(c.de.mana).checked_div(v).unwrap_or_default(),
            _ => 0,
        }
    }

    fn mas(&self, v: i64) -> String {
        format!("+{v}{}", if self.tipo == 2 { "%" } else { "" })
    }
}

impl Opcion {
    fn cuanto(&self) -> Option<&Cuanto> {
        self.percent.as_ref().or(self.add.as_ref()).or(self.add_final.as_ref())
    }

    fn valor(&self, e: &Ejemplar, grado: u8, c: Consulta) -> i64 {
        let Some(x) = self.cuanto() else { return 0 };
        let base = if x.level_type == "itemLevel" { x.values.nivel(e.nivel.into()) } else { x.values.grado(grado.into()) };
        let suma: i64 = x.per.iter().filter(|p| matches!(p.attribute.as_str(), "level" | "totalLevel")).map(|p| i64::from(c.de.nivel) * p.times.max(1) / p.divisor.max(1)).sum();
        limitar(base + suma)
    }
}

fn tipo(grupo: u8, numero: u16) -> usize {
    usize::from(grupo) * POR_GRUPO + usize::from(numero)
}

/// Si el byte de las excelentes enciende esta opcion.
fn toca(excelentes: u8, numero: u8) -> bool {
    (1..=8).contains(&numero) && excelentes >> (numero - 1) & 1 != 0
}

/// La opcion de un engarce y el grado de su esfera, desde 0. `None` si esta vacio.
fn engarce(b: u8) -> Option<(u8, u8)> {
    (b < ENGARCES * 5).then_some((b % ENGARCES, b / ENGARCES))
}

fn estado(v: &Cuentas, n: &str) -> bool {
    if n == "classUsable" { v.clase_sirve } else { v.estados.get(n).copied().unwrap_or_default() }
}

fn se_cumple(x: &str, t: &Objeto, v: &Cuentas, c: Consulta) -> bool {
    if let Some(m) = x.strip_prefix("tag:") {
        return t.es(m);
    }
    if let Some(k) = x.strip_prefix("class:") {
        return CLASES.get(c.de.clase) == Some(&k);
    }
    let n = |k: &str| v.numeros.get(k.trim()).copied().unwrap_or_default();
    for (signo, prueba) in [
        (">=", i64::ge as fn(&i64, &i64) -> bool),
        ("<=", i64::le),
        ("!=", i64::ne),
        ("=", i64::eq),
        (">", i64::gt),
        ("<", i64::lt),
    ] {
        if let Some((a, b)) = x.split_once(signo) {
            return b.trim().parse().is_ok_and(|b| prueba(&n(a), &b));
        }
    }
    v.numeros.get(x).map_or_else(|| estado(v, x), |n| *n != 0)
}

/// La durabilidad maxima, que crece con el nivel.
fn maxima(e: &Ejemplar, t: &Objeto, excelente: bool) -> i64 {
    if t.es("luckyItem") {
        return 255;
    }
    let mut d = i64::from(if t.magic_durability > 0 { t.magic_durability } else { t.durability });
    // Del pergamino de sangre en adelante no crece.
    if (e.grupo, e.numero) < (13, 51) {
        for n in 0..e.nivel {
            d = match n {
                0..=3 => d + 1,
                4..=8 => d + 2,
                9..=12 => d + i64::from(n) - 6,
                13 => (d + 7).min(255),
                _ => (d + 8).min(255),
            };
        }
    }
    if t.es("darkLordPet") {
        d = 255;
    }
    if e.antiguo.is_some() {
        d + 20
    } else if excelente && !t.es("divineArchangelWeapon") {
        d + 15
    } else {
        d
    }
}

fn duracion(s: i64) -> String {
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    let partes = [(h, "h"), (m, "min"), (s, "s")];
    partes.iter().filter(|p| p.0 > 0).map(|(n, u)| format!("{n} {u}")).collect::<Vec<_>>().join(" ")
}

/// Lo propio del cuerno de Fenrir, que depende de su color.
fn fenrir(l: &mut Salida, e: &Ejemplar, c: Consulta) {
    if (e.grupo, e.numero) != (13, 37) {
        return;
    }
    let mut azul = |es: String, en: String| l.pon(if c.idioma == "es" { es } else { en }, Tono::Azul, false);
    let n = c.de.nivel;
    match e.excelentes {
        1 => azul("Aumenta el daño final un 10%".into(), "Increase final damage 10%".into()),
        2 => azul("Absorbe un 10% del daño final".into(), "Absorb final damage 10%".into()),
        4 => {
            azul(format!("Vida +{}", n / 2), format!("Added {} of Life", n / 2));
            azul(format!("Maná +{}", n / 2), format!("Added {} of Mana", n / 2));
            azul(format!("Ataque +{}", n / 12), format!("Added {} Attack", n / 12));
            azul(format!("Magia +{}", n / 25), format!("Added {} Wizardry", n / 25));
        }
        _ => {}
    }
    if matches!(e.excelentes, 1 | 2) {
        azul("Aumenta la velocidad".into(), "Increase speed".into());
    }
    l.espacio();
    l.pon(segun(c.idioma, "Permite invocar al Fenrir al llevarlo puesto", "Can summon the Fenrir when equipped"), Tono::Amarillo, false);
}

/// Las lineas que se van escribiendo. Los espacios seguidos cuentan como uno.
#[derive(Default)]
struct Salida(Vec<Linea>);

impl Salida {
    fn pon(&mut self, t: impl Into<String>, tono: Tono, negrita: bool) {
        let texto = t.into();
        if texto.trim().is_empty() {
            return self.espacio();
        }
        self.0.push(Linea { texto, tono, negrita });
    }

    fn espacio(&mut self) {
        if self.0.last().is_some_and(|l| !l.texto.is_empty()) {
            self.0.push(Linea { texto: String::new(), tono: Tono::Blanco, negrita: false });
        }
    }

    fn fin(mut self) -> Vec<Linea> {
        if self.0.last().is_some_and(|l| l.texto.is_empty()) {
            self.0.pop();
        }
        self.0
    }
}
