//! Modelos con esqueleto: personajes, armas, alas, NPC y monstruos.
//!
//! A diferencia de [`crate::Modelo`], conserva los huesos y todas las acciones, para mezclarlas y colgar cosas de ellos.
//! Las piezas de armadura no traen mas que su malla: se mueven con los huesos del jugador, emparejados por su numero.

use crate::archivo::{Error, leer, u32_en};
use crate::modelo::{muestrear, ruta_segura};
use glam::{Mat4, Quat, Vec3};
use gltf::animation::util::ReadOutputs;
use std::{collections::HashMap, path::Path};

const LIMITE: u64 = 64 << 20;
const HUESOS: usize = 256;
const ACCIONES: usize = 1024;
const CLAVES: usize = 1024;
/// Posturas de un hueso en todo el modelo, 28 bytes cada una.
const POSTURAS: usize = 1 << 21;
const VERTICES: usize = 1 << 20;

/// Lugar y giro de un hueso respecto a su padre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Postura {
    pub mover: Vec3,
    pub girar: Quat,
}

impl Postura {
    pub fn mezclar(self, otra: Self, cuanto: f32) -> Self {
        Self { mover: self.mover.lerp(otra.mover, cuanto), girar: self.girar.slerp(otra.girar, cuanto) }
    }

    fn matriz(self) -> Mat4 {
        Mat4::from_rotation_translation(self.girar, self.mover)
    }
}

#[derive(Debug)]
pub struct Hueso {
    pub nombre: String,
    /// Siempre menor que el numero del propio hueso.
    pub padre: Option<usize>,
    pub reposo: Postura,
    /// Lleva un vertice de la malla a los ejes del hueso.
    pub inversa: Mat4,
}

#[derive(Debug)]
pub struct Accion {
    /// Fotogramas distintos; despues del ultimo viene una copia del primero.
    pub claves: usize,
    huesos: usize,
    posturas: Vec<Postura>,
}

impl Accion {
    /// La postura de un hueso en un instante, contado en fotogramas.
    pub fn postura(&self, hueso: usize, cuadro: f32) -> Option<Postura> {
        if hueso >= self.huesos {
            return None;
        }
        let muestras = self.posturas.len() / self.huesos;
        let cuadro = if cuadro.is_finite() { cuadro.clamp(0.0, (muestras - 1) as f32) } else { 0.0 };
        let i = cuadro as usize;
        let en = |k: usize| self.posturas.get(k.min(muestras - 1) * self.huesos + hueso).copied();
        Some(en(i)?.mezclar(en(i + 1)?, cuadro - i as f32))
    }
}

#[derive(Debug)]
pub struct Malla {
    pub posiciones: Vec<[f32; 3]>,
    pub normales: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub huesos: Vec<[u16; 4]>,
    pub pesos: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
    /// Ruta de la imagen respecto a la carpeta del modelo.
    pub textura: Option<String>,
    /// El nombre original de la textura, que dice como se dibuja.
    pub nombre_textura: String,
    /// El nombre del material, con el que las tablas la llaman: distingue dos mallas con la misma imagen.
    pub material: String,
    pub numero: u16,
    /// El numero de su textura, con el que el original dice cual brilla.
    pub numero_textura: u16,
    pub recorte: bool,
}

#[derive(Debug)]
pub struct Figura {
    /// Lo que hay por encima del primer hueso: el giro de los ejes del MU a los de glTF.
    pub raiz: Mat4,
    pub huesos: Vec<Hueso>,
    /// Los huesos de los que cuelgan cosas, por su papel: `weapon.right`, `wing`...
    pub uniones: HashMap<String, usize>,
    pub acciones: Vec<Accion>,
    pub mallas: Vec<Malla>,
}

impl Figura {
    pub fn leer(ruta: &Path) -> Result<Self, Error> {
        Self::de_bytes(&leer(ruta, LIMITE)?, ruta)
    }

    /// Lee un modelo ya en memoria; `ruta` solo sirve para los mensajes.
    pub fn de_bytes(bytes: &[u8], ruta: &Path) -> Result<Self, Error> {
        // La biblioteca `gltf` se cierra con algunos archivos mal formados: aqui se queda en un error.
        std::panic::catch_unwind(|| Self::interpretar(bytes, ruta))
            .unwrap_or_else(|_| Err(Error::corrupto(ruta, "glTF mal formado")))
    }

    /// Las matrices que llevan cada vertice a su sitio, en reposo o en un instante de una accion.
    pub fn matrices(&self, accion: Option<(usize, f32)>) -> Vec<Mat4> {
        self.esqueleto(accion).iter().zip(&self.huesos).map(|(g, h)| *g * h.inversa).collect()
    }

    /// Donde esta cada hueso respecto al modelo.
    pub fn esqueleto(&self, accion: Option<(usize, f32)>) -> Vec<Mat4> {
        let accion = accion.and_then(|(a, t)| Some((self.acciones.get(a)?, t)));
        let mut globales: Vec<Mat4> = Vec::with_capacity(self.huesos.len());
        for (i, h) in self.huesos.iter().enumerate() {
            let p = accion.and_then(|(a, t)| a.postura(i, t)).unwrap_or(h.reposo);
            let padre = h.padre.and_then(|p| globales.get(p)).copied().unwrap_or(self.raiz);
            globales.push(padre * p.matriz());
        }
        globales
    }

    /// El hueso de la cabeza, si el modelo dice cual es; el de los jugadores es el 20.
    pub fn cabeza(&self) -> Option<usize> {
        self.uniones.get("head").copied().or_else(|| self.huesos.get(20).filter(|h| h.nombre.eq_ignore_ascii_case("Bip01 Head")).map(|_| 20))
    }

    /// El hueso que hace un papel, o que se llama asi.
    pub fn union(&self, papel: &str) -> Option<usize> {
        self.uniones.get(papel).copied().or_else(|| self.huesos.iter().position(|h| h.nombre.eq_ignore_ascii_case(papel)))
    }

    fn interpretar(bytes: &[u8], ruta: &Path) -> Result<Self, Error> {
        let error = |m: &str| Error::corrupto(ruta, m);
        let largo = u32_en(bytes, 12).and_then(|l| usize::try_from(l).ok()).ok_or_else(|| error("incompleto"))?;
        let json = bytes.get(20..).and_then(|b| b.get(..largo)).ok_or_else(|| error("incompleto"))?;
        let extra: serde_json::Value = serde_json::from_slice(json).map_err(|e| Error::corrupto(ruta, e.to_string()))?;
        let entero = |ruta: &str| extra.pointer(ruta).and_then(serde_json::Value::as_u64);
        let g = gltf::Gltf::from_slice(bytes).map_err(|e| Error::corrupto(ruta, e.to_string()))?;
        let blob = g.blob.as_deref().ok_or_else(|| error("sin datos binarios"))?;
        let buffer = |b: gltf::Buffer| (b.index() == 0).then_some(blob);

        let piel = g.skins().next().ok_or_else(|| error("sin esqueleto"))?;
        let juntas: Vec<usize> = piel.joints().map(|j| j.index()).collect();
        if juntas.is_empty() || juntas.len() > HUESOS {
            return Err(error("numero de huesos no valido"));
        }
        let cual = |nodo: usize| juntas.iter().position(|j| *j == nodo);
        let mut padres = vec![None; g.nodes().count()];
        for n in g.nodes() {
            for h in n.children() {
                if let Some(p) = padres.get_mut(h.index()) {
                    *p = Some(n.index());
                }
            }
        }
        let inversas: Vec<Mat4> = match piel.reader(buffer).read_inverse_bind_matrices() {
            Some(m) => m.map(|m| Mat4::from_cols_array_2d(&m)).collect(),
            None => vec![Mat4::IDENTITY; juntas.len()],
        };
        if inversas.len() != juntas.len() {
            return Err(error("esqueleto sin todas sus matrices"));
        }
        let local = |n: &gltf::Node| {
            let (mover, girar, _) = n.transform().decomposed();
            Postura { mover: Vec3::from(mover), girar: Quat::from_array(girar).normalize() }
        };
        let mut huesos = Vec::with_capacity(juntas.len());
        let mut raiz = Mat4::IDENTITY;
        for (i, (j, inversa)) in piel.joints().zip(inversas).enumerate() {
            let arriba = padres.get(j.index()).copied().flatten();
            let padre = arriba.and_then(cual);
            if padre.is_some_and(|p| p >= i) {
                return Err(error("huesos desordenados"));
            }
            if let (None, Some(n)) = (padre, arriba.and_then(|a| g.nodes().nth(a))) {
                raiz = local(&n).matriz();
            }
            huesos.push(Hueso { nombre: j.name().unwrap_or_default().to_owned(), padre, reposo: local(&j), inversa });
        }
        if huesos.iter().any(|h| !h.inversa.is_finite() || !h.reposo.mover.is_finite() || !h.reposo.girar.is_finite()) {
            return Err(error("hueso no valido"));
        }

        let mut acciones = vec![];
        let mut total = 0;
        if g.animations().count() > ACCIONES {
            return Err(error("demasiadas acciones"));
        }
        for a in g.animations() {
            let mut mover = vec![vec![]; huesos.len()];
            let mut girar = vec![vec![]; huesos.len()];
            let (mut muestras, mut fin) = (1, 0_f32);
            for canal in a.channels() {
                let Some(h) = cual(canal.target().node().index()) else { continue };
                let r = canal.reader(buffer);
                let (Some(tiempos), Some(valores)) = (r.read_inputs(), r.read_outputs()) else { continue };
                let tiempos: Vec<f32> = tiempos.take(CLAVES + 1).collect();
                if tiempos.iter().any(|t| !t.is_finite()) || !tiempos.is_sorted() || tiempos.len() > CLAVES {
                    return Err(error("tiempos de animacion no validos"));
                }
                muestras = muestras.max(tiempos.len());
                fin = fin.max(tiempos.last().copied().unwrap_or_default());
                match (valores, mover.get_mut(h), girar.get_mut(h)) {
                    (ReadOutputs::Translations(v), Some(m), _) => *m = tiempos.into_iter().zip(v.map(Vec3::from)).collect(),
                    (ReadOutputs::Rotations(v), _, Some(g)) => {
                        *g = tiempos.into_iter().zip(v.into_f32().map(Quat::from_array)).collect();
                    }
                    _ => {}
                }
            }
            total += muestras * huesos.len();
            if total > POSTURAS {
                return Err(error("demasiadas posturas"));
            }
            let mut posturas = Vec::with_capacity(muestras * huesos.len());
            for k in 0..muestras {
                let t = fin * k as f32 / (muestras - 1).max(1) as f32;
                for (h, (m, g)) in huesos.iter().zip(mover.iter().zip(&girar)) {
                    let p = Postura {
                        mover: muestrear(m, t, Vec3::lerp).unwrap_or(h.reposo.mover),
                        girar: muestrear(g, t, Quat::slerp).unwrap_or(h.reposo.girar).normalize(),
                    };
                    if !p.mover.is_finite() || !p.girar.is_finite() {
                        return Err(error("postura no valida"));
                    }
                    posturas.push(p);
                }
            }
            let claves = entero(&format!("/animations/{}/extras/bmd_keys", a.index())).and_then(|k| usize::try_from(k).ok());
            let mut claves = claves.unwrap_or(muestras).clamp(1, muestras);
            // Al andar, el hueso raiz avanza con el paso. El original lo deja en su sitio, porque a los personajes los mueve el
            // juego, y da la vuelta una clave antes: la ultima repite a la primera, pero adelantada.
            if extra.pointer(&format!("/animations/{}/extras/lock_positions", a.index())).and_then(|l| l.as_bool()) == Some(true) {
                let primera = posturas.first().map_or(Vec3::ZERO, |p: &Postura| p.mover);
                for p in posturas.iter_mut().step_by(huesos.len()) {
                    (p.mover.x, p.mover.y) = (primera.x, primera.y);
                }
                claves = claves.saturating_sub(1).max(1);
            }
            acciones.push(Accion { claves, huesos: huesos.len(), posturas });
        }

        let mut mallas = vec![];
        for nodo in g.nodes() {
            let (Some(malla), Some(_)) = (nodo.mesh(), nodo.skin()) else { continue };
            // Solo el nivel de detalle mas fino.
            if entero(&format!("/nodes/{}/extras/lod", nodo.index())).is_some_and(|l| l > 0) {
                continue;
            }
            for p in malla.primitives() {
                let r = p.reader(buffer);
                let (Some(pos), Some(nor), Some(uv), Some(j), Some(w), Some(ind)) = (
                    r.read_positions(),
                    r.read_normals(),
                    r.read_tex_coords(0),
                    r.read_joints(0),
                    r.read_weights(0),
                    r.read_indices(),
                ) else {
                    continue;
                };
                let posiciones: Vec<[f32; 3]> = pos.take(VERTICES + 1).collect();
                let normales: Vec<[f32; 3]> = nor.take(VERTICES + 1).collect();
                let uv: Vec<[f32; 2]> = uv.into_f32().take(VERTICES + 1).collect();
                let de: Vec<[u16; 4]> = j.into_u16().take(VERTICES + 1).collect();
                let pesos: Vec<[f32; 4]> = w.into_f32().take(VERTICES + 1).collect();
                let indices: Vec<u32> = ind.into_u32().take(6 * VERTICES).collect();
                let n = posiciones.len();
                if n == 0 || n > VERTICES || [normales.len(), uv.len(), de.len(), pesos.len()] != [n; 4] {
                    return Err(error("malla con listas de distinto tamano"));
                }
                if posiciones.iter().flatten().chain(pesos.iter().flatten()).any(|v| !v.is_finite()) {
                    return Err(error("vertice no valido"));
                }
                // La tarjeta grafica leeria fuera de la malla o del esqueleto.
                if indices.iter().any(|&i| i as usize >= n) || indices.len() % 3 != 0 {
                    return Err(error("malla con indices fuera de rango"));
                }
                if de.iter().flatten().any(|&h| usize::from(h) >= huesos.len()) {
                    return Err(error("malla con huesos fuera de rango"));
                }
                let material = p.material();
                let textura = material.pbr_metallic_roughness().base_color_texture();
                let textura = textura.and_then(|t| match t.texture().source().source() {
                    gltf::image::Source::Uri { uri, .. } => ruta_segura(&uri.replace("%20", " ")),
                    gltf::image::Source::View { .. } => None,
                });
                let e = format!("/meshes/{}/primitives/{}/extras", malla.index(), p.index());
                let original = extra.pointer(&format!("{e}/texture")).and_then(|t| t.as_str());
                mallas.push(Malla {
                    posiciones,
                    normales,
                    uv,
                    huesos: de,
                    pesos,
                    indices,
                    nombre_textura: original.or(textura.as_deref()).unwrap_or_default().to_owned(),
                    textura,
                    material: material.name().unwrap_or_default().to_owned(),
                    numero: entero(&format!("{e}/bmd_mesh")).and_then(|n| u16::try_from(n).ok()).unwrap_or_default(),
                    numero_textura: entero(&format!("{e}/bmd_texture")).and_then(|n| u16::try_from(n).ok()).unwrap_or_default(),
                    recorte: material.alpha_mode() == gltf::material::AlphaMode::Mask,
                });
            }
        }
        let uniones = g.nodes().filter_map(|n| {
            let papel = n.name()?.strip_prefix("attach.")?;
            Some((papel.to_owned(), cual(padres.get(n.index()).copied().flatten()?)?))
        });
        let uniones = uniones.collect();
        Ok(Self { raiz, huesos, uniones, acciones, mallas })
    }
}
