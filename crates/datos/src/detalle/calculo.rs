//! Los numeros de la ventana del personaje, con las cuentas del cliente original (`CHARACTER_MACHINE` y `CCharacterInfoWindow`).
//! El servidor no los manda. Faltan los efectos pasajeros y las habilidades de maestro.

use super::{Consulta, Detalles, Ejemplar, GLADIADOR, LUCHADOR, MAESTRIA, MAXIMO, SENOR, engarce, limitar, octeto};
use crate::objetos::{Arma, Objeto};
use std::collections::BTreeMap;

/// Lo que se lleva puesto, por su hueco.
pub type Equipo = BTreeMap<u8, Ejemplar>;

const DERECHA: u8 = 0;
const IZQUIERDA: u8 = 1;
const CASCO: u8 = 2;
const ARMADURA: u8 = 3;
const GUANTES: u8 = 5;
const BOTAS: u8 = 6;
const ALAS: u8 = 7;
const MASCOTA: u8 = 8;
const COLGANTE: u8 = 9;
const ANILLOS: [u8; 2] = [10, 11];
const HUECOS: u8 = 12;

const MAGO: usize = 0;
const CABALLERO: usize = 1;
const ELFA: usize = 2;
const INVOCADORA: usize = 5;

/// Las opciones de conjunto que cuentan aqui, por su numero.
const ATAQUE_MINIMO: u8 = 5;
const ATAQUE_MAXIMO: u8 = 6;
const PODER_MAGICO: u8 = 7;
const ACIERTO: u8 = 9;
const DEFENSA: u8 = 10;
const CRITICO: u8 = 15;
const DE_HABILIDAD: u8 = 19;
const DE_ESCUDO: u8 = 22;
const ELEMENTOS: [&str; 7] = ["ice", "poison", "lightning", "fire", "earth", "wind", "water"];
/// Las armaduras del gladiador que no tienen casco.
const SIN_CASCO: [u16; 7] = [15, 20, 23, 32, 37, 47, 48];

/// Lo que cuenta la ventana del personaje.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Calculo {
    /// Lo que suman los objetos a fuerza, agilidad, vitalidad, energia y mando.
    pub extra: [i64; 5],
    pub dano: (i64, i64),
    /// Con dos armas, o con flechas mejoradas.
    pub dos_armas: bool,
    pub acierto: i64,
    pub acierto_pk: i64,
    /// Lo que suman el nivel 380 y la armonia al acierto entre jugadores.
    pub acierto_extra: i64,
    pub critico: i64,
    pub defensa: i64,
    pub bloqueo: i64,
    /// El conjunto completo da una decima parte mas.
    pub conjunto: bool,
    pub defensa_conjunto: i64,
    pub bloqueo_pk: i64,
    pub bloqueo_extra: i64,
    pub magia: (i64, i64),
    /// Lo que suma el baston, entre parentesis.
    pub baston: Option<i64>,
    pub maldicion: (i64, i64),
    pub libro: Option<i64>,
}

/// Una pieza puesta, con sus opciones y si cumple lo que pide.
struct Pieza<'a> {
    e: &'a Ejemplar,
    t: &'a Objeto,
    opciones: Vec<(&'a str, &'a str, i64)>,
    sirve: bool,
}

impl Pieza<'_> {
    /// Lo que suman sus opciones de un tipo a un atributo.
    fn suma(&self, tipo: &str, atributo: &str) -> i64 {
        if !self.sirve {
            return 0;
        }
        self.opciones.iter().filter(|o| o.0 == tipo && o.1 == atributo).map(|o| o.2).sum()
    }

    /// Cada opcion que sube un tanto por ciento, una tras otra.
    fn por_ciento(&self, v: i64, atributo: &str) -> i64 {
        if !self.sirve {
            return v;
        }
        self.opciones.iter().filter(|o| o.0 == "excellent" && o.1 == atributo).fold(v, |v, o| (v + v * o.2 / 100).min(MAXIMO))
    }

    fn arma(&self) -> bool {
        !matches!(self.t.arma, Arma::Shield | Arma::Otra) || self.t.es("ammunition")
    }

    fn arco(&self) -> bool {
        matches!(self.t.arma, Arma::Bow | Arma::Crossbow) || self.t.es("ammunition")
    }

    /// Un baston o un libro de invocadora.
    fn baston(&self) -> bool {
        matches!(self.t.arma, Arma::Staff | Arma::Book)
    }

    /// Lo que pierde por gastado.
    fn gastado(&self, maxima: u16, con_extra: bool) -> f32 {
        let mut m = i64::from(maxima & 0xFF) + i64::from(self.e.nivel) + i64::from(self.e.nivel.saturating_sub(4));
        if con_extra && self.e.antiguo.is_some() {
            m += 20;
        } else if con_extra && self.e.excelentes & 63 > 0 {
            m += 15;
        }
        let falta = 1.0 - f32::from(self.e.durabilidad) / m as f32;
        if falta > 0.8 {
            0.5
        } else if falta > 0.7 {
            0.3
        } else if falta > 0.5 {
            0.2
        } else {
            0.0
        }
    }

    fn queda(&self, v: i64, con_extra: bool) -> i64 {
        v - (v as f32 * self.gastado(self.t.durability, con_extra)) as i64
    }
}

/// Lo que suman los engarces puestos.
struct Engarces {
    minimo: i64,
    maximo: i64,
    bloqueo: f32,
    defensa: i64,
    escudo: i64,
    magia: i64,
    acierto: i64,
    critico: i64,
}

impl Detalles {
    /// Las cuentas de quien lleva `equipo`. `habilidad` es la elegida, que cuenta en el dano magico.
    pub fn calcular(&self, equipo: &Equipo, habilidad: Option<u16>, c: Consulta) -> Calculo {
        let clase = c.de.clase;
        let extra = self.extra(equipo, c);
        let base = c.de.atributos.map(i64::from);
        let total: [i64; 5] = std::array::from_fn(|i| base.get(i).copied().unwrap_or_default() + extra.get(i).copied().unwrap_or_default());
        let [_, agilidad, _, energia, _] = total;
        let nivel = i64::from(c.de.nivel);
        let puestas: BTreeMap<u8, Pieza> = equipo.iter().filter(|(h, e)| **h < HUECOS && !(e.caduca && e.caducado)).filter_map(|(h, e)| {
            let t = c.objetos.objeto(e.grupo, e.numero)?;
            let mut opciones: Vec<_> = self.opciones_de(e, t, c).into_iter().map(|(tipo, o, v)| (tipo, o.attribute.as_str(), v)).collect();
            // Los anillos de mago no lo dicen en los datos.
            let anillo = match (e.grupo, e.numero, e.nivel) {
                (13, 20, 0 | 3) => 10,
                (13, 107, _) => 15,
                _ => 0,
            };
            if anillo > 0 {
                opciones.extend([("excellent", "wizardryBaseDmgIncrease", anillo), ("excellent", "physicalBaseDmgIncrease", anillo)]);
            }
            Some((*h, Pieza { e, t, opciones, sirve: e.durabilidad > 0 && self.cumple(e, t, &total, c) }))
        }).collect();
        let conjuntos = self.de_los_conjuntos(equipo, &total, c);
        let de_conjunto = |n: u8| conjuntos.iter().filter(|o| o.0 == n).map(|o| i64::from(o.1)).sum::<i64>();
        let g = self.sumar_engarces(&puestas, c);
        // La armonia que ya cuenta, por su clase y su numero.
        let armonia = |h: u8, clase: usize, n: u8| {
            let p = puestas.get(&h)?;
            let (suya, nivel) = p.e.armonia?;
            let (k, _, v) = self.armonia(p.e)?;
            (k == clase && suya == n && p.e.nivel >= nivel).then_some(v)
        };
        let en_manos = |clase, n| [DERECHA, IZQUIERDA].into_iter().filter_map(|h| armonia(h, clase, n)).sum::<i64>();
        let en_todo = |clase, n| (0..HUECOS).filter_map(|h| armonia(h, clase, n)).sum::<i64>();

        let mut r = Calculo { extra, ..Calculo::default() };
        let (dano, dos_armas) = self.dano(&puestas, clase, &total, [de_conjunto(ATAQUE_MINIMO) + g.minimo, de_conjunto(ATAQUE_MAXIMO) + g.maximo], c);
        r.dos_armas = dos_armas;
        let (mut minimo, mut maximo) = self.de_adornos(&puestas, dano, nivel / 12);
        minimo += en_manos(0, 1) + en_manos(0, 5);
        maximo += en_manos(0, 2) + en_manos(0, 5);
        r.dano = (minimo.min(maximo), maximo);

        let [fuerza, .., mando] = total;
        r.acierto = match clase {
            SENOR => nivel * 5 + agilidad * 5 / 2 + fuerza / 6 + mando / 10,
            LUCHADOR => nivel * 3 + agilidad * 5 / 4 + fuerza / 6,
            _ => nivel * 5 + agilidad * 3 / 2 + fuerza / 4,
        } + de_conjunto(ACIERTO) + g.acierto;
        let por = |n: f32, a: f32| (nivel as f32 * n + agilidad as f32 * a) as i64;
        (r.acierto_pk, r.bloqueo_pk) = match clase {
            CABALLERO => (por(3.0, 4.5), por(2.0, 0.5)),
            SENOR => (por(3.0, 4.0), por(2.0, 0.5)),
            ELFA => (por(3.0, 0.6), por(2.0, 0.1)),
            GLADIADOR => (por(3.0, 3.5), por(2.0, 0.25)),
            INVOCADORA => (por(3.0, 3.5), por(2.0, 0.5)),
            LUCHADOR => (por(2.6, 3.6), por(1.5, 0.2)),
            _ => (por(3.0, 4.0), por(2.0, 0.25)),
        };
        let de_380 = |n: u8| -> i64 {
            puestas.values().filter(|p| p.e.guardian).flat_map(|p| self.nivel_380.get(super::tipo(p.e.grupo, p.e.numero)).into_iter().flatten()).filter(|o| o.0 == n).map(|o| i64::from(o.1)).sum()
        };
        r.acierto_extra = de_380(1) + en_manos(0, 8) + en_manos(1, 7);
        r.bloqueo_extra = de_380(3) + (IZQUIERDA..HUECOS).filter_map(|h| armonia(h, 2, 6)).sum::<i64>();
        r.critico = puestas.values().map(|p| p.suma("luck", "criticalDamageChance")).sum::<i64>() + de_conjunto(CRITICO) + g.critico;

        r.bloqueo = self.bloqueo(&puestas, clase, agilidad, g.bloqueo);
        // El caballo del senor oscuro tambien defiende.
        let caballo = puestas.get(&MASCOTA).filter(|p| p.sirve && (p.e.grupo, p.e.numero) == (13, 4)).and(c.de.caballo).map_or(0, |n| super::mascota::defensa(agilidad, n));
        let defensa = self.defensa(&puestas, clase, agilidad, [de_conjunto(DEFENSA), de_conjunto(DE_ESCUDO), caballo], &g);
        let de_armonia = en_todo(2, 1);
        let lleva = |n: u16| puestas.values().any(|p| (p.e.grupo, p.e.numero) == (13, n));
        let en_anillos = |n: u16| ANILLOS.iter().filter_map(|h| equipo.get(h)).any(|e| (e.grupo, e.numero) == (13, n) && !(e.caduca && e.caducado));
        let mut anillo = if en_anillos(39) { (defensa + de_armonia) / 10 } else { 0 };
        if lleva(80) || lleva(106) {
            anillo += 50;
        }
        r.defensa = defensa + de_armonia + anillo;
        r.defensa_conjunto = (defensa + anillo) / 10;
        r.conjunto = conjunto_entero(&puestas, clase);

        let (magia, baston) = self.magia(&puestas, clase, energia, &g);
        r.baston = baston;
        let h = habilidad.and_then(|n| c.habilidades.de(n));
        let invoca = habilidad.is_some_and(|n| (223..=224).contains(&n));
        let dano_h = h.map_or(0, |h| i64::from(h.damage));
        let mut m = magia;
        if !invoca {
            m = (m.0 + dano_h, m.1 + dano_h + dano_h / 2);
            let poder = de_conjunto(PODER_MAGICO);
            if poder != 0 {
                let veces = 1.0 + poder as f32 / 100.0;
                m = ((m.0 as f32 * veces) as i64, (m.1 as f32 * veces) as i64);
            }
            let maestria = h.and_then(|h| ELEMENTOS.iter().zip(MAESTRIA..).find(|(e, _)| **e == h.elemento)).map_or(0, |(_, n)| de_conjunto(n));
            let mas = maestria + de_conjunto(DE_HABILIDAD);
            m = (m.0 + mas, m.1 + mas);
        }
        let de_armonia = en_todo(1, 1);
        let sin_adornos = m.1;
        m = self.de_adornos(&puestas, m, nivel / 25);
        r.magia = (m.0 + de_armonia, m.1 + de_armonia);
        r.baston = r.baston.and_then(|_| puestas.get(&DERECHA)).map(|p| {
            let poder = self.poder(p) as f32 / 100.0;
            ((sin_adornos + de_armonia) as f32 * (poder - poder * p.gastado(p.t.magic_durability, true))) as i64
        });
        if clase == INVOCADORA {
            self.maldecir(&puestas, energia, if invoca { dano_h } else { 0 }, &mut r);
        }
        r
    }

    /// El bonus antiguo de cada objeto sube un atributo. Las opciones de conjunto que suben atributos no cuentan en el original.
    pub(super) fn extra(&self, equipo: &Equipo, c: Consulta) -> [i64; 5] {
        let mut l = [0; 5];
        for (h, e) in equipo.iter().filter(|(h, e)| **h < HUECOS && e.durabilidad > 0 && !(e.caduca && e.caducado)) {
            let Some(t) = c.objetos.objeto(e.grupo, e.numero) else { continue };
            // Solo la primera capa del senor suma su mando.
            if *h == ALAS && (e.grupo, e.numero) == (13, 30) {
                let mando: i64 = self.opciones_de(e, t, c).iter().filter(|o| o.1.attribute == "totalLeadership").map(|o| o.2).sum();
                l[4] += mando;
            }
            let Some((_, grado)) = e.antiguo.filter(|a| a.1 > 0) else { continue };
            let (d, i) = match t.attack_type {
                1 => ("ancientBonusStrength", 0),
                2 => ("ancientBonusAgility", 1),
                3 => ("ancientBonusEnergy", 3),
                4 => ("ancientBonusVitality", 2),
                _ => continue,
            };
            if let (Some(o), Some(x)) = (self.opciones.get(d).and_then(|d| d.options.first()), l.get_mut(i)) {
                *x += o.valor(e, grado, c);
            }
        }
        l
    }

    /// Si la clase y los atributos bastan para llevarlo.
    fn cumple(&self, e: &Ejemplar, t: &Objeto, total: &[i64; 5], c: Consulta) -> bool {
        let pide_clase = |k: usize| super::CLASES.get(k).and_then(|k| t.class_requirements.get(*k)).copied().unwrap_or_default();
        let suya = pide_clase(c.de.clase);
        if suya > c.de.grado || (suya == 0 && !(c.de.clase == GLADIADOR && pide_clase(MAGO) > 0 && pide_clase(CABALLERO) > 0)) {
            return false;
        }
        let (nivel, pide) = self.requisitos(e, t);
        let menos = self.armonia(e).filter(|_| e.armonia.is_some_and(|a| e.nivel >= a.1)).map_or([0, 0], |(k, _, v)| match (k, e.armonia.map_or(0, |a| a.0)) {
            (0, 3) | (1, 2) => [v, 0],
            (0, 4) | (1, 3) => [0, v],
            _ => [0, 0],
        });
        nivel <= i64::from(c.de.nivel + c.de.maestro) && pide.iter().zip(menos.iter().chain(std::iter::repeat(&0))).zip(total).all(|((p, m), x)| p - m <= *x)
    }

    /// Las opciones encendidas de los conjuntos antiguos que se llevan.
    fn de_los_conjuntos(&self, equipo: &Equipo, total: &[i64; 5], c: Consulta) -> Vec<(u8, u8)> {
        let mut cuantas: BTreeMap<u8, usize> = BTreeMap::new();
        let mut otra: Option<&Ejemplar> = None;
        for (h, e) in equipo.iter().filter(|(h, e)| **h < HUECOS && !matches!(**h, ALAS | MASCOTA) && e.durabilidad > 0) {
            if !c.objetos.objeto(e.grupo, e.numero).is_some_and(|t| self.cumple(e, t, total, c)) {
                continue;
            }
            // Dos iguales cuentan como una.
            let igual = |o: &Ejemplar| (o.grupo, o.numero, o.antiguo.map(|a| a.0)) == (e.grupo, e.numero, e.antiguo.map(|a| a.0));
            if matches!(*h, IZQUIERDA | 11) && otra.is_some_and(igual) {
                continue;
            }
            if let Some((n, _)) = e.antiguo.and_then(|a| self.conjunto(e.grupo, e.numero, a.0)) {
                *cuantas.entry(n).or_default() += 1;
            }
            if matches!(*h, DERECHA | 10) {
                otra = Some(e);
            }
        }
        let mut l = vec![];
        for (n, puestas) in cuantas.into_iter().filter(|x| x.1 >= 2) {
            let Some(s) = self.conjuntos.get(usize::from(n)) else { continue };
            let completo = puestas >= usize::from(s.piezas);
            let clase = octeto(&s.clases, c.de.clase);
            let vale = |o: &(u8, u8)| o.1 != 0 && (o.0 < MAESTRIA || (clase != 0 && c.de.grado >= clase));
            for (i, par) in s.normales.iter().take(usize::from(s.piezas).saturating_sub(1)).enumerate() {
                if completo || i + 1 < puestas {
                    l.extend(par.iter().copied().filter(vale));
                }
            }
            l.extend(s.extras.iter().copied().filter(vale));
            if completo {
                l.extend(s.completas.iter().copied().filter(vale));
            }
        }
        l
    }

    fn sumar_engarces(&self, puestas: &BTreeMap<u8, Pieza>, c: Consulta) -> Engarces {
        let mut g = Engarces { minimo: 0, maximo: 0, bloqueo: 1.0, defensa: 0, escudo: 0, magia: 0, acierto: 0, critico: 0 };
        for p in puestas.values().filter(|p| p.t.maximum_sockets > 0 && p.e.durabilidad > 0) {
            for (n, grado) in p.e.engarces.iter().filter_map(|s| engarce(*s)) {
                let v = self.valor_de_engarce(n, grado, c);
                match n {
                    0 | 4 => (g.minimo, g.maximo) = (g.minimo + v, g.maximo + v),
                    2 => g.maximo += v,
                    3 => g.minimo += v,
                    10 => g.bloqueo *= 1.0 + v as f32 * 0.01,
                    11 => g.defensa += v,
                    12 => g.escudo += v,
                    18 => g.magia += v,
                    19 => g.acierto += v,
                    32 => g.critico += v,
                    _ => {}
                }
            }
            let Some((n, m)) = p.e.bono_engarces.and_then(|b| Some((b, self.bonos.get(usize::from(b))?))) else { continue };
            let v = m.calcular(m.valores.first().copied().unwrap_or_default(), c);
            match n {
                0 => (g.minimo, g.maximo) = (g.minimo + v, g.maximo + v),
                1 | 3 => g.magia += v,
                2 => (g.minimo, g.magia) = (g.minimo + v, g.magia + v),
                4 => g.defensa += v,
                _ => {}
            }
        }
        g
    }

    /// El dano fisico y si salen las dos manos.
    fn dano(&self, puestas: &BTreeMap<u8, Pieza>, clase: usize, total: &[i64; 5], mas: [i64; 2], c: Consulta) -> ((i64, i64), bool) {
        let [fuerza, agilidad, vitalidad, energia, _] = *total;
        let (d, i) = (puestas.get(&DERECHA), puestas.get(&IZQUIERDA));
        let con_arco = i.is_some_and(|p| p.t.arma == Arma::Bow && p.e.durabilidad > 0) || d.is_some_and(|p| p.t.arma == Arma::Crossbow && p.e.durabilidad > 0);
        let base = match clase {
            _ if con_arco => [agilidad / 7 + fuerza / 14, agilidad / 4 + fuerza / 8],
            ELFA | INVOCADORA => [(fuerza + agilidad) / 7, (fuerza + agilidad) / 4],
            CABALLERO => [fuerza / 6, fuerza / 4],
            GLADIADOR => [fuerza / 6 + energia / 12, fuerza / 4 + energia / 9],
            SENOR => [fuerza / 7 + energia / 14, fuerza / 5 + energia / 10],
            LUCHADOR => [fuerza / 7 + vitalidad / 15, fuerza / 5 + vitalidad / 12],
            _ => [fuerza / 8, fuerza / 4],
        };
        // Cada mano, y de cada una el minimo y el maximo.
        let (mut derecha, mut izquierda) = (base, base);
        let en = |l: &mut [i64; 2], f: &dyn Fn(i64, usize) -> i64| l.iter_mut().enumerate().for_each(|(k, v)| *v = f(*v, k));
        let normal = |p: &Pieza| p.suma("option", "physicalBaseDmg") + p.suma("option", "baseDamageBonus");
        if let Some(a) = puestas.get(&ALAS).filter(|a| a.t.durability != 0) {
            let v = a.queda(normal(a), false);
            en(&mut derecha, &|x, _| x + v);
            en(&mut izquierda, &|x, _| x + v);
        }
        let excelente = |p: &Pieza, v: i64| p.por_ciento(v + p.suma("excellent", "physicalBaseDmg"), "physicalBaseDmgIncrease");
        let propio = |p: &Pieza| {
            let t = p.t;
            [t.damage_min, t.damage_max].map(|b| p.queda(if t.damage_min == 0 { 0 } else { self.sumar(p.e, t, "damage", b, t.damage_min, true) } + normal(p), true))
        };
        if let Some(p) = d.filter(|p| p.e.durabilidad > 0) {
            let v = propio(p);
            en(if p.baston() { &mut izquierda } else { &mut derecha }, &|x, k| x + v.get(k).copied().unwrap_or_default());
            en(&mut derecha, &|x, _| excelente(p, x));
        }
        if let Some(p) = i.filter(|p| p.e.durabilidad > 0) {
            let v = propio(p);
            en(&mut izquierda, &|x, k| excelente(p, x + v.get(k).copied().unwrap_or_default()));
        }
        for p in [COLGANTE, 10, 11].iter().filter_map(|h| puestas.get(h)).filter(|p| p.e.durabilidad > 0) {
            for l in [&mut derecha, &mut izquierda] {
                en(l, &|x, _| excelente(p, x));
            }
        }
        for l in [&mut derecha, &mut izquierda] {
            en(l, &|x, k| x + mas.get(k).copied().unwrap_or_default());
        }
        let mut dos = false;
        // Las flechas mejoradas.
        if let (Some(a), Some(b)) = (d.filter(|p| p.arco()), i.filter(|p| p.arco())) {
            let sube = |x: i64, n: u8| x + (x as f32 * (f32::from(n * 2 + 1) * 0.01) + 1.0) as i64;
            if (b.e.grupo, b.e.numero) == (4, 7) && b.e.nivel > 0 {
                en(&mut derecha, &|x, _| sube(x, b.e.nivel));
                dos = clase == ELFA;
            } else if (a.e.grupo, a.e.numero) == (4, 15) && a.e.nivel > 0 {
                en(&mut izquierda, &|x, _| sube(x, a.e.nivel));
                dos = clase == ELFA;
            }
        }
        let _ = c;
        let usa_izquierda = i.is_some_and(|p| p.t.arma == Arma::Bow) || (!d.is_some_and(|p| p.t.arma == Arma::Crossbow) && d.is_none_or(|p| p.baston()));
        let mut r = if usa_izquierda { izquierda } else { derecha };
        let ([a, b], [x, y]) = (derecha, izquierda);
        let espada = |p: &&Pieza| matches!(p.t.arma, Arma::Sword | Arma::Axe | Arma::Mace | Arma::Glove);
        if matches!(clase, CABALLERO | GLADIADOR) && d.is_some_and(Pieza::arma) && i.is_some_and(Pieza::arma) {
            dos = true;
            r = [a * 55 / 100 + x * 55 / 100, b * 55 / 100 + y * 55 / 100];
        } else if clase == LUCHADOR && d.as_ref().is_some_and(espada) && i.as_ref().is_some_and(espada) {
            dos = true;
            r = [(a + x) * 60 / 100, (b + y) * 65 / 100];
        }
        ((r[0], r[1]), dos)
    }

    /// Lo que suman los anillos de transformacion y las mascotas.
    fn de_adornos(&self, puestas: &BTreeMap<u8, Pieza>, (mut a, mut b): (i64, i64), fenrir: i64) -> (i64, i64) {
        let anillo = ANILLOS.iter().filter_map(|h| puestas.get(h)).filter(|p| p.e.grupo == 13).map(|p| match p.e.numero {
            41 => 20,
            76 => 30,
            122 => 40,
            _ => 0,
        }).max().unwrap_or_default();
        (a, b) = (a + anillo, b + anillo);
        if let Some(p) = puestas.get(&MASCOTA).filter(|p| p.e.grupo == 13) {
            let veces = |v: i64, n: f32| v + (v as f32 * n) as i64;
            (a, b) = match p.e.numero {
                37 if p.e.excelentes == 4 => (a + fenrir, b + fenrir),
                64 => (veces(a, 0.4), veces(b, 0.4)),
                123 => (veces(a, 0.2), veces(b, 0.2)),
                1 => (veces(a, 0.3), veces(b, 0.3)),
                _ => (a, b),
            };
        }
        (a, b)
    }

    fn bloqueo(&self, puestas: &BTreeMap<u8, Pieza>, clase: usize, agilidad: i64, engarces: f32) -> i64 {
        let mut v = agilidad / match clase {
            ELFA | INVOCADORA => 4,
            SENOR => 7,
            LUCHADOR => 10,
            _ => 3,
        };
        if let Some(p) = puestas.get(&IZQUIERDA).filter(|p| p.e.durabilidad > 0) {
            let suyo = self.sumar(p.e, p.t, "blockRate", p.t.block_rate, p.t.block_rate, false).min(255);
            v += p.queda(suyo, true) + p.queda(p.suma("option", "defenseRatePvm"), true);
            v = p.por_ciento(v, "defenseRatePvm");
        }
        for h in (CASCO..=BOTAS).chain([11, 10]) {
            if let Some(p) = puestas.get(&h) {
                v = p.por_ciento(v, "defenseRatePvm");
            }
        }
        (v as f32 * engarces) as i64
    }

    fn defensa(&self, puestas: &BTreeMap<u8, Pieza>, clase: usize, agilidad: i64, [conjunto, de_escudo, caballo]: [i64; 3], g: &Engarces) -> i64 {
        let mut v = agilidad / match clase {
            ELFA => 10,
            CABALLERO | INVOCADORA => 3,
            MAGO => 4,
            SENOR => 7,
            LUCHADOR => 8,
            _ => 5,
        };
        let propia = |p: &Pieza| self.sumar(p.e, p.t, "defense", p.t.defense, p.t.defense, false);
        for (h, p) in puestas.range(IZQUIERDA..=ALAS).filter(|(_, p)| p.e.durabilidad > 0) {
            v += p.queda(propia(p) + p.suma("option", "defenseBase"), *h != ALAS);
        }
        if let Some(n) = nivel_del_conjunto(puestas, clase) {
            let veces = match n {
                10 => 0.05,
                11 => 0.1,
                12 => 0.15,
                13 => 0.2,
                14 => 0.25,
                15 => 0.3,
                _ => 0.0_f32,
            };
            v += (v as f32 * veces) as i64;
        }
        v += conjunto;
        let escudo = puestas.get(&IZQUIERDA);
        if escudo.is_some_and(|p| p.t.arma == Arma::Shield) {
            v += v * de_escudo / 100;
        }
        v += caballo + g.defensa;
        if let Some(p) = escudo.filter(|p| p.e.durabilidad > 0) {
            v = (v as f32 + (propia(p) * g.escudo) as f32 * 0.01) as i64;
        }
        limitar(v)
    }

    fn poder(&self, p: &Pieza) -> i64 {
        if p.t.magic_power == 0 {
            return 0;
        }
        let mas = self.formula(p.t, "magicPower", "perLevelAfterHalving").and_then(serde_json::Value::as_i64).unwrap_or_default();
        limitar(self.sumar(p.e, p.t, "magicPower", p.t.magic_power, p.t.magic_power, true) / 2 + mas * i64::from(p.e.nivel))
    }

    /// El dano magico sin la habilidad, y si lo sube un baston.
    fn magia(&self, puestas: &BTreeMap<u8, Pieza>, clase: usize, energia: i64, g: &Engarces) -> ((i64, i64), Option<i64>) {
        let (mut a, mut b) = (energia / 9, energia / 4);
        let (d, i) = (puestas.get(&DERECHA), puestas.get(&IZQUIERDA).filter(|p| p.e.durabilidad > 0 && clase != INVOCADORA));
        // La opcion de las espadas magicas sube los dos danos.
        let normal = |p: &Pieza| if p.opciones.iter().any(|o| o.1 == "baseDamageBonus") { p.suma("option", "baseDamageBonus") } else { p.suma("option", "wizardryBaseDmg") };
        let excelente = |p: &Pieza, v: i64| p.por_ciento(v + p.suma("excellent", "wizardryBaseDmg"), "wizardryBaseDmgIncrease");
        let mut pon = |v: i64, p: Option<&Pieza>| {
            (a, b) = (a + v, b + v);
            if let Some(p) = p {
                (a, b) = (excelente(p, a), excelente(p, b));
            }
        };
        if let Some(p) = puestas.get(&ALAS) {
            pon(p.queda(p.suma("option", "wizardryBaseDmg"), false), None);
        }
        if let Some(p) = d.filter(|p| p.e.durabilidad > 0) {
            pon(p.queda(normal(p), true), Some(p));
        }
        if let Some(p) = i.filter(|p| p.arma()) {
            pon(if clase == GLADIADOR { 0 } else { p.queda(normal(p), true) }, Some(p));
        }
        // El original vuelve a contar la mano izquierda, con la opcion de la derecha.
        if let Some(p) = i {
            pon(if clase == GLADIADOR { 0 } else { p.queda(d.map_or(0, normal), true) }, Some(p));
        }
        for p in [COLGANTE, 10, 11].iter().filter_map(|h| puestas.get(h)).filter(|p| p.e.durabilidad > 0) {
            pon(0, Some(p));
        }
        pon(g.magia, None);
        ((a, b), d.filter(|p| p.baston() || p.t.es("magicSword")).map(|_| 0))
    }

    fn maldecir(&self, puestas: &BTreeMap<u8, Pieza>, energia: i64, habilidad: i64, r: &mut Calculo) {
        let (mut a, mut b) = (energia / 9, energia / 4);
        if let Some(p) = puestas.get(&ALAS) {
            let v = p.queda(p.suma("option", "curseBaseDmg"), false);
            (a, b) = (a + v, b + v);
        }
        let libro = puestas.get(&IZQUIERDA);
        if let Some(p) = libro.filter(|p| p.e.durabilidad > 0) {
            let v = p.queda(p.suma("option", "curseBaseDmg"), true) + p.suma("excellent", "wizardryBaseDmg");
            (a, b) = (p.por_ciento(a + v, "wizardryBaseDmgIncrease"), p.por_ciento(b + v, "wizardryBaseDmgIncrease"));
        }
        // El fenrir y el diablillo no suben la maldicion.
        let sube = puestas.get(&MASCOTA).is_some_and(|p| matches!(p.e.numero, 64 | 123));
        (a, b) = (a + habilidad, b + habilidad + habilidad / 2);
        let anillo = ANILLOS.iter().filter_map(|h| puestas.get(h)).filter(|p| p.e.grupo == 13).map(|p| match p.e.numero {
            76 => 30,
            122 => 40,
            _ => 0,
        }).max().unwrap_or_default();
        (a, b) = (a + anillo, b + anillo);
        if sube {
            let n = if puestas.get(&MASCOTA).is_some_and(|p| p.e.numero == 64) { 0.4 } else { 0.2_f32 };
            (a, b) = (a + (a as f32 * n) as i64, b + (b as f32 * n) as i64);
        }
        r.maldicion = (a, b);
        r.libro = libro.filter(|p| p.t.arma == Arma::Book).map(|p| {
            let poder = self.poder(p) as f32 / 100.0;
            (b as f32 * (poder - poder * p.gastado(p.t.magic_durability, true))) as i64
        });
    }
}

/// Las piezas de la armadura que cuentan para el conjunto.
fn armadura(clase: usize) -> impl Iterator<Item = u8> {
    (CASCO..=BOTAS).filter(move |h| !(clase == GLADIADOR && *h == CASCO || clase == LUCHADOR && *h == GUANTES))
}

/// El nivel mas bajo de una armadura entera del mismo juego, desde +9.
fn nivel_del_conjunto(puestas: &BTreeMap<u8, Pieza>, clase: usize) -> Option<u8> {
    let l: Vec<&Pieza> = armadura(clase).map(|h| puestas.get(&h)).collect::<Option<_>>()?;
    let n = l.first()?.e.numero;
    let sin_casco = clase != GLADIADOR || puestas.get(&ARMADURA).is_some_and(|p| SIN_CASCO.contains(&p.e.numero));
    let nivel = l.iter().map(|p| p.e.nivel).min()?;
    (sin_casco && nivel >= 9 && l.iter().all(|p| p.e.numero == n)).then_some(nivel)
}

fn conjunto_entero(puestas: &BTreeMap<u8, Pieza>, clase: usize) -> bool {
    let l: Option<Vec<&Pieza>> = armadura(clase).map(|h| puestas.get(&h).filter(|p| p.e.durabilidad > 0)).collect();
    let sin_casco = clase != GLADIADOR || puestas.get(&ARMADURA).is_some_and(|p| SIN_CASCO.contains(&p.e.numero));
    l.is_some_and(|l| sin_casco && l.first().is_some_and(|a| l.iter().all(|p| p.e.numero == a.e.numero)))
}
