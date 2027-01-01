//! Como dibuja el original los objetos especiales de cada mapa. `migracion/reglas.py` lo extrae de su codigo.

use serde::Deserialize;
use std::{collections::HashMap, sync::LazyLock};

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Regla {
    /// No se dibuja: solo marca el lugar de un efecto.
    pub oculto: bool,
    pub mallas_ocultas: Vec<u16>,
    /// Numeros de textura cuyas mallas se suman a lo que tienen detras.
    pub suma_textura: Vec<u16>,
    pub suma_malla: Vec<Quien>,
    pub suma_todo: bool,
    /// Vueltas por segundo que da la textura en cada eje.
    pub corre_u: f32,
    pub corre_v: f32,
    pub corre_malla: Option<u16>,
    /// Clase (0 llama, 1 y 2 humo) y desplazamiento.
    pub fuegos: Vec<(u8, f32, f32, f32)>,
    /// Color y radio en casillas.
    pub luz: Option<(f32, f32, f32, f32)>,
    /// Como tiembla lo que suma luz: entre dos valores al azar si el tercero es cero; si no, amplitud, centro y velocidad de una onda.
    pub brillo: Option<[f32; 3]>,
    /// Velocidad de la animacion.
    pub velocidad: Option<f32>,
}

/// Una malla, por numero o por el nombre de su textura sin extension.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(untagged)]
pub enum Quien {
    Numero(u16),
    Nombre(String),
}

type Tabla = HashMap<u16, HashMap<u8, Regla>>;

static TABLA: LazyLock<Tabla> = LazyLock::new(|| {
    // Va dentro del programa y una prueba la lee entera: no puede fallar en casa del jugador.
    serde_json::from_str(include_str!("../reglas/objetos.json")).unwrap_or_default()
});

/// La regla de un tipo de objeto en una carpeta de mapa; la normal si no tiene.
pub fn de(carpeta: u16, tipo: u8) -> Regla {
    TABLA.get(&carpeta).and_then(|t| t.get(&tipo)).cloned().unwrap_or_default()
}

/// Cuantos mapas tienen reglas.
pub fn carpetas() -> usize {
    TABLA.len()
}

/// Los textos de una mezcla. La receta la comprueba el servidor.
#[derive(Debug, Clone, Deserialize)]
pub struct Mezcla {
    es: String,
    en: String,
    /// Si falla se pueden perder los objetos.
    pub peligrosa: bool,
}

impl Mezcla {
    pub fn nombre(&self, idioma: &str) -> &str {
        if idioma == "en" { &self.en } else { &self.es }
    }
}

/// Las mezclas de cada clase de ventana, por su numero.
pub fn mezclas() -> HashMap<String, HashMap<u16, Mezcla>> {
    serde_json::from_str(include_str!("../reglas/mezclas.json")).unwrap_or_default()
}
