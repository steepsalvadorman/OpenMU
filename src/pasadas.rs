//! Como se dibuja cada malla de un objeto del mapa: las reglas de `BMD::DrawMesh` sobre las pasadas que pide su programa.

use crate::preparar::DatosObjeto;
use bevy::prelude::*;
use mu_datos::{guiones::{Juego, Memoria, Pasada, guiones}, reglas::Regla, textura::Marcas};

/// Los `RENDER_*` del original.
const TEXTURA: i32 = 0x2;
const CROMO: i32 = 0x4;
const METAL: i32 = 0x8;
const SUMA: i32 = 0x40;
const RESTA: i32 = 0x80;
const CROMO2: i32 = 0x200;
const CROMO3: i32 = 0x800;
const CROMO4: i32 = 0x1000;
const CROMO5: i32 = 0x4000;
const ACEITE: i32 = 0x8000;
const CROMO6: i32 = 0x1_0000;
const CROMO7: i32 = 0x2_0000;

/// Lo que hace falta saber de una malla.
#[derive(Clone, Debug)]
pub struct Malla {
    pub numero: u16,
    pub textura: u16,
    /// Su textura, sin extension.
    pub nombre: String,
    pub marcas: Marcas,
}

/// De donde sale la imagen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Imagen {
    Suya,
    /// Una de las numeradas del original.
    Otra(i32),
    /// Una por su archivo.
    Archivo(&'static str),
}

/// Como queda una malla en una pasada.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hecha {
    pub imagen: Imagen,
    pub suma: bool,
    /// Oscurece lo que tiene detras (`RENDER_DARK`).
    pub resta: bool,
    pub alfa: f32,
    /// Como se mueve la imagen segun hacia donde mira cada punto; 0 si no es un reflejo.
    pub reflejo: u32,
    pub color: [f32; 3],
    /// 0 con la luz del suelo segun hacia donde mira, 1 con ella sin mas; 2 y 3, lo mismo con luz blanca.
    pub luz: u32,
    pub mueve: [f32; 2],
}

impl Hecha {
    /// Lo que cambia de un fotograma a otro, en los datos del sombreador.
    pub fn poner(&self, d: &mut DatosObjeto) -> bool {
        let [r, g, b] = self.color;
        let (color, mueve) = (Vec4::new(r, g, b, self.luz as f32), Vec2::from(self.mueve));
        let cambia = d.color != color || d.mueve != mueve;
        (d.color, d.mueve, d.reflejo) = (color, mueve, self.reflejo);
        cambia
    }
}

/// `ResolveMaterial` y `DrawMesh`. `None` si no se dibuja.
pub fn resolver(p: &Pasada, m: &Malla) -> Option<Hecha> {
    let numero = i32::from(m.numero);
    if m.marcas.oculta || (p.malla >= 0 && p.malla != numero) || p.malla < -1 || p.oculta == numero {
        return None;
    }
    let lleva = |b: i32| p.banderas & b == b;
    // En un cuerpo entero, lo que dice su textura manda sobre la malla que se pida.
    let brilla = if p.malla == -1 && m.marcas.suma_luz { i32::from(m.textura) } else { p.brilla };
    let corre = m.marcas.corre || p.corre == numero;
    let mueve = if (brilla == numero || corre || brilla == -2) && p.mueve != [0.0; 2] { p.mueve } else { [0.0; 2] };
    let (color, propia) = (p.luz.unwrap_or([1.0; 3]), if p.luz.is_some() { 2 } else { 0 });
    let suya = if p.textura < 0 { Imagen::Suya } else { Imagen::Otra(p.textura) };
    let reflejo = [(CROMO2, 2), (CROMO3, 3), (CROMO4, 4), (CROMO5, 5), (CROMO6, 6), (CROMO7, 7), (ACEITE, 8), (CROMO, 1), (METAL, 9)].into_iter().find(|(b, _)| lleva(*b)).map(|(_, n)| n);
    if let Some(reflejo) = reflejo {
        let suma = lleva(SUMA) || matches!(reflejo, 3 | 4 | 5 | 7);
        // Estos suman aunque pidan restar; los que restan de verdad aun no se dibujan.
        if m.marcas.sin_brillo || (lleva(RESTA) && !suma) {
            return None;
        }
        let imagen = match (suya, reflejo) {
            (Imagen::Suya, 2..=4) => Imagen::Archivo("Effect/Chrome02.jpg"),
            (Imagen::Suya, 6) => Imagen::Archivo("Effect/Chrome06.jpg"),
            (Imagen::Suya, 9) => Imagen::Archivo("Effect/Shiny01.jpg"),
            (Imagen::Suya, 1) => Imagen::Archivo("Effect/Chrome01.jpg"),
            (otra, _) => otra,
        };
        // Un reflejo que suma luz se apaga con la opacidad; los demas se transparentan.
        let (color, alfa) = if suma { (color.map(|c| c * p.alfa), 1.0) } else { (color, p.alfa) };
        return Some(Hecha { imagen, suma, resta: false, alfa, reflejo, color, luz: propia + 1, mueve: [0.0; 2] });
    }
    if brilla <= -2 || i32::from(m.textura) == brilla {
        let resta = lleva(RESTA);
        return Some(Hecha { imagen: suya, suma: !resta, resta, alfa: 1.0, reflejo: 0, color: color.map(|c| c * p.fuerza.max(0.0)), luz: propia + 1, mueve });
    }
    if !lleva(TEXTURA) {
        return None;
    }
    if lleva(RESTA) && !lleva(SUMA) {
        return Some(Hecha { imagen: suya, suma: false, resta: true, alfa: 1.0, reflejo: 0, color: color.map(|c| c * p.alfa), luz: propia + 1, mueve });
    }
    let llana = u32::from(corre);
    Some(Hecha { imagen: suya, suma: lleva(SUMA), resta: false, alfa: if corre { 1.0 } else { p.alfa }, reflejo: 0, color, luz: propia + llana, mueve })
}

/// Un objeto de cada tipo, que se mueve para saber como se dibujan todos los suyos.
pub struct Modelo {
    mundo: u16,
    tipo: u8,
    yo: Vec<f32>,
    memoria: Memoria,
    mallas: Vec<Malla>,
    corre: i32,
    /// El temblor al azar lo pone el sombreador, distinto en cada ejemplar.
    tiembla: bool,
}

struct Oido<'a> {
    mallas: &'a [Malla],
    pasadas: Vec<Pasada>,
}

impl Juego for Oido<'_> {
    fn paso(&self) -> f32 {
        1.0
    }
    fn malla_llamada(&self, nombre: &str) -> i32 {
        self.mallas.iter().find(|m| m.nombre.eq_ignore_ascii_case(nombre)).map_or(-9, |m| i32::from(m.numero))
    }
    fn pasada(&mut self, p: Pasada) {
        self.pasadas.push(p);
    }
}

impl Modelo {
    pub fn nuevo(mundo: u16, tipo: u8, r: &Regla, mallas: Vec<Malla>) -> Self {
        let (g, mut memoria) = (guiones(), guiones().memoria());
        let mut yo = g.objeto_nuevo();
        if let Some([_, _, Some(crear)]) = g.objeto(mundo, tipo) {
            crear.correr(&mut Oido { mallas: &mallas, pasadas: vec![] }, &mut memoria, &mut yo, None, &[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
        }
        Self { mundo, tipo, yo, memoria, mallas, corre: r.corre_malla.map_or(-1, i32::from), tiembla: r.brillo.is_some_and(|b| b[2] == 0.0) }
    }

    pub fn mallas(&self) -> &[Malla] {
        &self.mallas
    }

    /// Las pasadas en un instante, en segundos.
    pub fn pasadas(&mut self, segundos: f32) -> Vec<Pasada> {
        let g = guiones();
        let c = g.globales;
        let mut poner = |i: usize, v: f32| {
            if let Some(d) = self.memoria.globales.get_mut(i) {
                *d = v;
            }
        };
        poner(c.reloj, segundos * 1000.0);
        poner(c.paso, 1.0);
        poner(c.corre, self.corre as f32);
        for k in 0..3 {
            poner(c.luz_cuerpo + k, -1.0);
        }
        let mut oido = Oido { mallas: &self.mallas, pasadas: vec![] };
        if let Some([Some(mover), ..]) = g.objeto(self.mundo, self.tipo) {
            mover.correr(&mut oido, &mut self.memoria, &mut self.yo, None, &[]);
        }
        // Mientras se ve sin esconderse: lo que solo marca el lugar de un efecto ya se quito antes.
        if let Some(d) = g.dibujo(self.mundo, self.tipo) {
            d.correr(&mut oido, &mut self.memoria, &mut self.yo, None, &[]);
        } else {
            let (o, lee) = (g.de_objeto, |i: usize| self.yo.get(i).copied().unwrap_or(0.0));
            oido.pasadas.push(Pasada {
                malla: -1,
                banderas: TEXTURA,
                alfa: 1.0,
                brilla: lee(o.mezcla) as i32,
                fuerza: lee(o.brillo),
                mueve: o.mueve.map(lee),
                oculta: lee(o.malla_oculta) as i32,
                textura: -1,
                luz: None,
                corre: self.memoria.globales.get(c.corre).map_or(-1, |v| *v as i32),
                sombreada: true,
            });
        }
        if self.tiembla {
            for p in &mut oido.pasadas {
                p.fuerza = 1.0;
            }
        }
        oido.pasadas
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::indexing_slicing, clippy::cast_possible_truncation)]
mod pruebas {
    use super::*;

    fn malla(numero: u16, nombre: &str) -> Malla {
        Malla { numero, textura: numero, nombre: nombre.into(), marcas: Marcas::de(nombre) }
    }

    /// Los bloques de la Torre perdida se dibujan dos veces: con su piedra y, tras los huecos, con la lava encima.
    #[test]
    fn la_lava_de_la_torre_va_en_otra_pasada() {
        let mut m = Modelo::nuevo(4, 3, &Regla::default(), vec![malla(0, "re_05"), malla(1, "re02")]);
        let p = m.pasadas(1.25);
        assert_eq!(p.len(), 2, "{p:?}");
        let lava = resolver(&p[1], &m.mallas()[1]).expect("se dibuja");
        assert!(lava.luz == 3 && matches!(lava.imagen, Imagen::Otra(_)) && lava.mueve[0] < 0.0, "{lava:?}");
        assert_eq!(resolver(&p[0], &m.mallas()[1]).expect("se dibuja").luz, 0);
    }

    #[test]
    #[ignore = "ayuda para mirar un mapa: MUNDO y CARPETA"]
    fn mirar() {
        let n = |v: &str| std::env::var(v).expect("falta").parse::<u16>().expect("numero");
        let (mundo, carpeta) = (n("MUNDO"), n("CARPETA"));
        for t in 0..160u8 {
            let ruta = format!("../MuMain/src/bin/Data/Object{carpeta}/Object{:02}.glb", u16::from(t) + 1);
            let Ok(m) = mu_datos::Modelo::leer(std::path::Path::new(&ruta)) else { continue };
            let r = mu_datos::reglas::de(carpeta, t);
            let l: Vec<_> = m.piezas.iter().map(|p| Malla { numero: p.numero_malla, textura: p.numero_textura, nombre: p.nombre_textura.split('.').next().unwrap_or_default().into(), marcas: Marcas::de(&p.nombre_textura) }).collect();
            let mut modelo = Modelo::nuevo(mundo, t, &r, l);
            let pasadas = modelo.pasadas(1.0);
            for m in modelo.mallas() {
                let h: Vec<_> = pasadas.iter().filter_map(|p| resolver(p, m)).map(|h| format!("{}{}{:?}{:?}", if h.suma { "suma " } else { "" }, if h.reflejo > 0 { "reflejo " } else { "" }, h.color, h.mueve)).collect();
                if h.len() != 1 || h[0] != "[1.0, 1.0, 1.0][0.0, 0.0]" {
                    println!("{t}: {} ({}) {h:?}{}", m.numero, m.nombre, if r.oculto { " OCULTO" } else { "" });
                }
            }
        }
    }

    /// El 58 de Karutan lleva cuatro mallas por su nombre, y una late con el tiempo.
    #[test]
    fn las_luces_de_karutan_laten() {
        let nombres = ["so_livea02", "solivea02_R", "so_livea03", "livea05_R"];
        let mut m = Modelo::nuevo(80, 58, &Regla::default(), nombres.iter().enumerate().map(|(i, n)| malla(i as u16, n)).collect());
        let late = |p: &[Pasada], m: &Modelo| resolver(&p[1], &m.mallas()[1]).expect("se dibuja").color[0];
        let (a, b) = (m.pasadas(0.0), m.pasadas(1.5));
        assert_eq!(a.len(), 4);
        assert!((late(&a, &m) - 0.5).abs() < 0.01 && late(&b, &m) > 0.95, "{} {}", late(&a, &m), late(&b, &m));
    }
}
