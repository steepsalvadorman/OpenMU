//! Un objeto como lo manda el servidor: de 5 a 15 bytes, segun lo que lleve.

/// Lo que se sabe de un objeto concreto.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Objeto {
    pub grupo: u8,
    pub numero: u16,
    pub nivel: u8,
    pub caduca: bool,
    pub caducado: bool,
    pub durabilidad: u8,
    pub suerte: bool,
    pub habilidad: bool,
    /// Opcion normal: su tipo y su grado.
    pub opcion: Option<(u8, u8)>,
    pub excelentes: u8,
    /// Conjunto antiguo y grado de su bonus.
    pub antiguo: Option<(u8, u8)>,
    pub armonia: u8,
    /// Opcion de los objetos de nivel 380.
    pub guardian: bool,
    pub bono_engarces: u8,
    pub engarces: Vec<u8>,
}

impl Objeto {
    /// Lee un objeto y devuelve tambien cuantos bytes ocupaba. `None` si esta cortado.
    pub fn leer(b: &[u8]) -> Option<(Self, usize)> {
        let &[alto, bajo, nivel, durabilidad, marcas] = b.first_chunk()?;
        let mut i = 5;
        let mut siguiente = |bit: u8| -> Option<Option<u8>> {
            if marcas & bit == 0 {
                return Some(None);
            }
            let v = *b.get(i)?;
            i += 1;
            Some(Some(v))
        };
        let opcion = siguiente(0x01)?;
        let excelentes = siguiente(0x08)?;
        let antiguo = siguiente(0x10)?;
        let armonia = siguiente(0x20)?;
        let engarces = siguiente(0x80)?;
        let cuantos = engarces.map_or(0, |e| usize::from(e & 0xF));
        let lista = b.get(i..i + cuantos)?.to_vec();
        Some((
            Self {
                grupo: alto >> 4,
                numero: u16::from(alto & 0xF) << 8 | u16::from(bajo),
                nivel: nivel & 0x3F,
                caduca: nivel & 0x40 != 0,
                caducado: nivel & 0x80 != 0,
                durabilidad,
                suerte: marcas & 2 != 0,
                habilidad: marcas & 4 != 0,
                opcion: opcion.map(|o| (o >> 4, o & 0xF)),
                excelentes: excelentes.unwrap_or_default(),
                antiguo: antiguo.map(|a| (a & 0xF, a >> 4)),
                armonia: armonia.unwrap_or_default(),
                guardian: marcas & 0x40 != 0,
                bono_engarces: engarces.unwrap_or_default() >> 4,
                engarces: lista,
            },
            i + cuantos,
        ))
    }

    /// Una lista de objetos, cada uno detras de su hueco. Se para en el primero cortado.
    pub fn lista(mut b: &[u8], cuantos: u8) -> Vec<(u8, Self)> {
        let mut v = vec![];
        for _ in 0..cuantos {
            let Some((&hueco, resto)) = b.split_first() else { break };
            let Some((o, n)) = Self::leer(resto) else { break };
            b = resto.get(n..).unwrap_or_default();
            v.push((hueco, o));
        }
        v
    }

    /// Objetos en el suelo: numero, si acaba de caer, casilla y objeto.
    pub fn suelo(mut b: &[u8], cuantos: u8) -> Vec<(u16, bool, (u8, u8), Self)> {
        let mut v = vec![];
        for _ in 0..cuantos {
            let Some((&[a, c, x, y], resto)) = b.split_first_chunk() else { break };
            let Some((o, n)) = Self::leer(resto) else { break };
            b = resto.get(n..).unwrap_or_default();
            v.push((u16::from_be_bytes([a & 0x7F, c]), a & 0x80 != 0, (x, y), o));
        }
        v
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_objetos_de_varios_tamanos() {
        // Una pocion, y una espada con opcion, suerte, habilidad, excelente y dos engarces.
        let b = [12, 0xE0, 3, 0, 5, 0, 13, 0x00, 26, 15, 255, 0x8F, 0x04, 0x3F, 0x12, 7, 9, 99];
        let l = Objeto::lista(&b, 3);
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].0, l[0].1.grupo, l[0].1.numero, l[0].1.durabilidad), (12, 14, 3, 5));
        let e = &l[1].1;
        assert_eq!((e.grupo, e.numero, e.nivel, e.opcion, e.excelentes), (0, 26, 15, Some((0, 4)), 0x3F));
        assert_eq!((e.suerte, e.habilidad, e.bono_engarces, e.engarces.as_slice()), (true, true, 1, [7, 9].as_slice()));
        assert!(Objeto::leer(&b[7..14]).is_none());
        for n in 0..b.len() {
            let _ = (Objeto::lista(&b[..n], 255), Objeto::suelo(&b[n..], 255));
        }
    }
}
