//! El cifrado del protocolo: XOR de 32 bytes para todo lo que se envia y «simple modulus» para los mensajes C3 y C4.
//!
//! Es el del cliente original y no protege de verdad: sus claves son publicas. Sirve para entenderse con el servidor.

const XOR32: [u8; 32] = [
    0xAB, 0x11, 0xCD, 0xFE, 0x18, 0x23, 0xC5, 0xA3, 0xCA, 0x33, 0xC1, 0xCC, 0x66, 0x67, 0x21, 0xF3, 0x32, 0x12, 0x15, 0x35, 0x29, 0xFF,
    0xFE, 0x1D, 0x44, 0xEF, 0xCD, 0x41, 0x26, 0x3C, 0x4E, 0x4D,
];
const XOR3: [u8; 3] = [0xFC, 0xCF, 0xAB];
const CLARO: usize = 8;
const CIFRADO: usize = 11;

/// Modulo, factor y XOR de cada uno de los cuatro valores de un bloque.
pub struct Claves([(u32, u32, u32); 4]);

/// Lo que envia el cliente.
pub const DEL_CLIENTE: Claves =
    Claves([(128_079, 23_489, 48_413), (164_742, 11_911, 46_165), (70_235, 19_816, 15_171), (106_898, 13_647, 37_433)]);
/// Lo que envia el servidor.
pub const DEL_SERVIDOR: Claves =
    Claves([(73_326, 18_035, 62_004), (109_989, 30_340, 64_409), (98_843, 24_701, 35_374), (171_058, 11_141, 64_599)]);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fallo {
    Tamano,
    Bloque,
    Suma,
    Contador { esperado: u8, recibido: u8 },
}

/// Oculta el usuario y la clave dentro del mensaje de entrada.
pub fn xor3(datos: &mut [u8]) {
    for (d, k) in datos.iter_mut().zip(XOR3.iter().cycle()) {
        *d ^= k;
    }
}

fn cabecera(p: &[u8]) -> usize {
    if matches!(p.first(), Some(0xC1 | 0xC3)) { 2 } else { 3 }
}

/// XOR encadenado: cada byte depende del anterior ya cifrado.
pub fn xor32(p: &mut [u8]) {
    let desde = cabecera(p) + 1;
    let mut antes = p.get(desde - 1).copied().unwrap_or_default();
    for (d, k) in p.iter_mut().zip(XOR32.iter().cycle()).skip(desde) {
        *d ^= antes ^ k;
        antes = *d;
    }
}

fn con_cabecera(tipo: u8, contenido: &[u8]) -> Option<Vec<u8>> {
    let mut p = vec![tipo];
    if matches!(tipo, 0xC1 | 0xC3) {
        p.push(u8::try_from(contenido.len() + 2).ok()?);
    } else {
        p.extend(u16::try_from(contenido.len() + 3).ok()?.to_be_bytes());
    }
    p.extend_from_slice(contenido);
    Some(p)
}

/// Cifra un mensaje C3 o C4. `None` si cifrado no cabe en su cabecera.
pub fn cifrar(p: &[u8], contador: u8, claves: &Claves) -> Option<Vec<u8>> {
    let mut claro = vec![contador];
    claro.extend_from_slice(p.get(cabecera(p)..)?);
    let mut salida = Vec::with_capacity(claro.len().div_ceil(CLARO) * CIFRADO);
    for bloque in claro.chunks(CLARO) {
        let mut entrada = [0; CLARO];
        for (d, s) in entrada.iter_mut().zip(bloque) {
            *d = *s;
        }
        let mut valores = [0_u32; 4];
        let mut antes = 0;
        for ((v, par), (modulo, factor, xor)) in valores.iter_mut().zip(entrada.as_chunks::<2>().0).zip(claves.0) {
            let x = xor ^ u32::from(u16::from_le_bytes(*par)) ^ antes;
            *v = x.wrapping_mul(factor) % modulo;
            antes = *v & 0xFFFF;
        }
        // Cada valor se mezcla con el siguiente; el ultimo queda igual.
        let siguientes = [valores[1], valores[2], valores[3]];
        for ((v, s), (_, _, xor)) in valores.iter_mut().zip(siguientes).zip(claves.0) {
            *v ^= xor ^ (s & 0xFFFF);
        }
        // Cuatro valores de 18 bits seguidos: 16 bits con el byte bajo primero y despues los dos altos.
        let junto = valores.iter().fold(0_u128, |a, v| {
            let [bajo, alto, resto, _] = v.to_le_bytes();
            a << 18 | u128::from(bajo) << 10 | u128::from(alto) << 2 | u128::from(resto & 3)
        });
        salida.extend(junto.to_be_bytes().iter().skip(16 - 9));
        let suma = bloque.iter().fold(0xF8, |a, b| a ^ b);
        salida.extend([bloque.len() as u8 ^ 0x3D ^ suma, suma]);
    }
    con_cabecera(*p.first()?, &salida)
}

/// Descifra un mensaje C3 o C4 y comprueba su contador y la suma de cada bloque.
pub fn descifrar(p: &[u8], contador: u8, claves: &Claves) -> Result<Vec<u8>, Fallo> {
    let contenido = p.get(cabecera(p)..).filter(|c| !c.is_empty() && c.len() % CIFRADO == 0).ok_or(Fallo::Tamano)?;
    let mut claro = Vec::with_capacity(contenido.len() / CIFRADO * CLARO);
    for bloque in contenido.as_chunks::<CIFRADO>().0 {
        let [datos @ .., tamano, suma] = bloque;
        let junto = datos.iter().fold(0_u128, |a, b| a << 8 | u128::from(*b));
        let mut valores = [54, 36, 18, 0].map(|d| {
            let v = (junto >> d) as u32 & 0x3FFFF;
            u32::from_le_bytes([(v >> 10) as u8, (v >> 2) as u8, (v & 3) as u8, 0])
        });
        let [a, b, c, d] = &mut valores;
        *c ^= claves.0[2].2 ^ (*d & 0xFFFF);
        *b ^= claves.0[1].2 ^ (*c & 0xFFFF);
        *a ^= claves.0[0].2 ^ (*b & 0xFFFF);
        let mut salida = [0; CLARO];
        let mut antes = 0;
        for ((d, v), (modulo, factor, xor)) in salida.as_chunks_mut::<2>().0.iter_mut().zip(valores).zip(claves.0) {
            *d = ((xor ^ (v.wrapping_mul(factor) % modulo) ^ antes) as u16).to_le_bytes();
            antes = v & 0xFFFF;
        }
        let largo = usize::from(tamano ^ suma ^ 0x3D);
        let util = salida.get(..largo).filter(|u| !u.is_empty()).ok_or(Fallo::Bloque)?;
        if salida.iter().fold(0xF8, |a, b| a ^ b) != *suma {
            return Err(Fallo::Suma);
        }
        claro.extend_from_slice(util);
    }
    let (&recibido, resto) = claro.split_first().ok_or(Fallo::Tamano)?;
    if recibido != contador {
        return Err(Fallo::Contador { esperado: contador, recibido });
    }
    con_cabecera(p.first().copied().unwrap_or_default(), resto).ok_or(Fallo::Tamano)
}
