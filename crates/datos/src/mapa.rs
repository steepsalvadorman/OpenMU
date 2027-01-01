//! El terreno y los objetos de un mapa, y el camino entre dos casillas.

use crate::archivo::{Error, f32_en, i16_en, leer};
use std::path::Path;

pub const LADO: usize = 256;
const CASILLAS: usize = LADO * LADO;
/// Unidades del MU por casilla.
pub const CASILLA: f32 = 100.0;

pub const ZONA_SEGURA: u8 = 0x01;
pub const NO_PASAR: u8 = 0x04;
pub const SIN_SUELO: u8 = 0x08;
/// La casilla no usa el mapa de alturas, sino [`ALTURA_ESPECIAL`].
pub const CON_ALTURA: u8 = 0x40;
pub const ALTURA_ESPECIAL: f32 = 1200.0;

/// La textura de capa que significa "ninguna".
pub const SIN_TEXTURA: u8 = 255;

/// Ningun archivo de terreno original se acerca a esto.
const LIMITE: u64 = 8 << 20;

/// Un objeto colocado en el mapa, en unidades y ejes del MU (Z hacia arriba) y grados.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Objeto {
    pub tipo: u8,
    pub pos: [f32; 3],
    pub angulo: [f32; 3],
    /// Negativa si el objeto esta reflejado.
    pub escala: f32,
}

/// Un mapa de 256 x 256 casillas. Todas las listas por casilla tienen exactamente ese tamano.
#[derive(Debug)]
pub struct Mapa {
    alturas: Vec<f32>,
    capa1: Vec<u8>,
    capa2: Vec<u8>,
    mezcla: Vec<u8>,
    luz: Vec<[u8; 3]>,
    atributos: Vec<u8>,
    pub objetos: Vec<Objeto>,
    /// Lo que faltaba o se descarto sin impedir la carga.
    pub avisos: Vec<String>,
}

/// El cifrado XOR de los archivos `.map`, `.att` y `.obj`.
fn descifrar(datos: &mut [u8]) {
    const CLAVE: [u8; 16] =
        [0xD1, 0x73, 0x52, 0xF6, 0xD2, 0x9A, 0xCB, 0x27, 0x3E, 0xAF, 0x59, 0x31, 0x37, 0xB3, 0xE7, 0xA2];
    let mut k = 0x5E_u8;
    for (b, clave) in datos.iter_mut().zip(CLAVE.iter().cycle()) {
        let cifrado = *b;
        *b = (cifrado ^ clave).wrapping_sub(k);
        k = cifrado.wrapping_add(0x3D);
    }
}

/// Los ejes caen siempre dentro del mapa, como en el original.
fn indice(x: usize, y: usize) -> usize {
    (y & (LADO - 1)) * LADO + (x & (LADO - 1))
}

fn leer_map(ruta: &Path) -> Result<[Vec<u8>; 3], Error> {
    let mut d = leer(ruta, LIMITE)?;
    if d.starts_with(b"MAP\x01") {
        return Err(Error::corrupto(ruta, "usa el cifrado de temporadas posteriores, que no esta soportado"));
    }
    descifrar(&mut d);
    let mut capas = d.get(2..2 + 3 * CASILLAS).ok_or_else(|| Error::corrupto(ruta, "incompleto"))?.chunks(CASILLAS);
    let mut capa = || capas.next().map(<[u8]>::to_vec).ok_or_else(|| Error::corrupto(ruta, "incompleto"));
    Ok([capa()?, capa()?, capa()?])
}

fn leer_att(ruta: &Path) -> Result<Vec<u8>, Error> {
    let mut d = leer(ruta, LIMITE)?;
    if d.starts_with(b"ATT\x01") {
        return Err(Error::corrupto(ruta, "usa el cifrado de temporadas posteriores, que no esta soportado"));
    }
    descifrar(&mut d);
    for (b, clave) in d.iter_mut().zip([0xFC, 0xCF, 0xAB].iter().cycle()) {
        *b ^= clave;
    }
    let cuerpo = d.get(4..).unwrap_or_default();
    match cuerpo.len() {
        CASILLAS => Ok(cuerpo.to_vec()),
        // Dos bytes por casilla; el cliente solo usa el primero.
        l if l == 2 * CASILLAS => Ok(cuerpo.iter().step_by(2).copied().collect()),
        l => Err(Error::corrupto(ruta, format!("tamano desconocido: {l}"))),
    }
}

/// Alturas de 8 bits (con paleta) o de 24 bits, segun el tamano del archivo.
fn leer_alturas(ruta: &Path) -> Result<Vec<f32>, Error> {
    const MINIMA_24: f32 = -500.0;
    let d = leer(ruta, LIMITE)?;
    let corto = || Error::corrupto(ruta, "incompleto");
    if d.len() > 4 + 1080 + CASILLAS {
        let p = d.get(4 + 54..4 + 54 + 3 * CASILLAS).ok_or_else(corto)?;
        let (pixeles, _) = p.as_chunks::<3>();
        return Ok(pixeles.iter().map(|&[b, g, r]| u32::from_le_bytes([r, g, b, 0]) as f32 + MINIMA_24).collect());
    }
    let p = d.get(4 + 1080..4 + 1080 + CASILLAS).ok_or_else(corto)?;
    Ok(p.iter().map(|&h| f32::from(h) * 1.5).collect())
}

fn leer_luz(ruta: &Path) -> Result<Vec<[u8; 3]>, Error> {
    let t = crate::textura::decodificar(ruta)?;
    if t.width() as usize != LADO || t.height() as usize != LADO {
        return Err(Error::corrupto(ruta, "no mide 256x256"));
    }
    // La primera fila de la imagen es la ultima del mapa.
    let punto = |x, y| t.get_pixel_checked(x, t.height() - 1 - y).map_or([255; 3], |p| { let [r, g, b, _] = p.0; [r, g, b] });
    Ok((0..t.height()).flat_map(|y| (0..t.width()).map(move |x| (x, y))).map(|(x, y)| punto(x, y)).collect())
}

fn leer_objetos(ruta: &Path, tipos: u16, avisos: &mut Vec<String>) -> Result<Vec<Objeto>, Error> {
    const TAMANOS: [usize; 6] = [30, 32, 33, 45, 46, 54];
    let mut d = leer(ruta, LIMITE)?;
    descifrar(&mut d);
    let corto = || Error::corrupto(ruta, "incompleto");
    let version = *d.first().ok_or_else(corto)?;
    let tamano = *TAMANOS.get(usize::from(version)).ok_or_else(|| Error::corrupto(ruta, format!("version {version} desconocida")))?;
    let total = i16_en(&d, 2).and_then(|n| usize::try_from(n).ok()).ok_or_else(corto)?;
    let registros = d.get(4..4 + total * tamano).ok_or_else(corto)?;
    let mut descartados = 0;
    let objetos = registros
        .chunks_exact(tamano)
        .filter_map(|r| {
            let tres = |en| Some([f32_en(r, en)?, f32_en(r, en + 4)?, f32_en(r, en + 8)?]);
            let objeto = (|| {
                let tipo = i16_en(r, 0).filter(|&t| t >= 0 && i32::from(t) < i32::from(tipos))?;
                let escala = f32_en(r, 26).filter(|e| e.abs() <= 1000.0)?;
                let pos = tres(2).filter(|p| p.iter().all(|c| c.abs() < 1e6))?;
                Some(Objeto { tipo: u8::try_from(tipo).ok()?, pos, angulo: tres(14)?, escala })
            })();
            descartados += usize::from(objeto.is_none());
            objeto
        })
        .collect();
    if descartados > 0 {
        avisos.push(format!("{}: {descartados} objetos descartados por tipo o medidas", ruta.display()));
    }
    Ok(objetos)
}

/// Si el archivo falta, deja el valor indicado y un aviso. Un archivo corrupto sigue siendo un error.
fn o_aviso<T>(r: Result<T, Error>, defecto: impl FnOnce() -> T, avisos: &mut Vec<String>) -> Result<T, Error> {
    match r {
        Err(e @ Error::Falta(_)) => {
            avisos.push(e.to_string());
            Ok(defecto())
        }
        r => r,
    }
}

impl Mapa {
    /// Carga la carpeta `World<n>`. `tipos` es cuantos tipos de objeto admite el mapa.
    pub fn cargar(datos: &Path, n: u16, tipos: u16) -> Result<Self, Error> {
        let dir = datos.join(format!("World{n}"));
        let mut avisos = vec![];
        let [capa1, capa2, mezcla] = leer_map(&dir.join(format!("EncTerrain{n}.map")))?;
        let atributos = leer_att(&dir.join(format!("EncTerrain{n}.att")))?;
        let alturas = o_aviso(leer_alturas(&dir.join("TerrainHeight.OZB")), || vec![0.0; CASILLAS], &mut avisos)?;
        let luz = o_aviso(leer_luz(&dir.join("TerrainLight.jpg")), || vec![[255; 3]; CASILLAS], &mut avisos)?;
        let objetos = leer_objetos(&dir.join(format!("EncTerrain{n}.obj")), tipos, &mut avisos);
        let objetos = o_aviso(objetos, Vec::new, &mut avisos)?;
        Ok(Self { alturas, capa1, capa2, mezcla, luz, atributos, objetos, avisos })
    }

    pub fn capa1(&self, x: usize, y: usize) -> u8 {
        self.capa1.get(indice(x, y)).copied().unwrap_or_default()
    }

    pub fn capa2(&self, x: usize, y: usize) -> u8 {
        self.capa2.get(indice(x, y)).copied().unwrap_or(SIN_TEXTURA)
    }

    /// Cuanto tapa la segunda capa a la primera, de 0 a 1.
    pub fn mezcla(&self, x: usize, y: usize) -> f32 {
        f32::from(self.mezcla.get(indice(x, y)).copied().unwrap_or_default()) / 255.0
    }

    pub fn luz(&self, x: usize, y: usize) -> [u8; 3] {
        self.luz.get(indice(x, y)).copied().unwrap_or([255; 3])
    }

    /// La altura de la esquina de una casilla.
    pub fn esquina(&self, x: usize, y: usize) -> f32 {
        if self.atributos.get(indice(x, y)).is_some_and(|a| a & CON_ALTURA != 0) {
            return ALTURA_ESPECIAL;
        }
        self.alturas.get(indice(x, y)).copied().unwrap_or_default()
    }

    /// La altura del terreno en un punto, en unidades del MU.
    pub fn altura(&self, x: f32, y: f32) -> f32 {
        let limpio = |v: f32| if v.is_nan() { 0.0 } else { (v / CASILLA).clamp(0.0, 255.0) };
        let (x, y) = (limpio(x), limpio(y));
        let (xi, yi) = (x as usize, y as usize);
        let (xd, yd) = (x - xi as f32, y - yi as f32);
        let izq = self.esquina(xi, yi) + (self.esquina(xi, yi + 1) - self.esquina(xi, yi)) * yd;
        let der = self.esquina(xi + 1, yi) + (self.esquina(xi + 1, yi + 1) - self.esquina(xi + 1, yi)) * yd;
        izq + (der - izq) * xd
    }

    /// Los atributos de una casilla; fuera del mapa no se puede pasar.
    pub fn atributo(&self, x: i32, y: i32) -> u8 {
        casilla(x, y).and_then(|i| self.atributos.get(i)).copied().unwrap_or(NO_PASAR)
    }

    pub fn se_puede_pisar(&self, x: i32, y: i32) -> bool {
        self.atributo(x, y) & (NO_PASAR | SIN_SUELO) == 0
    }

    /// Una casilla pisable para aparecer: la mas centrada de la mayor zona segura, o de la mayor zona pisable.
    pub fn entrada(&self) -> Option<(i32, i32)> {
        let zona = |segura: bool| {
            let vale = |x: i32, y: i32| self.se_puede_pisar(x, y) && (!segura || self.atributo(x, y) & ZONA_SEGURA != 0);
            self.mayor_zona(vale)
        };
        let (segura, pisable) = (zona(true), zona(false));
        let zona = if segura.len() >= 60 { segura } else { pisable };
        let n = i64::try_from(zona.len()).ok().filter(|&n| n > 0)?;
        let (sx, sy) = zona.iter().fold((0_i64, 0_i64), |(a, b), &(x, y)| (a + i64::from(x), b + i64::from(y)));
        let lejos = |&(x, y): &(i32, i32)| (i64::from(x) - sx / n).pow(2) + (i64::from(y) - sy / n).pow(2);
        zona.iter().copied().min_by_key(lejos)
    }

    fn mayor_zona(&self, vale: impl Fn(i32, i32) -> bool) -> Vec<(i32, i32)> {
        let mut vista = vec![false; CASILLAS];
        let mut mayor = vec![];
        for y in 0..LADO as i32 {
            for x in 0..LADO as i32 {
                let mut zona = vec![];
                let mut pila = vec![(x, y)];
                while let Some((x, y)) = pila.pop() {
                    let Some(v) = casilla(x, y).and_then(|i| vista.get_mut(i)) else { continue };
                    if *v || !vale(x, y) {
                        continue;
                    }
                    *v = true;
                    zona.push((x, y));
                    pila.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
                }
                if zona.len() > mayor.len() {
                    mayor = zona;
                }
            }
        }
        mayor
    }

    /// El camino mas corto entre dos casillas, sin la de salida. Vacio si no hay.
    pub fn camino(&self, de: (i32, i32), a: (i32, i32)) -> Vec<(i32, i32)> {
        use std::{cmp::Reverse, collections::BinaryHeap};
        let Some(salida) = casilla(de.0, de.1) else { return vec![] };
        if de == a || !self.se_puede_pisar(a.0, a.1) {
            return vec![];
        }
        let estimado = |p: (i32, i32)| {
            let (dx, dy) = (p.0.abs_diff(a.0), p.1.abs_diff(a.1));
            10 * dx.max(dy) + 4 * dx.min(dy)
        };
        // Por casilla, el coste hasta ella y de donde se llego.
        let mut visto = vec![(u32::MAX, de); CASILLAS];
        if let Some(v) = visto.get_mut(salida) {
            v.0 = 0;
        }
        let mut cola = BinaryHeap::from([(Reverse(estimado(de)), de)]);
        while let Some((_, p)) = cola.pop() {
            let coste = casilla(p.0, p.1).and_then(|i| visto.get(i)).map_or(u32::MAX, |v| v.0);
            if p == a {
                let mut camino = vec![];
                let mut q = a;
                while q != de && camino.len() < CASILLAS {
                    camino.push(q);
                    q = casilla(q.0, q.1).and_then(|i| visto.get(i)).map_or(de, |v| v.1);
                }
                camino.reverse();
                return camino;
            }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let q = (p.0 + dx, p.1 + dy);
                let diagonal = dx != 0 && dy != 0;
                // En diagonal no se recortan esquinas.
                let libre = self.se_puede_pisar(q.0, q.1)
                    && (!diagonal || self.se_puede_pisar(q.0, p.1) && self.se_puede_pisar(p.0, q.1));
                let c = coste.saturating_add(if diagonal { 14 } else { 10 });
                if let Some(v) = casilla(q.0, q.1).filter(|_| libre).and_then(|i| visto.get_mut(i))
                    && c < v.0
                {
                    *v = (c, p);
                    cola.push((Reverse(c + estimado(q)), q));
                }
            }
        }
        vec![]
    }
}

fn casilla(x: i32, y: i32) -> Option<usize> {
    let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
    (x < LADO && y < LADO).then(|| y * LADO + x)
}
