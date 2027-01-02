//! Sigue una habilidad: `habilidad NUMERO ACCION CUADRO ARMA_DERECHA ARMA_IZQUIERDA [suelta]`, con armas como 4:17 o -1.
#![allow(clippy::expect_used, clippy::print_stdout, clippy::indexing_slicing, clippy::unwrap_used)]
use mu_datos::guiones::{De, Juego, Nace, NaceEfecto, NaceEstela, guiones};

struct Oido;

impl Juego for Oido {
    fn paso(&self) -> f32 {
        1.0
    }
    fn particula(&mut self, p: Nace) {
        println!("    particula {} {} {:?}", p.tipo, p.sub, p.de);
    }
    fn estela(&mut self, p: NaceEstela) {
        println!("    junta {} {} {:?}", p.tipo, p.sub, p.de);
    }
    fn efecto(&mut self, p: NaceEfecto) {
        println!("    efecto {} {} {:?} giro {:?}", p.tipo, p.sub, p.de, p.angulo);
    }
    fn accion(&mut self, n: i32, de: De) {
        println!("    accion {n} {de:?}");
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (g, n) = (guiones(), a[0].parse().unwrap());
    let arma = |s: &str| s.split_once(':').map_or(-1, |(g_, n)| g.tipos.objeto + g_.parse::<i32>().unwrap() * 512 + n.parse::<i32>().unwrap()) as f32;
    let (o, q, mut m) = (g.de_objeto, g.de_persona, g.memoria());
    let (mut yo, mut otro) = (g.objeto_nuevo(), g.objeto_nuevo());
    (yo[o.tipo], yo[o.accion], yo[o.fotograma]) = (g.tipos.jugador as f32, a[1].parse().unwrap(), a[2].parse().unwrap());
    m.persona = vec![0.0; g.tamano_persona];
    m.globales[g.globales.paso] = 1.0;
    let suelta = a.len() > 5;
    for (i, v) in [(q.ultimo, -1.0), (q.exito, 1.0), (q.herido, 1.0), (q.blanco, if suelta { -1.0 } else { 1.0 }), (q.arma, arma(&a[3])), (q.arma + 1, arma(&a[4])), (q.montura, -1.0), (q.alas, -1.0), (q.clase, 2.0), (q.arco, 1.0)] {
        m.persona[i] = v;
    }
    let p = g.habilidad(n).expect("no hay");
    println!("paquete");
    if suelta {
        m.persona[q.ataque] = 1.0;
    }
    if let Some(p) = p[usize::from(suelta)] {
        p.correr(&mut Oido, &mut m, &mut yo, (!suelta).then_some(&mut otro), &[]);
    }
    while m.persona[q.ataque] >= 1.0 {
        m.globales[g.globales.limite] = 15.0;
        println!("fotograma {}", m.persona[q.ataque]);
        if let Some(p) = p[2] {
            p.correr(&mut Oido, &mut m, &mut yo, (!suelta).then_some(&mut otro), &[]);
        }
        m.persona[q.ataque] += 1.0;
        if m.persona[q.ataque] >= m.globales[g.globales.limite] {
            println!("golpe");
            if let Some(p) = p[3] {
                p.correr(&mut Oido, &mut m, &mut yo, (!suelta).then_some(&mut otro), &[]);
            }
            break;
        }
    }
}
