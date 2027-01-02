//! El brillo de un objeto por su nivel, por ser excelente o por ser de un conjunto antiguo, con las reglas de
//! `RenderPartObjectEffect` del original y los colores de `Items/Models` y `Effects/GlowColors.json`.

use crate::{archivo::{Error, tabla}, estilos::{Capa, Malla, Mallas, Numero, Tipo}};
use serde::Deserialize;
use serde_json::Value;
use std::{collections::HashMap, f32::consts::PI, path::Path};

/// Un objeto con lo que cambia su brillo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Lustre {
    pub grupo: u8,
    pub numero: u16,
    pub nivel: u8,
    pub excelente: bool,
    pub antiguo: bool,
}

/// El nivel con que brilla en lugar del suyo.
#[derive(Deserialize, Debug, Clone)]
#[serde(untagged)]
enum Niveles {
    Uno(u8),
    Cada(Vec<u8>),
}

impl Brillo {
    /// El brillo normal, a este nivel.
    pub(crate) fn a_nivel(n: u8) -> Self {
        Self { level: Some(Niveles::Uno(n)), ..Self::default() }
    }
}

/// La entrada `glow` de un modelo.
#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Brillo {
    level: Option<Niveles>,
    color: String,
    meshes: Option<Value>,
    hidden_mesh: Option<Value>,
    glow_again_in_white: Option<Value>,
    shine_color: String,
    shine_white: bool,
    shine_meshes: Option<Value>,
    shine_hidden_mesh: Option<Value>,
    shine_below_plus3: String,
    ancient_color: String,
    excellent: bool,
    excellent_mesh: Option<Value>,
}

impl Default for Brillo {
    fn default() -> Self {
        Self {
            level: None,
            color: "orange".into(),
            meshes: None,
            hidden_mesh: None,
            glow_again_in_white: None,
            shine_color: "white".into(),
            shine_white: false,
            shine_meshes: None,
            shine_hidden_mesh: None,
            shine_below_plus3: String::new(),
            ancient_color: "azure".into(),
            excellent: true,
            excellent_mesh: None,
        }
    }
}

#[derive(Deserialize, Debug)]
struct Pasada {
    kind: String,
    #[serde(default)]
    motion: Option<String>,
    #[serde(default = "uno")]
    opacity: f32,
    #[serde(default = "uno")]
    brightness: f32,
}

fn uno() -> f32 {
    1.0
}

#[derive(Deserialize, Debug)]
struct Resplandor {
    name: String,
    light: Option<f32>,
    passes: Vec<Pasada>,
}

/// Los colores y los brillos de los objetos por debajo de +3.
#[derive(Debug, Default)]
pub(crate) struct Brillos {
    colores: HashMap<String, [f32; 3]>,
    resplandores: Vec<Resplandor>,
}

/// Como se dibuja un objeto con su brillo: la luz de su cuerpo y lo que se suma encima.
#[derive(Debug, Clone, PartialEq)]
pub struct Encima {
    pub cuerpo: [Numero; 3],
    pub capas: Vec<Capa>,
}

fn fijos(c: [f32; 3]) -> [Numero; 3] {
    c.map(Numero::Fijo)
}

/// Las mallas que brillan: las que se nombran, o todas menos una.
fn mallas(solo: Option<&Value>, menos: Option<&Value>) -> Mallas {
    let lista = |v: &Value| v.as_array().map_or_else(|| Malla::leer(v).into_iter().collect(), |l| l.iter().filter_map(Malla::leer).collect::<Vec<_>>());
    match (solo, menos) {
        (Some(v), _) => Mallas::Solo(lista(v)),
        (None, Some(v)) => Mallas::Menos(lista(v)),
        (None, None) => Mallas::Todas,
    }
}

impl Brillos {
    pub fn cargar(datos: &Path) -> Result<Self, Error> {
        #[derive(Deserialize)]
        struct Colores {
            colors: HashMap<String, [f32; 3]>,
        }
        #[derive(Deserialize)]
        struct Shines {
            shines: Vec<Resplandor>,
        }
        let c: Colores = tabla(&datos.join("Effects/GlowColors.json"))?;
        let s: Shines = tabla(&datos.join("Effects/Shines.json"))?;
        Ok(Self { colores: c.colors, resplandores: s.shines })
    }

    fn color(&self, nombre: &str) -> [f32; 3] {
        self.colores.get(nombre).copied().unwrap_or([1.0; 3])
    }

    pub fn principal(&self, b: &Brillo) -> [f32; 3] {
        self.color(&b.color)
    }

    /// `None` si se dibuja tal cual.
    pub fn de(&self, b: &Brillo, l: Lustre) -> Option<Encima> {
        let nivel = match &b.level {
            None => l.nivel,
            Some(Niveles::Uno(n)) => *n,
            Some(Niveles::Cada(v)) => v.get(usize::from(l.nivel)).or(v.last()).copied().unwrap_or(l.nivel),
        };
        let mut capas = vec![];
        let mut capa = |movimiento: Option<&str>, mallas: Mallas, luz: [Numero; 3]| {
            let tipo = if movimiento.is_some() { Tipo::Reflejo } else { Tipo::Textura };
            capas.push(Capa { suma: true, mallas, luz, movimiento: movimiento.map(str::to_owned), ..Capa::simple(tipo) });
        };
        let color = fijos(self.color(&b.color));
        // La luz con que queda el cuerpo tine la siguiente capa.
        let destello = |fuerza: f32| fijos(if b.shine_white { [1.0; 3] } else { self.color(&b.shine_color).map(|c| c * fuerza) });
        let normal = || mallas(b.meshes.as_ref(), b.hidden_mesh.as_ref());
        let fuerte = || mallas(b.shine_meshes.as_ref(), b.shine_hidden_mesh.as_ref());
        // La luz comun que late en todo el juego.
        let late = |f: f32| Numero::Onda { de: 0.45 * f, a: 0.75 * f, segundos: PI / 2.0 };
        let mut cuerpo = fijos([1.0; 3]);
        match nivel {
            0..=2 => {
                if let Some(r) = self.resplandores.iter().find(|r| r.name == b.shine_below_plus3) {
                    let luz = r.light.unwrap_or(1.0);
                    cuerpo = fijos([luz; 3]);
                    for p in &r.passes {
                        let movimiento = (p.kind == "reflection").then(|| p.motion.as_deref().unwrap_or("slowDrift"));
                        capa(movimiento, fuerte(), destello(luz * p.opacity * p.brightness));
                    }
                }
            }
            3 | 4 => cuerpo = [late(1.0), late(0.6), late(0.6)],
            5 | 6 => cuerpo = [late(0.5), late(0.7), late(1.0)],
            7 | 8 => {
                cuerpo = fijos([0.8; 3]);
                capa(Some("slowDrift"), normal(), color);
            }
            _ => {
                cuerpo = fijos([0.9; 3]);
                match nivel {
                    9 | 10 => {}
                    11 | 12 => capa(Some("fastSweep"), fuerte(), destello(0.9)),
                    _ => capa(Some("swirl"), fuerte(), destello(0.9)),
                }
                capa(Some("stillShine"), normal(), color);
                capa(Some("slowDrift"), normal(), color);
            }
        }
        if let Some(m) = b.glow_again_in_white.as_ref().filter(|_| nivel >= 7) {
            capa(Some("slowDrift"), mallas(Some(m), None), fijos([1.0; 3]));
        }
        if l.excelente && b.excellent {
            let onda = |de, a| Numero::Onda { de, a, segundos: PI };
            capa(None, mallas(b.excellent_mesh.as_ref(), None), [onda(0.0, 1.0), onda(0.0, 0.3), onda(1.0, 0.0)]);
        } else if l.antiguo {
            let onda = |c: f32| Numero::Onda { de: -0.1 * c, a: 0.9 * c, segundos: 2.0 * PI };
            capa(Some("followsLight"), fuerte(), self.color(&b.ancient_color).map(onda));
        }
        (!capas.is_empty() || cuerpo != fijos([1.0; 3])).then_some(Encima { cuerpo, capas })
    }
}
