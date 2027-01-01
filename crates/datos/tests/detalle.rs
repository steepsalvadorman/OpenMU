//! El detalle de los objetos, con los datos del cliente original.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use mu_datos::{Detalles, Objetos, detalle::{Consulta, Ejemplar, Linea, Portador, Tono}, habilidades::Habilidades};
use std::path::PathBuf;

fn datos() -> PathBuf {
    std::env::var_os("MU_DATA")
        .map_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../../MuMain/src/bin/Data").into(), PathBuf::from)
}

struct Todo(Detalles, Objetos, Habilidades);

impl Todo {
    fn leer() -> Self {
        let d = datos();
        Self(Detalles::cargar(&d).unwrap(), Objetos::cargar(&d).unwrap(), Habilidades::cargar(&d).unwrap())
    }

    fn lineas(&self, e: &Ejemplar, de: &Portador, idioma: &str, puesto: bool) -> Vec<Linea> {
        self.0.lineas(e, Consulta { objetos: &self.1, habilidades: &self.2, monstruo: &|n| Some(format!("M{n}")), idioma, de, puesto })
    }
}

fn caballero() -> Portador {
    Portador { clase: 1, grado: 3, nivel: 400, maestro: 0, atributos: [1000, 1000, 1000, 100, 0], vida: 5000, mana: 1000, puesto: vec![], caballo: None }
}

fn tiene(l: &[Linea], t: &str) -> bool {
    l.iter().any(|l| l.texto.contains(t))
}

#[test]
fn una_espada_excelente_cuenta_cada_opcion() {
    let t = Todo::leer();
    // Kris: dano 6 ~ 11, nivel de caida 6.
    let simple = t.lineas(&Ejemplar { durabilidad: 20, ..Ejemplar::default() }, &caballero(), "en", false);
    assert_eq!((simple[1].texto.as_str(), simple[1].tono), ("Kris", Tono::Blanco));
    assert!(tiene(&simple, "6 ~ 11") && tiene(&simple, "[20/20]"), "{simple:#?}");
    // 20 + 40 * 6 * 3 / 100 de fuerza.
    assert!(tiene(&simple, ": 27"), "{simple:#?}");
    let e = Ejemplar { nivel: 15, durabilidad: 80, suerte: true, opcion: Some((0, 4)), excelentes: 0x3F, ..Ejemplar::default() };
    let l = t.lineas(&e, &caballero(), "en", false);
    assert_eq!((l[1].texto.as_str(), l[1].tono), ("Excellent Kris +15", Tono::Verde));
    // 6 + 6 * 25 / 6 + 5 + 66 y 11 + 30 + 66.
    assert!(tiene(&l, "102 ~ 107"), "{l:#?}");
    for x in ["+16", "Mana/8", "+7", "+2%", "level/20", "+10%", "+5%"] {
        assert!(tiene(&l, x), "falta {x}: {l:#?}");
    }
    assert!(t.lineas(&e, &caballero(), "es", false)[1].texto == "Excelente Kris +15");
}

#[test]
fn lo_que_falta_se_dice_en_rojo() {
    let t = Todo::leer();
    let pobre = Portador { clase: 1, grado: 1, nivel: 1, ..Portador::default() };
    let l = t.lineas(&Ejemplar::default(), &pobre, "es", false);
    assert!(l.iter().any(|l| l.tono == Tono::Rojo && l.texto.contains("falta 27")), "{l:#?}");
}

#[test]
fn un_conjunto_antiguo_enciende_lo_que_ya_cuenta() {
    let t = Todo::leer();
    let (g, n) = (8, 5);
    let cual = t.0.conjuntos_de(g, n).next().unwrap();
    let e = Ejemplar { grupo: g, numero: n, antiguo: Some((cual, 1)), ..Ejemplar::default() };
    let mut de = caballero();
    de.puesto = vec![(g, n, cual)];
    // Con una sola pieza el original no dice las opciones.
    let solo = t.lineas(&e, &de, "es", true);
    let donde = solo.iter().position(|l| l.texto == "Colocar Información de opción de artículo").unwrap();
    assert!(solo[donde + 1..].iter().all(|l| l.texto.is_empty()), "{solo:#?}");
    assert_eq!(solo[1].tono, Tono::FondoVerde);
    de.puesto.push((g, n, cual));
    let dos = t.lineas(&e, &de, "es", true);
    assert_eq!((dos[donde + 3].tono, dos[donde + 4].tono), (Tono::Azul, Tono::Gris), "{dos:#?}");
    assert_eq!(t.lineas(&e, &de, "es", false)[donde + 3].tono, Tono::Gris);
}

#[test]
fn engarces_armonia_y_nivel_380() {
    let t = Todo::leer();
    let (g, o) = t.1.todos().find(|(g, o)| *g == 0 && o.maximum_sockets > 0).unwrap();
    let e = Ejemplar { grupo: g, numero: o.number, engarces: vec![0xFE, 1, 50 * 4 + 10], bono_engarces: Some(0), ..Ejemplar::default() };
    let l = t.lineas(&e, &caballero(), "es", false);
    assert!(tiene(&l, "Zócalo 1: Ninguna") && tiene(&l, "Zócalo 2: Fuego(") && tiene(&l, "Zócalo 3: Agua(") && tiene(&l, "bonificación"), "{l:#?}");
    assert_eq!(l[1].tono, Tono::Violeta);
    // Cada engarce, con sus tildes bien leidas.
    let todas = t.lineas(&Ejemplar { engarces: (0..50).collect(), ..e }, &caballero(), "es", false);
    assert!(tiene(&todas, "Reducción de daño") && !tiene(&todas, "\u{fffd}"), "{todas:#?}");
    let l = t.lineas(&Ejemplar { numero: 22, nivel: 13, guardian: true, armonia: Some((1, 13)), ..Ejemplar::default() }, &caballero(), "es", false);
    assert!(tiene(&l, "Daño adicional +200") && tiene(&l, "éxito del ataque +10"), "{l:#?}");
    assert!(l.iter().any(|l| l.negrita && l.tono == Tono::Amarillo), "{l:#?}");
}

/// Ningun objeto, con ninguna combinacion, deja un hueco sin rellenar ni cierra el programa.
#[test]
fn todos_los_objetos_se_describen() {
    let t = Todo::leer();
    let mut mal = vec![];
    // Los numeros sin nombre no son objetos.
    for (grupo, o) in t.1.todos().filter(|(_, o)| !o.nombre("en").is_empty()) {
        for (nivel, todo) in [(0, 0_u8), (7, 0), (15, 255), (63, 255)] {
            let e = Ejemplar {
                grupo,
                numero: o.number,
                nivel,
                durabilidad: 255,
                suerte: todo > 0,
                habilidad: todo > 0,
                opcion: Some((todo & 3, todo & 7)),
                excelentes: todo,
                antiguo: (todo > 0).then_some((1, 2)),
                armonia: (todo > 0).then_some((todo & 15, 15)),
                guardian: todo > 0,
                bono_engarces: Some(todo),
                engarces: vec![todo; 5],
                caduca: todo > 0,
                caducado: todo > 0,
            };
            for idioma in ["es", "en"] {
                let l = t.lineas(&e, &caballero(), idioma, true);
                assert!(l.len() > 1 && !l[1].texto.is_empty(), "{grupo}-{}", o.number);
                // Los sobres con nombre por nivel no tienen nombre en los niveles que no existen.
                if nivel < 15 {
                    mal.extend(l.iter().filter(|l| l.texto.contains('{') || l.texto.contains('@')).map(|l| format!("{grupo}-{} +{nivel}: {}", o.number, l.texto)));
                }
            }
        }
    }
    assert!(mal.is_empty(), "{mal:#?}");
}
