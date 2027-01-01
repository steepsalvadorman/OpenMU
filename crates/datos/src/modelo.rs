//! Modelos `.glb` de los mapas: mallas en reposo y, si se mueven, la posicion de cada vertice en cada fotograma.
//!
//! Con las posiciones ya calculadas, la tarjeta grafica anima miles de copias sin gastar procesador.

use crate::archivo::{Error, leer, u32_en};
use glam::{Mat4, Quat, Vec3};
use gltf::animation::util::ReadOutputs;
use std::path::Path;

const LIMITE: u64 = 64 << 20;
const HUESOS: usize = 256;
const NODOS: usize = 4096;
const VERTICES: usize = 1 << 20;
const FOTOGRAMAS: usize = 1024;
/// Posiciones animadas por modelo, 16 bytes cada una.
const ANIMADOS: usize = 1 << 23;

#[derive(Debug)]
pub struct Pieza {
    pub posiciones: Vec<[f32; 3]>,
    pub normales: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    /// Ruta de la imagen respecto a la carpeta del modelo.
    pub textura: Option<String>,
    /// El nombre original de la textura, que dice como se dibuja.
    pub nombre_textura: String,
    pub numero_malla: u16,
    pub numero_textura: u16,
    pub recorte: bool,
    /// Por fotograma y vertice: x, y, z como bits de `f32` y la normal empaquetada. Vacio si no se mueve.
    pub poses: Vec<[u32; 4]>,
    pub minimo: [f32; 3],
    pub maximo: [f32; 3],
}

#[derive(Debug)]
pub struct Modelo {
    /// Fotogramas de la animacion, con el ultimo igual al primero; 1 si no se mueve.
    pub fotogramas: u32,
    pub piezas: Vec<Pieza>,
}

/// Las pistas de un nodo: tiempos y valores.
#[derive(Default, Clone)]
struct Pistas {
    mover: Vec<(f32, Vec3)>,
    girar: Vec<(f32, Quat)>,
}

pub(crate) fn muestrear<T: Copy>(pista: &[(f32, T)], t: f32, mezclar: impl Fn(T, T, f32) -> T) -> Option<T> {
    let i = pista.partition_point(|p| p.0 <= t);
    let antes = i.checked_sub(1).and_then(|i| pista.get(i));
    match (antes, pista.get(i)) {
        (Some(a), Some(b)) => Some(mezclar(a.1, b.1, ((t - a.0) / (b.0 - a.0).max(1e-6)).clamp(0.0, 1.0))),
        (Some(p), None) | (None, Some(p)) => Some(p.1),
        (None, None) => None,
    }
}

/// Normal en dos numeros de 16 bits (proyeccion octaedrica), como la espera el sombreador.
fn empaquetar(n: Vec3) -> u32 {
    let n = n / (n.x.abs() + n.y.abs() + n.z.abs()).max(1e-6);
    let (x, y) = if n.z >= 0.0 {
        (n.x, n.y)
    } else {
        ((1.0 - n.y.abs()) * 1f32.copysign(n.x), (1.0 - n.x.abs()) * 1f32.copysign(n.y))
    };
    let corto = |v: f32| u32::from(((v.clamp(-1.0, 1.0) * 32767.0).round() as i16).cast_unsigned());
    corto(x) | corto(y) << 16
}

fn globales(g: &gltf::Gltf, pistas: &[Pistas], t: Option<f32>) -> Vec<Mat4> {
    let mut global = vec![Mat4::IDENTITY; pistas.len()];
    let mut pila: Vec<_> = g.scenes().flat_map(|s| s.nodes()).map(|n| (n, Mat4::IDENTITY)).collect();
    // Un archivo malicioso puede enlazar los nodos en circulo: se visitan como mucho tantos como hay.
    let mut quedan = pistas.len();
    while let Some((n, padre)) = pila.pop() {
        if quedan == 0 {
            break;
        }
        quedan -= 1;
        let (mover, girar, escala) = n.transform().decomposed();
        let (mut mover, mut girar) = (Vec3::from(mover), Quat::from_array(girar));
        if let (Some(t), Some(p)) = (t, pistas.get(n.index())) {
            mover = muestrear(&p.mover, t, Vec3::lerp).unwrap_or(mover);
            girar = muestrear(&p.girar, t, Quat::slerp).unwrap_or(girar);
        }
        let m = padre * Mat4::from_scale_rotation_translation(Vec3::from(escala), girar.normalize(), mover);
        if let Some(d) = global.get_mut(n.index()) {
            *d = m;
        }
        pila.extend(n.children().map(|h| (h, m)));
    }
    global
}

struct Cruda {
    pieza: Pieza,
    pos: Vec<Vec3>,
    nor: Vec<Vec3>,
    /// Hasta cuatro huesos por vertice, con su peso.
    huesos: Vec<([u16; 4], [f32; 4])>,
}

impl Cruda {
    /// Posiciones y normales de un fotograma.
    fn posar<'a>(&'a self, m: &'a [Mat4]) -> impl Iterator<Item = (Vec3, Vec3)> + 'a {
        self.pos.iter().zip(&self.nor).zip(&self.huesos).map(|((&p, &n), (j, w))| {
            let mezcla = j.iter().zip(w).filter(|(_, w)| **w > 0.0).fold(Mat4::ZERO, |a, (&j, &w)| {
                a + m.get(usize::from(j)).copied().unwrap_or(Mat4::IDENTITY) * w
            });
            (mezcla.transform_point3(p), mezcla.transform_vector3(n).normalize_or(Vec3::Y))
        })
    }
}

impl Modelo {
    pub fn leer(ruta: &Path) -> Result<Self, Error> {
        Self::de_bytes(&leer(ruta, LIMITE)?, ruta)
    }

    /// Lee un modelo ya en memoria; `ruta` solo sirve para los mensajes.
    pub fn de_bytes(bytes: &[u8], ruta: &Path) -> Result<Self, Error> {
        // La biblioteca `gltf` 1.4.1 se cierra (`panic`) con algunos archivos mal formados que su validacion acepta.
        // Aqui se queda en un error. Necesita `panic = "unwind"`, que es lo normal.
        std::panic::catch_unwind(|| Self::interpretar(bytes, ruta))
            .unwrap_or_else(|_| Err(Error::corrupto(ruta, "glTF mal formado")))
    }

    fn interpretar(bytes: &[u8], ruta: &Path) -> Result<Self, Error> {
        let error = |m: &str| Error::corrupto(ruta, m);
        // El JSON trae los datos propios del MU, que la biblioteca de glTF no expone.
        let largo = u32_en(bytes, 12).and_then(|l| usize::try_from(l).ok()).ok_or_else(|| error("incompleto"))?;
        let json = bytes.get(20..).and_then(|b| b.get(..largo)).ok_or_else(|| error("incompleto"))?;
        let extra: serde_json::Value = serde_json::from_slice(json).map_err(|e| Error::corrupto(ruta, e.to_string()))?;
        let g = gltf::Gltf::from_slice(bytes).map_err(|e| Error::corrupto(ruta, e.to_string()))?;
        let blob = g.blob.as_deref().ok_or_else(|| error("sin datos binarios"))?;
        let buffer = |b: gltf::Buffer| (b.index() == 0).then_some(blob);
        let nodos = g.nodes().count();
        if nodos > NODOS {
            return Err(error("demasiados nodos"));
        }

        let mut pistas = vec![Pistas::default(); nodos];
        let (mut muestras, mut fin) = (1, 0_f32);
        for canal in g.animations().next().iter().flat_map(|a| a.channels()) {
            let r = canal.reader(buffer);
            let (Some(tiempos), Some(valores)) = (r.read_inputs(), r.read_outputs()) else { continue };
            let Some(p) = pistas.get_mut(canal.target().node().index()) else { continue };
            let tiempos: Vec<f32> = tiempos.take(FOTOGRAMAS + 1).collect();
            if tiempos.iter().any(|t| !t.is_finite()) || !tiempos.is_sorted() {
                return Err(error("tiempos de animacion no validos"));
            }
            muestras = muestras.max(tiempos.len());
            fin = fin.max(tiempos.last().copied().unwrap_or_default());
            match valores {
                ReadOutputs::Translations(v) => p.mover = tiempos.into_iter().zip(v.map(Vec3::from)).collect(),
                ReadOutputs::Rotations(v) => p.girar = tiempos.into_iter().zip(v.into_f32().map(Quat::from_array)).collect(),
                _ => {}
            }
        }
        if muestras > FOTOGRAMAS {
            return Err(error("demasiados fotogramas"));
        }
        // Una animacion de un solo fotograma trae dos muestras iguales.
        let entero = |ruta: &str| extra.pointer(ruta).and_then(serde_json::Value::as_u64);
        let quieto = entero("/animations/0/extras/bmd_keys").is_none_or(|k| k <= 1) || fin <= 0.0;
        let fotogramas = if quieto { 1 } else { muestras };

        let mut crudas = vec![];
        let mut inversas: Vec<(usize, Mat4)> = vec![];
        for nodo in g.nodes() {
            let (Some(malla), Some(piel)) = (nodo.mesh(), nodo.skin()) else { continue };
            // Solo el nivel de detalle mas fino.
            if entero(&format!("/nodes/{}/extras/lod", nodo.index())).is_some_and(|l| l > 0) {
                continue;
            }
            if piel.joints().count() > HUESOS {
                return Err(error("demasiados huesos"));
            }
            let leidas = piel.reader(buffer).read_inverse_bind_matrices().ok_or_else(|| error("piel sin matrices"))?;
            inversas = piel.joints().map(|j| j.index()).zip(leidas.map(|m| Mat4::from_cols_array_2d(&m))).collect();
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
                let pos: Vec<Vec3> = pos.take(VERTICES + 1).map(Vec3::from).collect();
                let nor: Vec<Vec3> = nor.take(VERTICES + 1).map(Vec3::from).collect();
                let uv: Vec<[f32; 2]> = uv.into_f32().take(VERTICES + 1).collect();
                let huesos: Vec<_> = j.into_u16().zip(w.into_f32()).take(VERTICES + 1).collect();
                let indices: Vec<u32> = ind.into_u32().take(6 * VERTICES).collect();
                let n = pos.len();
                if n == 0 || n > VERTICES || [nor.len(), uv.len(), huesos.len()] != [n; 3] {
                    return Err(error("malla con listas de distinto tamano"));
                }
                // La tarjeta grafica leeria fuera de la malla.
                if indices.iter().any(|&i| i as usize >= n) || indices.len() % 3 != 0 {
                    return Err(error("malla con indices fuera de rango"));
                }
                let material = p.material();
                let textura = material.pbr_metallic_roughness().base_color_texture();
                let textura = textura.and_then(|t| match t.texture().source().source() {
                    gltf::image::Source::Uri { uri, .. } => ruta_segura(&uri.replace("%20", " ")),
                    gltf::image::Source::View { .. } => None,
                });
                let e = format!("/meshes/{}/primitives/{}/extras", malla.index(), p.index());
                let numero = |k: &str| entero(&format!("{e}/{k}")).and_then(|n| u16::try_from(n).ok()).unwrap_or_default();
                let original = extra.pointer(&format!("{e}/texture")).and_then(|t| t.as_str());
                crudas.push(Cruda {
                    pieza: Pieza {
                        posiciones: vec![],
                        normales: vec![],
                        uv,
                        indices,
                        nombre_textura: original.or(textura.as_deref()).unwrap_or_default().to_owned(),
                        textura,
                        numero_malla: numero("bmd_mesh"),
                        numero_textura: numero("bmd_texture"),
                        recorte: material.alpha_mode() == gltf::material::AlphaMode::Mask,
                        poses: vec![],
                        minimo: [f32::MAX; 3],
                        maximo: [f32::MIN; 3],
                    },
                    pos,
                    nor,
                    huesos,
                });
            }
        }
        let total: usize = crudas.iter().map(|c| c.pos.len()).sum();
        if total.saturating_mul(fotogramas) > ANIMADOS {
            return Err(error("animacion demasiado grande"));
        }

        for k in 0..fotogramas {
            let t = (!quieto).then(|| fin * k as f32 / (fotogramas - 1).max(1) as f32);
            let global = globales(&g, &pistas, t);
            let huesos: Vec<Mat4> =
                inversas.iter().map(|(n, inv)| global.get(*n).copied().unwrap_or(Mat4::IDENTITY) * *inv).collect();
            for c in &mut crudas {
                let posados: Vec<_> = c.posar(&huesos).collect();
                for (p, n) in posados {
                    if !p.is_finite() {
                        return Err(error("posicion no valida"));
                    }
                    c.pieza.minimo = Vec3::from(c.pieza.minimo).min(p).to_array();
                    c.pieza.maximo = Vec3::from(c.pieza.maximo).max(p).to_array();
                    if k == 0 {
                        c.pieza.posiciones.push(p.to_array());
                        c.pieza.normales.push(n.to_array());
                    }
                    if !quieto {
                        c.pieza.poses.push([p.x.to_bits(), p.y.to_bits(), p.z.to_bits(), empaquetar(n)]);
                    }
                }
            }
        }
        // `fotogramas` cabe: no pasa de FOTOGRAMAS.
        Ok(Self { fotogramas: fotogramas as u32, piezas: crudas.into_iter().map(|c| c.pieza).collect() })
    }
}

/// Un nombre de imagen que no puede salir de la carpeta de datos.
pub(crate) fn ruta_segura(uri: &str) -> Option<String> {
    let u = uri.replace('\\', "/");
    let dentro = u.strip_prefix("../").unwrap_or(&u);
    let mala = dentro.starts_with('/') || dentro.contains(':') || dentro.split('/').any(|p| p == "..");
    (!mala).then_some(u)
}
