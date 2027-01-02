//! Dibuja las pantallas originales que interpreta `mu-rml`: convierte sus cajas en nodos del motor.

use crate::{figuras::Figuras, guion::{Orden, decir}, ventanas::Tapa};
use bevy::{input::mouse::{MouseScrollUnit, MouseWheel}, picking::hover::{HoverMap, Hovered}, prelude::*, text::{EditableText, EditableTextFilter, TextLayoutInfo, Justify, LineHeight, LineBreak}};
use mu_rml::{Caja, Contenido, Estilo, Pantalla, Recorte, Valor, evaluar};
use std::{collections::HashMap, path::{Path, PathBuf}};

/// El tamano de letra normal, en unidades de la pantalla de 640x480.
const LETRA: f32 = 8.125;

/// Lo que vale un pixel de una ventana de 1024x768: en ellos se miden las ventanas de la entrada.
pub const PIXEL: f32 = 0.625;
/// El de la barra de elegir personaje, que es de una de 800x600.
const PIXEL_BARRA: f32 = 0.8;

/// Una pieza con nombre de una pantalla, para que el juego ponga algo suyo en ella.
#[derive(Component, Clone, Debug)]
pub struct Pieza {
    pub pantalla: &'static str,
    /// Su identificador, o `celda` en las rejillas de objetos.
    pub id: String,
    /// Su numero entre las de su clase.
    pub numero: usize,
}

/// Una pantalla abierta. Al cambiar sus datos se vuelve a montar.
#[derive(Component, Clone, PartialEq)]
pub struct Abierta {
    pub nombre: &'static str,
    pub datos: Valor,
}

/// Se pulso algo que hace una llamada.
#[derive(Message, Debug)]
pub struct Suceso {
    pub pantalla: &'static str,
    pub nombre: String,
    pub argumentos: Vec<Valor>,
}

#[derive(Component)]
struct Pulsable(Vec<(String, Vec<Valor>)>, &'static str);

/// Lo que avisa al entrar y salir el raton.
#[derive(Component)]
struct Sobre {
    entra: Vec<(String, Vec<Valor>)>,
    sale: Vec<(String, Vec<Valor>)>,
    pantalla: &'static str,
}

/// Lo que explica una pieza cuando el raton se para en ella.
#[derive(Component)]
pub struct Pista(pub String);

/// Lo que responde al apretar, sin esperar a soltar; tambien al pasar por encima con el boton apretado si es para dibujar.
#[derive(Component)]
struct Apretable {
    sucesos: Vec<(String, Vec<Valor>)>,
    pantalla: &'static str,
    arrastra: bool,
}

/// Un mando que se corre: mientras se tenga apretado dice cuanto, de cero a uno, detras de sus argumentos.
#[derive(Component)]
struct Corredera {
    sucesos: Vec<(String, Vec<Valor>)>,
    pantalla: &'static str,
    /// Lo ultimo que dijo, si esta apretado.
    en: Option<f32>,
}

/// Baja, o sube, la primera lista de una pantalla.
#[derive(Message)]
pub struct Bajar(pub &'static str, pub f32);

/// Donde va el dibujo de un objeto: la pantalla y su numero.
#[derive(Component)]
pub struct HuecoIcono(pub &'static str, pub usize);

/// Los aspectos de algo que cambia con el raton encima y al apretarlo.
#[derive(Component)]
struct Cambia {
    normal: Aspecto,
    encima: Aspecto,
    pulsado: Aspecto,
}

/// El boton del raton esta apretado sobre el.
#[derive(Component, Default, PartialEq)]
struct Apretado(bool);

/// Lo que puede cambiar sin volver a montar.
#[derive(Clone, PartialEq, Default)]
struct Aspecto {
    fondo: Color,
    imagen: Option<(Handle<Image>, Rect, Color)>,
    /// Los bordes que no se estiran: izquierda, derecha, arriba y abajo.
    bordes: Option<[f32; 4]>,
    /// El color de sus letras.
    letra: Option<Color>,
}

#[derive(Resource)]
pub struct Pantallas {
    carpeta: PathBuf,
    tema: String,
    leidas: HashMap<&'static str, Option<Pantalla>>,
    bajadas: HashMap<(&'static str, u8), f32>,
}

#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
struct Montar;

/// Lo que cada modulo pone encima de una pantalla recien montada, antes de que se vea.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Adornar;

pub struct PantallasPlugin;

impl Plugin for PantallasPlugin {
    fn build(&self, app: &mut App) {
        let carpeta = app.world().resource::<crate::Datos>().0.join("Interface/RmlUi");
        app.insert_resource(Pantallas { carpeta, tema: "legacy".into(), leidas: HashMap::new(), bajadas: HashMap::new() })
            .init_resource::<RuedaTomada>()
            .add_observer(tirar)
            .add_systems(PreUpdate, rodar.after(bevy::picking::PickingSystems::Hover))
            .add_systems(PostUpdate, (seguir_listas, encoger).after(bevy::ui::UiSystems::Layout))
            .add_message::<Suceso>()
            .add_message::<Bajar>()
            .add_observer(pulsar)
            .add_observer(apretar)
            .add_observer(arrastrar)
            .add_observer(|e: On<PointerOver>, q: Query<&Sobre>, s: MessageWriter<Suceso>| avisar(q.get(e.entity).ok().map(|x| (&x.entra, x.pantalla)), s))
            .add_observer(|e: On<PointerOut>, q: Query<&Sobre>, s: MessageWriter<Suceso>| avisar(q.get(e.entity).ok().map(|x| (&x.sale, x.pantalla)), s))
            .configure_sets(PostUpdate, (Montar, Adornar).chain().before(bevy::ui::UiSystems::Prepare))
            // Cuando las ventanas ya estan abiertas o cerradas del todo: montar una que se cierra en el mismo instante falla.
            .add_systems(PostUpdate, montar.in_set(Montar))
            .add_systems(Update, (resaltar, ordenes, correr, bajar));
    }
}

/// Cambia las medidas que dependen de la letra por pixeles, en toda la pantalla.
fn unidades(c: &mut Caja, rem: f32, letra: f32, heredada: &str) {
    let propia = c.estilo.get("font-size").cloned().unwrap_or_default();
    // Una letra heredada ya esta calculada: no se vuelve a multiplicar.
    let letra = if propia.is_empty() || propia == heredada {
        letra
    } else {
        match medida(&sustituir(&sustituir(&propia, "rem", rem), "em", letra)) {
            Some(Val::Px(n)) if n > 0.0 => n,
            Some(Val::Percent(p)) => letra * p / 100.0,
            _ => letra,
        }
    };
    for e in [Some(&mut c.estilo), c.encima.as_mut(), c.pulsado.as_mut()].into_iter().flatten() {
        e.insert("font-size".into(), format!("{letra}px"));
        for v in e.values_mut().filter(|v| v.contains("em")) {
            *v = sustituir(&sustituir(v, "rem", rem), "em", letra);
        }
    }
    for h in &mut c.hijos {
        if let Contenido::Caja(h) = h {
            unidades(h, rem, letra, &propia);
        }
    }
}

/// Las pantallas que miden en pixeles de la ventana, y no en los de la pantalla de 640x480.
fn encoger_pixeles(c: &mut Caja, pixel: f32) {
    for v in c.estilo.values_mut().filter(|v| v.contains("px")) {
        *v = sustituir(v, "px", pixel);
    }
    for h in &mut c.hijos {
        if let Contenido::Caja(h) = h {
            encoger_pixeles(h, pixel);
        }
    }
}

/// Quita de las opciones las filas que no tienen frase: las de lo que aqui no se puede elegir.
fn podar(c: &mut Caja) {
    fn frase(c: &Caja) -> Option<&Caja> {
        c.cajas().find_map(|h| if h.clases.iter().any(|x| x == "option-row-label") { Some(h) } else { frase(h) })
    }
    c.hijos.retain(|h| {
        let Contenido::Caja(h) = h else { return true };
        let es = |n: &str| h.clases.iter().any(|x| x.starts_with(n));
        if es("option-key") {
            return true;
        }
        if es("option-row") && !es("option-row-label") { frase(h).is_none_or(|f| !vacia(f)) } else { !((es("option-section") || es("option-tuning")) && vacia(h)) }
    });
    for h in &mut c.hijos {
        if let Contenido::Caja(h) = h {
            podar(h);
        }
    }
}

fn llenar(c: &mut Caja) {
    if c.id == "panel" {
        c.estilo.extend([("left", "0"), ("top", "0"), ("width", "100%"), ("height", "100%")].map(|(k, v)| (k.to_owned(), v.to_owned())));
    }
    // El retrato del que se crea esta escondido hasta que tiene su primera imagen, que aqui la pone el juego.
    if c.id == "preview" {
        c.estilo.remove("visibility");
    }
    for h in &mut c.hijos {
        if let Contenido::Caja(h) = h {
            llenar(h);
        }
    }
}

/// Un texto seguido al lado de una caja que flota a la derecha: el motor no sabe de flotar, asi que se pone una fila con las
/// palabras sueltas, que saltan de linea donde toca, y despues la caja.
fn flotar(c: &mut Caja) {
    for h in &mut c.hijos {
        if let Contenido::Caja(h) = h {
            flotar(h);
        }
    }
    let es = |h: &Contenido, k: &str, v: &str| matches!(h, Contenido::Caja(c) if c.estilo.get(k).is_some_and(|x| x == v));
    let seguido = |h: &Contenido| match h {
        Contenido::Texto(t) => t.trim().is_empty(),
        Contenido::Caja(c) => c.etiqueta == "span" && c.hijos.iter().all(|h| matches!(h, Contenido::Texto(_))),
    };
    let Some((flota, resto)) = c.hijos.split_first().filter(|(f, r)| es(f, "float", "right") && !r.is_empty() && r.iter().all(seguido)) else { return };
    let mut flota = flota.clone();
    if let Contenido::Caja(f) = &mut flota {
        f.estilo.remove("float");
        f.estilo.insert("flex-shrink".into(), "0".into());
    }
    let mut fila = Caja { etiqueta: "div".into(), ..Caja::default() };
    fila.estilo.extend([("display", "flex"), ("flex-wrap", "wrap"), ("flex", "1 1 0px"), ("column-gap", "2.6px")].map(|(k, v)| (k.to_owned(), v.to_owned())));
    for h in resto {
        let Contenido::Caja(h) = h else { continue };
        let palabras: Vec<&str> = h.hijos.iter().filter_map(|t| if let Contenido::Texto(t) = t { Some(t.split_whitespace()) } else { None }).flatten().collect();
        for p in palabras {
            let mut una = Caja { hijos: vec![Contenido::Texto(p.to_owned())], ..h.clone() };
            una.estilo.remove("margin-right");
            fila.hijos.push(Contenido::Caja(una));
        }
    }
    c.estilo.insert("display".into(), "flex".into());
    c.estilo.insert("align-items".into(), "flex-start".into());
    c.hijos = vec![Contenido::Caja(fila), flota];
}

/// Multiplica los numeros que llevan una unidad y los deja en pixeles.
fn sustituir(v: &str, unidad: &str, factor: f32) -> String {
    let mut s = String::new();
    let mut r = v;
    while let Some((antes, tras)) = r.split_once(unidad) {
        let desde = antes.rfind(|c: char| !c.is_ascii_digit() && c != '.').map_or(0, |i| i + antes.get(i..).and_then(|a| a.chars().next()).map_or(1, char::len_utf8));
        let (texto, numero) = antes.split_at(desde);
        s.push_str(texto);
        match numero.parse::<f32>() {
            Ok(n) if !tras.starts_with(|c: char| c.is_alphanumeric()) => s.push_str(&format!("{}px", n * factor)),
            _ => {
                s.push_str(numero);
                s.push_str(unidad);
            }
        }
        r = tras;
    }
    s + r
}

/// Un numero con su unidad. `dp` y `px` son lo mismo a esta escala.
fn medida(v: &str) -> Option<Val> {
    let v = v.trim();
    if let Some(l) = v.strip_prefix("max(").and_then(|c| c.strip_suffix(')')) {
        let mut hondo = 0_i32;
        let partes = l.split(|c: char| {
            hondo += i32::from(c == '(') - i32::from(c == ')');
            hondo == 0 && c == ','
        });
        // Solo entre medidas fijas: un porcentaje no se puede comparar sin saber de que.
        let mayor = partes.filter_map(medida).filter_map(|v| if let Val::Px(n) = v { Some(n) } else { None }).reduce(f32::max);
        return mayor.map(Val::Px);
    }
    if let Some(c) = v.strip_prefix("calc(").and_then(|c| c.strip_suffix(')')) {
        // El motor no suma porcentajes y pixeles: si hay de los dos, los pixeles no cuentan.
        let porcentaje = c.contains('%');
        let limpio = c.replace("calc", "");
        let limpio = if porcentaje { sin_pixeles(&limpio).replace('%', "") } else { limpio.replace("px", "").replace("dp", "") };
        let n = evaluar(&limpio, &|_| Valor::Nulo)?.numero() as f32;
        return Some(if porcentaje { Val::Percent(n) } else { Val::Px(n) });
    }
    let fin = v.find(|c: char| !c.is_ascii_digit() && !matches!(c, '.' | '-' | '+')).unwrap_or(v.len());
    let (n, unidad) = v.split_at(fin);
    let n: f32 = n.parse().ok()?;
    Some(match unidad {
        "%" => Val::Percent(n),
        "em" | "rem" => Val::Px(n * LETRA),
        "vw" => Val::Vw(n),
        "vh" => Val::Vh(n),
        "" | "px" | "dp" => Val::Px(n),
        _ => return None,
    })
}

/// Las palabras de un valor, sin partir lo que va entre parentesis.
fn palabras(v: &str) -> Vec<&str> {
    let mut hondo = 0_i32;
    v.split(|c: char| {
        hondo += i32::from(c == '(') - i32::from(c == ')');
        hondo == 0 && c.is_whitespace()
    })
    .filter(|p| !p.is_empty())
    .collect()
}

/// Lo que le falta a `calc(100% - 17px)` para el ancho entero.
fn falta(v: &str) -> Option<f32> {
    let c = v.trim().strip_prefix("calc(")?.strip_suffix(')')?;
    (c.contains("px") && c.contains('%') && medida(v) == Some(Val::Percent(100.0))).then_some(())?;
    let n = evaluar(&c.replace("calc", "").replace("100%", "0").replace("px", ""), &|_| Valor::Nulo)?.numero() as f32;
    (n < 0.0).then_some(-n)
}

/// Los pixeles que se suman a un porcentaje en una cuenta.
fn de_mas(v: &str) -> Option<f32> {
    let c = v.trim().strip_prefix("calc(")?.strip_suffix(')')?;
    let (antes, _) = c.split_once('%')?;
    let desde = antes.rfind(|c: char| !c.is_ascii_digit() && c != '.').map_or(0, |i| i + 1);
    let quita = format!("{}%", antes.get(desde..)?);
    let n = evaluar(&c.replace("calc", "").replacen(&quita, "0", 1).replace("px", "").replace("dp", ""), &|_| Valor::Nulo)?.numero() as f32;
    (n != 0.0 && c.contains("px")).then_some(n)
}

/// Pone a cero los pixeles de una cuenta.
fn sin_pixeles(t: &str) -> String {
    let mut s = String::new();
    let mut numero = String::new();
    let mut r = t.chars().peekable();
    while let Some(c) = r.next() {
        if c.is_ascii_digit() || (c == '.' && !numero.is_empty()) {
            numero.push(c);
            continue;
        }
        if !numero.is_empty() {
            let unidad = matches!(c, 'p' | 'd') && matches!(r.peek(), Some('x' | 'p'));
            s.push_str(if unidad { "0" } else { &numero });
            numero.clear();
            if unidad {
                r.next();
                continue;
            }
        }
        s.push(c);
    }
    s + &numero
}

fn largo(e: &Estilo, k: &str) -> Val {
    e.get(k).and_then(|v| medida(v)).unwrap_or(Val::Auto)
}

/// `1px 2px 3px 4px`, con sus formas cortas, y cada lado por separado.
fn lados(e: &Estilo, k: &str, sufijo: &str) -> UiRect {
    let corto: Vec<Val> = e.get(&format!("{k}{sufijo}")).map(|v| palabras(v).into_iter().filter_map(|p| if p == "auto" { Some(Val::Auto) } else { medida(p) }).collect()).unwrap_or_default();
    let cero = Val::Px(0.0);
    let (t, r, b, l) = match *corto.as_slice() {
        [a] => (a, a, a, a),
        [a, b] => (a, b, a, b),
        [a, b, c] => (a, b, c, b),
        [a, b, c, d] => (a, b, c, d),
        _ => (cero, cero, cero, cero),
    };
    let uno = |lado: &str, d: Val| e.get(&format!("{k}-{lado}{sufijo}")).and_then(|v| if v.trim() == "auto" { Some(Val::Auto) } else { palabras(v).into_iter().find_map(medida) }).unwrap_or(d);
    UiRect { top: uno("top", t), right: uno("right", r), bottom: uno("bottom", b), left: uno("left", l) }
}

pub fn color(t: &str) -> Option<Color> {
    let t = t.trim();
    if let Some(h) = t.strip_prefix('#') {
        let d: Vec<u8> = h.chars().filter_map(|c| c.to_digit(16)).map(|d| d as u8).collect();
        return Some(match *d.as_slice() {
            [r, g, b] => Color::srgb_u8(r * 17, g * 17, b * 17),
            [r, g, b, a] => Color::srgba_u8(r * 17, g * 17, b * 17, a * 17),
            [a, b, c, d, e, f] => Color::srgb_u8(a * 16 + b, c * 16 + d, e * 16 + f),
            [a, b, c, d, e, f, g, h] => Color::srgba_u8(a * 16 + b, c * 16 + d, e * 16 + f, g * 16 + h),
            _ => return None,
        });
    }
    if let Some((_, r)) = t.split_once('(') {
        let n: Vec<f32> = r.trim_end_matches(')').split(',').filter_map(|n| n.trim().trim_end_matches('%').parse().ok()).collect();
        return match *n.as_slice() {
            [r, g, b] => Some(Color::srgb(r / 255.0, g / 255.0, b / 255.0)),
            // RCSS cuenta la opacidad de 0 a 255; un valor de hasta 1 es una fraccion.
            [r, g, b, a] => Some(Color::srgba(r / 255.0, g / 255.0, b / 255.0, if a <= 1.0 { a } else { a / 255.0 })),
            _ => None,
        };
    }
    Some(match t {
        "white" => Color::WHITE,
        "black" => Color::BLACK,
        "transparent" => Color::NONE,
        "red" => Color::srgb_u8(255, 0, 0),
        "green" => Color::srgb_u8(0, 128, 0),
        "blue" => Color::srgb_u8(0, 0, 255),
        "yellow" => Color::srgb_u8(255, 255, 0),
        "gray" | "grey" => Color::srgb_u8(128, 128, 128),
        _ => return None,
    })
}

/// No tiene ningun texto dentro.
fn vacia(c: &Caja) -> bool {
    c.hijos.iter().all(|h| match h {
        Contenido::Texto(t) => t.trim().is_empty(),
        Contenido::Caja(c) => vacia(c),
    })
}

fn flex_propio(e: &Estilo) -> bool {
    e.get("display").is_some_and(|d| d.contains("flex"))
}

fn nodo(e: &Estilo, solo_texto: bool) -> Node {
    let es = |k: &str, v: &str| e.get(k).is_some_and(|x| x == v);
    let flex = es("display", "flex") || es("display", "inline-flex");
    let absoluta = es("position", "absolute") || es("position", "fixed");
    let alinear = |k: &str| match e.get(k).map(String::as_str) {
        Some("center") => Some(AlignItems::Center),
        Some("flex-end") => Some(AlignItems::FlexEnd),
        Some("flex-start") => Some(AlignItems::FlexStart),
        Some("stretch") => Some(AlignItems::Stretch),
        _ => None,
    };
    // `overflow` lleva uno o dos valores: a lo ancho y a lo alto.
    let general = |i: usize| e.get("overflow").and_then(|o| o.split_whitespace().nth(i).or_else(|| o.split_whitespace().next()));
    let recorta = |k: &str, i: usize| match e.get(k).map(String::as_str).or_else(|| general(i)) {
        Some("hidden") => OverflowAxis::Clip,
        Some("auto" | "scroll") => OverflowAxis::Scroll,
        _ => OverflowAxis::Visible,
    };
    // `flex: crece encoge medida`.
    let flexible = |i: usize| e.get("flex").and_then(|f| f.split_whitespace().nth(i));
    let crece = flexible(0).and_then(|f| f.parse().ok());
    let mut n = Node {
        display: match e.get("display").map(String::as_str) {
            Some("none") => Display::None,
            Some("flex" | "inline-flex") => Display::Flex,
            _ if solo_texto => Display::Flex,
            _ => Display::Block,
        },
        position_type: if absoluta { PositionType::Absolute } else { PositionType::Relative },
        left: largo(e, "left"),
        right: largo(e, "right"),
        top: largo(e, "top"),
        bottom: largo(e, "bottom"),
        width: largo(e, "width"),
        height: largo(e, "height"),
        min_width: largo(e, "min-width"),
        min_height: largo(e, "min-height"),
        max_width: largo(e, "max-width"),
        max_height: largo(e, "max-height"),
        margin: lados(e, "margin", ""),
        padding: lados(e, "padding", ""),
        border: {
            let corto = lados(e, "border", "");
            let ancho = lados(e, "border", "-width");
            if ancho == UiRect::all(Val::Px(0.0)) { corto } else { ancho }
        },
        box_sizing: if es("box-sizing", "border-box") { BoxSizing::BorderBox } else { BoxSizing::ContentBox },
        // Lo que se desplaza a lo alto tampoco se sale a lo ancho.
        overflow: match (recorta("overflow-x", 0), recorta("overflow-y", 1)) {
            (OverflowAxis::Visible, OverflowAxis::Scroll) => Overflow { x: OverflowAxis::Clip, y: OverflowAxis::Scroll },
            (x, y) => Overflow { x, y },
        },
        flex_direction: match e.get("flex-direction").map(String::as_str) {
            Some("column") => FlexDirection::Column,
            Some("column-reverse") => FlexDirection::ColumnReverse,
            Some("row-reverse") => FlexDirection::RowReverse,
            _ => FlexDirection::Row,
        },
        flex_wrap: if es("flex-wrap", "wrap") || (solo_texto && !flex) { FlexWrap::Wrap } else { FlexWrap::NoWrap },
        align_items: alinear("align-items").unwrap_or_default(),
        justify_content: match e.get(if flex { "justify-content" } else { "text-align" }).map(String::as_str) {
            Some("center") => JustifyContent::Center,
            Some("flex-end" | "right") => JustifyContent::FlexEnd,
            Some("space-between") => JustifyContent::SpaceBetween,
            Some("space-around") => JustifyContent::SpaceAround,
            _ => JustifyContent::default(),
        },
        flex_grow: crece.or_else(|| e.get("flex-grow")?.parse().ok()).unwrap_or(0.0),
        flex_basis: flexible(2).and_then(medida).or_else(|| medida(e.get("flex-basis")?)).unwrap_or(Val::Auto),
        flex_shrink: e.get("flex-shrink").map(String::as_str).or_else(|| flexible(1)).and_then(|f| f.parse().ok()).unwrap_or(1.0),
        row_gap: e.get("row-gap").or_else(|| e.get("gap")).and_then(|g| medida(g)).unwrap_or(Val::Px(0.0)),
        column_gap: e.get("column-gap").or_else(|| e.get("gap")).and_then(|g| medida(g)).unwrap_or(Val::Px(0.0)),
        ..default()
    };
    // Lo que se suma a un porcentaje del sitio va en el margen.
    for (k, m) in [("left", &mut n.margin.left), ("top", &mut n.margin.top)] {
        if let Some(f) = e.get(k).filter(|_| absoluta).and_then(|v| de_mas(v)) {
            *m = Val::Px(f + if let Val::Px(x) = *m { x } else { 0.0 });
        }
    }
    // El motor no resta pixeles de un porcentaje: se deja el hueco al otro lado.
    if let Some(f) = e.get("width").and_then(|w| falta(w)) {
        n.width = Val::Auto;
        match (absoluta, n.left) {
            (true, Val::Px(l)) => n.right = Val::Px(f - l),
            (true, _) => (n.left, n.right) = (Val::Px(0.0), Val::Px(f)),
            _ => n.margin.right = Val::Px(f),
        }
    }
    n
}

/// Las imagenes `.tga` se guardan como `.png`, y a veces al reves.
fn archivo(p: &Path) -> Option<PathBuf> {
    [p.to_path_buf(), p.with_extension("png"), p.with_extension("jpg")].iter().find_map(|p| mu_datos::hallar(p))
}

/// Una transformacion de RCSS: una matriz desde la esquina, o giros, escalas y desplazamientos desde el centro.
fn colocar(t: &str, ancho: Val, alto: Val) -> Option<UiTransform> {
    let mut u = UiTransform::IDENTITY;
    for p in palabras(t) {
        let (f, dentro) = p.strip_suffix(')')?.split_once('(')?;
        // Un `calc` con comas dentro no llega aqui: las escalas del programa valen uno.
        let l: Vec<&str> = dentro.split(',').map(str::trim).collect();
        let numero = |i: usize| l.get(i).and_then(|n| evaluar(&n.replace("calc", "").replace("deg", ""), &|_| Valor::Nulo)).map(|v| v.numero() as f32);
        let largo = |i: usize| l.get(i).and_then(|v| medida(v)).unwrap_or(Val::ZERO);
        match f {
            "rotate" => u.rotation = Rot2::degrees(numero(0)?),
            "scale" => u.scale = Vec2::new(numero(0)?, numero(1).or(numero(0))?),
            "scaleX" => u.scale.x = numero(0)?,
            "translate" => u.translation = Val2::new(largo(0), largo(1)),
            "translateX" => u.translation.x = largo(0),
            "translateY" => u.translation.y = largo(0),
            "matrix" => {
                // El motor gira y escala desde el centro.
                let (Val::Px(w), Val::Px(h)) = (ancho, alto) else { return None };
                let n: Vec<f32> = l.iter().filter_map(|n| n.parse().ok()).collect();
                let [a, b, c, d, x, y] = *n.as_slice() else { return None };
                let (ejes, centro) = (Mat2::from_cols(Vec2::new(a, b), Vec2::new(c, d)), Vec2::new(w, h) / 2.0);
                let mueve = ejes * centro + Vec2::new(x, y) - centro;
                u = UiTransform {
                    translation: Val2::px(mueve.x, mueve.y),
                    scale: Vec2::new(ejes.x_axis.length(), ejes.y_axis.length()),
                    rotation: Rot2::radians(b.atan2(a)),
                };
            }
            _ => return None,
        }
    }
    (u != UiTransform::IDENTITY).then_some(u)
}

struct Pintor<'a> {
    pantalla: &'a Pantalla,
    /// Donde esta el archivo de la pantalla: sus imagenes se nombran desde ahi.
    carpeta: PathBuf,
    nombre: &'static str,
    figuras: &'a mut Figuras,
    imagenes: &'a mut Assets<Image>,
    celdas: usize,
    /// El plano de la ventana entera.
    plano: i32,
    campos: u8,
    /// Lo que cabe en sus cuadros de texto, si son de una clave y si solo admiten cifras.
    escribir: (usize, bool, bool),
    /// Los de la pantalla, para lo que ya llevan escrito sus cuadros.
    datos: &'a Valor,
    listas: u8,
    /// Hasta donde se habia bajado en cada lista.
    bajadas: &'a HashMap<(&'static str, u8), f32>,
}

impl Pintor<'_> {
    fn recorte(&mut self, r: &Recorte) -> Option<(Handle<Image>, Rect)> {
        let h = self.figuras.textura(&archivo(&r.archivo)?, self.imagenes)?;
        let [x, y, w, a] = r.caja;
        Some((h, Rect::new(x, y, x + w, y + a)))
    }

    fn aspecto(&mut self, e: &Estilo) -> Aspecto {
        let transparencia = e.get("opacity").and_then(|o| o.trim().parse::<f32>().ok()).unwrap_or(1.0);
        let velar = |c: Color| c.with_alpha(c.alpha() * transparencia);
        let fondo = e.get("background-color").or_else(|| e.get("background")).and_then(|c| color(c)).map_or(Color::NONE, velar);
        // `filter: brightness(0.6)` apaga los botones que no se pueden usar.
        let brillo = e.get("filter").and_then(|f| f.split_once("brightness(")?.1.split(')').next()?.trim().parse::<f32>().ok()).unwrap_or(1.0);
        let t = e.get("image-color").and_then(|c| color(c)).unwrap_or(Color::WHITE).to_srgba();
        let tinte = Color::srgba(t.red * brillo, t.green * brillo, t.blue * brillo, transparencia);
        let imagen = e.get("decorator").and_then(|d| {
            // La primera que se entienda; las demas formas de decorar aun no se dibujan.
            let d = d.split_once("image(")?.1;
            let n = d.split(|c: char| c == ')' || c.is_whitespace()).next()?.to_owned();
            let r = self.pantalla.hoja.recortes.get(&n)?.clone();
            let (h, mut rect) = self.recorte(&r)?;
            // `cover` ensena solo el trozo que cabe: los medidores dejan ver la parte de abajo de su imagen.
            if d.contains("cover") && let Some(Val::Percent(p)) = e.get("height").and_then(|h| medida(h)) {
                rect.min.y = rect.max.y - rect.height() * (p / 100.0).clamp(0.0, 1.0);
            }
            // Sin escalar, una caja estrecha corta la imagen en vez de encogerla.
            if d.contains("scale-none") && let Some(Val::Px(w)) = e.get("width").and_then(|w| medida(w)) {
                rect.max.x = rect.max.x.min(rect.min.x + w);
            }
            Some((h, rect, tinte))
        });
        let (mut imagen, mut bordes) = (imagen, None);
        // `ninepatch(todo, centro)`: solo se estira el centro.
        let partes = e.get("decorator").and_then(|d| d.split_once("ninepatch(")?.1.split(')').next()?.split_once(','));
        if let Some((todo, centro)) = partes
            && let (Some(t), Some(c)) = (self.pantalla.hoja.recortes.get(todo.trim()).cloned(), self.pantalla.hoja.recortes.get(centro.trim()))
        {
            let ([tx, ty, tw, ta], [cx, cy, cw, ca]) = (t.caja, c.caja);
            bordes = Some([cx - tx, tx + tw - cx - cw, cy - ty, ty + ta - cy - ca]);
            imagen = self.recorte(&t).map(|(h, r)| (h, r, tinte));
        }
        // `tiled-box`: las nueve piezas de un marco, seguidas en la misma imagen.
        let piezas: Vec<Recorte> = e.get("decorator").and_then(|d| d.split_once("tiled-box(")?.1.split_once(')')).map(|d| d.0.split(',').filter_map(|n| self.pantalla.hoja.recortes.get(n.trim()).cloned()).collect()).unwrap_or_default();
        if let [primera, .., ultima] = piezas.as_slice() {
            let ([ax, ay, aw, ah], [bx, by, bw, bh]) = (primera.caja, ultima.caja);
            bordes = Some([aw, bw, ah, bh]);
            imagen = self.recorte(&Recorte { caja: [ax, ay, bx + bw - ax, by + bh - ay], ..primera.clone() }).map(|(h, r)| (h, r, tinte));
        }
        Aspecto { fondo, imagen, bordes, letra: e.get("color").and_then(|c| color(c)) }
    }

    fn caja(&mut self, p: &mut ChildSpawnerCommands, c: &Caja) {
        let e = &c.estilo;
        if e.get("display").is_some_and(|d| d == "none") || e.get("visibility").is_some_and(|v| v == "hidden") {
            return;
        }
        // Un boton sin texto es de algo que aqui no existe.
        if c.etiqueta == "button" && c.clases.iter().any(|x| x == "btn") && vacia(c) {
            return;
        }
        let normal = self.aspecto(e);
        let en_linea = |c: &Caja| matches!(c.etiqueta.as_str(), "span" | "b" | "i" | "br") 
            && !c.estilo.get("position").is_some_and(|p| p == "absolute")
            && c.estilo.get("display").is_none_or(|d| d.starts_with("inline"));
        let solo_texto = !c.hijos.is_empty() && c.hijos.iter().all(|h| match h {
            Contenido::Texto(_) => true,
            Contenido::Caja(c) => en_linea(c),
        });
        let mut n = nodo(e, solo_texto);
        // Un trozo de un renglon que solo dice donde va a lo ancho se queda en su renglon.
        if c.etiqueta == "span" && n.position_type == PositionType::Absolute && (n.top, n.bottom) == (Val::Auto, Val::Auto) {
            n.top = px(0);
        }
        // Un texto solo se centra con sus margenes: ver `texto`.
        if solo_texto && c.hijos.len() == 1 && ["text-align", "white-space"].iter().zip(["center", "nowrap"]).all(|(k, v)| e.get(*k).is_some_and(|x| x == v)) && matches!(c.hijos.first(), Some(Contenido::Texto(_))) {
            n.justify_content = JustifyContent::default();
        }
        // En RCSS lo absoluto se mide desde el antepasado colocado, y aqui desde su padre: un padre sin colocar ni tamano que solo
        // agrupa cosas absolutas se extiende hasta ocupar el sitio del suyo.
        let suelta = !e.contains_key("position") && ["height", "decorator", "background-color"].iter().all(|k| !e.contains_key(*k)) && e.get("width").is_none_or(|w| w == "100%");
        let absoluto = |h: &Contenido| matches!(h, Contenido::Caja(c) if c.estilo.get("position").is_some_and(|p| p == "absolute") || c.estilo.get("display").is_some_and(|d| d == "none"));
        if suelta && !c.hijos.is_empty() && c.hijos.iter().all(absoluto) {
            n = Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: percent(100), height: percent(100), ..default() };
        }
        // Las celdas que flotan a la izquierda llenan filas.
        let flota = |h: &Contenido| matches!(h, Contenido::Caja(c) if c.estilo.get("float").is_some_and(|f| f == "left"));
        if !c.hijos.is_empty() && c.hijos.iter().all(flota) {
            (n.display, n.flex_wrap, n.align_content) = (Display::Flex, FlexWrap::Wrap, AlignContent::FlexStart);
        }
        // Una fila de cajas en linea.
        let en_fila = |h: &Contenido| matches!(h, Contenido::Caja(c) if c.estilo.get("display").is_some_and(|d| d == "inline-block") && !c.estilo.contains_key("float"));
        if !flex_propio(e) && c.hijos.len() > 1 && c.hijos.iter().all(en_fila) {
            (n.display, n.flex_wrap, n.align_items) = (Display::Flex, FlexWrap::NoWrap, AlignItems::FlexStart);
        }
        let borde = e.iter().filter(|(k, _)| k.starts_with("border")).find_map(|(_, v)| v.split_whitespace().find_map(color).or_else(|| color(v)));
        if borde.is_none() {
            n.border = UiRect::ZERO;
        }
        let radio = e.get("border-radius").and_then(|r| medida(r.split_whitespace().next()?)).unwrap_or(Val::Px(0.0));
        n.border_radius = BorderRadius::all(radio);
        let (ancho, alto) = (n.width, n.height);
        let lista = (n.overflow.y == OverflowAxis::Scroll).then(|| {
            self.listas += 1;
            (self.nombre, self.listas)
        });
        // El chat se ve sin la suya hasta que se pide su marco.
        let sin_barra = self.nombre == "chat_log" && !self.datos.campo("show_frame").es_cierto();
        // `scroll` ensena siempre su barra, que ocupa un lado; `auto`, solo si hace falta.
        let siempre = e.get("overflow-y").or_else(|| e.get("overflow")).is_some_and(|o| o.ends_with("scroll")) && !sin_barra;
        if lista.is_some() && siempre {
            n.box_sizing = BoxSizing::BorderBox;
            n.padding.right = match n.padding.right {
                Val::Px(r) => Val::Px(r + BARRA),
                _ => Val::Px(BARRA),
            };
        }
        let mut nuevo = p.spawn((n, BackgroundColor(normal.fondo), BorderColor::all(borde.unwrap_or(Color::NONE))));
        if let Some((image, rect, color)) = &normal.imagen {
            let d = e.get("decorator").map_or("", String::as_str);
            let (flip_x, flip_y) = (d.contains("flip-horizontal") || d.contains("rotate-180"), d.contains("flip-vertical") || d.contains("rotate-180"));
            let image_mode = normal.bordes.map_or(NodeImageMode::Stretch, |[l, r, t, b]| {
                NodeImageMode::Sliced(TextureSlicer { border: BorderRect { min_inset: Vec2::new(l, t), max_inset: Vec2::new(r, b) }, max_corner_scale: 1.0, ..default() })
            });
            nuevo.insert(ImageNode { image: image.clone(), rect: Some(*rect), color: *color, image_mode, visual_box: VisualBox::BorderBox, flip_x, flip_y, ..default() });
        }
        // `tiled-horizontal(izquierda, centro, derecha)`: los extremos guardan su forma y el centro llena lo demas.
        if let Some(t) = e.get("decorator").and_then(|d| d.split_once("tiled-horizontal(")?.1.split_once(')')).map(|t| t.0.to_owned()) {
            let trozos: Vec<_> = t.split(',').filter_map(|n| self.pantalla.hoja.recortes.get(n.trim()).cloned()).filter_map(|r| self.recorte(&r)).collect();
            if let ([(ih, ir), (mh, mr), (dh, dr)], Val::Px(alto)) = (trozos.as_slice(), alto) {
                let ancho = |r: &Rect| px(r.width() * alto / r.height().max(1.0));
                let parte = |h: &Handle<Image>, r: &Rect, n: Node| {
                    (ImageNode { image_mode: NodeImageMode::Stretch, ..ImageNode::new(h.clone()).with_rect(*r) }, Node { position_type: PositionType::Absolute, top: px(0), height: percent(100), ..n }, Pickable::IGNORE)
                };
                nuevo.with_children(|p| {
                    p.spawn(parte(ih, ir, Node { left: px(0), width: ancho(ir), ..default() }));
                    p.spawn(parte(mh, mr, Node { left: ancho(ir), right: ancho(dr), ..default() }));
                    p.spawn(parte(dh, dr, Node { right: px(0), width: ancho(dr), ..default() }));
                });
            }
        }
        if c.etiqueta == "img"
            && let Some(h) = c.atributo("src").filter(|s| !s.is_empty()).and_then(|s| archivo(&self.carpeta.join(s))).and_then(|r| self.figuras.textura(&r, self.imagenes))
        {
            nuevo.insert(ImageNode { image_mode: NodeImageMode::Stretch, visual_box: VisualBox::BorderBox, ..ImageNode::new(h) });
        }
        if let Some(t) = e.get("transform").and_then(|t| colocar(t, ancho, alto)) {
            nuevo.insert(t);
        }
        if c.clases.iter().any(|x| x == "item-cell") {
            nuevo.insert((Pieza { pantalla: self.nombre, id: "celda".into(), numero: self.celdas }, Tapa));
            self.celdas += 1;
        } else if c.clases.iter().any(|x| x == "chat-line") {
            nuevo.insert(Pieza { pantalla: self.nombre, id: "linea".into(), numero: self.celdas });
            self.celdas += 1;
        } else if !c.id.is_empty() {
            nuevo.insert(Pieza { pantalla: self.nombre, id: c.id.clone(), numero: 0 });
        }
        if c.etiqueta == "input" && matches!(c.atributo("type"), Some("text" | "password")) {
            let renglon = e.get("line-height").and_then(|l| medida(l)).and_then(|l| if let Val::Px(n) = l { Some(n) } else { None }).filter(|n| *n > 6.0);
            let secreto = c.atributo("type") == Some("password") || self.escribir.1;
            let color = e.get("color").and_then(|c| color(c)).unwrap_or(Color::WHITE);
            // Lo que ya tenia escrito, y cuanto cabe: `username` y `max_username`.
            let suyo = c.atributo("data-value").unwrap_or_default();
            let escrito = match (c.atributo("value"), self.datos.campo(suyo)) {
                (Some(v), _) => v.to_owned(),
                (_, Valor::Texto(t)) => t.to_string(),
                _ => String::new(),
            };
            let caben = if let Valor::Numero(n) = self.datos.campo(&format!("max_{suyo}")) { n as usize } else { self.escribir.0 };
            crate::ventanas::campo(&mut nuevo, self.campos, caben, secreto, &escrito, LETRA, color, renglon);
            if self.escribir.2 {
                nuevo.insert(EditableTextFilter::new(|c| c.is_ascii_digit()));
            }
            self.campos += 1;
            return;
        }
        if c.etiqueta == "textarea" {
            let color = e.get("color").and_then(|c| color(c)).unwrap_or(Color::WHITE);
            crate::ventanas::campo(&mut nuevo, self.campos, 900, false, c.atributo("value").unwrap_or_default(), LETRA, color, None);
            nuevo.entry::<EditableText>().and_modify(|mut t| t.allow_newlines = true);
            nuevo.insert(TextLayout::linebreak(LineBreak::WordBoundary));
            self.campos += 1;
            return;
        }
        // Los objetos los dibuja el juego en 3D sobre su hueco.
        if let Some(i) = c.id.strip_prefix("item_icon_").and_then(|n| n.parse().ok()) {
            nuevo.insert(HuecoIcono(self.nombre, i));
        }
        if let Some(z) = e.get("z-index").and_then(|z| z.trim().parse::<f32>().ok()) {
            // Una caja que se adelanta lo hace sobre toda la pantalla, no solo sobre sus hermanas.
            nuevo.insert(ZIndex(z as i32));
            if z > 0.0 {
                nuevo.insert(GlobalZIndex(self.plano));
            }
        }
        let de = |k: &str| -> Vec<_> { c.sucesos.iter().filter(|(n, _)| n == k).flat_map(|(_, l)| l.iter().cloned()).collect() };
        let (mut clic, sucesos) = (de("click"), de("mousedown"));
        // El unico que espera a soltar sin ser un clic es quitarse una mejora.
        clic.extend(de("mouseup"));
        // A los de la barra de la entrada les pone el clic el propio juego.
        if self.nombre == "login_main" && matches!(c.id.as_str(), "btn_menu" | "btn_credit") {
            clic.push((c.id.clone(), vec![]));
        }
        let (entra, sale) = (de("mouseover"), de("mouseout"));
        if sucesos.is_empty() && !(entra.is_empty() && sale.is_empty()) {
            nuevo.insert(Sobre { entra, sale, pantalla: self.nombre });
        }
        if let Some(t) = c.atributo("data-hint").filter(|t| !t.trim().is_empty()) {
            nuevo.insert(Pista(t.to_owned()));
        }
        if c.sucesos.iter().any(|(n, _)| n == "drag") {
            let sucesos = if sucesos.is_empty() { de("drag") } else { sucesos };
            nuevo.insert((Corredera { sucesos, pantalla: self.nombre, en: None }, Tapa));
        } else if !sucesos.is_empty() {
            nuevo.insert((Apretable { sucesos, pantalla: self.nombre, arrastra: c.sucesos.iter().any(|(n, _)| n == "mouseover") }, Tapa));
        }
        let apretable = c.sucesos.iter().any(|(n, _)| n == "mousedown");
        // Lo que no se puede usar no responde.
        let apagado = c.clases.iter().any(|x| x == "disabled") && e.get("pointer-events").is_some_and(|p| p == "none");
        let pulsable = !clic.is_empty() && !apagado;
        if pulsable {
            nuevo.insert((Pulsable(clic, self.nombre), Tapa));
        } else if !apretable && e.get("pointer-events").is_some_and(|p| p == "none") {
            nuevo.insert(Pickable::IGNORE);
        } else {
            nuevo.insert(Tapa);
        }
        let encima = c.encima.as_ref().map_or_else(|| normal.clone(), |x| self.aspecto(x));
        let pulsado = c.pulsado.as_ref().map_or_else(|| encima.clone(), |x| self.aspecto(x));
        if encima != normal || pulsado != normal {
            nuevo.insert((Cambia { normal, encima, pulsado }, Hovered::default(), Apretado::default()));
        }
        if let Some(l) = lista {
            nuevo.insert((Lista(l), ScrollPosition(Vec2::new(0.0, self.bajadas.get(&l).copied().unwrap_or(if l.0 == "chat_log" { f32::MAX } else { 0.0 })))));
        }
        let mut pieza = |n: &str| lista.filter(|_| !sin_barra).and_then(|_| self.figuras.textura(&archivo(&self.carpeta.join(format!("../../../newui_scroll{n}.tga")))?, self.imagenes));
        let carril = [(pieza("bar_up"), 3.0), (pieza("bar_m"), 15.0), (pieza("bar_down"), 3.0)];
        let pulgar = pieza("_on");
        nuevo.with_children(|p| {
            if let Some(h) = pulgar {
                let ver = if siempre { Visibility::Inherited } else { Visibility::Hidden };
                for (i, (h, alto)) in carril.into_iter().enumerate() {
                    let n = match i {
                        0 => Node { top: px(0), height: px(3), ..default() },
                        1 => Node { top: px(3), bottom: px(3), ..default() },
                        _ => Node { bottom: px(0), height: px(3), ..default() },
                    };
                    p.spawn((Carril(siempre), ImageNode { image: h.unwrap_or_default(), rect: Some(Rect::new(0.0, 0.0, 7.0, alto)), image_mode: NodeImageMode::Stretch, ..default() }, IgnoreScroll(BVec2::TRUE), ver, ZIndex(1), Pickable::IGNORE,
                        Node { position_type: PositionType::Absolute, right: px(0), width: px(BARRA), ..n }));
                }
                p.spawn((Pulgar, Carril(siempre), ImageNode::new(h).with_rect(Rect::new(0.0, 0.0, 15.0, PULGAR)), IgnoreScroll(BVec2::TRUE), ver, ZIndex(2), Tapa,
                    Node { position_type: PositionType::Absolute, right: px(0), top: px(0), width: px(15), height: px(PULGAR), ..default() }));
            }
            for h in &c.hijos {
                match h {
                    Contenido::Caja(c) => self.caja(p, c),
                    Contenido::Texto(t) => texto(p, t, e, solo_texto, c.clases.iter().any(|x| matches!(x.as_str(), "text-fit" | "native-fit" | "mix-fit")), c.hijos.len() == 1),
                }
            }
        });
    }
}

fn texto(p: &mut ChildSpawnerCommands, t: &str, e: &Estilo, recorta: bool, ajusta: bool, solo: bool) {
    // El espacio fijo cuenta: hay filas que solo lo tienen a el para darles altura.
    let t = if recorta { t.trim_matches(' ') } else { t };
    if t.is_empty() {
        return;
    }
    let tamano = match e.get("font-size").and_then(|f| medida(f)) {
        Some(Val::Px(n)) if n > 0.0 => n,
        _ => LETRA,
    };
    let t = match e.get("text-transform").map(String::as_str) {
        Some("uppercase") => t.to_uppercase(),
        Some("lowercase") => t.to_lowercase(),
        _ => t.to_owned(),
    };
    let justify = match e.get("text-align").map(String::as_str) {
        Some("center") => Justify::Center,
        Some("right") => Justify::Right,
        _ => Justify::Left,
    };
    let linea = match e.get("line-height").and_then(|l| medida(l)) {
        Some(Val::Px(n)) if e.get("line-height").is_some_and(|l| l.contains("px") || l.contains("dp")) => LineHeight::Px(n),
        Some(Val::Px(n)) if n > 0.0 && n < 4.0 => LineHeight::RelativeToFont(n),
        _ => LineHeight::RelativeToFont(1.2),
    };
    let corte = if e.get("white-space").is_some_and(|w| w == "nowrap") { LineBreak::NoWrap } else { LineBreak::WordBoundary };
    // Un texto centrado que no cabe empieza por la izquierda, como en el original. Una linea mide lo justo, sin redondear hacia arriba.
    let mut n = Node { top: Val::Px(0.5), ..default() };
    if solo && justify == Justify::Center && corte == LineBreak::NoWrap {
        n.margin = UiRect::horizontal(Val::Auto);
        n.flex_shrink = 0.0;
    }
    if corte == LineBreak::NoWrap || !t.contains(' ') {
        n.height = Val::Px(match linea {
            LineHeight::Px(a) => a,
            LineHeight::RelativeToFont(a) => a * tamano,
        });
    }
    let mut nuevo = p.spawn((
        n,
        Text::new(t),
        crate::ventanas::fuente(tamano, e.get("font-weight").is_some_and(|g| matches!(g.as_str(), "bold" | "bolder" | "600" | "700" | "800" | "900"))),
        linea,
        TextLayout { justify, linebreak: corte, ..default() },
        TextColor(e.get("color").and_then(|c| color(c)).unwrap_or(Color::WHITE)),
        Pickable::IGNORE,
    ));
    if ajusta {
        nuevo.insert((Ajusta, TextLayout { justify, linebreak: LineBreak::NoWrap, ..default() }));
    }
}

fn montar(
    mut commands: Commands,
    mut pantallas: ResMut<Pantallas>,
    mut figuras: ResMut<Figuras>,
    mut imagenes: ResMut<Assets<Image>>,
    abiertas: Query<(Entity, &Abierta, Option<&GlobalZIndex>), Changed<Abierta>>,
) {
    for (e, a, plano) in &abiertas {
        let Pantallas { carpeta, tema, leidas, bajadas } = &mut *pantallas;
        let p = leidas.entry(a.nombre).or_insert_with(|| {
            Pantalla::cargar(carpeta, a.nombre, tema).inspect_err(|e| error!("{e}")).ok()
        });
        commands.entity(e).despawn_related::<Children>();
        let Some(p) = p else { continue };
        let (mut caja, avisos) = p.montar(&a.datos);
        let rem = if caja.clases.iter().any(|c| c == "scene-bar-scale") { PIXEL_BARRA } else if caja.clases.iter().any(|c| c.starts_with("scene-")) { PIXEL } else { LETRA };
        if a.nombre == "char_info_balloon" {
            encoger_pixeles(&mut caja, PIXEL);
        }
        unidades(&mut caja, rem, LETRA, "");
        // El juego dice cuanto mide el marco de algunas: aqui lo dice el nodo en el que se abren.
        if a.datos.campo("llena").es_cierto() {
            llenar(&mut caja);
        }
        if a.datos.campo("solo_con_frase").es_cierto() {
            podar(&mut caja);
        }
        flotar(&mut caja);
        for x in avisos {
            warn!("{}: {x}", a.nombre);
        }
        let escribir = match a.datos.campo("input_max") {
            Valor::Numero(n) => (n as usize, a.datos.campo("input_secret").es_cierto(), a.datos.campo("input_digits").es_cierto()),
            _ => (80, false, false),
        };
        let mut pintor = Pintor { pantalla: p, carpeta: carpeta.join("themes").join(&*tema), nombre: a.nombre, figuras: figuras.bypass_change_detection(), imagenes: &mut imagenes, plano: plano.map_or(0, |z| z.0), celdas: 0, campos: 0, escribir, datos: &a.datos, listas: 0, bajadas };
        commands.entity(e).with_children(|h| if caja.id.is_empty() { caja.cajas().for_each(|c| pintor.caja(h, c)) } else { pintor.caja(h, &caja) });
    }
}

/// Una caja cuyo contenido se desplaza, y su numero dentro de la pantalla.
#[derive(Component)]
struct Lista((&'static str, u8));

/// El mando de la barra: mide lo mismo sea cual sea el largo de la lista, como en el original.
#[derive(Component)]
struct Pulgar;
const PULGAR: f32 = 30.0;
const BARRA: f32 = 15.0;
/// Lo que mide cada punta del carril.
const TAPA: f32 = 3.0;

/// Una pieza de la barra, y si se ve aunque todo quepa.
#[derive(Component)]
struct Carril(bool);

/// Lo que se puede bajar en una lista, en puntos.
fn recorrido(n: &ComputedNode) -> f32 {
    // El mando tambien cuenta como contenido: en una lista mas baja que el, no sobra nada.
    if n.content_size.y * n.inverse_scale_factor <= PULGAR + 2.0 * TAPA + 0.5 { 0.0 } else { ((n.content_size.y - n.size.y) * n.inverse_scale_factor).max(0.0) }
}

/// La rueda baja la lista que hay debajo del raton; si no hay ninguna, es de la camara.
fn rodar(mut rueda: MessageReader<MouseWheel>, raton: Res<HoverMap>, padres: Query<&ChildOf>, mut listas: Query<(&ComputedNode, &mut ScrollPosition), With<Lista>>, mut tomada: ResMut<RuedaTomada>) {
    let bajo = raton.values().flat_map(|m| m.keys()).find_map(|e| std::iter::once(*e).chain(padres.iter_ancestors(*e)).find(|e| listas.contains(*e)));
    tomada.0 = bajo.is_some();
    let pasos: f32 = rueda.read().map(|r| if r.unit == MouseScrollUnit::Line { r.y * 30.0 } else { r.y }).sum();
    if pasos != 0.0 && let Some((n, mut p)) = bajo.and_then(|e| listas.get_mut(e).ok()) {
        p.y = (p.y - pasos).clamp(0.0, recorrido(n));
    }
}

fn bajar(mut pedidos: MessageReader<Bajar>, mut listas: Query<(&Lista, &ComputedNode, &mut ScrollPosition)>) {
    for Bajar(cual, cuanto) in pedidos.read() {
        for (_, n, mut p) in listas.iter_mut().filter(|(l, ..)| l.0 == (*cual, 1)) {
            let hay = recorrido(n);
            p.y = (p.y.min(hay) + cuanto).clamp(0.0, hay);
        }
    }
}

fn tirar(tiron: On<PointerDrag>, pulgares: Query<&ChildOf, With<Pulgar>>, mut listas: Query<(&ComputedNode, &mut ScrollPosition), With<Lista>>) {
    if let Some((n, mut p)) = pulgares.get(tiron.entity).ok().and_then(|c| listas.get_mut(c.parent()).ok()) {
        let via = (n.size.y * n.inverse_scale_factor - PULGAR).max(1.0);
        p.y = (p.y + tiron.delta.y * recorrido(n) / via).clamp(0.0, recorrido(n));
    }
}

/// Coloca cada mando y recuerda hasta donde se bajo, porque una ventana se vuelve a montar cuando cambian sus datos.
fn seguir_listas(listas: Query<(Entity, &Lista, Ref<ComputedNode>, Ref<ScrollPosition>, &Children)>, mut cajas: Query<&mut Node, Without<Carril>>, mut piezas: Query<(&mut Node, &mut Visibility, &Carril, Has<Pulgar>)>, mut pantallas: ResMut<Pantallas>) {
    for (e, l, n, p, hijos) in &listas {
        if !(n.is_changed() || p.is_changed()) {
            continue;
        }
        // El chat que esta abajo del todo sigue abajo cuando llega algo nuevo.
        let fondo = l.0.0 == "chat_log" && p.y >= recorrido(&n) - 15.0;
        pantallas.bypass_change_detection().bajadas.insert(l.0, if fondo { f32::MAX } else { p.y });
        let (hay, via) = (recorrido(&n), n.size.y * n.inverse_scale_factor - PULGAR - 2.0 * TAPA);
        // Cuando sale la barra, el contenido se queda con lo que ella deja.
        if hay > 1.0 && !piezas.is_empty() && let Ok(mut c) = cajas.get_mut(e) && c.box_sizing != BoxSizing::BorderBox {
            c.box_sizing = BoxSizing::BorderBox;
            c.padding.right = if let Val::Px(r) = c.padding.right { px(r + BARRA) } else { px(BARRA) };
        }
        for h in hijos {
            if let Ok((mut nodo, mut v, carril, es_pulgar)) = piezas.get_mut(*h) {
                v.set_if_neq(if hay > 1.0 || carril.0 { Visibility::Inherited } else { Visibility::Hidden });
                let arriba = px(TAPA + if hay > 1.0 { via * p.y.min(hay) / hay } else { 0.0 });
                if es_pulgar && nodo.top != arriba {
                    nodo.top = arriba;
                }
            }
        }
    }
}

/// Un texto que se encoge si no cabe en su caja, como los `text-fit` del original.
#[derive(Component)]
struct Ajusta;

fn encoger(mut commands: Commands, mut textos: Query<(Entity, &TextLayoutInfo, &mut TextFont, &ChildOf), With<Ajusta>>, cajas: Query<&ComputedNode>) {
    for (e, t, mut f, padre) in &mut textos {
        let Ok(caja) = cajas.get(padre.parent()) else { continue };
        let (cabe, mide) = (caja.content_box().width(), t.size.x);
        if cabe <= 0.0 || mide <= 0.0 {
            continue;
        }
        if mide > cabe + 1.0 && let FontSize::Px(n) = f.font_size {
            // El original solo usa letras de un numero entero de pixeles.
            let pixel = caja.inverse_scale_factor;
            f.font_size = FontSize::Px((n * cabe / mide / pixel).floor().max(1.0) * pixel);
        }
        commands.entity(e).remove::<Ajusta>();
    }
}

/// La rueda la esta usando una lista.
#[derive(Resource, Default)]
pub struct RuedaTomada(pub bool);

fn resaltar(
    botones: Res<ButtonInput<MouseButton>>,
    mut cambian: Query<(Entity, Ref<Hovered>, &mut Apretado, &Cambia, &mut BackgroundColor, Option<&mut ImageNode>)>,
    hijos: Query<&Children>,
    mut letras: Query<&mut TextColor>,
) {
    for (e, h, mut apretado, c, mut f, i) in &mut cambian {
        // Sigue apretado mientras no se suelte el boton, aunque se salga y vuelva a entrar.
        let ahora = h.0 && botones.pressed(MouseButton::Left) && (apretado.0 || botones.just_pressed(MouseButton::Left));
        if !h.is_changed() && !apretado.set_if_neq(Apretado(ahora)) {
            continue;
        }
        apretado.set_if_neq(Apretado(ahora));
        let a = if ahora { &c.pulsado } else if h.0 { &c.encima } else { &c.normal };
        let suyos = [c.normal.letra, c.encima.letra, c.pulsado.letra];
        if let Some(nueva) = a.letra.filter(|n| suyos.iter().flatten().any(|s| s != n)) {
            // Solo las que toman su color de el.
            for x in hijos.iter_descendants(e) {
                if let Ok(mut l) = letras.get_mut(x) && suyos.contains(&Some(l.0)) {
                    l.0 = nueva;
                }
            }
        }
        f.0 = a.fondo;
        if let (Some(mut i), Some((imagen, rect, tinte))) = (i, &a.imagen) {
            (i.image, i.rect, i.color) = (imagen.clone(), Some(*rect), *tinte);
        }
    }
}

fn correr(botones: Res<ButtonInput<MouseButton>>, ventana: Single<&Window, With<bevy::window::PrimaryWindow>>, mut mandos: Query<(Entity, &mut Corredera, &ComputedNode, &UiGlobalTransform)>, raton: Res<HoverMap>, mut sucesos: MessageWriter<Suceso>) {
    for (e, mut c, n, lugar) in &mut mandos {
        let empieza = botones.just_pressed(MouseButton::Left) && raton.values().any(|m| m.contains_key(&e));
        if !botones.pressed(MouseButton::Left) || !(empieza || c.en.is_some()) {
            if c.en.is_some() {
                c.en = None;
            }
            continue;
        }
        let Some(x) = ventana.physical_cursor_position().and_then(|p| lugar.try_inverse().map(|l| l.transform_point2(p).x)) else { continue };
        let v = (x / n.size.x.max(1.0) + 0.5).clamp(0.0, 1.0);
        // El del chat se mueve a lo alto: se le avisa siempre, y el mira donde esta el raton.
        if c.en.replace(v) != Some(v) || c.pantalla == "chat_log" {
            sucesos.write_batch(c.sucesos.iter().map(|(nombre, a)| Suceso { pantalla: c.pantalla, nombre: nombre.clone(), argumentos: a.iter().cloned().chain([f64::from(v).into()]).collect() }));
        }
    }
}

fn avisar(que: Option<(&Vec<(String, Vec<Valor>)>, &'static str)>, mut sucesos: MessageWriter<Suceso>) {
    if let Some((l, pantalla)) = que {
        sucesos.write_batch(l.iter().map(|(nombre, argumentos)| Suceso { pantalla, nombre: nombre.clone(), argumentos: argumentos.clone() }));
    }
}

fn apretar(clic: On<PointerPress>, apretables: Query<&Apretable>, mut sucesos: MessageWriter<Suceso>) {
    if let Ok(a) = apretables.get(clic.entity) {
        sucesos.write_batch(a.sucesos.iter().map(|(nombre, argumentos)| Suceso { pantalla: a.pantalla, nombre: nombre.clone(), argumentos: argumentos.clone() }));
    }
}

fn arrastrar(paso: On<PointerOver>, apretables: Query<&Apretable>, botones: Res<ButtonInput<MouseButton>>, mut sucesos: MessageWriter<Suceso>) {
    if let Ok(a) = apretables.get(paso.entity)
        && a.arrastra
        && botones.any_pressed([MouseButton::Left, MouseButton::Right])
    {
        sucesos.write_batch(a.sucesos.iter().map(|(nombre, argumentos)| Suceso { pantalla: a.pantalla, nombre: nombre.clone(), argumentos: argumentos.clone() }));
    }
}

fn pulsar(clic: On<PointerClick>, pulsables: Query<&Pulsable>, mut sucesos: MessageWriter<Suceso>) {
    if let Ok(p) = pulsables.get(clic.entity) {
        for (nombre, argumentos) in &p.0 {
            // Borrar una tecla es del boton derecho, y cambiarla, del izquierdo.
            let derecho = clic.button == PointerButton::Secondary;
            if (nombre == "option_clear_key" && !derecho) || (nombre == "option_capture_key" && derecho) {
                continue;
            }
            sucesos.write(Suceso { pantalla: p.1, nombre: nombre.clone(), argumentos: argumentos.clone() });
        }
    }
}

/// `pantalla nombre` abre cualquiera sin datos, para verla; `pantalla` sola la cierra.
fn ordenes(mut commands: Commands, mut recibidas: MessageReader<Orden>, mut sucesos: MessageReader<Suceso>, vistas: Query<Entity, With<DePrueba>>) {
    for s in sucesos.read() {
        decir(&serde_json::json!({"pantalla": s.pantalla, "suceso": s.nombre, "argumentos": s.argumentos.iter().map(ToString::to_string).collect::<Vec<_>>()}));
    }
    for o in recibidas.read().filter(|o| o.nombre == "pantalla") {
        for v in &vistas {
            commands.entity(v).despawn();
        }
        if !o.resto.trim().is_empty() {
            // Solo se usa en pruebas: unas decenas de bytes por pantalla vista.
            let nombre: &'static str = Box::leak(o.resto.trim().to_owned().into_boxed_str());
            commands.spawn((DePrueba, Abierta { nombre, datos: Valor::Nulo }, Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }, Pickable::IGNORE));
        }
    }
}

#[derive(Component)]
struct DePrueba;

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn entiende_las_transformaciones() {
        let t = |t: &str| colocar(t, Val::Px(10.0), Val::Px(20.0));
        assert_eq!(t("none"), None);
        assert_eq!(t("scale(calc(1 / 1))"), None);
        assert_eq!(t("translateY(-50%) scale(calc(1 / 1))").map(|u| u.translation), Some(Val2::new(Val::ZERO, Val::Percent(-50.0))));
        assert_eq!(t("rotate(45deg)").map(|u| u.rotation), Some(Rot2::degrees(45.0)));
        // Una matriz que solo mueve, mueve lo mismo desde el centro.
        assert_eq!(t("matrix(1, 0, 0, 1, 3, 4)").map(|u| u.translation), Some(Val2::px(3.0, 4.0)));
    }

    #[test]
    fn entiende_las_medidas_y_los_colores() {
        assert_eq!(medida("12dp"), Some(Val::Px(12.0)));
        assert_eq!(medida("calc(145px + 3px * 2)"), Some(Val::Px(151.0)));
        assert_eq!(medida("calc(50% * 1)"), Some(Val::Percent(50.0)));
        assert_eq!(medida("calc(100% - 14px)"), Some(Val::Percent(100.0)));
        assert_eq!(medida("auto"), None);
        assert_eq!(de_mas("calc(100% - 51px * 1 - 292px * 1)"), Some(-343.0));
        assert_eq!((de_mas("calc(100%)"), de_mas("12px")), (None, None));
        assert_eq!(sustituir("calc(59px - 2em) 3rem", "rem", 2.0), "calc(59px - 2em) 6px");
        assert_eq!(sustituir("calc(59px - 2em)", "em", 10.0), "calc(59px - 20px)");
        assert_eq!(palabras("1px calc(2px + 3px) auto"), ["1px", "calc(2px + 3px)", "auto"]);
        assert_eq!(color("#fff"), Some(Color::srgb_u8(255, 255, 255)));
        assert_eq!(color("rgba(0, 0, 0, 255)"), Some(Color::srgba(0.0, 0.0, 0.0, 1.0)));
        assert_eq!(color("nada"), None);
    }
}
