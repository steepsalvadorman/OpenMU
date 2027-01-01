//! Lectura y escritura de los campos de un mensaje. Fuera de sus limites se lee cero y no se escribe nada; los
//! mensajes comprueban su tamano antes, asi que eso solo pasa en los elementos de una lista.

pub fn byte(p: &[u8], i: usize) -> u8 {
    p.get(i).copied().unwrap_or_default()
}

pub fn bits(p: &[u8], i: usize, cuantos: u32, desde: u32) -> u8 {
    (u32::from(byte(p, i)) >> desde & ((1 << cuantos) - 1)) as u8
}

pub fn trozo<const N: usize>(p: &[u8], i: usize) -> [u8; N] {
    p.get(i..).and_then(|p| p.first_chunk()).copied().unwrap_or([0; N])
}

pub fn parte(p: &[u8], i: usize, largo: usize) -> &[u8] {
    let p = p.get(i..).unwrap_or_default();
    p.get(..largo).unwrap_or(p)
}

/// Texto hasta su cero o hasta el final del campo.
pub fn texto(p: &[u8], i: usize, largo: usize) -> String {
    let p = parte(p, i, largo);
    String::from_utf8_lossy(p.split(|b| *b == 0).next().unwrap_or_default()).into_owned()
}

/// El codigo y, si lo lleva, el subcodigo de un mensaje.
pub fn codigo(p: &[u8], con_sub: bool) -> Option<(u8, Option<u8>)> {
    let i = if matches!(p.first()?, 0xC1 | 0xC3) { 2 } else { 3 };
    Some((*p.get(i)?, if con_sub { Some(*p.get(i + 1)?) } else { None }))
}

pub fn cabecera(tipo: u8, codigo: u8, sub: Option<u8>, largo: usize) -> Vec<u8> {
    let mut p = vec![0; largo];
    let i = if matches!(tipo, 0xC1 | 0xC3) { 2 } else { 3 };
    poner(&mut p, 0, &[tipo]);
    poner(&mut p, i, &[codigo]);
    if let Some(s) = sub {
        poner(&mut p, i + 1, &[s]);
    }
    p
}

/// Escribe el tamano en la cabecera. Un mensaje que no cabe en ella se queda vacio y la conexion lo rechaza.
pub fn cerrar(mut p: Vec<u8>) -> Vec<u8> {
    let largo = p.len();
    match p.first() {
        Some(0xC1 | 0xC3) if largo <= 0xFF => poner(&mut p, 1, &[largo as u8]),
        Some(0xC2 | 0xC4) if largo <= 0xFFFF => poner(&mut p, 1, &(largo as u16).to_be_bytes()),
        _ => p.clear(),
    }
    p
}

pub fn poner(p: &mut [u8], i: usize, v: &[u8]) {
    if let Some(d) = p.get_mut(i..).and_then(|p| p.get_mut(..v.len())) {
        d.copy_from_slice(v);
    }
}

pub fn poner_bits(p: &mut [u8], i: usize, v: u8, cuantos: u32, desde: u32) {
    let mascara = ((1_u32 << cuantos) - 1) << desde;
    if let Some(d) = p.get_mut(i) {
        *d = (u32::from(*d) & !mascara | u32::from(v) << desde & mascara) as u8;
    }
}

/// Lo que cabe del texto, sin partir una letra.
pub fn hasta(t: &str, largo: usize) -> &[u8] {
    t.get(..t.floor_char_boundary(largo)).unwrap_or_default().as_bytes()
}
