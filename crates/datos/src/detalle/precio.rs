//! Lo que vale un objeto en una tienda (`ItemValue` del original).

use super::{Consulta, Detalles, Ejemplar, Linea, Tono, del_codigo, maxima, rellena};
use crate::objetos::Objeto;

/// Para que se pregunta el precio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trato {
    Comprar,
    Vender,
    Reparar,
}

const TOPE: i64 = 3_000_000_000;
/// Las joyas que se agrupan de diez en diez, por su numero en el grupo de las alas.
const GRUPOS: [(u16, i32); 10] = [
    (30, 9_000_000),
    (31, 6_000_000),
    (136, 45_000_000),
    (137, 36_000_000),
    (138, 60_000_000),
    (139, 18_600),
    (140, 18_600),
    (141, 810_000),
    (142, 18_600),
    (143, 18_600),
];

fn redondear(v: i64) -> i64 {
    match v {
        1000.. => v / 100 * 100,
        100.. => v / 10 * 10,
        _ => v,
    }
}

/// Un precio con sus puntos de millar: `1,234,567`.
pub fn con_comas(v: i64) -> String {
    let n = v.unsigned_abs().to_string();
    let mut s = String::new();
    for (i, c) in n.chars().enumerate() {
        if i > 0 && (n.len() - i).is_multiple_of(3) {
            s.push(',');
        }
        s.push(c);
    }
    if v < 0 { format!("-{s}") } else { s }
}

/// Los precios que dependen solo del objeto, su nivel y cuantos hay.
fn fijo(e: &Ejemplar, t: &Objeto) -> Option<i64> {
    let (nivel, cuantos) = (e.nivel, i64::from(e.durabilidad));
    let de = |l: &[i64]| l.get(usize::from(nivel)).copied();
    let flechas = |l: [i64; 4]| if t.durability > 0 { de(&l).unwrap_or_default() * cuantos / i64::from(t.durability) } else { 0 };
    if t.es("bloodCastleTicketPart") {
        return Some(de(&[0, 10_000, 50_000, 100_000, 300_000, 500_000, 800_000, 1_000_000, 1_200_000]).unwrap_or_default());
    }
    let hasta_7 = |l: [i64; 8]| l.get(usize::from(nivel.min(7))).copied().unwrap_or_default();
    Some(match (e.grupo, e.numero) {
        (4, 7) => flechas([100, 1400, 2200, 3000]),
        (4, 15) => flechas([70, 1200, 2000, 2800]),
        // El original multiplica en 32 bits, y las pilas grandes se desbordan.
        (12, n) if GRUPOS.iter().any(|g| g.0 == n) => GRUPOS.iter().find(|g| g.0 == n).map_or(0, |g| g.1.wrapping_mul(i32::from(nivel) + 1).wrapping_mul(10).into()),
        (14, 13) => 9_000_000,
        (14, 14) => 6_000_000,
        (12, 15) => 810_000,
        (14, 16) => 45_000_000,
        (14, 22) => 36_000_000,
        (14, 141) => 224_000 * 3,
        (14, 142) => 182_000 * 3,
        (14, 143) => 157_000 * 3,
        (14, 144) => 121_000 * 3,
        (13, 14) => de(&[180_000, 7_500_000]).unwrap_or_default(),
        (13, 3) => 960_000,
        (13, 15) => 33_000_000,
        (13, 18) => 3 * if nivel == 1 { 50_000 } else { 200_000 + 20_000 * (i64::from(nivel) - 1) },
        (14, 28 | 111) => 600_000,
        (14, 29 | 110 | 101 | 103..=108) => cuantos * 30_000,
        (14, 102 | 109) => 30_000,
        (13, 29) => 5000,
        (14, 21) => match nivel {
            0..=2 => 9000,
            3 => cuantos * 3900,
            _ => 0,
        },
        (14, 17) => hasta_7([30_000, 10_000, 50_000, 100_000, 300_000, 500_000, 800_000, 1_000_000]),
        (14, 18) => hasta_7([30_000, 15_000, 75_000, 150_000, 450_000, 750_000, 1_200_000, 1_500_000]),
        (14, 19) => hasta_7([120_000, 60_000, 84_000, 120_000, 180_000, 240_000, 300_000, 180_000]),
        (13, 49..=51) => match nivel {
            1 => 500_000,
            2 => 600_000,
            3 => 800_000,
            4 => 1_000_000,
            5 => 1_200_000,
            6 => 1_400_000,
            _ => 9000,
        },
        _ if t.es("secondClassQuestItem") || t.es("thirdClassQuestItem") => 9000,
        (14, 9) if nivel == 1 => 1000,
        (14, 20) => 900,
        (14, 51 | 63) => 200_000,
        (14, 52) => 99,
        (14, 10) => 750,
        (14, 31) => 60_000_000,
        (14, 7) => de(&[900_000, 450_000]).unwrap_or_default() * cuantos,
        (13, 7) => de(&[1_500_000, 1_200_000]).unwrap_or_default(),
        (13, 11) => de(&[100_000, 2_400_000]).unwrap_or_default(),
        (14, n @ 35..=37) => i64::from(n - 34) * 2000 * cuantos,
        (14, n @ 38..=40) => i64::from(n - 37) * 2500 * cuantos,
        (14, 100 | 85..=87 | 90) => 300 * cuantos,
        _ => return None,
    })
}

impl Detalles {
    /// El precio en zen. Las mascotas del senor oscuro valen por su nivel: ver `precio_de_mascota`.
    pub fn precio(&self, e: &Ejemplar, t: &Objeto, para: Trato, c: Consulta) -> i64 {
        if t.buy_price != 0 {
            let v = i64::from(t.buy_price);
            return redondear(if para == Trato::Comprar { v } else { v / 3 });
        }
        let (g, n) = (e.grupo, e.numero);
        let opciones: Vec<(&str, &str, i64)> = self.opciones_de(e, t, c).into_iter().map(|(k, o, v)| (k, o.attribute.as_str(), v)).collect();
        // Los anillos de mago y el dinorant llevan las suyas aparte.
        let sueltas = del_codigo(e);
        let sueltas_excelentes = sueltas.iter().any(|(f, _)| *f != "AbsorbDAdditionalDamage" && *f != "MaxAGDIncreased");
        let excelente = sueltas_excelentes || opciones.iter().any(|o| o.0 == "excellent" || o.1 == "attackSpeedAny");
        let nivel = i32::from(e.nivel);
        let mut n2 = i32::from(t.level) + nivel * 3 + if excelente { 25 } else { 0 };
        let alas = g == 12 && (n <= 6 || matches!(n, 36..=43 | 50));
        let mut v: i64 = if let Some(v) = fijo(e, t) {
            // Cada mejora del dinorant vale lo mismo.
            v + if (g, n) == (13, 3) { 300_000 * sueltas.len() as i64 } else { 0 }
        } else if t.sell_value > 0 {
            let mut v = i64::from(t.sell_value) * i64::from(t.sell_value) * 10 / 12;
            if g == 14 && matches!(n, 3 | 6) {
                v = 1500;
            }
            if g == 14 && n <= 8 {
                if nivel > 0 {
                    v = v.saturating_mul(1 << nivel.min(30));
                }
                v = v / 10 * 10 * i64::from(e.durabilidad);
                return if para == Trato::Comprar { v } else { v / 3 / 10 * 10 };
            }
            v
        } else if (g, n) == (13, 20) {
            if nivel == 0 { 3000 } else { 0 }
        } else if g == 13 && matches!(n, 52 | 53) {
            3_000_000
        } else if (g, n) == (13, 31) {
            match nivel {
                0 => 30_000_000,
                1 => 15_000_000,
                _ => 0,
            }
        } else if (g == 12 && !alas) || g == 13 || g == 15 {
            let base = 100 + i64::from(n2.wrapping_mul(n2).wrapping_mul(n2));
            opciones.iter().filter(|o| o.1 == "healthRecoveryMultiplier").fold(base, |v, o| v + v * o.2)
        } else if (g, n) == (14, 53) {
            0
        } else {
            const SUBE: [i32; 11] = [4, 10, 25, 45, 65, 95, 135, 185, 245, 305, 365];
            n2 += usize::from(e.nivel).checked_sub(5).and_then(|i| SUBE.get(i)).copied().unwrap_or_default();
            let cubo = (40 + n2).wrapping_mul(n2).wrapping_mul(n2);
            let mut v = if alas { i64::from(cubo.wrapping_mul(11).wrapping_add(40_000_000)) } else { 100 + i64::from(cubo / 8) };
            if g <= 6 && !t.dos_manos {
                v = v * 80 / 100;
            }
            v = self.por_opciones(v, e, t, &opciones);
            v + self.por_engarces(v, e, t, c)
        };
        v = v.min(TOPE);
        if para == Trato::Reparar {
            v = redondear(v);
        }
        if para != Trato::Comprar {
            v /= 3;
        }
        let cuantos = i64::from(e.durabilidad);
        v = match (g, n) {
            (13, 32) | (14, 45..=50) => cuantos * 50,
            (13, 33) => cuantos * 100,
            (13, 34) => cuantos * 1000,
            (13, 35) => cuantos * 10_000,
            (13, 36) => 30_000,
            (13, 37) => 50_000,
            _ => v,
        };
        if t.es("gambleItem") {
            v = 1_000_000;
        }
        let aparte = match (g, n) {
            (14, 112 | 113 | 121..=124) | (13, 80 | 76 | 64 | 65 | 109..=115) => Some(1000),
            (13, 122 | 123) => Some(2000),
            (12, 130..=135) => Some(80),
            _ => None,
        };
        v = aparte.unwrap_or(v);
        // Lo gastado baja el precio de venta, menos en lo que no se gasta.
        let no_se_gasta = aparte.is_some() || t.es("ammunition") || g >= 14 || (g == 12 && (7..=19).contains(&n)) || (g == 13 && matches!(n, 7 | 10 | 11 | 14..=20 | 29 | 32..=37 | 49..=51 | 128..=134));
        if para == Trato::Vender && !no_se_gasta && (g, n) != (13, 31) {
            let gastado = 1.0 - f32::from(e.durabilidad) / maxima(e, t, self.excelente(e, t)) as f32;
            v -= i64::from((v as f32 * 0.6 * gastado) as i64 as u32);
        }
        if t.es("luckyItem") { 0 } else { redondear(v) }
    }

    fn por_opciones(&self, mut v: i64, e: &Ejemplar, t: &Objeto, opciones: &[(&str, &str, i64)]) -> i64 {
        let mas = |v: i64, n: f64| v + (v as f64 * n / 10.0) as i64;
        let grado = |v: i64, n: i64| match n {
            1 => mas(v, 6.0),
            2 => mas(v, 14.0),
            3 => mas(v, 28.0),
            4 => mas(v, 56.0),
            _ => v,
        };
        let con_alas = e.grupo == 12 && (e.numero <= 6 || matches!(e.numero, 36..=43 | 49 | 50));
        let habilidad = t.skill.filter(|_| e.habilidad).is_some_and(|s| matches!(s, 18..=24 | 56 | 234 | 235 | 238 | 260 | 261));
        let mut hecha = false;
        for (tipo, atributo, n) in opciones {
            // La habilidad va detras de las opciones de las alas.
            if *tipo != "wing" && !hecha {
                hecha = true;
                if habilidad {
                    v += (v as f64 * 1.5) as i64;
                }
            }
            v = match (*tipo, *atributo) {
                ("luck", _) => v + (v as f64 * 25.0 / 100.0) as i64,
                ("option", "defenseRatePvm") => if n % 5 == 0 { grado(v, n / 5) } else { v },
                ("option", "healthRecoveryMultiplier") => if con_alas { grado(v, *n) } else if n % 4 == 0 { grado(v, n / 4) } else { v },
                ("option", "physicalBaseDmg" | "baseDamageBonus" | "wizardryBaseDmg" | "curseBaseDmg" | "defenseBase") => if n % 4 == 0 { grado(v, n / 4) } else { v },
                ("excellent", _) | ("wing", "attackSpeedAny") => v * 2,
                ("wing", a) if a != "totalLeadership" => v + (v as f64 * 25.0 / 100.0) as i64,
                _ => v,
            };
        }
        if habilidad && !hecha {
            v += (v as f64 * 1.5) as i64;
        }
        v
    }

    fn por_engarces(&self, v: i64, e: &Ejemplar, t: &Objeto, c: Consulta) -> i64 {
        if t.maximum_sockets == 0 {
            return 0;
        }
        let mut suma = (v as f32 * (e.engarces.len() as f32 * 0.8)) as i64;
        for (n, grado) in e.engarces.iter().filter_map(|s| super::engarce(*s)) {
            let clase = match n {
                10..=15 => 1,
                16..=20 => 2,
                21..=28 => 3,
                29..=33 => 4,
                34..=40 => 5,
                _ => 0,
            };
            let esfera = Ejemplar { grupo: 12, numero: 100 + u16::from(grado) * 6 + clase, ..Ejemplar::default() };
            if let Some(t) = c.objetos.objeto(12, esfera.numero) {
                suma += self.precio(&esfera, t, Trato::Comprar, c);
            }
        }
        suma
    }

    /// Lo que vale una mascota del senor oscuro: en la tienda dan un tercio.
    pub fn precio_de_mascota(numero: u16, nivel: u8, para: Trato) -> i64 {
        let v = i64::from(nivel) * if numero == 4 { 2_000_000 } else { 1_000_000 };
        if para == Trato::Comprar { v } else { redondear(v / 3) }
    }

    /// Lo que cuesta reparar. Uno mismo paga dos veces y media lo que pide el herrero. Nada, si no se repara.
    pub fn arreglo(&self, e: &Ejemplar, t: &Objeto, propio: bool, c: Consulta) -> Option<i64> {
        if t.repairable == Some(false) || e.grupo >= 14 {
            return None;
        }
        let gastado = 1.0 - f32::from(e.durabilidad) / maxima(e, t, self.excelente(e, t)) as f32;
        if gastado <= 0.0 {
            return Some(0);
        }
        let raiz = (self.precio(e, t, Trato::Reparar, c).min(400_000_000) as f64).sqrt();
        let mut v = (3.5 * raiz * raiz.sqrt() * f64::from(gastado)) as i64 + 1;
        if e.durabilidad == 0 {
            v = (v as f64 * 1.4) as i64;
        }
        if propio {
            v = (v as f64 * 2.5) as i64;
        }
        Some(redondear(v))
    }

    /// Lo que cobra el entrenador por curar del todo a una mascota.
    pub fn curar(e: &Ejemplar, t: &Objeto, valor: i64) -> i64 {
        let gastado = 1.0 - f32::from(e.durabilidad) / maxima(e, t, false) as f32;
        if gastado <= 0.0 {
            return 0;
        }
        let raiz = (valor.min(400_000_000) as f64).sqrt();
        let v = (3.5 * raiz * raiz.sqrt() * f64::from(gastado)) as i64 + 1;
        redondear(if e.durabilidad == 0 { (v as f64 * 1.4) as i64 } else { v })
    }

    /// El cuadro del martillo: el coste, el nombre y lo que le queda.
    pub fn cuadro_de_arreglo(&self, e: &Ejemplar, t: &Objeto, propio: bool, c: Consulta) -> Vec<Linea> {
        let (Some(v), Some((nombre, tono))) = (self.arreglo(e, t, propio, c), self.nombre(e, c)) else { return vec![] };
        let linea = |texto: String, tono, negrita| Linea { texto, tono, negrita };
        let nada = || linea(String::new(), Tono::Blanco, false);
        let mut l = vec![nada(), linea(rellena("RepairingCostS", c.idioma, &[&con_comas(v)]), tono, true), nada(), linea(nombre, tono, true), nada()];
        if !e.caduca {
            l.push(linea(rellena("DurabilityDD", c.idioma, &[&e.durabilidad, &maxima(e, t, self.excelente(e, t))]), Tono::Blanco, false));
        }
        l.push(nada());
        l
    }

    /// Las dos lineas del precio en una tienda, del color del nombre.
    pub fn lineas_de_precio(&self, e: &Ejemplar, t: &Objeto, para: Trato, c: Consulta) -> Vec<Linea> {
        // El original lo ensena en 32 bits sin signo.
        let v = con_comas(i64::from(self.precio(e, t, para, c) as u32));
        let tono = self.nombre(e, c).map_or(Tono::Blanco, |n| n.1);
        let texto = if para == Trato::Comprar { rellena("PurchasingPriceSS", c.idioma, &[&v, &v]) } else { rellena("SellingPriceS", c.idioma, &[&v]) };
        vec![Linea { texto, tono, negrita: false }, Linea { texto: String::new(), tono: Tono::Blanco, negrita: false }]
    }

    /// Si una tienda lo compra.
    pub fn se_vende(e: &Ejemplar, t: &Objeto) -> bool {
        if e.caduca && e.caducado && t.sellable_when_rental_expired {
            return true;
        }
        let no = match (e.grupo, e.numero, e.nivel) {
            (14, 21, 1) | (13, 20, 1 | 2) | (14, 20, 1..=5) => true,
            (13, 20, 0) => e.caduca && !e.caducado,
            _ => false,
        };
        !no && t.sellable != Some(false)
    }
}
