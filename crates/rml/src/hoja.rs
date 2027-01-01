//! Hojas de estilo RCSS: reglas, selectores y hojas de imagenes.

use crate::documento::Elemento;
use std::{collections::HashMap, path::{Path, PathBuf}};

/// Un trozo de una imagen.
#[derive(Debug, Clone, PartialEq)]
pub struct Recorte {
    pub archivo: PathBuf,
    /// x, y, ancho y alto en pixeles de la imagen.
    pub caja: [f32; 4],
    /// Pixeles de la imagen por unidad de la pantalla.
    pub escala: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Simple {
    etiqueta: Option<String>,
    id: Option<String>,
    clases: Vec<String>,
    atributos: Vec<(String, Option<String>)>,
    pseudos: Vec<Pseudo>,
}

#[derive(Debug, Clone, PartialEq)]
enum Pseudo {
    Encima,
    Pulsado,
    /// Cada `a` elementos desde el `b`.
    Hijo(i32, i32),
    Ultimo,
    No(Box<Simple>),
    /// Estados que aqui no se dan: foco, marcado, arrastre...
    Otro,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Union {
    Dentro,
    Hijo,
    Siguiente,
    Hermano,
}

#[derive(Debug, Clone)]
struct Regla {
    /// Del ultimo al primero, con lo que une cada uno al siguiente.
    selector: Vec<(Simple, Union)>,
    peso: (u32, u32, u32, usize),
    valores: std::sync::Arc<Vec<(String, String)>>,
}

#[derive(Debug, Default, Clone)]
pub struct Hoja {
    reglas: Vec<Regla>,
    pub recortes: HashMap<String, Recorte>,
    /// Los valores con nombre del tema: `token(nombre)`.
    pub(crate) fichas: HashMap<String, String>,
    /// Lo que no se entendio.
    pub avisos: Vec<String>,
}

/// Un elemento ya montado, tal como lo ven los selectores.
pub(crate) struct Visto<'a> {
    pub etiqueta: &'a str,
    pub id: &'a str,
    pub clases: &'a [String],
    pub atributos: &'a [(String, String)],
    /// Posicion entre sus hermanos, desde 1, y cuantos son.
    pub puesto: (i32, i32),
    /// El hermano anterior: su etiqueta, su id y sus clases.
    pub anterior: Option<(&'a str, &'a str, &'a [String])>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) struct Raton {
    pub encima: bool,
    pub pulsado: bool,
}

impl Simple {
    fn leer(t: &str) -> Option<Self> {
        let mut s = Self::default();
        let mut r = t;
        let fin = |r: &str| r.find(['.', '#', ':', '[']).unwrap_or(r.len());
        if !r.starts_with(['.', '#', ':', '[']) {
            let (n, resto) = r.split_at(fin(r));
            s.etiqueta = (n != "*").then(|| n.to_owned());
            r = resto;
        }
        while let Some(c) = r.chars().next() {
            let cola = r.get(1..)?;
            if c == '[' {
                let (a, resto) = cola.split_once(']')?;
                s.atributos.push(match a.split_once('=') {
                    Some((k, v)) => (k.trim().to_owned(), Some(v.trim().trim_matches(['"', '\'']).to_owned())),
                    None => (a.trim().to_owned(), None),
                });
                r = resto;
                continue;
            }
            // Un parentesis puede llevar dentro otro selector.
            let hasta = match (c, cola.find('(')) {
                (':', Some(p)) if p < fin(cola) => cola.find(')')? + 1,
                _ => fin(cola),
            };
            let (n, resto) = cola.split_at(hasta);
            r = resto;
            match c {
                '.' => s.clases.push(n.to_owned()),
                '#' => s.id = Some(n.to_owned()),
                _ => s.pseudos.push(match n.split_once('(').map(|(a, b)| (a, b.trim_end_matches(')').trim())) {
                    None if n == "hover" => Pseudo::Encima,
                    None if n == "active" => Pseudo::Pulsado,
                    None if n == "first-child" => Pseudo::Hijo(0, 1),
                    None if n == "last-child" => Pseudo::Ultimo,
                    Some(("nth-child", x)) => match x {
                        "odd" => Pseudo::Hijo(2, 1),
                        "even" => Pseudo::Hijo(2, 0),
                        _ => {
                            let x = x.replace(' ', "");
                            match x.split_once('n') {
                                Some((a, b)) => Pseudo::Hijo(match a { "" | "+" => 1, "-" => -1, _ => a.parse().ok()? }, if b.is_empty() { 0 } else { b.parse().ok()? }),
                                None => Pseudo::Hijo(0, x.parse().ok()?),
                            }
                        }
                    },
                    Some(("not", x)) => Pseudo::No(Box::new(Self::leer(x)?)),
                    _ => Pseudo::Otro,
                }),
            }
        }
        Some(s)
    }

    fn casa(&self, v: &Visto, r: Raton) -> bool {
        self.etiqueta.as_ref().is_none_or(|e| e == v.etiqueta)
            && self.id.as_ref().is_none_or(|i| i == v.id)
            && self.clases.iter().all(|c| v.clases.contains(c))
            && self.atributos.iter().all(|(k, x)| v.atributos.iter().any(|(a, b)| a == k && x.as_ref().is_none_or(|x| x == b)))
            && self.pseudos.iter().all(|p| match p {
                Pseudo::Encima => r.encima,
                Pseudo::Pulsado => r.pulsado,
                Pseudo::Hijo(0, b) => v.puesto.0 == *b,
                Pseudo::Hijo(a, b) => (v.puesto.0 - b) % a == 0 && (v.puesto.0 - b) / a >= 0,
                Pseudo::Ultimo => v.puesto.0 == v.puesto.1,
                Pseudo::No(s) => !s.casa(v, r),
                Pseudo::Otro => false,
            })
    }

    fn casa_hermano(&self, h: Option<(&str, &str, &[String])>) -> bool {
        h.is_some_and(|(etiqueta, id, clases)| {
            self.casa(&Visto { etiqueta, id, clases, atributos: &[], puesto: (0, 0), anterior: None }, Raton::default())
        })
    }
}

fn selector(t: &str) -> Option<Vec<(Simple, Union)>> {
    // Los signos que unen se separan para leerlos como palabras.
    let mut limpio = String::new();
    let mut hondo = 0;
    for c in t.chars() {
        hondo += match c {
            '(' | '[' => 1,
            ')' | ']' => -1,
            _ => 0,
        };
        if hondo == 0 && matches!(c, '>' | '+' | '~') {
            limpio.extend([' ', c, ' ']);
        } else if hondo > 0 && c == ' ' {
            limpio.push('\u{1}');
        } else {
            limpio.push(c);
        }
    }
    let mut l: Vec<(Simple, Union)> = vec![];
    let mut union = Union::Dentro;
    for p in limpio.split_whitespace() {
        match p {
            ">" => union = Union::Hijo,
            "+" => union = Union::Siguiente,
            "~" => union = Union::Hermano,
            _ => {
                l.push((Simple::leer(&p.replace('\u{1}', " "))?, union));
                union = Union::Dentro;
            }
        }
    }
    l.reverse();
    (!l.is_empty()).then_some(l)
}

fn sin_comentarios(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    let mut r = t;
    while let Some((a, b)) = r.split_once("/*") {
        s.push_str(a);
        r = b.split_once("*/").map_or("", |p| p.1);
    }
    s.push_str(r);
    s
}

/// Parte un bloque por sus llaves: lo de antes, lo de dentro y lo de despues.
fn bloque(t: &str) -> Option<(&str, &str, &str)> {
    let abre = t.find('{')?;
    let mut hondo = 0_i32;
    for (i, c) in t.char_indices().skip_while(|(i, _)| *i < abre) {
        match c {
            '{' => hondo += 1,
            '}' => hondo -= 1,
            _ => {}
        }
        if hondo == 0 {
            return Some((t.get(..abre)?, t.get(abre + 1..i)?, t.get(i + 1..)?));
        }
    }
    None
}

fn declaraciones(t: &str) -> Vec<(String, String)> {
    t.split(';').filter_map(|d| d.split_once(':')).map(|(k, v)| (k.trim().to_lowercase(), v.trim().to_owned())).collect()
}

impl Hoja {
    /// Anade un archivo; los suyos pesan mas que los anteriores a igualdad de selector.
    pub fn anadir(&mut self, texto: &str, carpeta: &Path) {
        let mut limpio = sin_comentarios(texto);
        while let Some((antes, resto)) = limpio.split_once("token(") {
            let (nombre, tras) = resto.split_once(')').unwrap_or((resto, ""));
            let valor = self.fichas.get(nombre.trim()).cloned().unwrap_or_else(|| {
                // Las letras las pone cada idioma.
                if !nombre.starts_with("font-") {
                    self.avisos.push(format!("token desconocido: {nombre}"));
                }
                String::new()
            });
            limpio = format!("{antes}{valor}{tras}");
        }
        self.reglas_de(&limpio, carpeta, 0);
    }

    fn reglas_de(&mut self, mut t: &str, carpeta: &Path, hondo: u32) {
        while let Some((antes, dentro, tras)) = bloque(t) {
            t = tras;
            let antes = antes.trim();
            if let Some(nombre) = antes.strip_prefix("@spritesheet") {
                self.recortar(nombre.trim(), dentro, carpeta);
            } else if antes.starts_with("@media") {
                // Las pantallas se dibujan siempre a su tamano de referencia: solo cuentan las reglas de tema y de ancho grande.
                if hondo < 3 && !antes.contains("max-") {
                    self.reglas_de(dentro, carpeta, hondo + 1);
                }
            } else if !antes.starts_with('@') {
                let valores = std::sync::Arc::new(declaraciones(dentro));
                for s in antes.split(',') {
                    let Some(l) = selector(s) else {
                        self.avisos.push(format!("selector no entendido: {s}"));
                        continue;
                    };
                    let cuenta = |f: &dyn Fn(&Simple) -> usize| l.iter().map(|(s, _)| f(s)).sum::<usize>() as u32;
                    let peso = (
                        cuenta(&|s| usize::from(s.id.is_some())),
                        cuenta(&|s| s.clases.len() + s.atributos.len() + s.pseudos.len()),
                        cuenta(&|s| usize::from(s.etiqueta.is_some())),
                        self.reglas.len(),
                    );
                    self.reglas.push(Regla { selector: l, peso, valores: valores.clone() });
                }
            }
        }
    }

    fn recortar(&mut self, nombre: &str, dentro: &str, carpeta: &Path) {
        let d = declaraciones(dentro);
        let Some((_, src)) = d.iter().find(|(k, _)| k == "src") else {
            self.avisos.push(format!("hoja sin imagen: {nombre}"));
            return;
        };
        let archivo = carpeta.join(src.trim_matches(['"', '\'']));
        let escala = d.iter().find(|(k, _)| k == "resolution").and_then(|(_, v)| v.trim_end_matches('x').parse().ok()).unwrap_or(1.0);
        for (k, v) in d.iter().filter(|(k, _)| k != "src" && k != "resolution") {
            let n: Vec<f32> = v.split_whitespace().filter_map(|n| n.trim_end_matches("px").parse().ok()).collect();
            match n.as_slice() {
                &[x, y, w, h] => {
                    self.recortes.insert(k.clone(), Recorte { archivo: archivo.clone(), caja: [x, y, w, h], escala });
                }
                _ => self.avisos.push(format!("recorte no entendido: {k}: {v}")),
            }
        }
    }

    /// Los valores que tocan a un elemento, del que menos pesa al que mas.
    pub(crate) fn valores(&self, v: &Visto, padres: &[Visto], r: Raton) -> Vec<(String, String)> {
        let mut l: Vec<&Regla> = self.reglas.iter().filter(|regla| casa(&regla.selector, v, padres, r)).collect();
        l.sort_by_key(|r| r.peso);
        l.into_iter().flat_map(|r| r.valores.iter().cloned()).collect()
    }
}

fn casa(s: &[(Simple, Union)], v: &Visto, padres: &[Visto], r: Raton) -> bool {
    let Some(((propio, union), resto)) = s.split_first() else { return true };
    if !propio.casa(v, r) {
        return false;
    }
    let Some(((otro, _), _)) = resto.split_first() else { return true };
    match union {
        Union::Dentro => (0..padres.len()).rev().any(|i| {
            let Some((p, arriba)) = padres.get(..=i).and_then(|p| p.split_last()) else { return false };
            casa(resto, p, arriba, r)
        }),
        Union::Hijo => padres.split_last().is_some_and(|(p, arriba)| casa(resto, p, arriba, r)),
        // Para los hermanos basta con mirar el anterior, y lo de mas arriba desde el mismo padre.
        Union::Siguiente | Union::Hermano => {
            otro.casa_hermano(v.anterior)
                && resto.split_first().is_none_or(|(_, mas)| {
                    mas.is_empty() || padres.split_last().is_some_and(|(p, arriba)| casa(mas, p, arriba, r) || (0..arriba.len()).rev().any(|i| arriba.get(..=i).and_then(|a| a.split_last()).is_some_and(|(p, a)| casa(mas, p, a, r))))
                })
        }
    }
}

/// Las hojas que enlaza la cabecera de un documento.
pub(crate) fn enlaces(e: &Elemento) -> Vec<String> {
    let Some(cabeza) = e.buscar("head") else { return vec![] };
    cabeza.elementos().filter(|e| e.etiqueta == "link").filter_map(|e| e.atributo("href")).map(str::to_owned).collect()
}
