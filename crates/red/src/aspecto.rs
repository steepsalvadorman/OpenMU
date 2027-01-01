//! El aspecto de un jugador como lo manda el servidor: clase, postura y lo que lleva puesto, en 27 bytes.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Puesto {
    pub grupo: u8,
    pub numero: u16,
    /// Nivel de brillo de 0 a 7, no el nivel exacto del objeto.
    pub brillo: u8,
    pub excelente: bool,
    pub antiguo: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Aspecto {
    /// Numero de clase del servidor.
    pub clase: u8,
    pub conjunto_antiguo: bool,
    pub es_gm: bool,
    /// Mano derecha y mano izquierda.
    pub armas: [Option<Puesto>; 2],
    /// Casco, armadura, pantalon, guantes y botas.
    pub ropa: [Option<Puesto>; 5],
    pub alas: Option<Puesto>,
    pub mascota: Option<Puesto>,
    /// Color del Fenrir: 1 negro, 2 azul, 3 dorado.
    pub variante: u8,
}

fn puesto(b: [u8; 3]) -> Option<Puesto> {
    let [alto, bajo, brillo] = b;
    (alto != 0xFF || bajo != 0xFF).then(|| Puesto {
        grupo: alto >> 4,
        numero: u16::from(alto & 0xF) << 8 | u16::from(bajo),
        brillo: brillo >> 4,
        excelente: brillo & 8 != 0,
        antiguo: brillo & 4 != 0,
    })
}

impl Aspecto {
    pub const LARGO: usize = 27;

    /// Las mejoras y los males que lleva: van detras de su aspecto.
    pub fn estados(b: &[u8]) -> &[u8] {
        let Some([n, resto @ ..]) = b.get(Self::LARGO..) else { return &[] };
        resto.get(..usize::from(*n)).unwrap_or(resto)
    }

    pub fn leer(b: &[u8]) -> Option<Self> {
        let [clase, marcas, resto @ ..] = b.first_chunk::<{ Self::LARGO }>()?;
        let (objetos, cola) = resto.as_chunks::<3>();
        let &[d, i, casco, armadura, pantalon, guantes, botas, [a1, a2, m1]] = objetos.first_chunk::<8>()?;
        let &[m2] = cola.first_chunk::<1>()?;
        let mascota = puesto([m1, m2, 0]);
        Some(Self {
            clase: *clase,
            conjunto_antiguo: marcas & 0x10 != 0,
            es_gm: marcas & 0x20 != 0,
            armas: [puesto(d), puesto(i)],
            ropa: [casco, armadura, pantalon, guantes, botas].map(puesto),
            alas: puesto([a1, a2, 0]),
            // Los bits del color del Fenrir comparten sitio con el numero, que no pasa de 511.
            mascota: mascota.map(|p| Puesto { numero: p.numero & 0x1FF, ..p }),
            variante: if mascota.is_some() { m1 >> 1 & 7 } else { 0 },
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_el_caballero_de_prueba() {
        // `test0Dk`, tal como lo manda OpenMU.
        let b = [
            0x07, 0, 0, 0x1A, 0x78, 0, 0x1A, 0x78, 0x70, 0x2D, 0x78, 0x80, 0x2D, 0x78, 0x90, 0x2D, 0x78, 0xA0, 0x2D, 0x78, 0xB0, 0x2D, 0x78,
            0xC0, 0x24, 0xD6, 0x25,
        ];
        let a = Aspecto::leer(&b).unwrap_or_default();
        let espada = Puesto { grupo: 0, numero: 26, brillo: 7, excelente: true, antiguo: false };
        assert_eq!((a.clase, a.armas), (7, [Some(espada); 2]));
        assert_eq!(a.ropa.map(|r| r.map(|r| (r.grupo, r.numero))), [7, 8, 9, 10, 11].map(|g| Some((g, 45))));
        assert_eq!(a.alas.map(|a| (a.grupo, a.numero)), Some((12, 36)));
        // El Cuerno de Fenrir dorado: objeto 37 con el color 3.
        assert_eq!((a.mascota.map(|m| (m.grupo, m.numero)), a.variante), (Some((13, 37)), 3));
        assert!(Aspecto::leer(&b[..26]).is_none());
        assert_eq!(Aspecto::leer(&[0xFF; 27]).map(|a| (a.armas, a.alas, a.mascota)), Some(([None; 2], None, None)));
    }
}
