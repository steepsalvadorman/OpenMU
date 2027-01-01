//! Sigue a una particula: `vida tipo sub [fotogramas]`.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use mu_datos::guiones::{Dibujo, Juego, guiones};

#[derive(Default)]
struct Ver(Vec<Dibujo>);

impl Juego for Ver {
    fn paso(&self) -> f32 {
        1.0
    }
    fn dibujo(&mut self, d: Dibujo) {
        self.0.push(d);
    }
}

fn main() {
    let a: Vec<i32> = std::env::args().skip(1).map(|a| a.parse().unwrap()).collect();
    let (g, mut ver) = (guiones(), Ver::default());
    let (mut m, mut p) = (g.memoria(), vec![0.0; g.tamano_particula]);
    m.globales[g.globales.paso] = 1.0;
    let mut dueno = vec![1.0; g.tamano_objeto];
    let [crear, mover, pintar] = g.particula(a[0]);
    crear.unwrap().correr(&mut ver, &mut m, &mut p, Some(&mut dueno), &[1000.0, 1000.0, 100.0, 0.0, 0.0, 0.0, 0.1, 0.1, 0.1, a[1] as f32, 1.0, 0.0]);
    for i in 0..a.get(2).copied().unwrap_or(30) {
        mover.unwrap().correr(&mut ver, &mut m, &mut p, Some(&mut dueno), &[]);
        pintar.unwrap().correr(&mut ver, &mut m, &mut p, Some(&mut dueno), &[0.0, 64.0, 64.0]);
        println!("{i}: vive {} vida {} {:?}", p[g.de_particula.vive], p[g.de_particula.vida], ver.0.pop());
    }
}
