//! El montaje: une documento, estilos y datos en un arbol de cajas.

use crate::{
    Error,
    documento::{Elemento, Hijo},
    expresion::{Valor, evaluar, llamadas},
    hoja::{Hoja, Raton, Visto, enlaces},
};
use std::{collections::{BTreeMap, HashMap}, path::{Path, PathBuf}};

const HEREDADAS: [&str; 14] = [
    "color", "font-family", "font-size", "font-weight", "font-style", "font-effect", "text-align", "line-height", "white-space", "letter-spacing",
    "word-break", "pointer-events", "text-transform", "visibility",
];
/// Repeticiones de una lista que se montan como mucho.
const REPETIDOS: usize = 2000;

pub type Estilo = BTreeMap<String, String>;

#[derive(Debug, Clone, PartialEq)]
pub enum Contenido {
    Caja(Caja),
    Texto(String),
}

/// Un elemento listo para dibujar.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Caja {
    pub etiqueta: String,
    pub id: String,
    pub clases: Vec<String>,
    pub atributos: Vec<(String, String)>,
    pub estilo: Estilo,
    /// Sus estilos con el raton encima y pulsado, si cambian.
    pub encima: Option<Estilo>,
    pub pulsado: Option<Estilo>,
    /// Cada suceso con las llamadas que hace.
    pub sucesos: Vec<(String, Vec<(String, Vec<Valor>)>)>,
    pub hijos: Vec<Contenido>,
}

impl Caja {
    pub fn cajas(&self) -> impl Iterator<Item = &Self> {
        self.hijos.iter().filter_map(|h| if let Contenido::Caja(c) = h { Some(c) } else { None })
    }

    /// Busca por identificador.
    pub fn buscar(&self, id: &str) -> Option<&Self> {
        if self.id == id { Some(self) } else { self.cajas().find_map(|c| c.buscar(id)) }
    }

    pub fn atributo(&self, n: &str) -> Option<&str> {
        self.atributos.iter().find(|(k, _)| k == n).map(|(_, v)| v.as_str())
    }

    /// Todo su texto seguido.
    pub fn texto(&self) -> String {
        self.hijos.iter().map(|h| match h {
            Contenido::Texto(t) => t.clone(),
            Contenido::Caja(c) => c.texto(),
        }).collect()
    }
}

/// Una pantalla con sus estilos.
pub struct Pantalla {
    cuerpo: Elemento,
    pub hoja: Hoja,
    pub avisos: Vec<String>,
}

struct Montador<'a> {
    hoja: &'a Hoja,
    datos: &'a Valor,
    locales: Vec<(String, Valor)>,
    avisos: Vec<String>,
}

impl Pantalla {
    /// Lee `<nombre>.rml` con el tema pedido. Cada archivo se busca en el tema, despues en el tema del que hereda y al final
    /// en la carpeta comun.
    pub fn cargar(carpeta: &Path, nombre: &str, tema: &str) -> Result<Self, Error> {
        let mut bases = vec![carpeta.join("themes").join(tema)];
        if tema == "classic" {
            bases.push(carpeta.join("themes/legacy"));
        }
        bases.push(carpeta.to_path_buf());
        let hallar = |n: &str| bases.iter().find_map(|b| mu_datos::hallar(&b.join(n)));
        let leer = |p: &PathBuf| std::fs::read_to_string(p).map_err(|e| Error(format!("{}: {e}", p.display())));
        let documento = |p: &PathBuf| Elemento::leer(&leer(p)?).map_err(|e| Error(format!("{}: {e}", p.display())));
        let ruta = hallar(&format!("{nombre}.rml")).ok_or_else(|| Error(format!("no existe la pantalla {nombre}")))?;
        let doc = documento(&ruta)?;
        let mut cuerpo = doc.buscar("body").cloned().ok_or_else(|| Error(format!("{}: sin cuerpo", ruta.display())))?;
        let (mut hoja, mut avisos) = (Hoja::default(), vec![]);
        // Los colores y letras con nombre del tema; el propio manda sobre el heredado.
        for b in bases.iter().rev() {
            if let Ok(t) = std::fs::read_to_string(b.join("tokens.ini")) {
                let l = t.lines().map(|l| l.split_once(';').map_or(l, |l| l.0)).filter_map(|l| l.split_once('='));
                hoja.fichas.extend(l.map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned())));
            }
        }
        let mut pendientes = enlaces(&doc);
        pendientes.reverse();
        let mut vueltas = 0;
        while let Some(enlace) = pendientes.pop() {
            vueltas += 1;
            let Some(p) = hallar(&enlace).filter(|_| vueltas < 100) else {
                avisos.push(format!("falta {enlace}"));
                continue;
            };
            if enlace.ends_with(".rcss") {
                hoja.anadir(&leer(&p)?, p.parent().unwrap_or(carpeta));
                continue;
            }
            // Una plantilla envuelve el contenido y trae sus propias hojas.
            let plantilla = documento(&p)?;
            pendientes.extend(enlaces(&plantilla).into_iter().rev());
            let Some(t) = plantilla.buscar("template") else { continue };
            if cuerpo.atributo("template") == t.atributo("name") {
                let mut marco = t.buscar("body").cloned().unwrap_or_else(|| t.clone());
                let hueco = t.atributo("content").unwrap_or("content").to_owned();
                if marco.llenar(&hueco, &mut std::mem::take(&mut cuerpo.hijos)) {
                    cuerpo.hijos = marco.hijos;
                    // Las dos etiquetas `body` son la misma: el marco pone lo que la pantalla no dice, y las clases se juntan.
                    for (k, v) in marco.atributos {
                        match cuerpo.atributos.iter_mut().find(|(n, _)| *n == k) {
                            Some((_, suyo)) if k == "class" => *suyo = format!("{v} {suyo}"),
                            Some(_) => {}
                            None => cuerpo.atributos.push((k, v)),
                        }
                    }
                } else {
                    avisos.push(format!("la plantilla {enlace} no tiene el hueco {hueco}"));
                }
            }
        }
        avisos.append(&mut hoja.avisos);
        Ok(Self { cuerpo, hoja, avisos })
    }

    /// Llena la pantalla con unos datos. Devuelve tambien las expresiones que no se entendieron.
    pub fn montar(&self, datos: &Valor) -> (Caja, Vec<String>) {
        let mut m = Montador { hoja: &self.hoja, datos, locales: vec![], avisos: vec![] };
        // El original agranda el panel y encoge las letras para dibujarlas nitidas. Aqui todo va a tamano de referencia.
        let base = Estilo::from(["--root-scale", "--ui-scale", "--hud-scale"].map(|v| (v.to_owned(), "1".to_owned())));
        // Los datos que empiezan por `--` son las medidas que el programa pone a la pantalla.
        let mut base = base;
        if let Valor::Mapa(d) = datos {
            base.extend(d.iter().filter(|(k, _)| k.starts_with("--")).map(|(k, v)| (k.clone(), v.to_string())));
        }
        let caja = m.caja(&self.cuerpo, &[], (1, 1), None, &base);
        (caja.unwrap_or_default(), m.avisos)
    }

    /// Los nombres de datos que usa la pantalla.
    pub fn nombres(&self) -> Vec<String> {
        let vistos = std::cell::RefCell::new(std::collections::BTreeSet::new());
        fn recorrer(e: &Elemento, f: &dyn Fn(&str)) {
            for (k, v) in &e.atributos {
                if k.starts_with("data-") {
                    f(v);
                }
            }
            for h in &e.hijos {
                match h {
                    Hijo::Elemento(e) => recorrer(e, f),
                    Hijo::Texto(t) => t.split("{{").skip(1).filter_map(|t| t.split_once("}}")).for_each(|(t, _)| f(t)),
                }
            }
        }
        recorrer(&self.cuerpo, &|t| {
            evaluar(t, &|n| {
                vistos.borrow_mut().insert(n.split('.').next().unwrap_or(n).to_owned());
                Valor::Nulo
            });
        });
        vistos.into_inner().into_iter().collect()
    }
}

/// Sustituye `var(--x, otro)` por su valor.
fn variables(v: &str, e: &Estilo, hondo: u32) -> String {
    let Some((antes, r)) = v.split_once("var(") else { return v.to_owned() };
    if hondo > 8 {
        return String::new();
    }
    let mut nivel = 1;
    let fin = r.char_indices().find(|(_, c)| {
        nivel += match c {
            '(' => 1,
            ')' => -1,
            _ => 0,
        };
        nivel == 0
    });
    let Some((i, _)) = fin else { return v.to_owned() };
    let (dentro, tras) = (r.get(..i).unwrap_or_default(), r.get(i + 1..).unwrap_or_default());
    let (nombre, otro) = dentro.split_once(',').unwrap_or((dentro, ""));
    let valor = e.get(nombre.trim()).cloned().unwrap_or_else(|| otro.trim().to_owned());
    variables(&format!("{antes}{}{tras}", variables(&valor, e, hondo + 1)), e, hondo + 1)
}

impl Montador<'_> {
    fn dato(&self, n: &str) -> Valor {
        let mut partes = n.split('.');
        let primero = partes.next().unwrap_or_default();
        let base = self.locales.iter().rev().find(|(k, _)| k == primero).map_or_else(|| self.datos.campo(primero), |(_, v)| v.clone());
        partes.fold(base, |v, p| v.campo(p))
    }

    fn evaluar(&mut self, t: &str) -> Valor {
        let v = evaluar(t, &|n| self.dato(n));
        v.unwrap_or_else(|| {
            self.avisos.push(format!("expresion no entendida: {t}"));
            Valor::Nulo
        })
    }

    fn texto(&mut self, t: &str) -> String {
        let mut s = String::new();
        let mut r = t;
        while let Some((antes, tras)) = r.split_once("{{") {
            s.push_str(antes);
            let Some((e, resto)) = tras.split_once("}}") else { break };
            s.push_str(&self.evaluar(e).to_string());
            r = resto;
        }
        s.push_str(r);
        s
    }

    fn caja(&mut self, e: &Elemento, padres: &[Visto], puesto: (i32, i32), anterior: Option<&Caja>, heredado: &Estilo) -> Option<Caja> {
        let mut c = Caja { etiqueta: e.etiqueta.clone(), ..Caja::default() };
        let mut propios = vec![];
        for (k, v) in &e.atributos {
            let Some(d) = k.strip_prefix("data-") else {
                match k.as_str() {
                    "id" => c.id = self.texto(v),
                    "class" => c.clases.extend(self.texto(v).split_whitespace().map(str::to_owned)),
                    "style" => {
                        let t = self.texto(v);
                        propios.extend(t.split(';').filter_map(|d| d.split_once(':')).map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned())));
                    }
                    _ => {
                        let v = self.texto(v);
                        c.atributos.push((k.clone(), v));
                    }
                }
                continue;
            };
            if let Some(n) = d.strip_prefix("class-") {
                if self.evaluar(v).es_cierto() {
                    c.clases.push(n.to_owned());
                }
            } else if let Some(n) = d.strip_prefix("style-") {
                let v = self.evaluar(v).to_string();
                // Un valor vacio quita el estilo en linea: queda el de la hoja.
                if !v.trim().is_empty() {
                    propios.push((n.to_owned(), v));
                }
            } else if let Some(n) = d.strip_prefix("attrif-") {
                if self.evaluar(v).es_cierto() {
                    c.atributos.push((n.to_owned(), String::new()));
                }
            } else if let Some(n) = d.strip_prefix("attr-") {
                let v = self.evaluar(v).to_string();
                match n {
                    "class" => c.clases.extend(v.split_whitespace().map(str::to_owned)),
                    "id" => c.id = v,
                    _ => c.atributos.push((n.to_owned(), v)),
                }
            } else if let Some(n) = d.strip_prefix("event-") {
                match llamadas(v, &|n| self.dato(n)) {
                    Some(l) => c.sucesos.push((n.to_owned(), l)),
                    None => self.avisos.push(format!("suceso no entendido: {v}")),
                }
            } else if matches!(d, "value" | "checked") {
                // El nombre del dato que edita, y su valor.
                let valor = self.evaluar(v).to_string();
                c.atributos.push((k.clone(), v.clone()));
                c.atributos.push((d.to_owned(), valor));
            } else if d == "if" {
                if !self.evaluar(v).es_cierto() {
                    return None;
                }
            } else if !matches!(d, "for" | "model" | "rml") {
                c.atributos.push((k.clone(), v.clone()));
            }
        }
        let visto = Visto {
            etiqueta: &c.etiqueta,
            id: &c.id,
            clases: &c.clases,
            atributos: &c.atributos,
            puesto,
            anterior: anterior.map(|a| (a.etiqueta.as_str(), a.id.as_str(), a.clases.as_slice())),
        };
        let estilo = |r: Raton| {
            let mut s: Estilo = heredado.iter().filter(|(k, _)| k.starts_with("--") || HEREDADAS.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
            s.extend(self.hoja.valores(&visto, padres, r));
            s.extend(propios.iter().cloned());
            let resueltos: Vec<_> = s.iter().filter(|(_, v)| v.contains("var(")).map(|(k, v)| (k.clone(), variables(v, &s, 0))).collect();
            s.extend(resueltos);
            s
        };
        let normal = estilo(Raton::default());
        let distinto = |s: Estilo| (s != normal).then_some(s);
        let encima = distinto(estilo(Raton { encima: true, pulsado: false }));
        let pulsado = distinto(estilo(Raton { encima: true, pulsado: true }));

        let mut hijos: Vec<Contenido> = vec![];
        // Los padres se vuelven a describir, porque sus textos son de esta llamada.
        let mut linea: Vec<Visto> = padres
            .iter()
            .map(|p| Visto { etiqueta: p.etiqueta, id: p.id, clases: p.clases, atributos: p.atributos, puesto: p.puesto, anterior: p.anterior })
            .collect();
        linea.push(visto);
        let total = e.elementos().count() as i32;
        let mut n = 0;
        for h in &e.hijos {
            let h = match h {
                Hijo::Texto(t) => {
                    let t = self.texto(t);
                    if !t.is_empty() {
                        hijos.push(Contenido::Texto(t));
                    }
                    continue;
                }
                Hijo::Elemento(h) => h,
            };
            let ultimo = |hijos: &[Contenido]| hijos.iter().rev().find_map(|h| if let Contenido::Caja(c) = h { Some(c.clone()) } else { None });
            if let Some(f) = h.atributo("data-for") {
                let (nombres, lista) = f.split_once(':').unwrap_or(("it", f));
                let mut nombres = nombres.split(',').map(str::trim);
                let (uno, indice) = (nombres.next().unwrap_or("it"), nombres.next().unwrap_or("it_index"));
                let Valor::Lista(l) = self.evaluar(lista) else { continue };
                for (i, v) in l.into_iter().take(REPETIDOS).enumerate() {
                    self.locales.push((uno.to_owned(), v));
                    self.locales.push((indice.to_owned(), Valor::Numero(i as f64)));
                    n += 1;
                    let c = self.caja(h, &linea, (n, total), ultimo(&hijos).as_ref(), &normal);
                    hijos.extend(c.map(Contenido::Caja));
                    self.locales.truncate(self.locales.len() - 2);
                }
            } else {
                n += 1;
                let c = self.caja(h, &linea, (n, total), ultimo(&hijos).as_ref(), &normal);
                hijos.extend(c.map(Contenido::Caja));
            }
        }
        drop(linea);
        (c.estilo, c.encima, c.pulsado, c.hijos) = (normal, encima, pulsado, hijos);
        Some(c)
    }
}

/// Los recortes que nombra un `decorator: image(nombre)`.
pub fn recortes_usados(hoja: &Hoja, e: &Estilo) -> HashMap<String, bool> {
    let d = e.get("decorator").map_or("", String::as_str);
    let nombres = d.split("image(").skip(1).filter_map(|t| t.split(|c: char| c == ')' || c.is_whitespace()).next());
    nombres.map(|n| (n.to_owned(), hoja.recortes.contains_key(n))).collect()
}
