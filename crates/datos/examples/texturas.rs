//! Dice que texturas de los objetos de un mapa no se encuentran: `texturas datos carpeta`.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use mu_datos::Modelo;
use std::path::Path;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = Path::new(&a[0]).join(format!("Object{}", a[1]));
    let mut l: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "glb")).collect();
    l.sort();
    for p in l {
        match Modelo::leer(&p) {
            Ok(m) => {
                for x in m.piezas {
                    let esta = x.textura.as_ref().is_some_and(|t| mu_datos::hallar(&dir.join(t)).is_some());
                    if !esta {
                        println!("{}: malla {} {} {:?}", p.file_name().unwrap().to_string_lossy(), x.numero_malla, x.nombre_textura, x.textura);
                    }
                }
            }
            Err(e) => println!("{e}"),
        }
    }
}
