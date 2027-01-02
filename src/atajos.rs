//! Las teclas rapidas del jugador: las habilidades de 1 a 0 y lo que se bebe con Q, W, E y R. Las guarda el servidor.

use crate::{
    actores::Catalogos,
    bolsa::{Almacen, Bolsa, Hueco, PUESTOS, objeto_en},
    charla::{MisHabilidades, Saberes, lanzables},
    guion::{Orden, decir},
    mundo::{Fase, Recibido, Red},
    pantallas::Suceso,
};
use bevy::{picking::hover::HoverMap, prelude::*};
use mu_red::{Objeto, paquetes::{envio, juego}};

/// Lo que ocupan todas las opciones en el mensaje: las habilidades, las opciones y las pociones.
const TAMANO: usize = 30;
/// El sitio del objeto de cada tecla y el de su nivel.
const POCIONES: [(usize, usize); 4] = [(21, 26), (22, 27), (23, 28), (25, 29)];
const TECLAS: [KeyCode; 4] = [KeyCode::KeyQ, KeyCode::KeyW, KeyCode::KeyE, KeyCode::KeyR];
/// Las del original van de 1 a 9 y acaban en 0.
const NUMEROS: [KeyCode; 10] = [
    KeyCode::Digit0,
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

#[derive(Resource, Default)]
pub struct Atajos {
    /// La habilidad de cada numero.
    pub habilidades: [Option<u16>; 10],
    /// El numero en el grupo de las pociones y el nivel de lo que se bebe con cada tecla.
    pub pociones: [Option<(u16, u8)>; 4],
    /// La barra ensena las teclas de 6 a 0.
    pub arriba: bool,
    /// Lo que mando el servidor, con las opciones que aqui no se tocan.
    todo: Vec<u8>,
}

/// Lo que se puede poner en Q, W, E y R.
fn se_bebe(grupo: u8, numero: u16) -> bool {
    grupo == 14 && matches!(numero, 0..=10 | 35..=40 | 46..=50 | 70 | 71 | 78..=82 | 85..=87 | 94 | 133)
}

impl Atajos {
    fn leer(&mut self, b: &[u8]) {
        for (i, h) in self.habilidades.iter_mut().enumerate() {
            let n = b.get(i * 2..i * 2 + 2).and_then(|b| b.try_into().ok()).map_or(0, u16::from_be_bytes);
            *h = (n != 0 && n != u16::MAX).then_some(n);
        }
        for (p, (objeto, nivel)) in self.pociones.iter_mut().zip(POCIONES) {
            let n = b.get(objeto).copied().unwrap_or_default();
            *p = se_bebe(14, n.into()).then_some((n.into(), b.get(nivel).copied().unwrap_or_default()));
        }
        self.todo = b.to_vec();
    }

    fn escribir(&self) -> Vec<u8> {
        let mut b = self.todo.clone();
        b.resize(TAMANO, 0);
        for (trozo, h) in b.chunks_exact_mut(2).zip(self.habilidades) {
            trozo.copy_from_slice(&h.unwrap_or(u16::MAX).to_be_bytes());
        }
        for (p, (objeto, nivel)) in self.pociones.iter().zip(POCIONES) {
            let (n, v) = p.map_or((u8::MAX, 0), |(n, v)| (n.to_le_bytes()[0], v));
            for (en, v) in [(objeto, n), (nivel, v)] {
                if let Some(x) = b.get_mut(en) {
                    *x = v;
                }
            }
        }
        b
    }

    /// Los cinco numeros que ensena la barra.
    pub fn fila(&self) -> [usize; 5] {
        if self.arriba { [6, 7, 8, 9, 0] } else { [1, 2, 3, 4, 5] }
    }

    pub fn de(&self, numero: usize) -> Option<u16> {
        self.habilidades.get(numero).copied().flatten()
    }

    /// Lo que bebe una tecla, en el orden en que se gasta: de lo mas fuerte a lo mas flojo.
    fn orden(&self, tecla: usize) -> Vec<u16> {
        const VIDA: &[u16] = &[3, 2, 1, 0];
        const MANA: &[u16] = &[6, 5, 4];
        const ESCUDO: &[u16] = &[37, 36, 35];
        const MIXTA: &[u16] = &[40, 39, 38];
        let puesto = self.pociones.get(tecla).copied().flatten();
        let familia: &[u16] = match (puesto.map(|p| p.0), tecla) {
            (Some(0..=3), _) => VIDA,
            (Some(4..=6), _) => MANA,
            (Some(35..=37), _) => ESCUDO,
            (Some(38..=40), _) => MIXTA,
            // Lo que no es de ninguna familia se bebe solo.
            (Some(n), _) => return vec![n],
            (None, 0) => VIDA,
            (None, 1) => MANA,
            (None, 2) => &[8],
            (None, _) => ESCUDO,
        };
        familia.to_vec()
    }

    fn vale(&self, tecla: usize, o: &Objeto) -> bool {
        // Las de vida valen de cualquier nivel.
        o.numero <= 3 || o.nivel == self.pociones.get(tecla).copied().flatten().map_or(0, |p| p.1)
    }

    /// El hueco y el objeto que gastaria una tecla.
    pub fn bebida<'a>(&self, tecla: usize, b: &'a Bolsa) -> Option<(u8, &'a Objeto)> {
        self.orden(tecla).iter().find_map(|n| {
            // El original empieza por el final de la mochila.
            b.mochila.range(PUESTOS..).rev().find(|(_, o)| o.grupo == 14 && o.numero == *n && self.vale(tecla, o)).map(|(h, o)| (*h, o))
        })
    }

    /// Cuantas quedan para una tecla.
    pub fn cuantas(&self, tecla: usize, b: &Bolsa) -> u32 {
        let orden = self.orden(tecla);
        b.mochila.range(PUESTOS..).filter(|(_, o)| o.grupo == 14 && orden.contains(&o.numero) && self.vale(tecla, o)).map(|(_, o)| u32::from(o.durabilidad)).sum()
    }
}

pub struct AtajosPlugin;

impl Plugin for AtajosPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Atajos>()
            .add_systems(OnExit(Fase::Mundo), |mut a: ResMut<Atajos>| *a = Atajos::default())
            // Llegan antes que el mapa.
            .add_systems(Update, recibir.run_if(resource_exists::<Red>))
            .add_systems(Update, (teclas, ordenes).run_if(in_state(Fase::Mundo)).run_if(resource_exists::<Red>));
    }
}

fn recibir(mut recibidos: MessageReader<Recibido>, mut a: ResMut<Atajos>, mut mias: ResMut<MisHabilidades>) {
    for Recibido(m) in recibidos.read() {
        if let Some(c) = juego::ApplyKeyConfiguration::leer(m) {
            a.leer(c.configuration());
            // Se empieza con la primera que haya entre 1 y 5.
            mias.elegida = (1..=5).find_map(|i| a.de(i)).or(mias.elegida);
        }
    }
}

/// Con Control, un numero sobre una habilidad de la lista o una letra sobre un objeto los asigna. Sin el, los usa.
#[allow(clippy::too_many_arguments)]
fn teclas(
    teclas: Res<ButtonInput<KeyCode>>,
    escribe: Query<(), With<crate::ventanas::Cuadro>>,
    mut sucesos: MessageReader<Suceso>,
    mut encima: Local<Option<usize>>,
    raton: Res<HoverMap>,
    (huecos, padres): (Query<&Hueco>, Query<&ChildOf>),
    (bolsa, catalogos, saberes, red): (Res<Bolsa>, Res<Catalogos>, Res<Saberes>, Res<Red>),
    mut mias: ResMut<MisHabilidades>,
    mut a: ResMut<Atajos>,
) {
    for s in sucesos.read().filter(|s| s.pantalla == "main_frame") {
        let n = s.argumentos.first().map_or(0, |v| v.numero() as usize);
        match s.nombre.as_str() {
            "skill_grid_hover" => *encima = Some(n),
            "skill_unhover" => *encima = None,
            "skill_hotkey_click" => {
                let cual = a.fila().get(n).and_then(|i| a.de(*i));
                mias.elegida = cual.or(mias.elegida);
                mias.abierta = false;
            }
            _ => {}
        }
    }
    if !escribe.is_empty() {
        return;
    }
    let asigna = teclas.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let mut cambia = false;
    if let Some(i) = NUMEROS.iter().position(|t| teclas.just_pressed(*t)) {
        let sobre = encima.filter(|_| mias.abierta && asigna).and_then(|n| lanzables(&mias, &saberes).nth(n));
        if let Some(n) = sobre {
            // Una habilidad esta en una sola tecla.
            let nueva = a.de(i) != Some(n);
            if nueva {
                a.habilidades.iter_mut().filter(|h| **h == Some(n)).for_each(|h| *h = None);
                if let Some(h) = a.habilidades.get_mut(i) {
                    *h = Some(n);
                }
            }
            cambia = nueva;
        } else if let Some(n) = a.de(i).filter(|n| mias.lista.iter().any(|l| l.1 == *n)) {
            mias.elegida = Some(n);
            let arriba = i == 0 || i > 5;
            if a.arriba != arriba {
                a.arriba = arriba;
            }
        }
    }
    if let Some(i) = TECLAS.iter().position(|t| teclas.just_pressed(*t)) {
        if asigna {
            let hueco = raton.values().flat_map(|m| m.keys()).flat_map(|e| std::iter::once(*e).chain(padres.iter_ancestors(*e))).find_map(|e| huecos.get(e).ok()).filter(|h| h.0 == Almacen::Mochila && h.1 >= PUESTOS);
            let o = hueco.and_then(|h| bolsa.mochila.get(&objeto_en(&bolsa, *h, &catalogos)?)).filter(|o| se_bebe(o.grupo, o.numero));
            if let (Some(o), Some(p)) = (o, a.bypass_change_detection().pociones.get_mut(i)) {
                let nuevo = Some((o.numero, o.nivel));
                cambia = std::mem::replace(p, nuevo) != nuevo;
            }
        } else if let Some((h, _)) = a.bebida(i, &bolsa) {
            red.enviar(envio::consume_item_request(h, 0, 0));
        }
    }
    if cambia {
        a.set_changed();
        // Se guardan al cambiar, para no perderlas si se corta la conexion.
        red.enviar(envio::save_key_configuration(&a.escribir()));
    }
}

/// Si una habilidad se puede usar ahora: si no, su icono va en gris.
pub fn disponible(n: u16, b: &Bolsa, c: &Catalogos) -> bool {
    let puesto = |h: u8| b.mochila.get(&h).filter(|o| o.durabilidad > 0);
    let montura = puesto(8).is_some_and(|o| c.objetos.objeto(o.grupo, o.numero).is_some_and(|t| t.es("hornMount")));
    let arma = || [0, 1].into_iter().filter_map(puesto).any(|o| o.grupo <= 3);
    let guantes = || [0, 1].into_iter().filter_map(puesto).any(|o| o.grupo == 0 && (32..=35).contains(&o.numero));
    match n {
        // Las del asedio, que solo se lanzan con la batalla del castillo empezada (`IsCanBCSkill`).
        44..=46 | 57 | 73 | 74 | 269 if !b.asedio => false,
        18..=23 | 56 => !montura,
        47 => montura && [0, 1].into_iter().filter_map(puesto).any(|o| o.grupo == 3),
        41..=43 | 55 => arma(),
        // Los golpes del luchador: a pie, y los mas fuertes con sus guantes (`CMonkSystem`).
        260 | 261 | 269 => !montura,
        262 | 265 => !montura && guantes(),
        264 => guantes(),
        62 => puesto(8).is_some_and(|o| (o.grupo, o.numero) == (13, 4)),
        _ => true,
    }
}

/// `atajo numero habilidad` pone una habilidad en una tecla; `atajos` las cuenta.
fn ordenes(mut recibidas: MessageReader<Orden>, mut a: ResMut<Atajos>, b: Res<Bolsa>, red: Res<Red>) {
    for o in recibidas.read() {
        match o.nombre.as_str() {
            "atajo" => {
                if let Some((i, n)) = o.resto.split_once(' ').and_then(|(i, n)| Some((i.trim().parse::<usize>().ok()?, n.trim().parse::<u16>().ok()?)))
                    && let Some(h) = a.habilidades.get_mut(i)
                {
                    *h = (n > 0).then_some(n);
                    red.enviar(envio::save_key_configuration(&a.escribir()));
                }
            }
            "atajos" => decir(&serde_json::json!({"habilidades": a.habilidades, "pociones": a.pociones, "bebe": (0..4).map(|i| a.bebida(i, &b).map(|b| (b.0, b.1.numero))).collect::<Vec<_>>()})),
            _ => {}
        }
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod pruebas {
    use super::*;

    #[test]
    fn la_configuracion_vuelve_igual() {
        let mut b: Vec<u8> = (0..TAMANO as u8).collect();
        b[..20].copy_from_slice(&[255; 20]);
        b[2..4].copy_from_slice(&[1, 4]);
        for (i, n) in [(21, 3), (22, 6), (23, 8), (25, 35)] {
            b[i] = n;
        }
        let mut a = Atajos::default();
        a.leer(&b);
        assert_eq!((a.de(1), a.de(2), a.pociones[0], a.pociones[3]), (Some(260), None, Some((3, 26)), Some((35, 29))));
        assert_eq!(a.escribir(), b);
        assert_eq!(a.escribir()[20], 20);
        // Un personaje nuevo no tiene nada guardado: ceros, que no son ninguna habilidad.
        a.leer(&[0; TAMANO]);
        assert!(a.habilidades.iter().all(Option::is_none) && a.pociones.iter().all(|p| *p == Some((0, 0))));
        a.leer(&[]);
    }
}
