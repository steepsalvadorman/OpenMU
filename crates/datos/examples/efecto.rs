//! Sigue la vida de un efecto con modelo propio: `cargo run -p mu-datos --example efecto -- TIPO [VARIANTE]`.
#![allow(clippy::expect_used, clippy::print_stdout, clippy::indexing_slicing)]
use mu_datos::guiones::{Brillo, Calca, De, Juego, Nace, NaceEfecto, NaceEstela, Pasada, guiones};

struct Oido;

impl Juego for Oido {
    fn paso(&self) -> f32 {
        1.0
    }
    fn claves(&self, _: i32) -> f32 {
        10.0
    }
    fn particula(&mut self, p: Nace) {
        println!("    particula {} {} {:?}", p.tipo, p.sub, p.pos);
    }
    fn estela(&mut self, p: NaceEstela) {
        println!("    junta {} {}", p.tipo, p.sub);
    }
    fn efecto(&mut self, p: NaceEfecto) {
        println!("    efecto {p:?}");
    }
    fn brillo(&mut self, p: Brillo) {
        println!("    brillo {p:?}");
    }
    fn calca(&mut self, p: Calca) {
        println!("    calca {p:?}");
    }
    fn pasada(&mut self, p: Pasada) {
        println!("    {p:?}");
    }
}

fn main() {
    let n: Vec<i32> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let (g, tipo, sub) = (guiones(), n[0], n.get(1).copied().unwrap_or(0));
    let (o, mut m, mut yo, mut dueno) = (g.de_objeto, g.memoria(), vec![0.0; g.tamano_objeto], g.objeto_nuevo());
    println!("modelo {:?}", g.modelo(tipo));
    (yo[o.vive], yo[o.tipo], yo[o.se_ve]) = (1.0, tipo as f32, 1.0);
    m.globales[g.globales.paso] = 1.0;
    let e = NaceEfecto { tipo, sub, pos: [1000.0, 1000.0, 100.0], angulo: [0.0; 3], luz: [1.0; 3], escala: 0.0, de: De::Yo, clave: -1.0, indice: 0, clase: 0, blanco: -1 };
    let [crear, mover, ver, pintar] = g.efecto(tipo).expect("no hay");
    let mut juego = Oido;
    crear.expect("nace").correr(&mut juego, &mut m, &mut yo, Some(&mut dueno), &e.entrada());
    for i in 0..n.get(2).copied().unwrap_or(200) {
        println!("{i}: vida {} pos {:?} escala {} alfa {} luz {:?} brillo {} accion {} cuadro {}", yo[o.vida], &yo[o.pos..o.pos + 3], yo[o.escala], yo[o.alfa], &yo[o.luz..o.luz + 3], yo[o.brillo], yo[o.accion], yo[o.fotograma]);
        for p in [pintar, mover, ver].into_iter().flatten() {
            p.correr(&mut juego, &mut m, &mut yo, Some(&mut dueno), &[]);
        }
        if yo[o.vive] == 0.0 {
            break;
        }
    }
}
