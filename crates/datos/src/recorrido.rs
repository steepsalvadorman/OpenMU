//! El paseo de la camara por la escena de la entrada (`CWScript<n>.cws` y `CCameraMove`).

use crate::archivo::{Error, f32_en, leer};
use std::path::Path;

/// Los archivos del original llevan diez puntos.
const LIMITE: u64 = 1 << 16;
const FIRMA: &[u8] = b"CWS\0";
/// A esta distancia de un punto la camara empieza a torcer hacia el siguiente.
const CURVA: f32 = 300.0;
/// Los puntos se hicieron para una version anterior del mapa: el original los corrige.
const CORRIGE: [f32; 2] = [-300.0, 650.0];
/// El original gira un paso en cada imagen que dibuja, y no en cada fotograma de los 25 de antes: lo de una pantalla de 60.
const GIROS: f32 = 60.0 / 25.0;
/// Lo que se aleja hacia un lado, siempre el mismo, por cada nivel.
const APARTE: f32 = 110.0 * std::f32::consts::FRAC_1_SQRT_2;
/// La altura de la camara, ya corregida.
pub const ALTURA: f32 = 650.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Punto {
    lugar: [f32; 2],
    /// Unidades por fotograma del original.
    rapidez: f32,
    /// Cuanto se aleja la camara.
    nivel: f32,
}

/// Por donde va la camara. Da vueltas sin parar.
#[derive(Debug)]
pub struct Recorrido {
    puntos: Vec<Punto>,
    meta: usize,
    /// Por donde iria en linea recta de punto a punto: dice cuando se llega a cada uno.
    recto: [f32; 2],
    /// Donde esta, que ademas redondea las esquinas.
    lugar: [f32; 2],
    nivel: f32,
    angulo: f32,
    /// Hacia donde esta girando.
    hacia: f32,
}

fn resta(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    let ([ax, ay], [bx, by]) = (a, b);
    [ax - bx, ay - by]
}

fn largo([x, y]: [f32; 2]) -> f32 {
    x.hypot(y)
}

fn suma([ax, ay]: [f32; 2], [bx, by]: [f32; 2], cuanto: f32) -> [f32; 2] {
    [ax + bx * cuanto, ay + by * cuanto]
}

fn unidad([x, y]: [f32; 2]) -> [f32; 2] {
    let l = x.hypot(y);
    if l <= f32::EPSILON { [0.0; 2] } else { [x / l, y / l] }
}

/// El angulo de una direccion, como el `Angle[2]` de la camara: con 0 mira hacia +y.
fn angulo([x, y]: [f32; 2]) -> f32 {
    if x.abs() < f32::EPSILON && y.abs() < f32::EPSILON { 0.0 } else { x.atan2(y).to_degrees().rem_euclid(360.0) }
}

impl Recorrido {
    pub fn cargar(ruta: &Path) -> Result<Self, Error> {
        let d = leer(ruta, LIMITE)?;
        let corto = || Error::corrupto(ruta, "incompleto");
        let cuerpo = d.strip_prefix(FIRMA).ok_or_else(|| Error::corrupto(ruta, "no es un recorrido"))?;
        let (cuantos, cuerpo) = cuerpo.split_first_chunk::<4>().ok_or_else(corto)?;
        let n = usize::try_from(u32::from_le_bytes(*cuantos)).unwrap_or(usize::MAX);
        let puntos: Vec<Punto> = cuerpo
            .as_chunks::<28>()
            .0
            .iter()
            .take(n)
            .filter_map(|r| Some(Punto { lugar: [f32_en(r, 4)?, f32_en(r, 8)?], rapidez: f32_en(r, 20)?, nivel: f32_en(r, 24)? }))
            .filter(|p| p.lugar.iter().all(|c| c.abs() < 1e6) && p.rapidez.is_finite() && p.nivel.is_finite())
            .collect();
        if puntos.len() != n {
            return Err(corto());
        }
        Self::nuevo(puntos).ok_or_else(|| Error::corrupto(ruta, "sin puntos"))
    }

    fn nuevo(puntos: Vec<Punto>) -> Option<Self> {
        let (primero, ultimo) = (puntos.first()?, puntos.last()?);
        // El original empieza en el ultimo punto, camino del primero.
        let angulo = angulo(resta(primero.lugar, ultimo.lugar));
        let (lugar, nivel) = (suma(ultimo.lugar, CORRIGE, 1.0), ultimo.nivel);
        (puntos.len() > 1).then_some(Self { meta: 0, recto: lugar, lugar, nivel, angulo, hacia: angulo, puntos })
    }

    fn punto(&self, i: usize) -> Punto {
        self.puntos.get(i % self.puntos.len()).copied().unwrap_or(Punto { lugar: self.recto, rapidez: 0.0, nivel: self.nivel })
    }

    /// Avanza tantos fotogramas del original.
    pub fn avanzar(&mut self, paso: f32) {
        let n = self.puntos.len();
        // Como mucho una vuelta entera, por si todos los puntos estan juntos.
        for _ in 0..n {
            let (meta, origen) = (self.punto(self.meta), self.punto(self.meta + n - 1));
            let (falta, lleva) = (resta(meta.lugar, self.recto), resta(self.recto, origen.lugar));
            let (lejos, hecho) = (largo(falta), largo(lleva));
            let rapidez = (meta.rapidez * paso).clamp(0.0, 100.0);
            if lejos <= rapidez {
                self.meta = (self.meta + 1) % n;
                continue;
            }
            let recta = unidad(falta);
            let mezclar = |otra: [f32; 2], cerca: f32| {
                let parte = cerca / CURVA * 0.5 + 0.5;
                unidad(suma(otra.map(|c| c * (1.0 - parte)), recta, parte))
            };
            let curva = if lejos <= CURVA {
                mezclar(unidad(resta(self.punto(self.meta + 1).lugar, meta.lugar)), lejos)
            } else if hecho <= CURVA {
                mezclar(unidad(resta(origen.lugar, self.punto(self.meta + n - 2).lugar)), hecho)
            } else {
                recta
            };
            if lejos > 5.0 && hecho > 5.0 {
                self.hacia = angulo(curva);
            }
            let gira = (self.hacia - self.angulo + 180.0).rem_euclid(360.0) - 180.0;
            self.angulo = (self.angulo + gira.signum() * (gira.abs() / 30.0).min(1.0) * GIROS * paso).rem_euclid(360.0);
            self.recto = suma(self.recto, recta, rapidez);
            self.lugar = suma(self.lugar, curva, rapidez);
            if lejos + hecho > f32::EPSILON {
                self.nivel = (origen.nivel * lejos + meta.nivel * hecho) / (lejos + hecho);
            }
            return;
        }
    }

    /// Donde esta la camara, en unidades del MU.
    pub fn lugar(&self) -> [f32; 2] {
        suma(suma(self.lugar, CORRIGE, 1.0), [APARTE, -APARTE], self.nivel)
    }

    pub fn angulo(&self) -> f32 {
        self.angulo
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cuadrado() -> Option<Recorrido> {
        let p = |x, y| Punto { lugar: [x, y], rapidez: 20.0, nivel: 8.0 };
        Recorrido::nuevo(vec![p(0.0, 0.0), p(2000.0, 0.0), p(2000.0, 2000.0), p(0.0, 2000.0)])
    }

    #[test]
    fn da_vueltas_sin_perderse() -> Result<(), &'static str> {
        let mut r = cuadrado().ok_or("sin puntos")?;
        let mut metas = vec![];
        for _ in 0..2000 {
            r.avanzar(1.0);
            if metas.last() != Some(&r.meta) {
                metas.push(r.meta);
            }
            let [x, y] = r.recto;
            assert!((-400.0..=2100.0).contains(&x) && (-100.0..=2800.0).contains(&y), "{x} {y}");
        }
        assert_eq!(metas.get(..6), Some([0, 1, 2, 3, 0, 1].as_slice()));
        Ok(())
    }

    #[test]
    fn el_giro_es_suave() -> Result<(), &'static str> {
        let mut r = cuadrado().ok_or("sin puntos")?;
        for _ in 0..1000 {
            let antes = r.angulo();
            r.avanzar(0.5);
            let gira = (r.angulo() - antes + 180.0).rem_euclid(360.0) - 180.0;
            assert!(gira.abs() <= 0.501 * GIROS, "{gira}");
        }
        Ok(())
    }
}
