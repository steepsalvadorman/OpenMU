//! Lo que no se puede hacer con cada objeto: tirarlo, guardarlo, comerciar con el o ponerlo en la tienda propia.

use super::Ejemplar;
use crate::objetos::Objeto;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manejo {
    Comerciar,
    Tirar,
    Guardar,
    TiendaPropia,
}

/// Si el original no deja hacer eso con el objeto.
pub fn impide(e: &Ejemplar, t: &Objeto, que: Manejo) -> bool {
    use Manejo::{Comerciar, Guardar, TiendaPropia, Tirar};
    match que {
        Tirar => return (e.caduca && t.droppable_while_rented == Some(false)) || t.droppable == Some(false),
        Guardar if e.caduca => return true,
        TiendaPropia if e.caduca && t.personal_shop_sellable_while_rented == Some(false) => return true,
        _ => {}
    }
    match (e.grupo, e.numero, e.nivel) {
        // La senal de lord se puede siempre; el corazon del senor oscuro y los anillos de guerrero, nunca.
        (14, 21, 3) => false,
        (14, 11, 13) | (13, 20, 1..) => true,
        // Un talisman de movilidad que ya guarda un sitio.
        (13, 70, _) if que == Guardar && e.durabilidad == 1 => true,
        _ => {
            let vale = match que {
                Comerciar => t.tradable,
                Guardar => t.storable,
                TiendaPropia => t.personal_shop_sellable,
                Tirar => t.droppable,
            };
            vale == Some(false)
        }
    }
}

/// Si hay que preguntar antes de venderlo o de tirarlo.
pub fn valioso(e: &Ejemplar, t: &Objeto) -> bool {
    let vale = t.es("valuable") || e.antiguo.is_some() || e.excelentes > 0 || (e.nivel > 6 && e.grupo < 12) || (e.grupo, e.numero, e.nivel) == (13, 20, 0);
    let alquilado = e.caduca && !e.caducado;
    // Las mascotas de alquiler solo valen cuando se les acaba el tiempo.
    vale && !alquilado && (e.caducado || !(t.es("pandaOrSkeleton") || t.es("guardianPet")))
}

/// Si al pulsarlo con el boton derecho se usa, en vez de ponerselo o tirarlo.
pub fn se_usa(e: &Ejemplar, t: &Objeto) -> bool {
    match (e.grupo, e.numero) {
        (14, 0..=10 | 35..=40 | 46..=50 | 85..=87 | 94 | 133) | (13, 48 | 60 | 81 | 82) => true,
        (14, 20) => e.nivel == 0,
        (14, 11) => e.nivel == 14,
        // Los pergaminos y orbes que ensenan una habilidad.
        (15, _) | (12, 7..=14 | 16..=24 | 35 | 44..=48) => true,
        (13, 54..=58) => true,
        _ => ["elitePotion", "buffScroll", "battleOrStrengthScroll", "elixir"].iter().any(|m| t.es(m)),
    }
}

/// Si dos montones se hacen uno al soltar el primero encima del segundo.
pub fn se_juntan(a: &Ejemplar, b: &Ejemplar) -> bool {
    let menos = |n: u8| a.durabilidad < n && b.durabilidad < n;
    let iguales = a.numero == b.numero;
    match (a.grupo, a.numero) {
        _ if a.grupo != b.grupo => false,
        (4, 7 | 15) => iguales && a.nivel == b.nivel,
        (13, 32..=34) => iguales,
        (14, 7) => iguales && menos(250),
        (14, 0..=8 | 35..=40 | 46..=50 | 78..=82 | 85..=87) => iguales && menos(3),
        (14, 29) => iguales,
        (14, 70 | 71 | 90 | 94) => iguales && menos(50),
        (14, 88) => iguales && menos(10),
        (14, 89) => iguales && menos(30),
        (14, 100) => iguales && menos(255),
        _ => false,
    }
}

/// El cuerno de un fenrir gastado, que una joya de bendicion arregla.
pub fn arregla_fenrir(joya: &Ejemplar, a: &Ejemplar) -> bool {
    (joya.grupo, joya.numero, a.grupo, a.numero) == (14, 13, 13, 37) && a.durabilidad != 255
}

/// Si soltar una joya sobre un objeto la gasta en el.
pub fn joya_vale(joya: &Ejemplar, tj: &Objeto, a: &Ejemplar, t: &Objeto) -> bool {
    let engarces = t.maximum_sockets > 0;
    if arregla_fenrir(joya, a) {
        return true;
    }
    let refina = tj.es("refineStone");
    if joya.grupo != 14 && !refina {
        return false;
    }
    if t.es("luckyItem") {
        return match joya.numero {
            161 => a.armonia.is_none(),
            160 => a.durabilidad > 0,
            _ => false,
        };
    }
    // Las armas, las armaduras y las alas; las flechas, no.
    if t.es("ammunition") || !(a.grupo < 12 || (a.grupo == 12 && a.numero <= 6) || t.slot == "wings") {
        return false;
    }
    match joya.numero {
        _ if refina => !engarces && a.armonia.is_some(),
        13 => a.nivel < 6,
        14 => a.nivel < 9,
        16 => true,
        42 => !engarces && a.armonia.is_none() && a.grupo < 12,
        _ => false,
    }
}

/// Cuantos hay en un monton, si se cuentan. Las joyas juntas van de diez en diez.
pub fn cuantos(e: &Ejemplar, t: &Objeto) -> Option<u32> {
    match (e.grupo, e.numero) {
        (14, 0..=8 | 35..=40 | 46..=50 | 85..=90 | 94 | 133) => (e.durabilidad > 1).then_some(e.durabilidad.into()),
        (14, _) if t.es("elitePotion") || t.es("elixir") => (e.durabilidad > 1).then_some(e.durabilidad.into()),
        (12, 30 | 31 | 136..=143) => Some((u32::from(e.nivel) + 1) * 10),
        _ => None,
    }
}

/// El color de las casillas de un objeto gastado, con los nombres del original.
pub fn tinte(e: &Ejemplar, t: &Objeto, maxima: f32) -> &'static str {
    let se_gasta = e.grupo < 12
        || (e.grupo == 13 && matches!(e.numero, 8..=10 | 12 | 13 | 21..=28 | 38..=42 | 76 | 80 | 107 | 122 | 123))
        || ((e.grupo, e.numero) == (13, 20) && !matches!(e.nivel, 1 | 2))
        || t.es("guardianPet")
        || t.es("gemJewelry");
    let queda = f32::from(e.durabilidad);
    match () {
        () if !se_gasta || (t.es("ammunition") && e.grupo >= 12) => "tint-normal",
        () if queda <= 0.0 => "tint-durability-100",
        () if queda <= maxima * 0.2 => "tint-durability-80",
        () if queda <= maxima * 0.3 => "tint-durability-70",
        () if queda <= maxima * 0.5 => "tint-durability-50",
        () => "tint-normal",
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn de(grupo: u8, numero: u16, nivel: u8) -> Ejemplar {
        Ejemplar { grupo, numero, nivel, durabilidad: 1, ..Ejemplar::default() }
    }

    #[test]
    fn los_casos_aparte() {
        let t = Objeto { tradable: Some(false), ..Objeto::default() };
        // La senal de lord se comercia aunque su ficha diga que no.
        assert!(!impide(&de(14, 21, 3), &t, Manejo::Comerciar));
        assert!(impide(&de(14, 21, 0), &t, Manejo::Comerciar));
        assert!(impide(&de(13, 20, 1), &Objeto::default(), Manejo::Guardar));
        assert!(impide(&de(13, 70, 0), &Objeto::default(), Manejo::Guardar));
        assert!(!impide(&de(13, 70, 0), &Objeto::default(), Manejo::Comerciar));
        assert!(!impide(&de(0, 1, 0), &Objeto::default(), Manejo::Tirar));
    }

    #[test]
    fn las_joyas_y_los_montones() {
        let (t, j) = (Objeto::default(), Objeto::default());
        assert!(joya_vale(&de(14, 13, 0), &j, &de(0, 1, 5), &t) && !joya_vale(&de(14, 13, 0), &j, &de(0, 1, 6), &t));
        assert!(joya_vale(&de(14, 14, 0), &j, &de(7, 1, 8), &t) && !joya_vale(&de(14, 14, 0), &j, &de(14, 1, 0), &t));
        assert!(joya_vale(&de(14, 13, 0), &j, &de(13, 37, 0), &t));
        assert!(se_juntan(&de(14, 1, 0), &de(14, 1, 0)) && !se_juntan(&de(14, 1, 0), &de(14, 2, 0)));
        assert!(!se_juntan(&Ejemplar { durabilidad: 3, ..de(14, 1, 0) }, &de(14, 1, 0)));
        assert_eq!(cuantos(&de(12, 30, 2), &t), Some(30));
        assert_eq!(tinte(&de(0, 1, 0), &t, 10.0), "tint-durability-80");
    }

    #[test]
    fn se_pregunta_por_lo_valioso() {
        let t = Objeto::default();
        assert!(valioso(&de(0, 1, 7), &t) && !valioso(&de(0, 1, 6), &t) && !valioso(&de(14, 1, 9), &t));
        assert!(!valioso(&Ejemplar { caduca: true, ..de(0, 1, 9) }, &t));
        assert!(valioso(&Ejemplar { excelentes: 1, ..de(0, 1, 0) }, &t));
    }
}
