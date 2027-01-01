//! Los estilos de brillo de `Effects/RenderStyles.json`: por capas, como se dibuja un modelo que no es una malla simple.

use crate::archivo::{Error, tabla};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::{collections::HashMap, path::Path};

/// Un numero que puede cambiar con el tiempo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Numero {
    Fijo(f32),
    Onda { de: f32, a: f32, segundos: f32 },
    Rebote { de: f32, a: f32, segundos: f32 },
    Avance(f32),
    Rampa { de: f32, a: f32, segundos: f32 },
    Cuadros { cuantos: f32, paso: f32, segundos: f32 },
    Azar { de: f32, a: f32, paso: f32 },
    Zigzag { de: f32, a: f32, segundos: f32 },
}

impl Numero {
    pub fn en(self, t: f32) -> f32 {
        use std::f32::consts::{PI, TAU};
        match self {
            Self::Fijo(n) => n,
            Self::Onda { de, a, segundos } => (de + a) / 2.0 + (t / segundos * TAU).sin() * (a - de) / 2.0,
            Self::Rebote { de, a, segundos } => de + (t / segundos * PI).sin().abs() * (a - de),
            Self::Avance(v) => (t * v).fract(),
            Self::Rampa { de, a, segundos } => de + (t / segundos).fract() * (a - de),
            Self::Cuadros { cuantos, paso, segundos } => (t / segundos).floor().rem_euclid(cuantos) * paso,
            Self::Azar { de, a, paso } => {
                // Un valor nuevo por fotograma del original, siempre el mismo para el mismo instante.
                let n = ((t * 25.0).floor() * 12.9898).sin() * 43_758.547;
                let pasos = ((a - de) / paso).floor() + 1.0;
                de + (n.fract().abs() * pasos).floor() * paso
            }
            Self::Zigzag { de, a, segundos } => {
                let f = (t / segundos).rem_euclid(2.0);
                de + (if f < 1.0 { f } else { 2.0 - f }) * (a - de)
            }
        }
    }

    pub fn cambia(self) -> bool {
        !matches!(self, Self::Fijo(_))
    }

    fn leer(v: &Value) -> Option<Self> {
        if let Some(n) = v.as_f64() {
            return Some(Self::Fijo(n as f32));
        }
        let n = |k: &str| v.get(k).and_then(Value::as_f64).map(|n| n as f32).filter(|n| n.is_finite());
        let (de, a) = (n("from"), n("to"));
        let segundos = n("seconds").filter(|s| *s > 0.0);
        Some(match v.get("shape").and_then(Value::as_str) {
            Some("wave") => Self::Onda { de: de?, a: a?, segundos: segundos? },
            Some("bounce") => Self::Rebote { de: de?, a: a?, segundos: segundos? },
            Some("scroll") => Self::Avance(n("perSecond")?),
            Some("ramp") => Self::Rampa { de: de?, a: a?, segundos: segundos? },
            Some("frames") => Self::Cuadros { cuantos: n("count")?.max(1.0), paso: n("step")?, segundos: n("secondsEach").filter(|s| *s > 0.0)? },
            Some("random") => Self::Azar { de: de?, a: a?, paso: n("step").filter(|p| *p > 0.0)? },
            Some("zigzag") => Self::Zigzag { de: de?, a: a?, segundos: segundos? },
            // El giro de los objetos de apuesta empieza en su primer valor.
            Some("turn") => Self::Fijo(de?),
            // Un tanto del valor del objeto, que aqui siempre es uno.
            _ => Self::Fijo(n("itemTimes")?),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Malla {
    Numero(u16),
    Nombre(String),
}

impl Malla {
    pub fn es(&self, numero: u16, nombre: &str) -> bool {
        match self {
            Self::Numero(n) => *n == numero,
            Self::Nombre(n) => n.eq_ignore_ascii_case(nombre),
        }
    }

    pub(crate) fn leer(v: &Value) -> Option<Self> {
        v.as_u64().and_then(|n| u16::try_from(n).ok()).map(Self::Numero).or_else(|| v.as_str().map(|s| Self::Nombre(s.to_owned())))
    }
}

/// Que mallas dibuja una capa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mallas {
    Todas,
    TodasYOcultas,
    Solo(Vec<Malla>),
    Menos(Vec<Malla>),
    Ninguna,
}

impl Mallas {
    fn leer(v: Option<&Value>) -> Self {
        let lista = |v: &Value| v.as_array().map(|l| l.iter().filter_map(Malla::leer).collect::<Vec<_>>());
        match v {
            None | Some(Value::Null) => Self::Todas,
            Some(Value::String(s)) if s == "none" => Self::Ninguna,
            Some(Value::String(_)) => Self::TodasYOcultas,
            Some(v) => lista(v).map(Self::Solo).or_else(|| lista(v.get("allBut")?).map(Self::Menos)).unwrap_or(Self::Todas),
        }
    }

    pub fn incluye(&self, numero: u16, nombre: &str) -> bool {
        match self {
            Self::Todas | Self::TodasYOcultas => true,
            Self::Solo(l) => l.iter().any(|m| m.es(numero, nombre)),
            Self::Menos(l) => !l.iter().any(|m| m.es(numero, nombre)),
            Self::Ninguna => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    Textura,
    /// Una imagen que se mueve sobre la malla segun hacia donde mira.
    Reflejo,
    Plano,
    SoloBrillo,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Capa {
    pub tipo: Tipo,
    pub movimiento: Option<String>,
    /// Se suma a lo que tiene debajo.
    pub suma: bool,
    pub mallas: Mallas,
    /// Una imagen distinta de la de la malla, respecto a la carpeta de datos.
    pub textura: Option<String>,
    /// La luz con que se dibuja, ya contando la que dejo la capa anterior.
    pub luz: [Numero; 3],
    pub opacidad: Numero,
    pub brilla: Mallas,
    pub fuerza: Numero,
    pub corre: [Numero; 2],
}

impl Capa {
    /// Una capa sobre todas las mallas, con luz blanca.
    pub fn simple(tipo: Tipo) -> Self {
        let uno = Numero::Fijo(1.0);
        Self {
            tipo,
            movimiento: None,
            suma: false,
            mallas: Mallas::Todas,
            textura: None,
            luz: [uno; 3],
            opacidad: uno,
            brilla: Mallas::Ninguna,
            fuerza: uno,
            corre: [Numero::Fijo(0.0); 2],
        }
    }

    /// Esa malla se suma a lo de debajo en esta capa.
    pub fn suma_malla(&self, numero: u16, nombre: &str) -> bool {
        self.suma || self.brilla.incluye(numero, nombre)
    }

    pub fn cambia(&self) -> bool {
        self.luz.iter().chain(&self.corre).chain([&self.opacidad, &self.fuerza]).any(|n| n.cambia())
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Estilo {
    pub capas: Vec<Capa>,
}

/// Una condicion, mirada para algo que lleva puesto un personaje vivo.
fn se_dibuja(c: Option<&Value>) -> bool {
    let Some(c) = c.and_then(Value::as_object) else { return true };
    c.iter().all(|(k, v)| match k.as_str() {
        "place" => v == "worn",
        "withoutBuff" | "notAnimation" | "opacityAbove" => true,
        "level" => v.get(0).and_then(Value::as_u64) == Some(0),
        "hiddenMesh" => v == "none",
        "cycleHalf" => v.get("half").is_some_and(|h| h == "first"),
        _ => false,
    })
}

/// Un campo de una capa, con el valor que da el objeto si el estilo se lo deja a el.
fn campo<'a>(capa: &'a Map<String, Value>, valores: &'a Map<String, Value>, k: &str) -> Option<&'a Value> {
    let v = capa.get(k)?;
    match v.get("eachItem").and_then(Value::as_str) {
        Some(n) => valores.get(n).or_else(|| v.get("default")).filter(|v| !v.is_null()),
        None => Some(v),
    }
}

fn luz(v: &Value) -> Option<[Numero; 3]> {
    let l = v.as_array().or_else(|| ["tint", "timesOpacity", "fromRed"].iter().find_map(|k| v.get(*k)?.as_array()));
    match l.map(Vec::as_slice) {
        Some([r, g, b]) => Some([Numero::leer(r)?, Numero::leer(g)?, Numero::leer(b)?]),
        _ => v.get("brightness").and_then(Numero::leer).map(|n| [n; 3]),
    }
}

/// Todos los estilos, sin los valores que pone cada objeto.
#[derive(Debug, Default)]
pub struct Estilos(HashMap<String, Vec<Map<String, Value>>>);

impl Estilos {
    pub fn cargar(datos: &Path) -> Result<Self, Error> {
        #[derive(Deserialize)]
        struct Archivo {
            looks: Vec<Aspecto>,
        }
        #[derive(Deserialize)]
        struct Aspecto {
            name: String,
            layers: Vec<Map<String, Value>>,
        }
        let a: Archivo = tabla(&datos.join("Effects/RenderStyles.json"))?;
        Ok(Self(a.looks.into_iter().map(|l| (l.name, l.layers)).collect()))
    }

    pub fn nombres(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    /// El estilo de un modelo, con sus valores propios (`renderStyleValues`).
    pub fn de(&self, nombre: &str, valores: &Map<String, Value>) -> Option<Estilo> {
        let uno = Numero::Fijo(1.0);
        let mut antes = [uno; 3];
        let mut capas = vec![];
        for c in self.0.get(nombre)? {
            let campo = |k| campo(c, valores, k);
            if let Some(l) = campo("light").and_then(luz) {
                antes = l;
            }
            if !se_dibuja(c.get("onlyWhen")) {
                continue;
            }
            let numero = |k, sin| campo(k).and_then(Numero::leer).unwrap_or(sin);
            capas.push(Capa {
                tipo: match campo("kind").and_then(Value::as_str) {
                    Some("reflection") => Tipo::Reflejo,
                    Some("flatColor") => Tipo::Plano,
                    Some("glowOnly") => Tipo::SoloBrillo,
                    _ => Tipo::Textura,
                },
                movimiento: campo("motion").and_then(Value::as_str).map(str::to_owned),
                suma: campo("blend").is_some_and(|b| b == "glow"),
                mallas: Mallas::leer(campo("meshes")),
                textura: campo("texture").and_then(Value::as_str).map(str::to_owned),
                luz: antes,
                opacidad: numero("opacity", uno),
                brilla: match campo("glowMesh") {
                    None => Mallas::Ninguna,
                    Some(v) if v == "none" => Mallas::Ninguna,
                    Some(v) if v == "all" => Mallas::Todas,
                    Some(v) => Mallas::Solo(Malla::leer(v).into_iter().collect()),
                },
                fuerza: numero("glowStrength", uno),
                corre: [numero("scrollU", Numero::Fijo(0.0)), numero("scrollV", Numero::Fijo(0.0))],
            });
        }
        Some(Estilo { capas })
    }
}
