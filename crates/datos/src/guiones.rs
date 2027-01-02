//! Ejecuta los efectos del original: particulas, clima y lo que hace cada objeto de los mapas.
//!
//! `migracion/efectos.py` traduce su codigo a programas cortos y aqui se interpretan. Las medidas son las suyas: cien por
//! casilla, el tercer eje hacia arriba y los angulos en grados. Lo que toca al juego se le pide a [`Juego`].

use serde::Deserialize;
use serde_json::Value;
use std::{collections::HashMap, sync::LazyLock};

/// Lo que un efecto pide al juego.
pub trait Juego {
    /// Cuantos fotogramas del original (25 por segundo) dura este.
    fn paso(&self) -> f32;
    fn particula(&mut self, _p: Nace) {}
    fn estela(&mut self, _e: NaceEstela) {}
    fn brillo(&mut self, _b: Brillo) {}
    /// Luz en el suelo: lugar, color y radio en casillas.
    fn luz(&mut self, _x: f32, _y: f32, _color: [f32; 3], _radio: i32) {}
    fn dibujo(&mut self, _d: Dibujo) {}
    fn mezcla(&mut self, _m: u8) {}
    /// Una textura que cubre la pantalla: esquina y tamano del trozo, y color.
    fn velo(&mut self, _textura: i32, _uv: [f32; 4], _color: [f32; 3]) {}
    fn suelo(&self, _x: f32, _y: f32) -> f32 {
        0.0
    }
    fn atributo(&self, _x: f32, _y: f32) -> i32 {
        0
    }
    /// Un punto relativo a un hueso de quien ejecuta (o de su dueno), en el mundo.
    fn hueso(&self, _n: i32, _p: [f32; 3], _de: De) -> Option<[f32; 3]> {
        None
    }
    fn hueso_llamado(&self, _nombre: &str) -> i32 {
        0
    }
    fn cuantos_huesos(&self, _de: De) -> i32 {
        1
    }
    /// El numero de la malla que lleva una textura, o -1.
    fn malla_llamada(&self, _nombre: &str) -> i32 {
        -1
    }
    fn pasada(&mut self, _p: Pasada) {}
    fn efecto(&mut self, _e: NaceEfecto) {}
    /// Quita los efectos de una clase y variante (-1, todas) que tengan ese dueno.
    fn borra(&mut self, _tipo: i32, _de: De, _sub: i32) {}
    fn busca(&self, _tipo: i32, _de: De, _sub: i32) -> bool {
        false
    }
    /// Lo mismo con las estelas, y todas las particulas de una clase.
    fn borra_estela(&mut self, _tipo: i32, _de: De, _sub: i32) {}
    fn busca_estela(&self, _tipo: i32, _de: De, _sub: i32) -> bool {
        false
    }
    fn borra_particulas(&mut self, _tipo: i32) {}
    /// Mira como estan los huesos en otro fotograma de la accion; en uno negativo, como estan ahora.
    fn pose(&mut self, _cuadro: f32, _del_dueno: bool) {}
    fn hueso_en_pose(&self, n: i32, p: [f32; 3]) -> Option<[f32; 3]> {
        self.hueso(n, p, De::Yo)
    }
    /// Los fotogramas de animacion que pasan en uno del juego.
    fn ritmo(&self) -> f32 {
        0.0
    }
    /// Anade un tramo al rastro que alguien deja al moverse.
    fn rastro(&mut self, _r: NaceRastro) {}
    fn borra_rastros(&mut self, _de: De, _sub: i32) {}
    /// Si hay alguien vivo a esa distancia de quien ejecuta.
    fn cerca(&self, _lugar: [f32; 3], _radio: f32) -> bool {
        false
    }
    /// La luz del suelo.
    fn alumbra(&self, _x: f32, _y: f32) -> [f32; 3] {
        [1.0; 3]
    }
    /// Cuantos fotogramas tiene una accion de quien ejecuta.
    fn claves_de(&self, _de: De, accion: i32) -> f32 {
        self.claves(accion)
    }
    fn claves(&self, _accion: i32) -> f32 {
        1.0
    }
    /// Si lleva una mejora o un mal.
    fn estado(&self, _n: i32, _de: De) -> bool {
        false
    }
    /// Un gesto (`SetAction`).
    fn accion(&mut self, _n: i32, _de: De) {}
    fn calca(&mut self, _c: Calca) {}
    fn aro(&mut self, _a: Aro) {}
    fn objeto(&mut self, _tipo: i32, _pos: [f32; 3], _angulo: [f32; 3]) {}
    fn tamano(&self, _textura: i32) -> [f32; 2] {
        [64.0; 2]
    }
}

/// De quien es lo que nace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum De {
    Nadie,
    /// De quien ejecuta el programa.
    Yo,
    Dueno,
    Cualquiera,
    /// A quien apunta, que no es su dueno.
    Blanco,
}

impl De {
    fn leer(v: &Value) -> Option<Self> {
        Some(match v.as_u64()? {
            0 => Self::Nadie,
            1 => Self::Yo,
            2 => Self::Dueno,
            4 => Self::Blanco,
            _ => Self::Cualquiera,
        })
    }
}

/// Un efecto con modelo propio que nace (`CreateEffect`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NaceEfecto {
    pub tipo: i32,
    pub sub: i32,
    pub pos: [f32; 3],
    pub angulo: [f32; 3],
    pub luz: [f32; 3],
    pub escala: f32,
    pub de: De,
    pub clave: f32,
    pub indice: i32,
    pub clase: i32,
    pub blanco: i32,
}

impl NaceEfecto {
    /// Lo que recibe su programa, por orden.
    pub fn entrada(&self) -> [f32; 16] {
        let ([x, y, z], [a, b, c], [r, v, l]) = (self.pos, self.angulo, self.luz);
        [x, y, z, a, b, c, r, v, l, self.sub as f32, self.clave, self.indice as f32, self.clase as f32, 0.0, self.escala, self.blanco as f32]
    }
}

/// Una textura tendida sobre el suelo (`RenderTerrainAlphaBitmap`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Calca {
    pub textura: i32,
    pub lugar: [f32; 2],
    /// En casillas.
    pub lado: [f32; 2],
    pub luz: [f32; 3],
    pub giro: f32,
    pub alfa: f32,
    pub agua: bool,
}

/// Un aro de cuadros alrededor de un punto (`RenderCircle`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aro {
    pub textura: i32,
    pub pos: [f32; 3],
    pub abajo: f32,
    pub arriba: f32,
    pub alto: f32,
    pub giro: f32,
    pub luz_arriba: f32,
    pub v: f32,
}

/// Una particula que nace (`CreateParticle`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nace {
    pub tipo: i32,
    pub sub: i32,
    pub pos: [f32; 3],
    pub angulo: [f32; 3],
    pub luz: [f32; 3],
    pub escala: f32,
    pub de: De,
}

/// Un rayo o una estela que nace (`CreateJoint`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NaceEstela {
    pub tipo: i32,
    pub sub: i32,
    pub pos: [f32; 3],
    pub destino: [f32; 3],
    pub angulo: [f32; 3],
    pub escala: f32,
    pub clave: i32,
    pub de: De,
    /// Un color en vez del que le da su programa.
    pub color: Option<[f32; 3]>,
}

/// Una vez que se dibuja una malla, o todas (`BMD::RenderMesh` y `RenderBody`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pasada {
    /// -1 si son todas.
    pub malla: i32,
    /// Los `RENDER_*` del original.
    pub banderas: i32,
    pub alfa: f32,
    /// La textura cuya malla suma luz (-2, todas), y cuanta.
    pub brilla: i32,
    pub fuerza: f32,
    pub mueve: [f32; 2],
    pub oculta: i32,
    /// La que sustituye a la de la malla, o -1.
    pub textura: i32,
    /// La luz con que se dibuja; `None` si es la del suelo.
    pub luz: Option<[f32; 3]>,
    /// La malla que va con toda su luz y cuya textura se mueve.
    pub corre: i32,
    /// Si la luz depende de hacia donde mira cada punto; solo cuenta cuando trae la suya.
    pub sombreada: bool,
}

/// Un tramo de un rastro (`CreateBlur` y `CreateObjectBlur`): la linea entre dos puntos.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NaceRastro {
    /// El de un objeto, o el del arma de un personaje.
    pub objeto: bool,
    pub de: De,
    pub puntas: [[f32; 3]; 2],
    pub luz: [f32; 3],
    pub tipo: i32,
    pub corto: bool,
    /// Distingue los que deja a la vez el mismo.
    pub sub: i32,
    /// Lo que dura, o -1.
    pub vida: i32,
    /// Oscurece en vez de alumbrar.
    pub oscuro: bool,
}

/// Un resplandor de un solo fotograma (`CreateSprite`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brillo {
    pub tipo: i32,
    pub sub: i32,
    pub pos: [f32; 3],
    pub luz: [f32; 3],
    pub escala: f32,
    pub giro: f32,
}

/// Un cuadro de cara a la camara.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dibujo {
    pub textura: i32,
    pub pos: [f32; 3],
    pub lado: [f32; 2],
    pub luz: [f32; 3],
    pub giro: f32,
    /// Esquina y tamano del trozo de textura.
    pub uv: [f32; 4],
}

#[derive(Clone, Copy, Debug)]
enum N {
    I(i32),
    F(f32),
}

impl N {
    fn f(self) -> f32 {
        match self {
            N::I(i) => i as f32,
            N::F(f) => f,
        }
    }

    fn i(self) -> i32 {
        match self {
            N::I(i) => i,
            N::F(f) => f as i32,
        }
    }

    fn si(self) -> bool {
        match self {
            N::I(i) => i != 0,
            N::F(f) => f != 0.0,
        }
    }
}

/// Un lugar de la memoria: ambito, posicion y, si depende de una cuenta, cuanto se le suma.
#[derive(Debug)]
struct Sitio(u8, usize, Option<Box<E>>);

#[derive(Debug)]
enum E {
    N(N),
    Lee(Sitio, bool),
    Pon(Sitio, bool, Box<E>),
    Mas(Sitio, i32, bool),
    Bin(Op, Box<E>, Box<E>),
    Mate(Fun, Vec<E>),
    Elige(Box<E>, Box<E>, Box<E>),
    Sec(Box<E>, Box<E>),
    Llama(Vec<S>),
    Fps(Box<E>),
    HayDueno,
    Ancho(Box<E>, usize),
    Suelo(Box<E>, Box<E>),
    Atributo(Box<E>, Box<E>),
    HuesoLlamado(String),
    CuantosHuesos(De),
    Vec(Box<[E; 3]>, Sitio),
    Copia(Sitio, Sitio),
    Escala(Sitio, Box<E>, Sitio),
    Suma(Sitio, Sitio, Box<E>, Sitio),
    Norma(Sitio),
    Largo(Sitio),
    Matriz(Sitio, Sitio),
    Rota(Sitio, Sitio, Sitio),
    Mueve(Sitio, Sitio, Sitio),
    Hueso(Box<E>, Option<Sitio>, Sitio, De),
    Particula(Box<E>, [Sitio; 3], Box<E>, Box<E>, De, bool),
    Brillo(Box<E>, Sitio, Box<E>, Sitio, Box<E>, Box<E>),
    Luz(Box<E>, Box<E>, Sitio, Box<E>),
    Dibujo(Box<E>, Sitio, Box<E>, Box<E>, Sitio, Vec<E>),
    Mezcla(u8),
    Velo(Box<[E; 6]>),
    Estela(Box<([E; 4], [Sitio; 3], De, Option<Sitio>)>),
    Efecto(Box<([E; 7], [Sitio; 3], De)>),
    Borra(Box<E>, De, Box<E>),
    Busca(Box<E>, De, Box<E>),
    BorraEstela(Box<E>, De, Box<E>),
    BuscaEstela(Box<E>, De, Box<E>),
    BorraParticulas(Box<E>),
    Pose(Box<E>, bool),
    HuesoEnPose(Box<E>, Option<Sitio>, Sitio),
    Ritmo,
    Rastro(Box<(bool, De, [Sitio; 3], [E; 4], bool)>),
    BorraRastros(De, Box<E>),
    Cerca(Box<E>),
    /// Hacia donde queda un punto desde otro, en grados.
    Hacia(Box<[E; 4]>),
    Estado(i32, De),
    Accion(Box<E>, De),
    Alumbra(Box<E>, Box<E>, Sitio),
    Claves,
    /// Los fotogramas de un gesto de otro.
    ClavesDe(De, Box<E>),
    /// Un paso de la animacion, a una velocidad.
    Anima(Box<E>),
    Calca(Box<([E; 7], Sitio, bool)>),
    Aro(Box<([E; 7], Sitio)>),
    Objeto(Box<E>, Sitio, Sitio),
    /// Un trozo que comparten varios programas.
    Trozo(usize),
    /// La ultima punta de una estela sigue a su cabeza; a veces deja otra detras.
    Cola(Sitio, bool, usize, Box<E>),
    MallaLlamada(String),
    Pasada(Box<[E; 9]>),
}

#[derive(Debug)]
enum S {
    E(E),
    Si(E, Vec<S>, Vec<S>),
    Para(E, Vec<S>, Vec<S>),
    /// Un trozo del que se sale con `break`.
    Una(Vec<S>),
    Segun(E, Vec<(Option<i32>, usize)>, Vec<S>),
    Salir,
    Seguir,
    Vuelve(E),
    Trozo(usize),
}

/// Un trozo compartido: unos dan un valor y otros son un paso mas.
#[derive(Debug)]
enum Trozo {
    Valor(E),
    Paso(S),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Op {
    Mas,
    Menos,
    Por,
    Entre,
    Resto,
    Igual,
    Distinto,
    Menor,
    Mayor,
    MenorIgual,
    MayorIgual,
    Y,
    O,
    BitY,
    BitO,
    BitX,
    Izq,
    Der,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Fun {
    Sin,
    Cos,
    Pow,
    Raiz,
    Abs,
    Min,
    Max,
    Mod,
    Atan2,
    Azar,
    Entre,
    EntreI,
    Unidad,
    Hipo,
    Clamp,
    Piso,
    Neg,
    No,
    Int,
    Flo,
}

#[derive(Debug)]
pub struct Guion {
    tope: usize,
    cuerpo: Vec<S>,
    /// Si pregunta donde estan los huesos del modelo.
    pub con_huesos: bool,
    /// Si suelta algo que se ve: particulas, brillos o luz.
    pub suelta: bool,
}

// --- Del JSON al arbol -----------------------------------------------------------------------------------------------

fn sitio(v: &Value) -> Option<Sitio> {
    let a = v.as_array()?;
    let resto = match a.get(2) {
        Some(d) => Some(caja(d)?),
        None => None,
    };
    Some(Sitio(u8::try_from(a.first()?.as_u64()?).ok()?, usize::try_from(a.get(1)?.as_u64()?).ok()?, resto))
}

fn variable(v: &Value) -> Option<(Sitio, bool)> {
    let a = v.as_array()?;
    let resto = match a.get(4) {
        Some(d) => Some(caja(d)?),
        None => None,
    };
    Some((Sitio(u8::try_from(a.get(1)?.as_u64()?).ok()?, usize::try_from(a.get(2)?.as_u64()?).ok()?, resto), a.get(3)?.as_i64()? == 1))
}

fn caja(v: &Value) -> Option<Box<E>> {
    expresion(v).map(Box::new)
}

fn operador(s: &str) -> Option<Op> {
    Some(match s {
        "+" => Op::Mas,
        "-" => Op::Menos,
        "*" => Op::Por,
        "/" => Op::Entre,
        "%" => Op::Resto,
        "==" => Op::Igual,
        "!=" => Op::Distinto,
        "<" => Op::Menor,
        ">" => Op::Mayor,
        "<=" => Op::MenorIgual,
        ">=" => Op::MayorIgual,
        "&&" | "y" => Op::Y,
        "||" => Op::O,
        "&" => Op::BitY,
        "|" => Op::BitO,
        "^" => Op::BitX,
        "<<" => Op::Izq,
        ">>" => Op::Der,
        _ => return None,
    })
}

fn funcion(s: &str) -> Option<Fun> {
    Some(match s {
        "sin" => Fun::Sin,
        "cos" => Fun::Cos,
        "pow" => Fun::Pow,
        "raiz" => Fun::Raiz,
        "abs" => Fun::Abs,
        "min" => Fun::Min,
        "max" => Fun::Max,
        "mod" => Fun::Mod,
        "atan2" => Fun::Atan2,
        "azar" => Fun::Azar,
        "entre" => Fun::Entre,
        "entrei" => Fun::EntreI,
        "unidad" => Fun::Unidad,
        "hipo" => Fun::Hipo,
        "clamp" => Fun::Clamp,
        "suelo1" => Fun::Piso,
        "neg" => Fun::Neg,
        "no" => Fun::No,
        "int" => Fun::Int,
        "f" => Fun::Flo,
        _ => return None,
    })
}

fn expresion(v: &Value) -> Option<E> {
    if let Some(n) = v.as_number() {
        return Some(E::N(match n.as_i64() {
            Some(i) => N::I(i as i32),
            None => N::F(n.as_f64()? as f32),
        }));
    }
    let a = v.as_array()?;
    let k = a.first()?.as_str()?;
    let arg = |i: usize| a.get(i);
    if let (Some(op), 3) = (operador(k), a.len()) {
        return Some(E::Bin(op, caja(arg(1)?)?, caja(arg(2)?)?));
    }
    if let Some(f) = funcion(k) {
        return Some(E::Mate(f, a.iter().skip(1).map(expresion).collect::<Option<_>>()?));
    }
    Some(match k {
        "v" => {
            let (s, entero) = variable(v)?;
            E::Lee(s, entero)
        }
        "=" => {
            let (s, entero) = variable(arg(1)?)?;
            E::Pon(s, entero, caja(arg(2)?)?)
        }
        "++" => E::Mas(variable(arg(1)?)?.0, i32::try_from(arg(2)?.as_i64()?).ok()?, arg(3)?.as_i64()? == 1),
        "?" => E::Elige(caja(arg(1)?)?, caja(arg(2)?)?, caja(arg(3)?)?),
        "sec" => E::Sec(caja(arg(1)?)?, caja(arg(2)?)?),
        "llama" => E::Llama(sentencias(arg(1)?)?),
        "fps" => E::Fps(caja(arg(1)?)?),
        "hay" => E::HayDueno,
        "ancho" => E::Ancho(caja(arg(1)?)?, 0),
        "alto" => E::Ancho(caja(arg(1)?)?, 1),
        "suelo" => E::Suelo(caja(arg(1)?)?, caja(arg(2)?)?),
        "atributo" => E::Atributo(caja(arg(1)?)?, caja(arg(2)?)?),
        "hnom" => E::HuesoLlamado(arg(1)?.as_str()?.to_owned()),
        "nhuesos" => E::CuantosHuesos(arg(1).and_then(De::leer).unwrap_or(De::Yo)),
        "vec" => E::Vec(Box::new([expresion(arg(1)?)?, expresion(arg(2)?)?, expresion(arg(3)?)?]), sitio(arg(4)?)?),
        "cp" => E::Copia(sitio(arg(1)?)?, sitio(arg(2)?)?),
        "esc" => E::Escala(sitio(arg(1)?)?, caja(arg(2)?)?, sitio(arg(3)?)?),
        "sum" => E::Suma(sitio(arg(1)?)?, sitio(arg(2)?)?, caja(arg(3)?)?, sitio(arg(4)?)?),
        "norma" => E::Norma(sitio(arg(1)?)?),
        "largo" => E::Largo(sitio(arg(1)?)?),
        "mat" => E::Matriz(sitio(arg(1)?)?, sitio(arg(2)?)?),
        "rot" => E::Rota(sitio(arg(1)?)?, sitio(arg(2)?)?, sitio(arg(3)?)?),
        "mueve" => E::Mueve(sitio(arg(1)?)?, sitio(arg(2)?)?, sitio(arg(3)?)?),
        "hueso" => E::Hueso(caja(arg(1)?)?, arg(2).and_then(sitio), sitio(arg(3)?)?, De::leer(arg(4)?)?),
        "part" => E::Particula(
            caja(arg(1)?)?,
            [sitio(arg(2)?)?, sitio(arg(3)?)?, sitio(arg(4)?)?],
            caja(arg(5)?)?,
            caja(arg(6)?)?,
            De::leer(arg(7)?)?,
            arg(8)?.as_i64()? == 1,
        ),
        "sprite" => E::Brillo(caja(arg(1)?)?, sitio(arg(2)?)?, caja(arg(3)?)?, sitio(arg(4)?)?, caja(arg(5)?)?, caja(arg(6)?)?),
        "luz" => E::Luz(caja(arg(1)?)?, caja(arg(2)?)?, sitio(arg(3)?)?, caja(arg(4)?)?),
        "dib" => E::Dibujo(caja(arg(1)?)?, sitio(arg(2)?)?, caja(arg(3)?)?, caja(arg(4)?)?, sitio(arg(5)?)?, a.iter().skip(6).map(expresion).collect::<Option<_>>()?),
        "mezcla" => E::Mezcla(u8::try_from(arg(1)?.as_u64()?).ok()?),
        "velo" => E::Velo(Box::new([expresion(arg(1)?)?, expresion(arg(2)?)?, expresion(arg(3)?)?, expresion(arg(4)?)?, expresion(arg(5)?)?, expresion(arg(6)?)?])),
        "mnom" => E::MallaLlamada(arg(1)?.as_str()?.to_owned()),
        "malla" => E::Pasada(Box::new(a.iter().skip(1).map(expresion).collect::<Option<Vec<_>>>()?.try_into().ok()?)),
        "junta" => E::Estela(Box::new((
            [expresion(arg(1)?)?, expresion(arg(5)?)?, expresion(arg(7)?)?, expresion(arg(8)?)?],
            [sitio(arg(2)?)?, sitio(arg(3)?)?, sitio(arg(4)?)?],
            De::leer(arg(6)?)?,
            arg(9).and_then(sitio),
        ))),
        "cola" => E::Cola(sitio(arg(1)?)?, arg(2)?.as_i64()? == 1, usize::try_from(arg(3)?.as_u64()?).ok()?, caja(arg(4)?)?),
        "efecto" => E::Efecto(Box::new((
            [expresion(arg(1)?)?, expresion(arg(5)?)?, expresion(arg(7)?)?, expresion(arg(8)?)?, expresion(arg(9)?)?, expresion(arg(10)?)?, expresion(arg(11)?)?],
            [sitio(arg(2)?)?, sitio(arg(3)?)?, sitio(arg(4)?)?],
            De::leer(arg(6)?)?,
        ))),
        "borra" => E::Borra(caja(arg(1)?)?, De::leer(arg(2)?)?, caja(arg(3)?)?),
        "busca" => E::Busca(caja(arg(1)?)?, De::leer(arg(2)?)?, caja(arg(3)?)?),
        "borrae" => E::BorraEstela(caja(arg(1)?)?, De::leer(arg(2)?)?, caja(arg(3)?)?),
        "buscae" => E::BuscaEstela(caja(arg(1)?)?, De::leer(arg(2)?)?, caja(arg(3)?)?),
        "borrap" => E::BorraParticulas(caja(arg(1)?)?),
        "pose" => E::Pose(caja(arg(1)?)?, arg(2).is_some()),
        "huesop" => E::HuesoEnPose(caja(arg(1)?)?, arg(2).and_then(sitio), sitio(arg(3)?)?),
        "ritmo" => E::Ritmo,
        "mancha" => E::Rastro(Box::new((
            arg(1)?.as_i64()? == 1,
            De::leer(arg(2)?)?,
            [sitio(arg(3)?)?, sitio(arg(4)?)?, sitio(arg(5)?)?],
            [expresion(arg(6)?)?, expresion(arg(7)?)?, expresion(arg(8)?)?, expresion(arg(9)?)?],
            arg(10)?.as_i64()? != 0,
        ))),
        "borram" => E::BorraRastros(De::leer(arg(1)?)?, caja(arg(2)?)?),
        "accion" => E::Accion(caja(arg(1)?)?, De::leer(arg(2)?)?),
        "estado" => E::Estado(i32::try_from(arg(1)?.as_i64()?).ok()?, De::leer(arg(2)?)?),
        "hacia" => E::Hacia(Box::new([expresion(arg(1)?)?, expresion(arg(2)?)?, expresion(arg(3)?)?, expresion(arg(4)?)?])),
        "cerca" => E::Cerca(caja(arg(1)?)?),
        "alumbra" => E::Alumbra(caja(arg(1)?)?, caja(arg(2)?)?, sitio(arg(3)?)?),
        "claves" if arg(1).is_some() => E::ClavesDe(De::leer(arg(1)?)?, caja(arg(2)?)?),
        "claves" => E::Claves,
        "anima" => E::Anima(caja(arg(1)?)?),
        "calca" => E::Calca(Box::new((
            [expresion(arg(1)?)?, expresion(arg(2)?)?, expresion(arg(3)?)?, expresion(arg(4)?)?, expresion(arg(5)?)?, expresion(arg(7)?)?, expresion(arg(8)?)?],
            sitio(arg(6)?)?,
            arg(9)?.as_i64()? == 1,
        ))),
        "aro" => E::Aro(Box::new(([expresion(arg(1)?)?, expresion(arg(3)?)?, expresion(arg(4)?)?, expresion(arg(5)?)?, expresion(arg(6)?)?, expresion(arg(7)?)?, expresion(arg(8)?)?], sitio(arg(2)?)?))),
        "trozo" => E::Trozo(usize::try_from(arg(1)?.as_u64()?).ok()?),
        "objeto" => E::Objeto(caja(arg(1)?)?, sitio(arg(2)?)?, sitio(arg(3)?)?),
        _ => return None,
    })
}

fn sentencias(v: &Value) -> Option<Vec<S>> {
    v.as_array()?.iter().map(sentencia).collect()
}

fn sentencia(v: &Value) -> Option<S> {
    let a = v.as_array()?;
    let arg = |i: usize| a.get(i);
    Some(match a.first()?.as_str()? {
        "si" => S::Si(expresion(arg(1)?)?, sentencias(arg(2)?)?, sentencias(arg(3)?)?),
        "para" => S::Para(expresion(arg(1)?)?, sentencias(arg(2)?)?, sentencias(arg(3)?)?),
        "una" => S::Una(sentencias(arg(1)?)?),
        "segun" => {
            let casos = arg(2)?.as_array()?.iter().map(|c| {
                let c = c.as_array()?;
                Some((c.first()?.as_i64().map(|i| i as i32), usize::try_from(c.get(1)?.as_u64()?).ok()?))
            });
            S::Segun(expresion(arg(1)?)?, casos.collect::<Option<_>>()?, sentencias(arg(3)?)?)
        }
        "trozo" => S::Trozo(usize::try_from(arg(1)?.as_u64()?).ok()?),
        "salir" => S::Salir,
        "seguir" => S::Seguir,
        "ret" => S::Vuelve(expresion(arg(1)?)?),
        _ => S::E(expresion(v)?),
    })
}

// --- La ejecucion ----------------------------------------------------------------------------------------------------

enum Sigue {
    Si,
    Salir,
    Seguir,
    Vuelve(N),
}

/// Un generador sencillo: aqui el azar solo es adorno.
#[derive(Debug, Clone)]
pub struct Azar(u32);

impl Default for Azar {
    fn default() -> Self {
        Self(0x9E37_79B9)
    }
}

impl Azar {
    /// Otra serie, desde otro principio.
    pub fn con(semilla: u32) -> Self {
        Self(semilla.max(1).wrapping_mul(0x9E37_79B9) | 1)
    }

    fn sigue(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// De 0 a 1.
    pub fn unidad(&mut self) -> f32 {
        (self.sigue() >> 8) as f32 / 16_777_216.0
    }

    /// Como el `rand()` de Windows: de 0 a 32767.
    fn entero(&mut self) -> i32 {
        (self.sigue() >> 17).cast_signed()
    }
}

/// La memoria con la que se ejecuta un programa. Se reutiliza de uno a otro.
#[derive(Default)]
pub struct Memoria {
    local: Vec<f32>,
    pub globales: Vec<f32>,
    pub heroe: Vec<f32>,
    /// A quien apunta el efecto que se ejecuta; vacia si a nadie.
    pub blanco: Vec<f32>,
    /// Lo que guarda de su ataque quien lanza una habilidad.
    pub persona: Vec<f32>,
    pub azar: Azar,
}

struct Maquina<'a, J: Juego> {
    m: &'a mut Memoria,
    yo: &'a mut [f32],
    dueno: Option<&'a mut [f32]>,
    juego: &'a mut J,
}

/// Vueltas que puede dar un bucle: los del original no pasan de unas decenas.
const VUELTAS: usize = 1000;

/// `AngleMatrix`: tres filas de cuatro.
pub fn matriz(a: [f32; 3]) -> [f32; 12] {
    let [(sr, cr), (sp, cp), (sy, cy)] = a.map(|g| g.to_radians().sin_cos());
    [cp * cy, sr * sp * cy - cr * sy, cr * sp * cy + sr * sy, 0.0, cp * sy, sr * sp * sy + cr * cy, cr * sp * sy - sr * cy, 0.0, -sp, sr * cp, cr * cp, 0.0]
}

/// `VectorRotate`.
pub fn rotar(v: [f32; 3], m: &[f32; 12]) -> [f32; 3] {
    let [a, b, c, _, d, e, f, _, g, h, i, _] = *m;
    let [x, y, z] = v;
    [x * a + y * b + z * c, x * d + y * e + z * f, x * g + y * h + z * i]
}

impl<J: Juego> Maquina<'_, J> {
    fn donde(&mut self, s: &Sitio) -> usize {
        s.1 + s.2.as_ref().map_or(0, |d| usize::try_from(self.val(d).i()).unwrap_or(0))
    }

    fn lee(&self, ambito: u8, i: usize) -> f32 {
        let de: &[f32] = match ambito {
            0 => &self.m.local,
            1 => self.yo,
            2 => self.dueno.as_deref().unwrap_or_default(),
            3 => &self.m.heroe,
            5 => &self.m.persona,
            6 => &self.m.blanco,
            _ => &self.m.globales,
        };
        de.get(i).copied().unwrap_or(0.0)
    }

    fn pon(&mut self, ambito: u8, i: usize, v: f32) {
        let de: &mut [f32] = match ambito {
            0 => &mut self.m.local,
            1 => self.yo,
            2 => match &mut self.dueno {
                Some(d) => d,
                None => return,
            },
            4 => &mut self.m.globales,
            5 => &mut self.m.persona,
            _ => return,
        };
        if let Some(d) = de.get_mut(i) {
            *d = v;
        }
    }

    fn vector(&mut self, s: &Sitio) -> [f32; 3] {
        let i = self.donde(s);
        [0, 1, 2].map(|k| self.lee(s.0, i + k))
    }

    fn deja(&mut self, s: &Sitio, v: [f32; 3]) {
        let i = self.donde(s);
        for (k, v) in v.into_iter().enumerate() {
            self.pon(s.0, i + k, v);
        }
    }

    fn matriz(&mut self, s: &Sitio) -> [f32; 12] {
        let i = self.donde(s);
        std::array::from_fn(|k| self.lee(s.0, i + k))
    }

    fn val(&mut self, e: &E) -> N {
        const CERO: N = N::I(0);
        match e {
            E::N(n) => *n,
            E::Lee(s, entero) => {
                let i = self.donde(s);
                let v = self.lee(s.0, i);
                if *entero { N::I(v as i32) } else { N::F(v) }
            }
            E::Pon(s, entero, v) => {
                let v = self.val(v);
                let v = if *entero { N::I(v.i()) } else { N::F(v.f()) };
                let i = self.donde(s);
                self.pon(s.0, i, v.f());
                v
            }
            E::Mas(s, cuanto, despues) => {
                let i = self.donde(s);
                let v = self.lee(s.0, i);
                let nuevo = v + *cuanto as f32;
                self.pon(s.0, i, nuevo);
                N::I(if *despues { v } else { nuevo } as i32)
            }
            E::Bin(op, a, b) => self.binaria(*op, a, b),
            E::Mate(f, a) => self.mate(*f, a),
            E::Elige(c, a, b) => {
                if self.val(c).si() {
                    self.val(a)
                } else {
                    self.val(b)
                }
            }
            E::Sec(a, b) => {
                self.val(a);
                self.val(b)
            }
            E::Llama(s) => match self.corre(s) {
                Sigue::Vuelve(n) => n,
                _ => CERO,
            },
            E::Fps(n) => {
                let n = self.val(n).i();
                // `ChanceOf`: una vez de cada `n` fotogramas del original, dure lo que dure el nuestro.
                N::I(i32::from(n > 0 && self.m.azar.unidad() <= self.juego.paso() / n as f32))
            }
            E::HayDueno => N::I(i32::from(self.dueno.is_some())),
            E::Ancho(t, cual) => {
                let t = self.val(t).i();
                N::F(self.juego.tamano(t).get(*cual).copied().unwrap_or(0.0))
            }
            E::Suelo(x, y) => {
                let (x, y) = (self.val(x).f(), self.val(y).f());
                N::F(self.juego.suelo(x, y))
            }
            E::Atributo(x, y) => {
                let (x, y) = (self.val(x).f(), self.val(y).f());
                N::I(self.juego.atributo(x, y))
            }
            E::CuantosHuesos(de) => N::I(self.juego.cuantos_huesos(*de).max(1)),
            E::HuesoLlamado(n) => N::I(self.juego.hueso_llamado(n)),
            E::Vec(v, s) => {
                let [x, y, z] = &**v;
                let v = [self.val(x).f(), self.val(y).f(), self.val(z).f()];
                self.deja(s, v);
                CERO
            }
            E::Copia(a, b) => {
                let v = self.vector(a);
                self.deja(b, v);
                CERO
            }
            E::Escala(a, k, b) => {
                let (v, k) = (self.vector(a), self.val(k).f());
                self.deja(b, v.map(|x| x * k));
                CERO
            }
            E::Suma(a, b, k, c) => {
                let ([ax, ay, az], [bx, by, bz], k) = (self.vector(a), self.vector(b), self.val(k).f());
                self.deja(c, [ax + bx * k, ay + by * k, az + bz * k]);
                CERO
            }
            E::Norma(a) => {
                let v = self.vector(a);
                let l = largo(v);
                if l > 0.0 {
                    self.deja(a, v.map(|x| x / l));
                }
                N::F(l)
            }
            E::Largo(a) => N::F(largo(self.vector(a))),
            E::Matriz(a, m) => {
                let t = matriz(self.vector(a));
                let i = self.donde(m);
                for (k, v) in t.into_iter().enumerate() {
                    self.pon(m.0, i + k, v);
                }
                CERO
            }
            E::Rota(v, m, d) => {
                let (v, m) = (self.vector(v), self.matriz(m));
                self.deja(d, rotar(v, &m));
                CERO
            }
            E::Mueve(pos, ang, vel) => {
                let ([x, y, z], a, v) = (self.vector(pos), self.vector(ang), self.vector(vel));
                let [vx, vy, vz] = rotar(v, &matriz(a));
                let t = self.juego.paso();
                self.deja(pos, [x + vx * t, y + vy * t, z + vz * t]);
                CERO
            }
            E::Hueso(n, desde, a, de) => {
                let n = self.val(n).i();
                let p = desde.as_ref().map_or([0.0; 3], |s| self.vector(s));
                if let Some(v) = self.juego.hueso(n, p, *de) {
                    self.deja(a, v);
                }
                CERO
            }
            E::Particula(tipo, [p, a, l], sub, escala, dueno, siempre) => {
                let n = Nace {
                    tipo: self.val(tipo).i(),
                    sub: self.val(sub).i(),
                    pos: self.vector(p),
                    angulo: self.vector(a),
                    luz: self.vector(l),
                    escala: self.val(escala).f(),
                    de: *dueno,
                };
                if *siempre || self.m.azar.unidad() <= self.juego.paso() {
                    self.juego.particula(n);
                }
                CERO
            }
            E::Brillo(tipo, p, escala, l, giro, sub) => {
                let b = Brillo {
                    tipo: self.val(tipo).i(),
                    sub: self.val(sub).i(),
                    pos: self.vector(p),
                    luz: self.vector(l),
                    escala: self.val(escala).f(),
                    giro: self.val(giro).f(),
                };
                self.juego.brillo(b);
                CERO
            }
            E::Luz(x, y, l, r) => {
                let (x, y, l, r) = (self.val(x).f(), self.val(y).f(), self.vector(l), self.val(r).i());
                self.juego.luz(x, y, l, r);
                CERO
            }
            E::Dibujo(t, p, w, h, l, resto) => {
                let mut r = resto.iter();
                let mut otro = |m: &mut Self| r.next().map_or(0.0, |e| m.val(e).f());
                let (giro, uv) = (otro(self), [otro(self), otro(self), otro(self), otro(self)]);
                let d = Dibujo { textura: self.val(t).i(), pos: self.vector(p), lado: [self.val(w).f(), self.val(h).f()], luz: self.vector(l), giro, uv };
                self.juego.dibujo(d);
                CERO
            }
            E::Mezcla(m) => {
                self.juego.mezcla(*m);
                CERO
            }
            E::Velo(v) => {
                let [t, x, y, w, h, c] = &**v;
                let (t, uv, c) = (self.val(t).i(), [x, y, w, h].map(|e| self.val(e).f()), self.val(c).i());
                self.juego.velo(t, uv, [c, c >> 8, c >> 16].map(|c| (c & 255) as f32 / 255.0));
                CERO
            }
            E::Estela(e) => {
                let ([tipo, sub, escala, clave], [pos, destino, angulo], dueno, color) = &**e;
                let n = NaceEstela {
                    tipo: self.val(tipo).i(),
                    sub: self.val(sub).i(),
                    pos: self.vector(pos),
                    destino: self.vector(destino),
                    angulo: self.vector(angulo),
                    escala: self.val(escala).f(),
                    clave: self.val(clave).i(),
                    de: *dueno,
                    color: color.as_ref().map(|c| self.vector(c)),
                };
                self.juego.estela(n);
                CERO
            }
            E::Cola(m, siempre, eje, doble) => {
                let (m, doble) = (self.matriz(m), self.val(doble).si());
                let deja = *siempre || self.lee(4, GUIONES.globales.deja_cola) != 0.0;
                cola(self.yo, &m, deja, *siempre, *eje, doble);
                CERO
            }
            E::MallaLlamada(n) => N::I(self.juego.malla_llamada(n)),
            E::Pasada(p) => {
                let [malla, banderas, alfa, brilla, fuerza, u, v, oculta, textura] = &**p;
                let g = GUIONES.globales;
                let luz = [0, 1, 2].map(|k| self.lee(4, g.luz_cuerpo + k));
                let p = Pasada {
                    malla: self.val(malla).i(),
                    banderas: self.val(banderas).i(),
                    alfa: self.val(alfa).f(),
                    brilla: self.val(brilla).i(),
                    fuerza: self.val(fuerza).f(),
                    mueve: [self.val(u).f(), self.val(v).f()],
                    oculta: self.val(oculta).i(),
                    textura: self.val(textura).i(),
                    // Quien lo ejecuta la deja negativa: si sigue asi, nadie la ha cambiado.
                    luz: (luz != [-1.0; 3]).then_some(luz),
                    corre: self.lee(4, g.corre) as i32,
                    sombreada: self.lee(4, g.sombreada) != 0.0,
                };
                self.juego.pasada(p);
                CERO
            }
            E::Efecto(e) => {
                let ([tipo, sub, clave, indice, clase, escala, blanco], [pos, angulo, luz], de) = &**e;
                let n = NaceEfecto {
                    tipo: self.val(tipo).i(),
                    sub: self.val(sub).i(),
                    pos: self.vector(pos),
                    angulo: self.vector(angulo),
                    luz: self.vector(luz),
                    escala: self.val(escala).f(),
                    de: *de,
                    clave: self.val(clave).f(),
                    indice: self.val(indice).i(),
                    clase: self.val(clase).i(),
                    blanco: self.val(blanco).i(),
                };
                self.juego.efecto(n);
                CERO
            }
            E::Borra(t, de, s) => {
                let (t, s) = (self.val(t).i(), self.val(s).i());
                self.juego.borra(t, *de, s);
                CERO
            }
            E::Busca(t, de, s) => {
                let (t, s) = (self.val(t).i(), self.val(s).i());
                N::I(i32::from(self.juego.busca(t, *de, s)))
            }
            E::BorraEstela(t, de, s) => {
                let (t, s) = (self.val(t).i(), self.val(s).i());
                self.juego.borra_estela(t, *de, s);
                CERO
            }
            E::BuscaEstela(t, de, s) => {
                let (t, s) = (self.val(t).i(), self.val(s).i());
                N::I(i32::from(self.juego.busca_estela(t, *de, s)))
            }
            E::Pose(c, del_dueno) => {
                let c = self.val(c).f();
                self.juego.pose(c, *del_dueno);
                CERO
            }
            E::HuesoEnPose(n, desde, a) => {
                let n = self.val(n).i();
                let p = desde.as_ref().map_or([0.0; 3], |s| self.vector(s));
                if let Some(v) = self.juego.hueso_en_pose(n, p) {
                    self.deja(a, v);
                }
                CERO
            }
            E::Ritmo => N::F(self.juego.ritmo()),
            E::Rastro(r) => {
                let (objeto, de, [a, b, luz], [tipo, corto, sub, vida], oscuro) = &**r;
                let r = NaceRastro {
                    objeto: *objeto,
                    de: *de,
                    puntas: [self.vector(a), self.vector(b)],
                    luz: self.vector(luz),
                    tipo: self.val(tipo).i(),
                    corto: self.val(corto).i() != 0,
                    sub: self.val(sub).i(),
                    vida: self.val(vida).i(),
                    oscuro: *oscuro,
                };
                self.juego.rastro(r);
                CERO
            }
            E::BorraRastros(de, sub) => {
                let sub = self.val(sub).i();
                self.juego.borra_rastros(*de, sub);
                CERO
            }
            E::BorraParticulas(t) => {
                let t = self.val(t).i();
                self.juego.borra_particulas(t);
                CERO
            }
            E::Accion(n, de) => {
                let n = self.val(n).i();
                self.juego.accion(n, *de);
                CERO
            }
            E::Estado(n, de) => N::I(i32::from(self.juego.estado(*n, *de))),
            E::Hacia(p) => {
                let [x, y, a, b] = &**p;
                let (x, y) = (self.val(x).f(), self.val(y).f());
                let (dx, dy) = (self.val(a).f() - x, self.val(b).f() - y);
                N::F(if dx.abs() < f32::EPSILON && dy.abs() < f32::EPSILON { 0.0 } else { dx.atan2(-dy).to_degrees().rem_euclid(360.0) })
            }
            E::Cerca(r) => {
                let (r, o) = (self.val(r).f(), GUIONES.de_objeto.pos);
                let lugar = [0, 1, 2].map(|k| self.lee(1, o + k));
                N::I(i32::from(self.juego.cerca(lugar, r)))
            }
            E::Alumbra(x, y, d) => {
                let (x, y) = (self.val(x).f(), self.val(y).f());
                let l = self.juego.alumbra(x, y);
                self.deja(d, l);
                CERO
            }
            E::ClavesDe(de, accion) => {
                let a = self.val(accion).i();
                N::I(self.juego.claves_de(*de, a) as i32)
            }
            E::Claves => {
                let a = self.lee(1, GUIONES.de_objeto.accion) as i32;
                N::I(self.juego.claves(a) as i32)
            }
            E::Anima(v) => {
                let (v, o) = (self.val(v).f(), GUIONES.de_objeto);
                let claves = self.juego.claves(self.lee(1, o.accion) as i32);
                // `PlayAnimation`: dice si sigue o ha dado la vuelta.
                if claves <= 1.0 {
                    return N::I(1);
                }
                let mut f = self.lee(1, o.fotograma) + v * self.juego.paso();
                if f <= 0.0 {
                    f += claves - 1.0;
                }
                let sigue = f < claves;
                self.pon(1, o.fotograma, if sigue { f } else { f % claves });
                N::I(i32::from(sigue))
            }
            E::Calca(c) => {
                let ([t, x, y, w, h, giro, alfa], luz, agua) = &**c;
                let c = Calca {
                    textura: self.val(t).i(),
                    lugar: [self.val(x).f(), self.val(y).f()],
                    lado: [self.val(w).f(), self.val(h).f()],
                    luz: self.vector(luz),
                    giro: self.val(giro).f(),
                    alfa: self.val(alfa).f(),
                    agua: *agua,
                };
                self.juego.calca(c);
                CERO
            }
            E::Aro(a) => {
                let ([t, abajo, arriba, alto, giro, luz, v], pos) = &**a;
                let a = Aro {
                    textura: self.val(t).i(),
                    pos: self.vector(pos),
                    abajo: self.val(abajo).f(),
                    arriba: self.val(arriba).f(),
                    alto: self.val(alto).f(),
                    giro: self.val(giro).f(),
                    luz_arriba: self.val(luz).f(),
                    v: self.val(v).f(),
                };
                self.juego.aro(a);
                CERO
            }
            E::Trozo(i) => match GUIONES.trozos.get(*i) {
                Some(Trozo::Valor(e)) => self.val(e),
                Some(Trozo::Paso(s)) => match self.corre(std::slice::from_ref(s)) {
                    Sigue::Vuelve(n) => n,
                    _ => CERO,
                },
                None => CERO,
            },
            E::Objeto(t, p, a) => {
                let (t, p, a) = (self.val(t).i(), self.vector(p), self.vector(a));
                self.juego.objeto(t, p, a);
                CERO
            }
        }
    }

    fn binaria(&mut self, op: Op, a: &E, b: &E) -> N {
        let a = self.val(a);
        match op {
            Op::Y if !a.si() => return N::I(0),
            Op::O if a.si() => return N::I(1),
            _ => {}
        }
        let b = self.val(b);
        let si = |v: bool| N::I(i32::from(v));
        if let (N::I(a), N::I(b)) = (a, b) {
            return match op {
                Op::Mas => N::I(a.wrapping_add(b)),
                Op::Menos => N::I(a.wrapping_sub(b)),
                Op::Por => N::I(a.wrapping_mul(b)),
                Op::Entre => N::I(a.checked_div(b).unwrap_or(0)),
                Op::Resto => N::I(a.checked_rem(b).unwrap_or(0)),
                Op::Igual => si(a == b),
                Op::Distinto => si(a != b),
                Op::Menor => si(a < b),
                Op::Mayor => si(a > b),
                Op::MenorIgual => si(a <= b),
                Op::MayorIgual => si(a >= b),
                Op::Y | Op::O => si(b != 0),
                Op::BitY => N::I(a & b),
                Op::BitO => N::I(a | b),
                Op::BitX => N::I(a ^ b),
                Op::Izq => N::I(a.wrapping_shl(b.cast_unsigned())),
                Op::Der => N::I(a.wrapping_shr(b.cast_unsigned())),
            };
        }
        let (x, y) = (a.f(), b.f());
        match op {
            Op::Mas => N::F(x + y),
            Op::Menos => N::F(x - y),
            Op::Por => N::F(x * y),
            Op::Entre => N::F(if y == 0.0 { 0.0 } else { x / y }),
            Op::Resto => N::F(if y == 0.0 { 0.0 } else { x % y }),
            Op::Igual => si(x == y),
            Op::Distinto => si(x != y),
            Op::Menor => si(x < y),
            Op::Mayor => si(x > y),
            Op::MenorIgual => si(x <= y),
            Op::MayorIgual => si(x >= y),
            Op::Y | Op::O => si(b.si()),
            Op::BitY => N::I(a.i() & b.i()),
            Op::BitO => N::I(a.i() | b.i()),
            Op::BitX => N::I(a.i() ^ b.i()),
            Op::Izq | Op::Der => N::I(0),
        }
    }

    fn mate(&mut self, f: Fun, a: &[E]) -> N {
        let mut v = [N::I(0); 3];
        for (d, e) in v.iter_mut().zip(a) {
            *d = self.val(e);
        }
        let [a, b, c] = v;
        let (x, y) = (a.f(), b.f());
        match f {
            Fun::Sin => N::F(x.sin()),
            Fun::Cos => N::F(x.cos()),
            Fun::Pow => N::F(x.powf(y)),
            Fun::Raiz => N::F(x.max(0.0).sqrt()),
            Fun::Abs => match a {
                N::I(i) => N::I(i.wrapping_abs()),
                N::F(f) => N::F(f.abs()),
            },
            Fun::Min => if x <= y { a } else { b },
            Fun::Max => if x >= y { a } else { b },
            Fun::Mod => N::F(if y == 0.0 { 0.0 } else { x % y }),
            Fun::Atan2 => N::F(x.atan2(y)),
            Fun::Azar => N::I(self.m.azar.entero()),
            Fun::Entre => N::F(x + (y - x) * self.m.azar.unidad()),
            Fun::EntreI => {
                let cuantos = (b.i() - a.i()).max(0) + 1;
                N::I(a.i() + self.m.azar.entero() % cuantos)
            }
            Fun::Unidad => N::F(self.m.azar.unidad()),
            Fun::Hipo => N::F(x.hypot(y)),
            Fun::Clamp => N::F(x.max(y).min(c.f())),
            Fun::Piso => N::F(x.floor()),
            Fun::Neg => match a {
                N::I(i) => N::I(i.wrapping_neg()),
                N::F(f) => N::F(-f),
            },
            Fun::No => N::I(i32::from(!a.si())),
            Fun::Int => N::I(a.i()),
            Fun::Flo => N::F(x),
        }
    }

    fn corre(&mut self, lista: &[S]) -> Sigue {
        for s in lista {
            let r = match s {
                S::E(e) => {
                    self.val(e);
                    Sigue::Si
                }
                S::Si(c, a, b) => {
                    let a = if self.val(c).si() { a } else { b };
                    self.corre(a)
                }
                S::Para(c, paso, cuerpo) => {
                    let mut fin = Sigue::Si;
                    for _ in 0..VUELTAS {
                        if !self.val(c).si() {
                            break;
                        }
                        match self.corre(cuerpo) {
                            Sigue::Salir => break,
                            Sigue::Vuelve(n) => {
                                fin = Sigue::Vuelve(n);
                                break;
                            }
                            _ => {}
                        }
                        self.corre(paso);
                    }
                    fin
                }
                S::Una(a) => match self.corre(a) {
                    Sigue::Salir => Sigue::Si,
                    r => r,
                },
                S::Segun(c, casos, cuerpo) => {
                    let c = self.val(c).i();
                    let desde = casos.iter().find(|(v, _)| *v == Some(c)).or_else(|| casos.iter().find(|(v, _)| v.is_none()));
                    match desde.and_then(|(_, i)| cuerpo.get(*i..)).map(|a| self.corre(a)) {
                        None | Some(Sigue::Salir) => Sigue::Si,
                        Some(r) => r,
                    }
                }
                S::Trozo(i) => match GUIONES.trozos.get(*i) {
                    Some(Trozo::Paso(s)) => self.corre(std::slice::from_ref(s)),
                    Some(Trozo::Valor(e)) => {
                        self.val(e);
                        Sigue::Si
                    }
                    None => Sigue::Si,
                },
                S::Salir => Sigue::Salir,
                S::Seguir => Sigue::Seguir,
                S::Vuelve(e) => Sigue::Vuelve(self.val(e)),
            };
            if !matches!(r, Sigue::Si) {
                return r;
            }
        }
        Sigue::Si
    }
}

/// Cuantos numeros ocupa un tramo de cola: cuatro esquinas.
pub const TRAMO: usize = 12;

/// `FollowTail` y `CreateTail`: mueve la ultima punta con la cabeza y, si toca, empuja la cola y deja una nueva.
fn cola(yo: &mut [f32], m: &[f32; 12], deja: bool, siempre: bool, eje: usize, doble: bool) {
    let c = GUIONES.de_estela;
    let lee = |yo: &[f32], i: usize| yo.get(i).copied().unwrap_or(0.0);
    if !siempre && let Some(d) = yo.get(c.tope_base).copied().zip(yo.get_mut(c.tope)) {
        *d.1 = d.0;
    }
    let punta = |yo: &mut [f32]| {
        let (medio, pos) = (lee(yo, c.escala) * 0.5, [0, 1, 2].map(|k| lee(yo, c.pos + k)));
        let mut lados = [[0.0; 3]; 4];
        for (k, (lado, signo)) in lados.iter_mut().zip([-medio, medio, -medio, medio]).enumerate() {
            if let Some(l) = lado.get_mut(if k < 2 { 0 } else { eje }) {
                *l = signo;
            }
        }
        for (k, lado) in lados.into_iter().enumerate() {
            let p = rotar(lado, m);
            for (j, (p, q)) in p.into_iter().zip(pos).enumerate() {
                if let Some(d) = yo.get_mut(c.cola + k * 3 + j) {
                    *d = p + q;
                }
            }
        }
    };
    if !deja && lee(yo, c.tramos) != 0.0 {
        punta(yo);
        return;
    }
    for vuelta in 0..if doble { 2 } else { 1 } {
        let tramos = (lee(yo, c.tramos) + 1.0).min(lee(yo, c.tope) - 1.0);
        if let Some(d) = yo.get_mut(c.tramos) {
            *d = tramos;
        }
        let n = tramos.max(0.0) as usize * TRAMO;
        if c.cola + n + TRAMO <= yo.len() {
            yo.copy_within(c.cola..c.cola + n, c.cola + TRAMO);
        }
        punta(yo);
        // La primera de las dos se queda a medio camino.
        if doble && vuelta == 0 && tramos > 1.0 {
            for k in 0..TRAMO {
                let medio = (lee(yo, c.cola + k) + lee(yo, c.cola + TRAMO + k)) / 2.0;
                if let Some(d) = yo.get_mut(c.cola + k) {
                    *d = medio;
                }
            }
        }
    }
}

fn largo([x, y, z]: [f32; 3]) -> f32 {
    (x * x + y * y + z * z).sqrt()
}

impl Guion {
    fn leer(v: &Value) -> Option<Self> {
        let a = v.as_array()?;
        let texto = v.to_string();
        let lleva = |n: &str| texto.contains(&format!("[\"{n}\""));
        Some(Self { tope: usize::try_from(a.first()?.as_u64()?).ok()?, cuerpo: sentencias(a.get(1)?)?, con_huesos: lleva("hueso"), suelta: ["mancha", "part", "sprite", "luz", "junta", "efecto"].iter().any(|n| lleva(n)) })
    }

    /// Ejecuta el programa. `entrada` son sus primeras variables.
    pub fn correr<J: Juego>(&self, juego: &mut J, m: &mut Memoria, yo: &mut [f32], dueno: Option<&mut [f32]>, entrada: &[f32]) {
        m.local.clear();
        m.local.extend(entrada);
        m.local.resize(self.tope.max(entrada.len()), 0.0);
        Maquina { m, yo, dueno, juego }.corre(&self.cuerpo);
    }
}

// --- Las tablas ------------------------------------------------------------------------------------------------------

/// Las clases que el dibujo trata de otra manera.
#[derive(Deserialize, Debug, Default, Clone, Copy)]
pub struct Tipos {
    pub rayo: i32,
    pub rayo_alto: i32,
    pub fuerza: i32,
    pub llamarada: i32,
    pub gota: i32,
    pub chispa: i32,
    pub cinta: i32,
    pub energia: i32,
    pub resplandor: i32,
    pub cifras: i32,
    pub jugador: i32,
    /// Desde aqui van los modelos de los objetos, 512 por grupo.
    pub objeto: i32,
    /// Lo que se ve al invocar una criatura.
    pub circulo: i32,
    pub invocacion: i32,
    /// El emblema que llevan sobre la cabeza los maestros del juego.
    pub insignia: i32,
    /// El arma de fuego que va en la mano de quien la lanza.
    pub empunado: i32,
    /// Las imagenes de los rastros de las armas: la primera de una fila, la ancha y la de lava.
    pub rastro: i32,
    pub rastro_ancho: i32,
    pub lava: i32,
    /// La onda y el golpe de las sombras del Lado Oscuro.
    pub onda: i32,
    pub impacto: i32,
    /// La cadena de rayos de la invocadora.
    pub cadena: i32,
    /// El circulo de quien acaba de llegar.
    pub llegada: i32,
    /// Lo que suelta el cuervo oscuro: sus proyectiles, sus chispas, el aire que corta y su golpe.
    pub espiritu: i32,
    pub centella: i32,
    pub viento: i32,
    pub golpe_oscuro: i32,
    /// El brillo de lo que hay en el suelo.
    pub destello: i32,
    /// Lo que flota y lo que gira bajo el personaje elegido, antes de entrar.
    pub elegido: i32,
    pub aurora: i32,
}

#[derive(Deserialize)]
struct Crudos {
    tipos: Tipos,
    campos: HashMap<String, HashMap<String, usize>>,
    tamano: HashMap<String, usize>,
    globales: HashMap<String, usize>,
    iniciales: Vec<f32>,
    texturas: HashMap<i32, String>,
    particulas: HashMap<i32, [Option<usize>; 3]>,
    estelas: HashMap<i32, [Option<usize>; 2]>,
    mapas: HashMap<u16, HashMap<i32, [Option<usize>; 3]>>,
    clima: HashMap<u16, [Option<usize>; 2]>,
    velos: HashMap<u16, usize>,
    propias: HashMap<u16, HashMap<i32, String>>,
    monstruos: HashMap<u16, HashMap<u16, usize>>,
    dibujos: HashMap<u16, HashMap<u8, usize>>,
    puestos: HashMap<u16, usize>,
    efectos: HashMap<i32, [Option<usize>; 4]>,
    modelos: HashMap<i32, String>,
    especies: HashMap<u16, i32>,
    aparecen: HashMap<u16, [Option<usize>; 2]>,
    habilidades: HashMap<u16, [Option<usize>; 4]>,
    luchador: HashMap<u16, [Option<usize>; 3]>,
    velocidades: Option<usize>,
    /// Lo que hace un jugador en cada fotograma.
    jugador: Option<usize>,
    /// Lo que se ve al ponerse una mejora y al quitarse.
    mejoras: HashMap<u8, [Option<usize>; 2]>,
    /// Lo que suelta cada prenda puesta y lo que brilla en la mano.
    prendas: HashMap<i32, [Option<usize>; 2]>,
    /// El modelo de cada montura y lo que hace en cada fotograma, por su archivo.
    monturas: HashMap<String, (i32, usize)>,
    /// El modelo de cada adorno de la ropa de nivel 15.
    adornos: HashMap<String, i32>,
    clases: HashMap<u8, u8>,
    trozos: Vec<Value>,
    programas: Vec<Value>,
}

/// Donde guarda sus cosas una particula.
#[derive(Debug, Default, Clone, Copy)]
pub struct CamposParticula {
    pub vive: usize,
    pub tipo: usize,
    pub textura: usize,
    pub sub: usize,
    pub escala: usize,
    pub pos: usize,
    pub angulo: usize,
    pub luz: usize,
    pub alfa: usize,
    pub vida: usize,
    pub se_mueve: usize,
    pub inicio: usize,
    pub fuerza: usize,
}

/// Donde guarda las suyas una estela.
#[derive(Debug, Default, Clone, Copy)]
pub struct CamposEstela {
    pub vive: usize,
    pub tipo: usize,
    pub textura: usize,
    pub sub: usize,
    pub mezcla: usize,
    pub caras: usize,
    pub escala: usize,
    pub pos: usize,
    pub luz: usize,
    pub vida: usize,
    pub repite: usize,
    pub al_reves: usize,
    pub clave: usize,
    pub tramos: usize,
    pub tope: usize,
    pub tope_base: usize,
    pub cola: usize,
}

/// Donde guarda las suyas un objeto.
#[derive(Debug, Default, Clone, Copy)]
pub struct CamposObjeto {
    pub vive: usize,
    pub sub: usize,
    pub se_ve: usize,
    pub tipo: usize,
    pub malla_oculta: usize,
    /// Lo que lleva cargado el Nova.
    pub carga: usize,
    /// A quien apunta: menos de cero, a nadie.
    pub apunta: usize,
    pub vida: usize,
    pub escala: usize,
    pub brillo: usize,
    /// Cuanto se desplaza la textura que corre.
    pub mueve: [usize; 2],
    pub fotograma: usize,
    pub alfa: usize,
    pub velocidad: usize,
    pub luz: usize,
    pub pos: usize,
    pub angulo: usize,
    pub mezcla: usize,
    pub accion: usize,
    /// El ojo izquierdo: de ahi cuelgan algunas estelas.
    pub ojo: usize,
}

/// Donde guarda lo de su ataque quien lanza una habilidad.
#[derive(Debug, Default, Clone, Copy)]
pub struct CamposPersona {
    /// Los fotogramas que lleva el ataque.
    pub ataque: usize,
    pub ultimo: usize,
    pub exito: usize,
    pub blanco: usize,
    /// La casilla a la que apunta.
    pub casilla: [usize; 2],
    pub destino: usize,
    pub monstruo: usize,
    pub clase: usize,
    pub segura: usize,
    pub a_si_mismo: usize,
    pub arma: usize,
    pub hueso_arma: usize,
    pub nivel_arma: usize,
    pub montura: usize,
    /// Los danos que ha recibido el blanco.
    pub herido: usize,
    /// Los golpes que lleva dados: los gestos se alternan.
    pub golpes: usize,
    pub alas: usize,
    pub dos_manos: usize,
    pub arco: usize,
    pub ballesta: usize,
    /// Lo que lleva puesto, de la cabeza a los pies: el casco es el segundo.
    pub ropa: usize,
    pub nivel_ropa: usize,
    /// Si lleva un conjunto entero de +9 o mas, de que nivel y de que color brilla.
    pub completo: usize,
    pub nivel_conjunto: usize,
    pub color_conjunto: usize,
    /// La ultima habilidad que lanzo.
    pub lanzada: usize,
    /// Un numero suyo, de 0 a 255, para que no hagan todos lo mismo a la vez.
    pub turno: usize,
    /// La mano de la que se pregunta, y su fama.
    pub mano: usize,
    pub fama: usize,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Globales {
    pub reloj: usize,
    pub paso: usize,
    pub suelo: usize,
    pub tiempo: usize,
    pub camara: usize,
    pub mundo: usize,
    pub lluvia: usize,
    pub lluvia_meta: usize,
    pub lluvia_rapidez: usize,
    pub lluvia_angulo: usize,
    pub lluvia_lugar: usize,
    pub pulso: usize,
    /// La luz del modelo que se dibuja y su malla que corre.
    pub luz_cuerpo: usize,
    pub corre: usize,
    /// Si en este fotograma las estelas dejan un tramo nuevo.
    pub deja_cola: usize,
    /// Si el modelo que se dibuja recibe la luz segun hacia donde mira.
    pub sombreada: usize,
    /// Un efecto pide dar otro paso.
    pub otra: usize,
    pub terremoto: usize,
    /// Lo rapido que ataca y que hace magia el heroe, y lo que avanza cada gesto de un jugador en un fotograma.
    pub ataque: usize,
    pub magia: usize,
    pub gestos: usize,
    /// Si en este fotograma toca uno de los de antes, que iban a 25 por segundo.
    pub tic: usize,
    /// Cuantos fotogramas pasan hasta el golpe.
    pub limite: usize,
}

/// Lo que nace, lo que se mueve y como se pinta.
#[derive(Default)]
pub struct Guiones {
    pub tipos: Tipos,
    pub de_particula: CamposParticula,
    pub de_objeto: CamposObjeto,
    pub de_estela: CamposEstela,
    pub de_persona: CamposPersona,
    pub globales: Globales,
    pub tamano_particula: usize,
    pub tamano_objeto: usize,
    pub tamano_estela: usize,
    pub tamano_persona: usize,
    pub iniciales: Vec<f32>,
    texturas: HashMap<i32, String>,
    particulas: HashMap<i32, [Option<usize>; 3]>,
    estelas: HashMap<i32, [Option<usize>; 2]>,
    mapas: HashMap<u16, HashMap<i32, [Option<usize>; 3]>>,
    clima: HashMap<u16, [Option<usize>; 2]>,
    velos: HashMap<u16, usize>,
    /// Las que cambia cada mapa.
    propias: HashMap<u16, HashMap<i32, String>>,
    monstruos: HashMap<u16, HashMap<u16, usize>>,
    dibujos: HashMap<u16, HashMap<u8, usize>>,
    /// Los objetos que el original anade a un mapa por su cuenta.
    puestos: HashMap<u16, usize>,
    efectos: HashMap<i32, [Option<usize>; 4]>,
    /// El archivo de cada modelo que no es de un mapa.
    modelos: HashMap<i32, String>,
    /// El tipo de cada monstruo por su numero.
    especies: HashMap<u16, i32>,
    /// Lo que cuelga de un monstruo desde que aparece.
    aparecen: HashMap<u16, [Option<usize>; 2]>,
    habilidades: HashMap<u16, [Option<usize>; 4]>,
    luchador: HashMap<u16, [Option<usize>; 3]>,
    velocidades: Option<usize>,
    /// Lo que hace un jugador en cada fotograma.
    jugador: Option<usize>,
    /// Lo que se ve al ponerse una mejora y al quitarse.
    mejoras: HashMap<u8, [Option<usize>; 2]>,
    /// Lo que suelta cada prenda puesta y lo que brilla en la mano.
    prendas: HashMap<i32, [Option<usize>; 2]>,
    /// El modelo de cada montura y lo que hace en cada fotograma, por su archivo.
    monturas: HashMap<String, (i32, usize)>,
    /// El modelo de cada adorno de la ropa de nivel 15.
    adornos: HashMap<String, i32>,
    /// La clase del cliente de cada una del servidor.
    clases: HashMap<u8, u8>,
    trozos: Vec<Trozo>,
    programas: Vec<Guion>,
    /// Programas que no se entendieron: una prueba comprueba que es cero.
    pub rotos: usize,
}

static GUIONES: LazyLock<Guiones> = LazyLock::new(|| {
    let Ok(c) = serde_json::from_str::<Crudos>(include_str!("../reglas/efectos.json")) else { return Guiones::default() };
    let campo = |que: &str, n: &str| c.campos.get(que).and_then(|t| t.get(n)).copied().unwrap_or(usize::MAX / 2);
    let (p, o, t, q) = (|n: &str| campo("particula", n), |n: &str| campo("objeto", n), |n: &str| campo("estela", n), |n: &str| campo("persona", n));
    let g = |n: &str| c.globales.get(n).copied().unwrap_or(usize::MAX / 2);
    let leidos: Vec<_> = c.programas.iter().map(Guion::leer).collect();
    // Lo que da un valor es `llama`; lo demas son pasos.
    let uno = |v: &Value| if v.get(0).and_then(Value::as_str) == Some("llama") { expresion(v).map(Trozo::Valor) } else { sentencia(v).map(Trozo::Paso) };
    let trozos: Vec<_> = c.trozos.iter().map(uno).collect();
    Guiones {
        tipos: c.tipos,
        de_particula: CamposParticula {
            vive: p("Live"),
            tipo: p("Type"),
            textura: p("TexType"),
            sub: p("SubType"),
            escala: p("Scale"),
            pos: p("Position"),
            angulo: p("Angle"),
            luz: p("Light"),
            alfa: p("Alpha"),
            vida: p("LifeTime"),
            se_mueve: p("bEnableMove"),
            inicio: p("StartPosition"),
            fuerza: p("TurningForce"),
        },
        de_objeto: CamposObjeto {
            vive: o("Live"),
            sub: o("SubType"),
            se_ve: o("Visible"),
            tipo: o("Type"),
            malla_oculta: o("HiddenMesh"),
            carga: o("m_bySkillCount"),
            apunta: o("m_sTargetIndex"),
            vida: o("LifeTime"),
            escala: o("Scale"),
            brillo: o("BlendMeshLight"),
            mueve: [o("BlendMeshTexCoordU"), o("BlendMeshTexCoordV")],
            fotograma: o("AnimationFrame"),
            alfa: o("Alpha"),
            velocidad: o("Velocity"),
            luz: o("Light"),
            pos: o("Position"),
            angulo: o("Angle"),
            mezcla: o("BlendMesh"),
            accion: o("CurrentAction"),
            ojo: o("EyeLeft"),
        },
        de_estela: CamposEstela {
            vive: t("Live"),
            tipo: t("Type"),
            textura: t("TexType"),
            sub: t("SubType"),
            mezcla: t("RenderType"),
            caras: t("RenderFace"),
            escala: t("Scale"),
            pos: t("Position"),
            luz: t("Light"),
            vida: t("LifeTime"),
            repite: t("bTileMapping"),
            al_reves: t("m_byReverseUV"),
            clave: t("PKKey"),
            tramos: t("NumTails"),
            tope: t("MaxTails"),
            tope_base: t("ReferenceMaxTails"),
            cola: t("Tails"),
        },
        de_persona: CamposPersona {
            ataque: q("AttackTime"),
            ultimo: q("LastAttackEffectTime"),
            exito: q("SkillSuccess"),
            blanco: q("TargetCharacter"),
            casilla: [q("SkillX"), q("SkillY")],
            destino: q("TargetPosition"),
            monstruo: q("MonsterIndex"),
            clase: q("Class"),
            segura: q("SafeZone"),
            a_si_mismo: q("ASiMismo"),
            arma: q("WeaponType"),
            hueso_arma: q("WeaponLinkBone"),
            nivel_arma: q("WeaponLevel"),
            montura: q("HelperType"),
            herido: q("Herido"),
            golpes: q("SwordCount"),
            alas: q("WingType"),
            dos_manos: q("DosManos"),
            arco: q("Arco"),
            ballesta: q("Ballesta"),
            ropa: q("PrendaType"),
            nivel_ropa: q("PrendaLevel"),
            completo: q("Completo"),
            nivel_conjunto: q("EquipmentLevelSet"),
            color_conjunto: q("ColorConjunto"),
            lanzada: q("CastEffectSkill"),
            turno: q("Turno"),
            mano: q("Mano"),
            fama: q("PK"),
        },
        globales: Globales {
            reloj: g("WorldTime"),
            paso: g("FPS_ANIMATION_FACTOR"),
            suelo: g("HeroTile"),
            tiempo: g("weather"),
            camara: g("Camara"),
            mundo: g("Mundo"),
            lluvia: g("RainCurrent"),
            lluvia_meta: g("RainTarget"),
            lluvia_rapidez: g("RainSpeed"),
            lluvia_angulo: g("RainAngle"),
            lluvia_lugar: g("RainPosition"),
            pulso: g("Time_Effect"),
            luz_cuerpo: g("BodyLight"),
            corre: g("StreamMesh"),
            deja_cola: g("s_layTails"),
            sombreada: g("LightEnable"),
            otra: g("Otra"),
            terremoto: g("EarthQuake"),
            limite: g("g_iLimitAttackTime"),
            ataque: g("HeroAttackSpeed"),
            magia: g("HeroMagicSpeed"),
            gestos: g("PlaySpeed"),
            tic: g("Tic"),
        },
        tamano_particula: c.tamano.get("particula").copied().unwrap_or(0),
        tamano_objeto: c.tamano.get("objeto").copied().unwrap_or(0),
        tamano_persona: c.tamano.get("persona").copied().unwrap_or(0),
        tamano_estela: c.tamano.get("estela").copied().unwrap_or(0),
        rotos: leidos.iter().filter(|l| l.is_none()).count() + trozos.iter().filter(|l| l.is_none()).count(),
        trozos: trozos.into_iter().map(|t| t.unwrap_or(Trozo::Paso(S::Seguir))).collect(),
        programas: leidos.into_iter().map(|l| l.unwrap_or(Guion { tope: 0, cuerpo: vec![], con_huesos: false, suelta: false })).collect(),
        iniciales: c.iniciales,
        texturas: c.texturas,
        particulas: c.particulas,
        estelas: c.estelas,
        mapas: c.mapas,
        clima: c.clima,
        velos: c.velos,
        propias: c.propias,
        monstruos: c.monstruos,
        dibujos: c.dibujos,
        puestos: c.puestos,
        efectos: c.efectos,
        modelos: c.modelos,
        especies: c.especies,
        aparecen: c.aparecen,
        habilidades: c.habilidades,
        luchador: c.luchador,
        velocidades: c.velocidades,
        jugador: c.jugador,
        mejoras: c.mejoras,
        prendas: c.prendas,
        adornos: c.adornos,
        monturas: c.monturas,
        clases: c.clases,
    }
});

pub fn guiones() -> &'static Guiones {
    &GUIONES
}

impl Guiones {
    fn programa(&self, i: Option<usize>) -> Option<&Guion> {
        self.programas.get(i?)
    }

    /// Como nace, se mueve y se pinta una clase de particula.
    pub fn particula(&self, tipo: i32) -> [Option<&Guion>; 3] {
        self.particulas.get(&tipo).map_or([None; 3], |p| p.map(|i| self.programa(i)))
    }

    /// Como nace y se mueve una clase de estela.
    pub fn estela(&self, tipo: i32) -> Option<[Option<&Guion>; 2]> {
        self.estelas.get(&tipo).map(|p| p.map(|i| self.programa(i)))
    }

    /// Lo que hace en cada fotograma un objeto de un mapa, lo que suelta cuando se ve y como empieza.
    pub fn objeto(&self, mundo: u16, tipo: impl Into<i32>) -> Option<[Option<&Guion>; 3]> {
        self.mapas.get(&mundo)?.get(&tipo.into()).map(|p| p.map(|i| self.programa(i)))
    }

    /// Como nace un efecto con modelo propio, como se mueve, lo que suelta mientras se ve y como se pinta.
    pub fn efecto(&self, tipo: i32) -> Option<[Option<&Guion>; 4]> {
        self.efectos.get(&tipo).map(|p| p.map(|i| self.programa(i)))
    }

    /// La clase de un jugador, como la cuenta el cliente.
    pub fn clase(&self, del_servidor: u8) -> u8 {
        self.clases.get(&del_servidor).copied().unwrap_or(0)
    }

    /// Las del luchador: su gesto, lo que crea al lanzarla y lo que hace uno mismo cuando el servidor contesta.
    pub fn luchador(&self, numero: u16) -> Option<[Option<&Guion>; 3]> {
        self.luchador.get(&numero).map(|p| p.map(|i| self.programa(i)))
    }

    /// Una habilidad: al llegar con un blanco, al llegar sin el, mientras dura y cuando da el golpe.
    pub fn habilidad(&self, numero: u16) -> Option<[Option<&Guion>; 4]> {
        self.habilidades.get(&numero).map(|p| p.map(|i| self.programa(i)))
    }

    pub fn jugador(&self) -> Option<&Guion> {
        self.programa(self.jugador)
    }

    /// Lo que suelta una prenda puesta, y lo que brilla si se lleva en la mano. El que la lleva lo ejecuta y ella es su dueno.
    pub fn prenda(&self, tipo: i32) -> [Option<&Guion>; 2] {
        self.prendas.get(&tipo).map_or([None; 2], |p| p.map(|i| self.programa(i)))
    }

    /// Una montura, por su archivo: su modelo y lo que hace. Su dueno es el jinete.
    pub fn montura(&self, archivo: &str) -> Option<(i32, &Guion)> {
        let (t, p) = *self.monturas.get(archivo)?;
        Some((t, self.programa(Some(p))?))
    }

    pub fn adorno(&self, archivo: &str) -> Option<i32> {
        self.adornos.get(archivo).copied()
    }

    /// Lo que se ve al ponerse una mejora o un mal, y al quitarse.
    pub fn mejora(&self, numero: u8) -> [Option<&Guion>; 2] {
        self.mejoras.get(&numero).map_or([None; 2], |p| p.map(|i| self.programa(i)))
    }

    pub fn modelo(&self, tipo: i32) -> Option<&str> {
        self.modelos.get(&tipo).map(String::as_str)
    }

    /// El tipo de un monstruo, o el de los jugadores.
    pub fn especie(&self, numero: Option<u16>) -> i32 {
        numero.and_then(|n| self.especies.get(&n)).copied().unwrap_or(self.tipos.jugador)
    }

    /// Lo que se cuelga de un monstruo al aparecer, y lo que se ve si nace entonces.
    pub fn aparece(&self, numero: u16) -> [Option<&Guion>; 2] {
        self.aparecen.get(&numero).map_or([None; 2], |p| p.map(|i| self.programa(i)))
    }

    /// Coloca los objetos que no estan en el archivo de un mapa.
    pub fn puestos(&self, mundo: u16) -> Option<&Guion> {
        self.programa(self.puestos.get(&mundo).copied())
    }

    /// Si un objeto solo marca el lugar de un efecto: sus programas esconden el modelo (`HiddenMesh = -2`).
    pub fn se_esconde(&self, mundo: u16, tipo: u8) -> bool {
        struct Nadie;
        impl Juego for Nadie {
            fn paso(&self) -> f32 {
                1.0
            }
        }
        let Some([mover, ver, crear]) = self.objeto(mundo, tipo) else { return false };
        let (o, mut m, mut yo) = (self.de_objeto, self.memoria(), self.objeto_nuevo());
        for p in [crear, mover, ver].into_iter().flatten() {
            p.correr(&mut Nadie, &mut m, &mut yo, None, &[]);
        }
        yo.get(o.malla_oculta) == Some(&-2.0)
    }

    /// Como nace y se mueve cada hoja, copo o gota de un mapa.
    pub fn clima(&self, mundo: u16) -> Option<[Option<&Guion>; 2]> {
        self.clima.get(&mundo).map(|p| p.map(|i| self.programa(i)))
    }

    /// Lo que suelta un monstruo en cada fotograma; algunos cambian segun el mapa.
    pub fn monstruo(&self, mundo: u16, numero: u16) -> Option<&Guion> {
        let suyos = self.monstruos.get(&numero)?;
        self.programa(suyos.get(&mundo).or_else(|| suyos.get(&255)).copied())
    }

    /// Como se dibuja un objeto que no se dibuja sin mas.
    pub fn dibujo(&self, mundo: u16, tipo: u8) -> Option<&Guion> {
        self.programa(self.dibujos.get(&mundo)?.get(&tipo).copied())
    }

    /// Lo que se pinta delante de todo un mapa.
    pub fn velo(&self, mundo: u16) -> Option<&Guion> {
        self.programa(self.velos.get(&mundo).copied())
    }

    /// El archivo de una textura en un mapa, y si es solo suya. `*` es el numero de su carpeta.
    pub fn textura(&self, mundo: u16, tipo: i32) -> Option<(&str, bool)> {
        let suya = self.propias.get(&mundo).and_then(|t| t.get(&tipo));
        suya.map(|t| (t.as_str(), true)).or_else(|| self.texturas.get(&tipo).map(|t| (t.as_str(), t.contains('*'))))
    }

    /// La memoria de un objeto recien creado (`CreateObject`).
    pub fn objeto_nuevo(&self) -> Vec<f32> {
        let (o, mut yo) = (self.de_objeto, vec![0.0; self.tamano_objeto]);
        for (i, v) in [(o.vive, 1.0), (o.se_ve, 1.0), (o.alfa, 1.0), (o.escala, 1.0), (o.velocidad, 0.16), (o.malla_oculta, -1.0), (o.mezcla, -1.0), (o.brillo, 1.0)] {
            if let Some(d) = yo.get_mut(i) {
                *d = v;
            }
        }
        yo
    }

    pub fn memoria(&self) -> Memoria {
        struct Nadie;
        impl Juego for Nadie {
            fn paso(&self) -> f32 {
                1.0
            }
        }
        let mut m = Memoria { globales: self.iniciales.clone(), heroe: vec![0.0; self.tamano_objeto], ..Memoria::default() };
        // Lo que dura cada gesto.
        if let Some(p) = self.programa(self.velocidades) {
            p.correr(&mut Nadie, &mut m, &mut [], None, &[]);
        }
        m
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::indexing_slicing, clippy::float_cmp)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Prueba {
        nacen: Vec<Nace>,
        luces: usize,
        dibujos: Vec<Dibujo>,
    }

    impl Juego for Prueba {
        fn paso(&self) -> f32 {
            1.0
        }
        fn particula(&mut self, p: Nace) {
            self.nacen.push(p);
        }
        fn luz(&mut self, _: f32, _: f32, _: [f32; 3], _: i32) {
            self.luces += 1;
        }
        fn dibujo(&mut self, d: Dibujo) {
            self.dibujos.push(d);
        }
    }

    #[test]
    fn todos_los_programas_se_entienden() {
        let g = guiones();
        assert_eq!(g.rotos, 0);
        assert!(g.programas.len() > 500 && g.mapas.len() > 60 && g.texturas.len() > 200);
        assert!(g.iniciales.len() > g.globales.camara + 2 && g.tamano_objeto > g.de_objeto.angulo + 2);
    }

    /// El objeto 113 de Karutan es una hoguera: da luz y suelta una llama por fotograma, que nace, se mueve y se pinta.
    #[test]
    fn la_hoguera_de_karutan_arde() {
        let g = guiones();
        let [mover, ver, _] = g.objeto(80, 113).expect("tiene programa");
        let (mut m, mut juego) = (g.memoria(), Prueba::default());
        let mut yo = vec![0.0; g.tamano_objeto];
        yo[g.de_objeto.escala] = 1.0;
        yo[g.de_objeto.alfa] = 1.0;
        for _ in 0..50 {
            mover.expect("se mueve").correr(&mut juego, &mut m, &mut yo, None, &[]);
            ver.expect("se ve").correr(&mut juego, &mut m, &mut yo, None, &[]);
        }
        assert_eq!(juego.luces, 50);
        assert_eq!(juego.nacen.len(), 50);
        let n = juego.nacen[0];
        let [crear, mover, pintar] = g.particula(n.tipo).map(|p| p.expect("la llama tiene programa"));
        let c = g.de_particula;
        let mut p = vec![0.0; g.tamano_particula];
        let [x, y, z] = n.pos;
        crear.correr(&mut juego, &mut m, &mut p, None, &[x, y, z, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, n.sub as f32, n.escala, 0.0]);
        assert!(p[c.vida] > 2.0, "vida {}", p[c.vida]);
        assert_eq!(p[c.vive], 1.0);
        let mut vueltas = 0;
        while p[c.vive] != 0.0 && vueltas < 500 {
            m.globales[g.globales.paso] = 1.0;
            mover.correr(&mut juego, &mut m, &mut p, None, &[]);
            pintar.correr(&mut juego, &mut m, &mut p, None, &[0.0, 64.0, 64.0]);
            vueltas += 1;
        }
        assert!((5..500).contains(&vueltas), "{vueltas}");
        assert_eq!(juego.dibujos.len(), vueltas);
    }

    /// Ningun programa de ningun mapa se queda en un bucle ni da numeros imposibles.
    #[test]
    fn todos_los_objetos_se_ejecutan() {
        let g = guiones();
        let (mut m, mut juego) = (g.memoria(), Prueba::default());
        m.globales[g.globales.paso] = 1.0;
        for programas in g.mapas.values() {
            for p in programas.values().flatten().filter_map(|i| g.programa(*i)) {
                let mut yo = vec![0.0; g.tamano_objeto];
                yo[g.de_objeto.escala] = 1.0;
                yo[g.de_objeto.alfa] = 1.0;
                for _ in 0..10 {
                    p.correr(&mut juego, &mut m, &mut yo, None, &[]);
                }
            }
        }
        let nacidas: Vec<_> = juego.nacen.iter().map(|n| n.tipo).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        assert!(juego.nacen.len() > 1000);
        for t in nacidas {
            assert!(g.texturas.contains_key(&t), "falta la textura {t}");
            assert!(g.particulas.contains_key(&t), "falta la particula {t}");
        }
    }

    /// Todos los efectos con modelo propio nacen, se mueven y se pintan sin dar numeros imposibles.
    #[test]
    fn todos_los_efectos_se_ejecutan() {
        let g = guiones();
        let (mut m, mut juego) = (g.memoria(), Prueba::default());
        m.globales[g.globales.paso] = 1.0;
        let o = g.de_objeto;
        assert!(g.efectos.len() > 450 && g.modelos.len() > 300);
        let (mut mueren, mut duenos) = (0, g.objeto_nuevo());
        for t in g.efectos.keys() {
            let [crear, mover, ver, pintar] = g.efecto(*t).expect("esta");
            for sub in 0..4 {
                let mut yo = vec![0.0; g.tamano_objeto];
                yo[o.vive] = 1.0;
                yo[o.tipo] = *t as f32;
                let n = NaceEfecto { tipo: *t, sub, pos: [100.0; 3], angulo: [0.0; 3], luz: [1.0; 3], escala: 0.0, de: De::Yo, clave: -1.0, indice: 0, clase: 0, blanco: -1 };
                crear.expect("nace").correr(&mut juego, &mut m, &mut yo, Some(&mut duenos), &n.entrada());
                for _ in 0..300 {
                    for p in [mover, ver, pintar].into_iter().flatten() {
                        p.correr(&mut juego, &mut m, &mut yo, Some(&mut duenos), &[0.0]);
                    }
                    if yo[o.vive] == 0.0 {
                        mueren += 1;
                        break;
                    }
                }
                assert!(yo.iter().all(|v| !v.is_nan()), "efecto {t} variante {sub}");
            }
        }
        assert!(mueren > g.efectos.len() * 3, "{mueren}");
    }
}
