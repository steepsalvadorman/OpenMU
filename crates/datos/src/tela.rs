//! Las telas que se mueven solas, como las capas y las melenas (`CPhysicsCloth`): una red de puntos unidos por hilos, con
//! la primera fila cosida a un hueso, que cae, la empuja el viento y rodea unas bolas puestas en el cuerpo.

use glam::{Quat, Vec3};

/// Cuanto tira el aire de ella.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Goma {
    #[default]
    Nada,
    Mucha,
    /// Con sus propias rachas, entre un minimo y cuantos mas.
    Rachas(u32, u32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tejido {
    /// Cada cara con su imagen.
    Opaco,
    #[default]
    Recortado,
    Luz,
}

/// Lo que no cambia de una tela. Los lugares son los de un cuerpo de pie: a lo ancho, hacia atras y hacia arriba.
#[derive(Clone, Debug, PartialEq)]
pub struct Corte {
    pub hueso: usize,
    pub lugar: [f32; 3],
    /// Cuantos puntos a lo ancho y a lo alto.
    pub puntos: [usize; 2],
    pub medida: [f32; 2],
    /// La de delante y la de detras.
    pub imagenes: [&'static str; 2],
    pub tejido: Tejido,
    pub goma: Goma,
    pub curva: bool,
    pub pegada: bool,
    /// Mas estrecha por arriba.
    pub hombros: bool,
    pub cilindro: bool,
    pub pesada: bool,
    /// Hacia que lado la aparta el viento.
    pub ladea: f32,
    /// Si brilla: cada punto lleva un resplandor.
    pub brilla: bool,
    /// Centro, radio y hueso de cada bola que no atraviesa.
    pub bolas: Vec<([f32; 3], f32, usize)>,
}

impl Default for Corte {
    fn default() -> Self {
        Self {
            hueso: 19,
            lugar: [0.0; 3],
            puntos: [10, 10],
            medida: [100.0; 2],
            imagenes: [""; 2],
            tejido: Tejido::default(),
            goma: Goma::default(),
            curva: false,
            pegada: false,
            hombros: false,
            cilindro: false,
            pesada: false,
            ladea: 0.0,
            brilla: false,
            bolas: vec![],
        }
    }
}

/// Lo que hay alrededor en un paso.
pub struct Aire<'a> {
    /// Cuanto dura, en fotogramas de los de antes.
    pub paso: f32,
    pub viento: f32,
    /// Milesimas de segundo.
    pub reloj: f32,
    /// Hacia donde mira quien la lleva, en grados.
    pub giro: f32,
    /// Donde queda un punto de un hueso.
    pub hueso: &'a dyn Fn(usize, Vec3) -> Option<Vec3>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Punto {
    pos: Vec3,
    rapidez: Vec3,
    fuerza: Vec3,
    /// Lo que hay que moverlo de una vez, y cuantos lo piden.
    empuje: Vec3,
    piden: u32,
    cosido: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Hilo {
    a: usize,
    b: usize,
    corto: f32,
    largo: f32,
    muelle: bool,
    suelto: bool,
    firme: bool,
}

#[derive(Clone, Debug)]
pub struct Tela {
    puntos: Vec<Punto>,
    hilos: Vec<Hilo>,
    semilla: u32,
}

const ESTRECHA: f32 = 0.6;
const PASO: f32 = 0.005;
const VECES: usize = 5;
const MASA: f32 = 0.0025;
const PESO: f32 = 9.8 * MASA;

/// De los ejes de un cuerpo de pie a los de un hueso.
fn del_hueso(p: Vec3) -> Vec3 {
    Vec3::new(p.z, -p.y, p.x)
}

/// Lo que se adelanta el borde de una tela curva.
fn comba(i: usize, n: usize) -> f32 {
    let m = 2.0 * (i as f32 / (n - 1) as f32 - 0.5).abs();
    10.0 * m * m
}

impl Punto {
    fn recolocar(&mut self) {
        if self.cosido {
            self.empuje = Vec3::ZERO;
        } else if self.piden > 0 {
            self.pos += self.empuje / self.piden as f32;
            self.empuje = Vec3::ZERO;
            self.piden = 0;
        }
    }
}

impl Tela {
    /// Cuelga recta desde su hueso. `None` si quien la lleva aun no tiene huesos.
    pub fn nueva(c: &Corte, aire: &Aire) -> Option<Self> {
        let [ancho, alto] = c.puntos;
        if ancho < 2 || alto < 2 {
            return None;
        }
        let origen = (aire.hueso)(c.hueso, Vec3::ZERO)?;
        let escala = (aire.hueso)(c.hueso, Vec3::X)?.distance(origen);
        let giro = Quat::from_rotation_z(aire.giro.to_radians());
        let mut puntos = Vec::with_capacity(ancho * alto);
        for j in 0..alto {
            let baja = j as f32 / (alto - 1) as f32;
            let w = c.medida[0] * if c.hombros { ESTRECHA + (1.0 - ESTRECHA) * baja } else { 1.0 };
            for i in 0..ancho {
                let k = i as f32 / (ancho - 1) as f32;
                let mut p = if c.cilindro {
                    Vec3::new(w * k, (k * std::f32::consts::PI).sin() * 100.0 - 30.0, c.medida[1] * baja)
                } else {
                    Vec3::new(w * (k - 0.5), 20.0, -c.medida[1] * baja)
                };
                if c.pegada {
                    p.y = 0.0;
                } else if c.curva {
                    p.y -= comba(i, ancho);
                }
                puntos.push(Punto { pos: origen + giro * p * escala, ..Punto::default() });
            }
        }
        let mut t = Self { hilos: vec![], semilla: (origen.x * 7.0 + origen.y) as u32, puntos };
        let elastica = c.goma == Goma::Mucha;
        for j in 0..alto {
            for i in 0..ancho {
                let a = ancho * j + i;
                if j < alto - 1 {
                    t.atar(Hilo { a, b: a + ancho, muelle: true, firme: !elastica, ..Hilo::default() });
                }
                if i < ancho - 1 {
                    t.atar(Hilo { a, b: a + 1, muelle: true, suelto: true, ..Hilo::default() });
                    if j < alto - 1 {
                        t.atar(Hilo { a, b: a + 1 + ancho, suelto: !elastica, ..Hilo::default() });
                    }
                    if j > 1 {
                        t.atar(Hilo { a, b: a + 1 - ancho, suelto: !elastica, ..Hilo::default() });
                    }
                }
            }
        }
        t.coser(c, aire)?;
        Some(t)
    }

    /// Un hilo tan largo como lo que separa ahora sus puntas.
    fn atar(&mut self, mut h: Hilo) {
        if let (Some(a), Some(b)) = (self.puntos.get(h.a), self.puntos.get(h.b)) {
            h.largo = a.pos.distance(b.pos);
            h.corto = h.largo * 0.8;
            self.hilos.push(h);
        }
    }

    /// La primera fila sigue a su hueso.
    fn coser(&mut self, c: &Corte, aire: &Aire) -> Option<()> {
        let [ancho, _] = c.puntos;
        let w = c.medida[0] * if c.hombros { ESTRECHA } else { 1.0 };
        let [x, y, z] = c.lugar;
        for (i, p) in self.puntos.iter_mut().take(ancho).enumerate() {
            let k = i as f32 / (ancho - 1) as f32;
            let mut v = Vec3::new(w * (k - 0.5) + x, if c.cilindro { (k * std::f32::consts::PI).sin() * 130.0 - 110.0 } else { y }, z);
            if c.curva {
                v.y -= comba(i, ancho);
            }
            p.pos = (aire.hueso)(c.hueso, del_hueso(v))?;
            p.cosido = true;
        }
        Some(())
    }

    fn azar(&mut self, n: u32) -> u32 {
        self.semilla = self.semilla.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.semilla >> 8) % n.max(1)
    }

    /// Un fotograma. `None` si se ha estirado tanto que hay que volver a colgarla, como al cambiar de sitio.
    pub fn mover(&mut self, c: &Corte, aire: &Aire) -> Option<()> {
        for _ in 0..VECES {
            self.paso(c, aire)?;
        }
        Some(())
    }

    fn paso(&mut self, c: &Corte, aire: &Aire) -> Option<()> {
        let [ancho, _] = c.puntos;
        let viento = if c.cilindro {
            (self.azar(10) + 25) as f32 / 50.0
        } else if let Goma::Rachas(de, cuantos) = c.goma {
            (self.azar(cuantos) + de) as f32 / 100.0
        } else {
            aire.viento
        } * aire.paso;
        let rumbo = (180.0 + aire.giro).to_radians();
        let sopla = Vec3::new(viento * rumbo.sin(), -viento * rumbo.cos(), 0.0);

        // El viento no da a todos por igual: un punto que va saltando recibe mas, y los de al lado algo.
        let fuerte = (aire.reloj / 400.0) as usize * 101 % self.puntos.len().max(1);
        for (i, p) in self.puntos.iter_mut().enumerate() {
            if p.cosido {
                p.fuerza = Vec3::ZERO;
                continue;
            }
            let lejos = (fuerte % ancho).abs_diff(i % ancho) + (fuerte / ancho).abs_diff(i / ancho);
            let da = match 5_usize.saturating_sub(lejos).min(4) {
                0 => 0.0,
                n => n as f32 + 2.0,
            };
            p.fuerza = da * sopla - p.rapidez * 0.01;
            p.fuerza.z += match c.goma {
                Goma::Nada => 0.0,
                Goma::Mucha => da * (viento + 0.1) * aire.paso,
                Goma::Rachas(..) => da * viento * aire.paso,
            };
            p.fuerza.x -= da * viento * c.ladea * aire.paso;
            p.fuerza.z -= PESO * if c.pesada { 180.0 } else { 100.0 } * aire.paso;
        }
        let tira = aire.paso * if c.goma == Goma::Mucha { 3.0 } else { 1.0 };
        for h in self.hilos.iter().filter(|h| h.muelle) {
            let Ok([a, b]) = self.puntos.get_disjoint_mut([h.a, h.b]) else { continue };
            let d = a.pos - b.pos;
            let l = d.length().max(0.001);
            if l > h.largo + 0.01 {
                let f = d * ((l - h.largo) / l * tira);
                a.fuerza -= f;
                b.fuerza += f;
            }
        }
        self.coser(c, aire)?;
        for p in self.puntos.iter_mut().filter(|p| !p.cosido) {
            p.rapidez += p.fuerza * (PASO / MASA);
            p.pos += p.rapidez * PASO;
        }

        // Fuera de las bolas.
        for (centro, radio, hueso) in &c.bolas {
            let centro = (aire.hueso)(*hueso, del_hueso(Vec3::from(*centro)))?;
            for p in &mut self.puntos {
                let (mut d, mut l) = (p.pos - centro, p.pos.distance(centro));
                if l < 0.01 {
                    (d, l) = (Vec3::X * 0.01, 0.01);
                }
                if l < *radio {
                    p.empuje += d * ((radio - l) / l);
                    p.piden += 1;
                }
            }
        }
        if !c.bolas.is_empty() {
            self.puntos.iter_mut().for_each(Punto::recolocar);
        }
        // Y que no se estire.
        for h in self.hilos.iter().filter(|h| h.suelto) {
            let Ok([a, b]) = self.puntos.get_disjoint_mut([h.a, h.b]) else { continue };
            let d = a.pos - b.pos;
            let l = d.length().max(0.001);
            let m = d * ((l - h.largo) * 0.5 / l);
            a.empuje -= m;
            b.empuje += m;
            a.piden += 1;
            b.piden += 1;
        }
        self.puntos.iter_mut().for_each(Punto::recolocar);
        for h in self.hilos.iter().filter(|h| h.firme) {
            let Ok([a, b]) = self.puntos.get_disjoint_mut([h.a, h.b]) else { continue };
            let d = b.pos - a.pos;
            let l = d.length().max(0.001);
            if l > h.largo * 20.0 || !l.is_finite() {
                return None;
            }
            let quiere = l.clamp(h.corto.min(h.largo), h.largo);
            b.pos -= d * ((l - quiere) / l);
        }
        Some(())
    }

    /// Donde esta cada punto, fila a fila.
    pub fn sitios(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.puntos.iter().map(|p| p.pos)
    }
}

/// El viento que sopla para todas, que va cambiando poco a poco.
pub fn soplar(viento: f32, azar: f32, paso: f32) -> f32 {
    (viento + (azar - 0.5) * 0.2 * paso).clamp(-0.2, 1.0)
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::indexing_slicing)]
mod pruebas {
    use super::*;

    fn capa() -> Corte {
        Corte { lugar: [0.0, 8.0, 10.0], medida: [180.0, 180.0], curva: true, hombros: true, bolas: vec![([0.0, -10.0, 0.0], 25.0, 17)], ..Corte::default() }
    }

    /// Un cuerpo de pie: el eje x del hueso va hacia arriba.
    fn hueso(_: usize, p: Vec3) -> Option<Vec3> {
        Some(Vec3::new(p.z, -p.y, p.x + 150.0))
    }

    #[test]
    fn cuelga_y_se_para() {
        let c = capa();
        let aire = Aire { paso: 1.0, viento: 0.3, reloj: 0.0, giro: 0.0, hueso: &hueso };
        let mut t = Tela::nueva(&c, &aire).expect("tiene huesos");
        for n in 0..500 {
            t.mover(&c, &Aire { reloj: n as f32 * 40.0, ..aire }).expect("no se rompe");
        }
        let p: Vec<Vec3> = t.sitios().collect();
        let (arriba, abajo) = (p[5], p[95]);
        assert!(p.iter().all(|p| p.is_finite()));
        assert!(arriba.z - abajo.z > 120.0 && arriba.distance(abajo) < 200.0, "{arriba} {abajo}");
    }

    #[test]
    fn se_rompe_si_su_dueno_salta_lejos() {
        let c = capa();
        let aire = Aire { paso: 1.0, viento: 0.0, reloj: 0.0, giro: 0.0, hueso: &hueso };
        let mut t = Tela::nueva(&c, &aire).expect("tiene huesos");
        let lejos = |h: usize, p: Vec3| hueso(h, p).map(|p| p + Vec3::X * 9000.0);
        assert!(t.mover(&c, &Aire { hueso: &lejos, ..aire }).is_none());
    }
}
