//! Lectura de RML: etiquetas, atributos y texto.

use crate::Error;

#[derive(Debug, Clone, Default)]
pub struct Elemento {
    pub etiqueta: String,
    pub atributos: Vec<(String, String)>,
    pub hijos: Vec<Hijo>,
}

#[derive(Debug, Clone)]
pub enum Hijo {
    Elemento(Elemento),
    Texto(String),
}

/// Etiquetas que no se cierran.
const SUELTAS: [&str; 5] = ["link", "img", "input", "br", "progress"];
/// Tambien se recorre con llamadas anidadas: no puede ser muy hondo.
const PROFUNDIDAD: usize = 64;

impl Elemento {
    pub fn atributo(&self, n: &str) -> Option<&str> {
        self.atributos.iter().find(|(k, _)| k == n).map(|(_, v)| v.as_str())
    }

    pub fn buscar(&self, etiqueta: &str) -> Option<&Self> {
        self.hijos.iter().find_map(|h| match h {
            Hijo::Elemento(e) if e.etiqueta == etiqueta => Some(e),
            Hijo::Elemento(e) => e.buscar(etiqueta),
            Hijo::Texto(_) => None,
        })
    }

    pub fn elementos(&self) -> impl Iterator<Item = &Self> {
        self.hijos.iter().filter_map(|h| if let Hijo::Elemento(e) = h { Some(e) } else { None })
    }

    /// Mete unos hijos en el elemento con ese identificador.
    pub(crate) fn llenar(&mut self, id: &str, nuevos: &mut Vec<Hijo>) -> bool {
        if self.atributo("id") == Some(id) {
            self.hijos.append(nuevos);
            return true;
        }
        self.hijos.iter_mut().any(|h| if let Hijo::Elemento(e) = h { e.llenar(id, nuevos) } else { false })
    }

    /// Lee un documento entero.
    pub fn leer(texto: &str) -> Result<Self, Error> {
        let mut pila = vec![Self::default()];
        let mut resto = texto.trim_start_matches('\u{FEFF}');
        while !resto.is_empty() {
            if let Some(r) = resto.strip_prefix("<!--") {
                resto = r.split_once("-->").map_or("", |p| p.1);
            } else if let Some(r) = resto.strip_prefix("</") {
                let (nombre, r) = r.split_once('>').ok_or_else(|| Error("etiqueta sin terminar".into()))?;
                resto = r;
                let nombre = nombre.trim();
                // Una suelta puede traer su cierre igualmente.
                if SUELTAS.contains(&nombre) && pila.last().is_none_or(|e| e.etiqueta != nombre) {
                    continue;
                }
                let Some(e) = pila.pop().filter(|e| e.etiqueta == nombre) else {
                    return Err(Error(format!("sobra </{nombre}>")));
                };
                pila.last_mut().ok_or_else(|| Error("cierre de mas".into()))?.hijos.push(Hijo::Elemento(e));
            } else if let Some(r) = resto.strip_prefix('<') {
                let (e, cerrada, r) = abrir(r)?;
                resto = r;
                if cerrada || SUELTAS.contains(&e.etiqueta.as_str()) {
                    if let Some(p) = pila.last_mut() {
                        p.hijos.push(Hijo::Elemento(e));
                    }
                } else if pila.len() < PROFUNDIDAD {
                    pila.push(e);
                } else {
                    return Err(Error("demasiados niveles".into()));
                }
            } else {
                let fin = resto.find('<').unwrap_or(resto.len());
                let (t, r) = resto.split_at(fin);
                resto = r;
                // Los espacios seguidos cuentan como uno.
                let junto = t.split_whitespace().collect::<Vec<_>>().join(" ");
                if !junto.is_empty() && let Some(p) = pila.last_mut() {
                    let (a, z) = (t.starts_with(char::is_whitespace), t.ends_with(char::is_whitespace));
                    let junto = format!("{}{junto}{}", if a { " " } else { "" }, if z { " " } else { "" });
                    p.hijos.push(Hijo::Texto(entidades(&junto)));
                }
            }
        }
        match pila.as_mut_slice() {
            [raiz] => Ok(std::mem::take(raiz)),
            _ => Err(Error(format!("falta cerrar <{}>", pila.last().map_or("", |e| &e.etiqueta)))),
        }
    }
}

fn abrir(t: &str) -> Result<(Elemento, bool, &str), Error> {
    let mal = || Error("etiqueta mal escrita".into());
    let fin = t.find(|c: char| c.is_whitespace() || c == '>' || c == '/').ok_or_else(mal)?;
    let (nombre, mut r) = t.split_at(fin);
    let mut e = Elemento { etiqueta: nombre.to_owned(), ..Elemento::default() };
    loop {
        r = r.trim_start();
        if let Some(r) = r.strip_prefix("/>") {
            return Ok((e, true, r));
        }
        if let Some(r) = r.strip_prefix('>') {
            return Ok((e, false, r));
        }
        let fin = r.find(|c: char| c.is_whitespace() || matches!(c, '=' | '>' | '/')).filter(|f| *f > 0).ok_or_else(mal)?;
        let (k, resto) = r.split_at(fin);
        r = resto.trim_start();
        let mut valor = String::new();
        if let Some(v) = r.strip_prefix('=') {
            let v = v.trim_start();
            let comilla = v.chars().next().filter(|c| matches!(c, '"' | '\'')).ok_or_else(mal)?;
            let (v, resto) = v.get(1..).and_then(|v| v.split_once(comilla)).ok_or_else(mal)?;
            valor = entidades(v);
            r = resto;
        }
        e.atributos.push((k.to_owned(), valor));
    }
}

fn entidades(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    let mut r = t;
    while let Some((antes, tras)) = r.split_once('&') {
        s.push_str(antes);
        let leida = tras.split_once(';').filter(|(n, _)| n.len() < 9).and_then(|(n, resto)| {
            let c = match n {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => '\u{A0}',
                _ => {
                    let n = n.strip_prefix('#')?;
                    let n = n.strip_prefix('x').map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())?;
                    char::from_u32(n)?
                }
            };
            Some((c, resto))
        });
        if let Some((c, resto)) = leida {
            s.push(c);
            r = resto;
        } else {
            s.push('&');
            r = tras;
        }
    }
    s.push_str(r);
    s
}
