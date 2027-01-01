//! El nombre de un objeto caido en el suelo, con los colores de `Tooltips/GroundLabels.json`.

use super::{Consulta, Detalles, Ejemplar, frase};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Etiqueta {
    pub texto: String,
    /// `#rrggbb`.
    pub color: String,
    pub fondo: String,
    pub gruesa: bool,
}

#[derive(Deserialize, Debug, Default)]
#[serde(default)]
struct Estilo {
    color: String,
    background: Option<String>,
    bold: bool,
}

#[derive(Deserialize, Debug, Default)]
#[serde(default)]
struct Regla {
    when: Vec<String>,
    style: String,
}

#[derive(Deserialize, Debug, Default)]
#[serde(default)]
pub(super) struct Estilos {
    styles: BTreeMap<String, Estilo>,
    standard: Vec<Regla>,
}

impl Detalles {
    fn vestir(&self, texto: String, estilo: &str) -> Etiqueta {
        let e = self.etiquetas.styles.get(estilo);
        Etiqueta {
            texto,
            color: e.map_or_else(|| "#ffffff".into(), |e| e.color.clone()),
            fondo: e.and_then(|e| e.background.clone()).unwrap_or_else(|| "#000000".into()),
            gruesa: e.is_some_and(|e| e.bold),
        }
    }

    /// Un montoncito de zen.
    pub fn etiqueta_de_zen(&self, cuanto: u32) -> Etiqueta {
        self.vestir(format!("Zen {cuanto}"), "zen")
    }

    /// Lo que se lee sobre un objeto caido.
    pub fn etiqueta(&self, e: &Ejemplar, c: Consulta) -> Option<Etiqueta> {
        let t = c.objetos.objeto(e.grupo, e.numero)?;
        let propia = t.ground_labels.iter().find(|r| r.levels.is_none_or(|[a, b]| (a..=b).contains(&e.nivel)));
        let v = self.cuentas(e, t, c);
        let (mut texto, _) = self.nombrar(e, t, &v, c, false);
        if let Some(r) = propia {
            return Some(self.vestir(texto, &r.style));
        }
        if let Some(s) = self.nombre_de_conjunto(e, c.idioma) {
            texto = format!("{s} {texto}");
        }
        let regla = self.etiquetas.standard.iter().find(|r| self.se_cumplen(&r.when, t, &v, c));
        // Solo los de la regla comun cuentan sus opciones detras.
        if e.habilidad && t.skill.is_some() {
            if (e.grupo, e.numero) == (13, 3) {
                texto.push_str(" +");
                texto.push_str(frase("KnightSpecificSkill", c.idioma));
            } else {
                texto.push_str(frase("Skill", c.idioma));
            }
        }
        if e.opcion.is_some_and(|o| o.1 > 0) {
            texto.push_str(frase("Option", c.idioma));
        }
        if e.suerte {
            texto.push_str(frase("Luck", c.idioma));
        }
        Some(self.vestir(texto, regla.map_or("", |r| r.style.as_str())))
    }
}
