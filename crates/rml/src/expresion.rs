//! Las expresiones de los enlaces de datos: `nivel > 5 && !muerto ? 'alto' : 'bajo'`.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Default)]
pub enum Valor {
    #[default]
    Nulo,
    Si(bool),
    Numero(f64),
    Texto(String),
    Lista(Vec<Valor>),
    Mapa(BTreeMap<String, Valor>),
}

impl Valor {
    pub fn es_cierto(&self) -> bool {
        match self {
            Self::Nulo => false,
            Self::Si(b) => *b,
            Self::Numero(n) => *n != 0.0,
            Self::Texto(t) => !t.is_empty() && t != "0" && t != "false",
            Self::Lista(l) => !l.is_empty(),
            Self::Mapa(_) => true,
        }
    }

    pub fn numero(&self) -> f64 {
        match self {
            Self::Si(b) => f64::from(u8::from(*b)),
            Self::Numero(n) => *n,
            Self::Texto(t) => t.trim().parse().unwrap_or_default(),
            _ => 0.0,
        }
    }

    pub fn mapa<K: Into<String>, V: Into<Self>>(l: impl IntoIterator<Item = (K, V)>) -> Self {
        Self::Mapa(l.into_iter().map(|(k, v)| (k.into(), v.into())).collect())
    }

    pub fn campo(&self, n: &str) -> Self {
        match self {
            Self::Mapa(m) => m.get(n).cloned().unwrap_or_default(),
            Self::Lista(l) if n == "size" => Self::Numero(l.len() as f64),
            Self::Lista(l) => n.parse::<usize>().ok().and_then(|i| l.get(i)).cloned().unwrap_or_default(),
            _ => Self::Nulo,
        }
    }
}

impl std::fmt::Display for Valor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Nulo | Self::Lista(_) | Self::Mapa(_) => Ok(()),
            Self::Si(b) => write!(f, "{}", u8::from(*b)),
            Self::Numero(n) => write!(f, "{n}"),
            Self::Texto(t) => f.write_str(t),
        }
    }
}

impl From<&str> for Valor {
    fn from(t: &str) -> Self {
        Self::Texto(t.to_owned())
    }
}
impl From<String> for Valor {
    fn from(t: String) -> Self {
        Self::Texto(t)
    }
}
impl From<bool> for Valor {
    fn from(b: bool) -> Self {
        Self::Si(b)
    }
}
impl From<f64> for Valor {
    fn from(n: f64) -> Self {
        Self::Numero(n)
    }
}
impl From<u32> for Valor {
    fn from(n: u32) -> Self {
        Self::Numero(n.into())
    }
}
impl From<Vec<Valor>> for Valor {
    fn from(l: Vec<Valor>) -> Self {
        Self::Lista(l)
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Ficha {
    Nombre(String),
    Numero(f64),
    Texto(String),
    Signo(&'static str),
}

const SIGNOS: [&str; 23] =
    ["||", "&&", "==", "!=", "<=", ">=", "<", ">", "+", "-", "*", "/", "%", "!", "?", ":", "|", "(", ")", ",", "[", "]", "="];

fn fichas(t: &str) -> Option<Vec<Ficha>> {
    let (mut l, mut r) = (vec![], t.trim_start());
    while let Some(c) = r.chars().next() {
        if c == '\'' || c == '"' {
            let (s, resto) = r.get(1..)?.split_once(c)?;
            l.push(Ficha::Texto(s.to_owned()));
            r = resto;
        } else if c.is_ascii_digit() {
            let fin = r.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(r.len());
            let (n, resto) = r.split_at(fin);
            l.push(Ficha::Numero(n.parse().ok()?));
            r = resto;
        } else if c.is_alphabetic() || c == '_' {
            let fin = r.find(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '.')).unwrap_or(r.len());
            let (n, resto) = r.split_at(fin);
            l.push(Ficha::Nombre(n.to_owned()));
            r = resto;
        } else {
            let s = SIGNOS.iter().find(|s| r.starts_with(**s))?;
            l.push(Ficha::Signo(s));
            r = r.get(s.len()..)?;
        }
        r = r.trim_start();
    }
    Some(l)
}

struct Lector<'a> {
    fichas: &'a [Ficha],
    datos: &'a dyn Fn(&str) -> Valor,
    hondo: u32,
}

impl Lector<'_> {
    fn signo(&mut self, s: &str) -> bool {
        match self.fichas.split_first() {
            Some((Ficha::Signo(x), resto)) if *x == s => {
                self.fichas = resto;
                true
            }
            _ => false,
        }
    }

    fn todo(&mut self) -> Option<Valor> {
        self.hondo += 1;
        if self.hondo > 64 {
            return None;
        }
        let v = self.binaria(0)?;
        let v = if self.signo("?") {
            let a = self.todo()?;
            if !self.signo(":") {
                return None;
            }
            let b = self.todo()?;
            if v.es_cierto() { a } else { b }
        } else {
            v
        };
        self.hondo -= 1;
        Some(v)
    }

    fn binaria(&mut self, nivel: usize) -> Option<Valor> {
        const NIVELES: [&[&str]; 6] = [&["||"], &["&&"], &["==", "!="], &["<=", ">=", "<", ">"], &["+", "-"], &["*", "/", "%"]];
        let Some(signos) = NIVELES.get(nivel) else { return self.unaria() };
        let mut a = self.binaria(nivel + 1)?;
        while let Some(s) = signos.iter().find(|s| self.signo(s)) {
            let b = self.binaria(nivel + 1)?;
            let texto = matches!(a, Valor::Texto(_)) || matches!(b, Valor::Texto(_));
            a = match *s {
                "||" => Valor::Si(a.es_cierto() || b.es_cierto()),
                "&&" => Valor::Si(a.es_cierto() && b.es_cierto()),
                "==" | "!=" => {
                    let igual = if texto { a.to_string() == b.to_string() } else { a.numero() == b.numero() };
                    Valor::Si(igual == (*s == "=="))
                }
                "<" => Valor::Si(a.numero() < b.numero()),
                ">" => Valor::Si(a.numero() > b.numero()),
                "<=" => Valor::Si(a.numero() <= b.numero()),
                ">=" => Valor::Si(a.numero() >= b.numero()),
                "+" if texto => Valor::Texto(format!("{a}{b}")),
                "+" => Valor::Numero(a.numero() + b.numero()),
                "-" => Valor::Numero(a.numero() - b.numero()),
                "*" => Valor::Numero(a.numero() * b.numero()),
                "/" => Valor::Numero(if b.numero() == 0.0 { 0.0 } else { a.numero() / b.numero() }),
                _ => Valor::Numero(if b.numero() == 0.0 { 0.0 } else { a.numero() % b.numero() }),
            };
        }
        Some(a)
    }

    fn unaria(&mut self) -> Option<Valor> {
        if self.signo("!") {
            return Some(Valor::Si(!self.unaria()?.es_cierto()));
        }
        if self.signo("-") {
            return Some(Valor::Numero(-self.unaria()?.numero()));
        }
        let mut v = if self.signo("(") {
            let v = self.todo()?;
            self.signo(")").then_some(v)?
        } else {
            let (f, resto) = self.fichas.split_first()?;
            self.fichas = resto;
            match f {
                Ficha::Numero(n) => Valor::Numero(*n),
                Ficha::Texto(t) => Valor::Texto(t.clone()),
                Ficha::Nombre(n) if n == "true" => Valor::Si(true),
                Ficha::Nombre(n) if n == "false" => Valor::Si(false),
                Ficha::Nombre(n) => (self.datos)(n),
                Ficha::Signo(_) => return None,
            }
        };
        while self.signo("[") {
            let i = self.todo()?;
            self.signo("]").then_some(())?;
            v = v.campo(&i.to_string());
            // Tras un indice puede seguir `.campo`, que llega como parte del nombre siguiente.
        }
        // Las funciones de formato: `valor | nombre(argumentos)`.
        while self.signo("|") {
            let Some((Ficha::Nombre(f), resto)) = self.fichas.split_first() else { return None };
            self.fichas = resto;
            let mut args = vec![];
            if self.signo("(") {
                while !self.signo(")") {
                    args.push(self.todo()?);
                    self.signo(",");
                }
            }
            let n = args.first().map_or(0, |a| a.numero() as usize).min(12);
            v = match f.as_str() {
                "to_lower" => Valor::Texto(v.to_string().to_lowercase()),
                "to_upper" => Valor::Texto(v.to_string().to_uppercase()),
                "format" => Valor::Texto(format!("{:.n$}", v.numero())),
                "round" => Valor::Numero(v.numero().round()),
                _ => v,
            };
        }
        Some(v)
    }
}

/// Calcula una expresion. `None` si no se entiende.
pub fn evaluar(t: &str, datos: &dyn Fn(&str) -> Valor) -> Option<Valor> {
    let f = fichas(t)?;
    let mut l = Lector { fichas: &f, datos, hondo: 0 };
    let v = l.todo()?;
    l.fichas.is_empty().then_some(v)
}

/// Una llamada de un evento: su nombre y sus argumentos ya calculados. Admite varias separadas por `;`.
pub fn llamadas(t: &str, datos: &dyn Fn(&str) -> Valor) -> Option<Vec<(String, Vec<Valor>)>> {
    let mut l = vec![];
    for una in t.split(';').map(str::trim).filter(|u| !u.is_empty()) {
        // `modelo = valor` asigna: se trata como la llamada `=modelo`.
        if let Some((a, b)) = una.split_once('=').filter(|(a, b)| !b.starts_with('=') && !a.ends_with(['!', '<', '>']) && !a.contains('(')) {
            l.push((format!("={}", a.trim()), vec![evaluar(b, datos)?]));
            continue;
        }
        let Some((n, args)) = una.split_once('(') else {
            l.push((una.to_owned(), vec![]));
            continue;
        };
        let f = fichas(args.strip_suffix(')')?)?;
        let mut lector = Lector { fichas: &f, datos, hondo: 0 };
        let mut valores = vec![];
        while !lector.fichas.is_empty() {
            valores.push(lector.todo()?);
            lector.signo(",");
        }
        l.push((n.trim().to_owned(), valores));
    }
    Some(l)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn calcula_como_el_original() {
        let d = |n: &str| match n {
            "nivel" => Valor::Numero(7.0),
            "nombre" => "Ana".into(),
            "lista" => vec![Valor::Numero(4.0), Valor::Numero(5.0)].into(),
            _ => Valor::Nulo,
        };
        let e = |t: &str| evaluar(t, &d).map(|v| v.to_string());
        assert_eq!(e("nivel * 2 + 1").as_deref(), Some("15"));
        assert_eq!(e("nivel > 5 && !nada ? 'alto' : 'bajo'").as_deref(), Some("alto"));
        assert_eq!(e("nombre + ' ' + nivel + 'px'").as_deref(), Some("Ana 7px"));
        assert_eq!(e("nombre == 'Ana' || falta").as_deref(), Some("1"));
        assert_eq!(e("lista[1] - 1").as_deref(), Some("4"));
        assert_eq!(e("2.345 | format(1)").as_deref(), Some("2.3"));
        assert_eq!(e("1 / 0").as_deref(), Some("0"));
        assert!(e("(1 + ").is_none() && e(&"(".repeat(500)).is_none() && e("1 $ 2").is_none());
        assert_eq!(llamadas("sumar(0, nombre); cerrar", &d), Some(vec![("sumar".into(), vec![Valor::Numero(0.0), "Ana".into()]), ("cerrar".into(), vec![])]));
    }
}
