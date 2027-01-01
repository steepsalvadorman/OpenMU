//! Los objetos de un mapa alrededor de una casilla: `cerca carpeta x y radio`.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

fn main() {
    let a: Vec<u16> = std::env::args().skip(1).map(|a| a.parse().unwrap()).collect();
    let m = mu_datos::Mapa::cargar(std::path::Path::new("../MuMain/src/bin/Data"), a[0], 160).unwrap();
    for o in &m.objetos {
        let [x, y, z] = o.pos.map(|v| v / 100.0);
        let d = (x - f32::from(a[1])).hypot(y - f32::from(a[2]));
        if d <= f32::from(a[3]) {
            println!("tipo {:3} en {x:.1} {y:.1} alto {z:.1} a {d:.1}, escala {}, giro {:?}", o.tipo, o.escala, o.angulo);
        }
    }
}
