//! El cuadro del caballo y del cuervo del senor oscuro, que tienen su propio nivel (`GIPetManager.cpp`).

use super::{Consulta, Detalles, Ejemplar, Linea, SENOR, Salida, Tono, frase, rellena};
use crate::objetos::Objeto;

/// Lo que dice el servidor de una mascota.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mascota {
    pub nivel: u8,
    pub experiencia: u32,
    pub vida: u8,
}

/// Lo que defiende el caballo.
pub(super) fn defensa(agilidad: i64, nivel: u8) -> i64 {
    5 + agilidad / 20 + i64::from(nivel) * 2
}

impl Detalles {
    /// El cuadro de una mascota. `extra` es lo que suman los objetos puestos a cada atributo.
    pub fn de_mascota(&self, e: &Ejemplar, t: &Objeto, m: Mascota, extra: [i64; 5], c: Consulta) -> Vec<Linea> {
        let i = c.idioma;
        let mut l = Salida(vec![]);
        let [fuerza, agilidad, _, _, mando] = std::array::from_fn(|k| c.de.atributos.get(k).copied().map_or(0, i64::from) + extra.get(k).copied().unwrap_or_default());
        let (caballo, n) = (e.numero == 4, i64::from(m.nivel));
        l.pon(frase(if caballo { "DarkHorse" } else { "DarkRaven" }, i), Tono::Azul, true);
        l.espacio();
        l.espacio();
        let sube = n + 1;
        l.pon(rellena("ExpUU", i, &[&m.experiencia, &((10 + sube) * sube * sube * sube * 100)]), Tono::Blanco, false);
        l.pon(format!("{} : {n}", frase("Level", i)), Tono::Blanco, false);
        if !caballo {
            let de = |k: &str, minimo: i64| t.pet_stats.get(k).map_or(0, |f| f.calcular(n, fuerza, mando, minimo));
            let minimo = de("minimumDamage", 0);
            l.pon(rellena("DmgRateDDD", i, &[&minimo, &de("maximumDamage", minimo), &de("attackSuccess", minimo)]), Tono::Blanco, false);
            l.pon(rellena("AttackSpeedD", i, &[&de("attackSpeed", minimo)]), Tono::Blanco, false);
        }
        l.pon(rellena("LifeD", i, &[&m.vida]), Tono::Blanco, false);
        let (nombre, pide, tiene) = if caballo { ("MinimumLevelRequirementD", 218 + n * 2, c.de.nivel.into()) } else { ("CharismaRequirementD", 185 + n * 15, mando) };
        l.pon(rellena(nombre, i, &[&pide]), if tiene >= pide { Tono::Blanco } else { Tono::Rojo }, false);
        if tiene < pide {
            l.pon(rellena("LackingD", i, &[&(pide - tiene)]), Tono::Rojo, false);
        }
        l.espacio();
        l.pon(rellena("CanBeEquippedByS", i, &[&frase("DarkLord", i)]), if c.de.clase == SENOR { Tono::Blanco } else { Tono::FondoRojo }, false);
        // El original cuenta cero de mana aqui.
        if let Some(x) = t.skill.filter(|_| e.habilidad).and_then(super::linea_de_habilidad) {
            l.pon(rellena(x, i, &[&0]), Tono::Azul, false);
        }
        for (_, o, v) in self.opciones_de(e, t, c) {
            self.escribir(&mut l, o, v, i);
        }
        if caballo {
            l.pon(rellena("IncreaseDefensiveSkillD", i, &[&defensa(agilidad, m.nivel)]), Tono::Azul, false);
            l.pon(rellena("AbsorbDAdditionalDamage", i, &[&((30 + n) / 2)]), Tono::Azul, false);
            l.pon(rellena("IncreaseDPossibleAttackDistance", i, &[&2]), Tono::Azul, false);
        }
        l.0
    }

    /// Lo que suman los objetos puestos a fuerza, agilidad, vitalidad, energia y mando.
    pub fn atributos_de_mas(&self, equipo: &super::Equipo, c: Consulta) -> [i64; 5] {
        self.extra(equipo, c)
    }
}
