//! Lo que dicen los personajes del servidor y los textos de las misiones.

use crate::archivo::{Error, leer};
use std::{collections::HashMap, path::Path};

const CLAVE: [u8; 3] = [0xFC, 0xCF, 0xAB];
const DIALOGO: usize = 88;
const PASO: usize = 41;

/// Una situacion de un dialogo: lo que dice el personaje y a donde lleva cada respuesta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dialogo {
    dice: i32,
    /// El texto de cada respuesta y su resultado: otra situacion, o una orden si pasa de 900.
    respuestas: Vec<(i32, i32)>,
}

/// Un paso de una mision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paso {
    dice: i32,
    contesta: i32,
    respuestas: Vec<i32>,
    titulo: i32,
    resumen: i32,
}

#[derive(Debug, Default)]
pub struct Misiones {
    textos: HashMap<i32, String>,
    dialogos: HashMap<u32, Dialogo>,
    pasos: HashMap<u32, Paso>,
}

fn claro(b: &[u8]) -> Vec<u8> {
    b.iter().zip(CLAVE.iter().cycle()).map(|(a, k)| a ^ k).collect()
}

fn entero(b: &[u8], i: usize) -> i32 {
    b.get(i..i + 4).and_then(|b| b.try_into().ok()).map_or(0, i32::from_le_bytes)
}

/// Une las letras y los `?` seguidos: ahi se perdieron un acento y la letra que le seguia.
fn reparar(t: &str, rotas: &HashMap<String, String>) -> String {
    let mut s = String::with_capacity(t.len() + 8);
    // Una pregunta abierta explica un `?` al final de una palabra, si lo que sigue no continua la frase.
    let mut pregunta = false;
    let mut resto = t;
    while let Some(c) = resto.chars().next() {
        if !(c.is_alphabetic() || c == '?') {
            pregunta |= c == '¿';
            s.push(c);
            resto = resto.get(c.len_utf8()..).unwrap_or_default();
            continue;
        }
        let fin = resto.find(|c: char| !(c.is_alphabetic() || c == '?')).unwrap_or(resto.len());
        let (palabra, tras) = resto.split_at(fin);
        resto = tras;
        let sigue = tras.starts_with(' ') && tras.trim_start().starts_with(char::is_lowercase);
        let cierra = pregunta && palabra.ends_with('?') && !sigue;
        let cuerpo = if cierra { palabra.trim_end_matches('?') } else { palabra };
        let en_pregunta = (pregunta && !cierra).then(|| rotas.get(&format!("¿{cuerpo}"))).flatten();
        match en_pregunta.or_else(|| rotas.get(cuerpo)).or_else(|| rotas.get(cuerpo.strip_suffix('?')?)) {
            Some(a) => {
                s.push_str(a);
                if cierra {
                    s.push('?');
                }
            }
            None => s.push_str(palabra),
        }
        pregunta &= !cierra;
    }
    s
}

impl Misiones {
    pub fn cargar(datos: &Path, idioma: &str) -> Result<Self, Error> {
        let rotas: HashMap<String, String> = serde_json::from_str(include_str!("../reglas/palabras_rotas.json")).unwrap_or_default();
        let dir = datos.join("Local");
        let ruta = dir.join(if idioma == "en" { "Eng/QuestWords_eng.bmd" } else { "Spn/QuestWords_spn.bmd" });
        let bytes = leer(&ruta, 8 << 20)?;
        let mut textos = HashMap::new();
        let mut resto = bytes.as_slice();
        while let Some((cabeza, tras)) = resto.split_first_chunk::<6>() {
            let c = claro(cabeza);
            let largo = c.get(4..6).and_then(|b| b.try_into().ok()).map_or(0, u16::from_le_bytes);
            let Some((t, tras)) = tras.split_at_checked(usize::from(largo)) else {
                return Err(Error::corrupto(&ruta, "incompleto".to_owned()));
            };
            // Las letras sueltas con acento estan en la codificacion de Windows, igual que en Unicode.
            let t: String = claro(t).into_iter().take_while(|b| *b != 0).map(char::from).collect();
            // Solo el texto en espanol llego danado.
            textos.insert(entero(&c, 0), if idioma == "en" { t } else { reparar(&t, &rotas) });
            resto = tras;
        }
        let dialogos = leer(&dir.join("NPCDialogue.bmd"), 1 << 20)?;
        let dialogos = dialogos.as_chunks::<DIALOGO>().0.iter().map(|b| {
            let b = claro(b);
            let respuestas = (0..10).map(|i| (entero(&b, 8 + i * 8), entero(&b, 12 + i * 8))).take_while(|(t, _)| *t != 0).collect();
            (entero(&b, 0) as u32, Dialogo { dice: entero(&b, 4), respuestas })
        });
        let pasos = leer(&dir.join("QuestProgress.bmd"), 1 << 20)?;
        let pasos = pasos.as_chunks::<PASO>().0.iter().map(|b| {
            let b = claro(b);
            // El quinto byte dice en que ventana sale.
            let respuestas = (0..5).map(|i| entero(&b, 13 + i * 4)).take_while(|t| *t != 0).collect();
            (entero(&b, 0) as u32, Paso { dice: entero(&b, 5), contesta: entero(&b, 9), respuestas, titulo: entero(&b, 33), resumen: entero(&b, 37) })
        });
        Ok(Self { textos, dialogos: dialogos.collect(), pasos: pasos.collect() })
    }

    pub fn texto(&self, n: i32) -> &str {
        self.textos.get(&n).map_or("", String::as_str)
    }

    /// Lo que dice un personaje en una situacion, y sus respuestas con lo que hacen.
    pub fn dialogo(&self, npc: u16, situacion: u16) -> Option<(&str, Vec<(&str, i32)>)> {
        let d = self.dialogos.get(&(u32::from(npc) << 16 | u32::from(situacion)))?;
        Some((self.texto(d.dice), d.respuestas.iter().map(|(t, r)| (self.texto(*t), *r)).collect()))
    }

    fn paso(&self, grupo: u16, numero: u16) -> Option<&Paso> {
        self.pasos.get(&(u32::from(grupo) << 16 | u32::from(numero)))
    }

    pub fn titulo(&self, grupo: u16, numero: u16) -> &str {
        self.paso(grupo, numero).map_or("", |p| self.texto(p.titulo))
    }

    pub fn resumen(&self, grupo: u16, numero: u16) -> &str {
        self.paso(grupo, numero).map_or("", |p| self.texto(p.resumen))
    }

    /// Lo que dice el personaje, lo que contesta el jugador y las respuestas que puede elegir. Sin respuestas, toca ensenar
    /// lo que pide y lo que da.
    pub fn charla(&self, grupo: u16, numero: u16) -> Option<(&str, &str, Vec<&str>)> {
        let p = self.paso(grupo, numero)?;
        Some((self.texto(p.dice), self.texto(p.contesta), p.respuestas.iter().map(|t| self.texto(*t)).collect()))
    }

    pub fn cuantos(&self) -> (usize, usize, usize) {
        (self.textos.len(), self.dialogos.len(), self.pasos.len())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn repara_sin_tocar_las_preguntas() {
        let r = |t: &str| {
            let rotas: HashMap<String, String> = [("h?oe", "héroe"), ("est?buscando", "está buscando"), ("Aceptar?", "Aceptaré"), ("¿Aceptar?", "Aceptarás")].map(|(a, b)| (a.to_owned(), b.to_owned())).into();
            reparar(t, &rotas)
        };
        assert_eq!(r("Un h?oe est?buscando"), "Un héroe está buscando");
        assert_eq!(r("¿Eres un h?oe?"), "¿Eres un héroe?");
        assert_eq!(r("¿Listo? Aceptar?"), "¿Listo? Aceptaré");
        assert_eq!(r("¿Aceptar?"), "¿Aceptar?");
        assert_eq!(r("¿Aceptar? la mision?"), "¿Aceptarás la mision?");
    }
}
