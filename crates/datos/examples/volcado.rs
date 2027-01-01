//! Escribe el detalle de todos los objetos como la orden `tooltip-snapshot` del cliente original, para comparar los dos archivos:
//! `volcado datos idioma clase,grado,nivel,maestro,fuerza,agilidad,vitalidad,energia,mando,vida,mana salida [tienda]`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use mu_datos::{Detalles, Monstruos, Objetos, detalle::{Consulta, Ejemplar, Portador, Tono, Trato}, habilidades::Habilidades};
use std::{fmt::Write, path::Path};

type Cambio = fn(&mut Ejemplar);

const VARIANTES: [(&str, Cambio); 31] = [
    ("plain", |_| {}),
    ("full", |e| {
        (e.suerte, e.habilidad, e.opcion, e.excelentes) = (true, true, Some((0, 4)), 63);
    }),
    ("ancient", |e| e.antiguo = Some((1, 0))),
    ("ancient bonus 1", |e| e.antiguo = Some((1, 1))),
    ("ancient bonus 2", |e| e.antiguo = Some((1, 2))),
    ("ancient bonus 3", |e| e.antiguo = Some((1, 3))),
    ("harmony", |e| e.armonia = Some((1, 13))),
    ("luck", |e| e.suerte = true),
    ("skill", |e| e.habilidad = true),
    ("option", |e| e.opcion = Some((0, 1))),
    ("option 2", |e| e.opcion = Some((0, 2))),
    ("option 3", |e| e.opcion = Some((0, 3))),
    ("option 4", |e| e.opcion = Some((0, 4))),
    ("option 5", |e| e.opcion = Some((0, 5))),
    ("option 6", |e| e.opcion = Some((0, 6))),
    ("option 7", |e| e.opcion = Some((0, 7))),
    ("option type 1", |e| e.opcion = Some((1, 1))),
    ("option type 2", |e| e.opcion = Some((2, 1))),
    ("option type 3", |e| e.opcion = Some((3, 1))),
    ("option 4 type 2", |e| e.opcion = Some((2, 4))),
    ("option 4 type 3", |e| e.opcion = Some((3, 4))),
    ("excellent", |e| e.excelentes = 1),
    ("excellent 2", |e| e.excelentes = 2),
    ("excellent 3", |e| e.excelentes = 4),
    ("excellent 4", |e| e.excelentes = 8),
    ("excellent 5", |e| e.excelentes = 16),
    ("excellent 6", |e| e.excelentes = 32),
    ("durability 1", |e| e.durabilidad = 1),
    ("durability 0", |e| e.durabilidad = 0),
    ("expired", |e| (e.caduca, e.caducado) = (true, true)),
    ("", |_| {}),
];

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = Path::new(&a[0]);
    let (detalles, objetos, habilidades, monstruos) = (Detalles::cargar(d).unwrap(), Objetos::cargar(d).unwrap(), Habilidades::cargar(d).unwrap(), Monstruos::cargar(d).unwrap());
    let n: Vec<u32> = a[2].split(',').map(|n| n.parse().unwrap()).collect();
    let de = Portador {
        clase: n[0] as usize,
        grado: n[1] as u8,
        nivel: n[2],
        maestro: n[3],
        atributos: [n[4], n[5], n[6], n[7], n[8]],
        vida: n[9],
        mana: n[10],
        puesto: vec![],
        caballo: None,
    };
    let idioma = a[1].as_str();
    let monstruo = |n| monstruos.de(n).map(|m| m.nombre(idioma).to_owned());
    let c = Consulta { objetos: &objetos, habilidades: &habilidades, monstruo: &monstruo, idioma, de: &de, puesto: true };
    let mut todos: Vec<_> = objetos.todos().filter(|(_, o)| !o.nombre("en").is_empty()).collect();
    todos.sort_by_key(|(g, o)| (*g, o.number));
    let mut s = String::new();
    for (grupo, o) in todos {
        for (nombre, cambio) in VARIANTES.iter().filter(|v| !v.0.is_empty()) {
            for nivel in 0..16 {
                let mut e = Ejemplar { grupo, numero: o.number, nivel, durabilidad: o.durability.min(255) as u8, ..Ejemplar::default() };
                cambio(&mut e);
                writeln!(s, "{grupo}/{} {nombre} +{nivel}", o.number).unwrap();
                // Las mascotas del senor oscuro tienen su propio cuadro.
                let mut lineas = if o.es("darkLordPet") { vec![] } else { detalles.lineas(&e, c) };
                // Con una tienda abierta, delante va el precio de venta.
                if a.get(4).is_some_and(|x| x == "tienda") && !o.es("darkLordPet") && Detalles::se_vende(&e, o) {
                    let sitio = lineas.iter().position(|l| !l.texto.is_empty()).unwrap_or_default();
                    lineas.splice(sitio..sitio, detalles.lineas_de_precio(&e, o, Trato::Vender, c));
                }
                for l in lineas {
                    if l.texto.is_empty() && l.tono == Tono::Blanco {
                        s.push_str("  <blank>\n");
                    } else {
                        writeln!(s, "  {}{} {}", l.tono.numero(), if l.negrita { " bold" } else { "" }, l.texto).unwrap();
                    }
                }
            }
        }
    }
    std::fs::write(&a[3], s).unwrap();
}
