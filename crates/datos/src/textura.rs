//! Imagenes decodificadas con limites y reducidas a todos sus tamanos (mipmaps).

use crate::archivo::{Error, leer};
use image::{ImageReader, Limits, RgbaImage};
use std::{io::Cursor, path::Path};

const LADO_MAXIMO: u32 = 4096;

/// Una imagen RGBA de 8 bits con todos sus niveles seguidos, del mayor al de un pixel.
#[derive(Debug)]
pub struct Textura {
    pub ancho: u32,
    pub alto: u32,
    pub niveles: u32,
    pub datos: Vec<u8>,
}

/// Decodifica una imagen sin dejar que una muy comprimida agote la memoria.
pub(crate) fn decodificar(ruta: &Path) -> Result<RgbaImage, Error> {
    let bytes = leer(ruta, 32 << 20)?;
    let error = |e: String| Error::corrupto(ruta, e);
    // La extension no siempre dice la verdad; un .tga no tiene marca y hay que creerla.
    let mut lector = ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|e| error(e.to_string()))?;
    if lector.format().is_none() {
        let formato = image::ImageFormat::from_path(ruta).map_err(|e| error(e.to_string()))?;
        lector.set_format(formato);
    }
    let mut limites = Limits::default();
    limites.max_image_width = Some(LADO_MAXIMO);
    limites.max_image_height = Some(LADO_MAXIMO);
    limites.max_alloc = Some(u64::from(LADO_MAXIMO) * u64::from(LADO_MAXIMO) * 8);
    lector.limits(limites);
    Ok(lector.decode().map_err(|e| error(e.to_string()))?.into_rgba8())
}

impl Textura {
    pub fn leer(ruta: &Path) -> Result<Self, Error> {
        let imagen = decodificar(ruta)?;
        let (ancho, alto) = imagen.dimensions();
        if ancho == 0 || alto == 0 {
            return Err(Error::corrupto(ruta, "imagen vacia"));
        }
        let mut datos = Vec::with_capacity(imagen.as_raw().len() * 4 / 3 + 64);
        datos.extend_from_slice(imagen.as_raw());
        let (mut actual, mut niveles) = (imagen, 1);
        while actual.width() > 1 || actual.height() > 1 {
            actual = mitad(&actual);
            datos.extend_from_slice(actual.as_raw());
            niveles += 1;
        }
        Ok(Self { ancho, alto, niveles, datos })
    }
}

fn mitad(i: &RgbaImage) -> RgbaImage {
    let (w, h) = i.dimensions();
    RgbaImage::from_fn((w / 2).max(1), (h / 2).max(1), |x, y| {
        let p = [(0, 0), (1, 0), (0, 1), (1, 1)]
            .map(|(dx, dy)| i.get_pixel_checked((x * 2 + dx).min(w - 1), (y * 2 + dy).min(h - 1)).map_or([0; 4], |p| p.0));
        // La suma de cuatro bytes entre cuatro cabe en un byte.
        image::Rgba(std::array::from_fn(|c| (p.iter().filter_map(|q| q.get(c)).map(|&v| u16::from(v)).sum::<u16>() / 4) as u8))
    })
}

/// Lo que el nombre de una textura dice sobre como se dibuja, tras el primer guion bajo: `_R` suma luz, `_H` no se ve,
/// `_S` corre y `_N` no refleja.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Marcas {
    pub suma_luz: bool,
    pub oculta: bool,
    pub corre: bool,
    /// No refleja ni brilla.
    pub sin_brillo: bool,
}

impl Marcas {
    pub fn de(nombre: &str) -> Self {
        let Some((_, resto)) = nombre.split_once('_') else { return Self::default() };
        let marca = resto.split('.').next().unwrap_or_default();
        let mut m = Self::default();
        let mut letras = marca.chars().take(4).peekable();
        if letras.peek().is_none() {
            return m;
        }
        while let Some(c) = letras.next() {
            match c {
                'R' => m.suma_luz = true,
                'H' => m.oculta = true,
                'S' => m.corre = true,
                'N' => m.sin_brillo = true,
                // `DC` y `DT` hablan de la sombra.
                'D' if matches!(letras.next(), Some('C' | 'T')) => {}
                _ => return Self::default(),
            }
        }
        m
    }
}
