//! Los gestos de saludar, reir o bailar: los propios salen de lo que se escribe (`CheckChatText`) y los de los demas
//! llegan por su numero (`ReceiveAction`).

use crate::{
    acciones::*,
    actores::{Actor, Heroe, Jugador},
    efectos::Sueltos,
    figuras::Gesto,
    idioma::txt,
    mundo::{Recibido, Red},
    vestuario,
};
use bevy::prelude::*;
use mu_red::paquetes::{envio, juego};

/// Lo que acaba de decir uno mismo.
#[derive(Message)]
pub struct Dicho(pub String);

/// El numero de cada gesto en los mensajes, el de un hombre y el de una mujer.
const GESTOS: [(u8, usize, usize); 30] = [
    (128, SIT1, SIT_FEMALE1),
    (129, POSE1, POSE_FEMALE1),
    (130, HEALING1, HEALING_FEMALE1),
    (131, GREETING1, GREETING_FEMALE1),
    (132, GOODBYE1, GOODBYE_FEMALE1),
    (133, CLAP1, CLAP_FEMALE1),
    (134, GESTURE1, GESTURE_FEMALE1),
    (135, DIRECTION1, DIRECTION_FEMALE1),
    (136, UNKNOWN1, UNKNOWN_FEMALE1),
    (137, CRY1, CRY_FEMALE1),
    (138, CHEER1, CHEER_FEMALE1),
    (139, AWKWARD1, AWKWARD_FEMALE1),
    (140, SEE1, SEE_FEMALE1),
    (141, WIN1, WIN_FEMALE1),
    (142, SMILE1, SMILE_FEMALE1),
    (143, SLEEP1, SLEEP_FEMALE1),
    (144, COLD1, COLD_FEMALE1),
    (145, AGAIN1, AGAIN_FEMALE1),
    (146, RESPECT1, RESPECT1),
    (147, SALUTE1, SALUTE1),
    (148, RUSH1, RUSH1),
    (149, SCISSORS, SCISSORS),
    (150, ROCK, ROCK),
    (151, PAPER, PAPER),
    (152, HUSTLE, HUSTLE),
    (153, PROVOCATION, PROVOCATION),
    (154, LOOK_AROUND, LOOK_AROUND),
    (155, CHEERS, CHEERS),
    (BAILE, POINT_DANCE, POINT_DANCE),
    // Las mejoras del luchador: el otro es el de al lado.
    (MEJORA, SKILL_ATT_UP_OURFORCES, SKILL_ATT_UP_OURFORCES),
];
const BAILE: u8 = 227;
const MEJORA: u8 = 164;

pub struct SaludosPlugin;

impl Plugin for SaludosPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Dicho>().add_systems(Update, (recibir, saludar).run_if(resource_exists::<Red>));
    }
}

/// Las palabras de cada gesto, en el orden en que las busca el original. Las que no son letras valen en cualquier sitio.
fn palabras() -> [(u8, Vec<&'static str>); 22] {
    [
        (131, vec![txt("Hello"), txt("Hi"), txt("Welcome"), txt("Thanks")]),
        (132, vec![txt("EnjoyTheGame"), txt("Bye"), txt("Bye280")]),
        (133, vec![txt("Good"), txt("Wow"), txt("Nice")]),
        (134, vec![txt("Here"), txt("Come")]),
        (135, vec![txt("There"), txt("That")]),
        (136, vec![txt("Not"), txt("Never"), txt("DoNot"), txt("DoNot302")]),
        (139, vec![";", txt("Sorry")]),
        (137, vec!["T_T", txt("Sad"), txt("Cry")]),
        (140, vec!["-.-", "-_-", txt("Huh"), txt("Pooh")]),
        (142, vec!["^^", "^.^", "^_^", txt("Haha"), txt("Hehe"), txt("Hoho"), txt("Hihi")]),
        (138, vec![txt("Great"), txt("OhYeah"), txt("OhYeah320"), txt("BeatIt")]),
        (141, vec![txt("Win"), txt("Victory")]),
        (143, vec![txt("Sleep"), txt("Tired")]),
        (144, vec![txt("Cold"), txt("Hurt")]),
        (145, vec![txt("Again"), txt("OK")]),
        (146, vec![txt("Respect"), txt("Defeated")]),
        (147, vec![txt("Sir")]),
        (148, vec![txt("Rush"), txt("GoGo")]),
        (152, vec![txt("Hustle"), "hustle"]),
        (BAILE, vec![txt("Dance"), "/dance"]),
        (153, vec![txt("ComeOn")]),
        (154, vec![txt("LookAround")]),
    ]
}

/// Si una frase lleva una palabra entera, con mayusculas o sin ellas. El original la buscaba tal cual, tambien dentro de
/// otras.
fn lleva(frase: &str, palabra: &str) -> bool {
    let palabra = palabra.trim().to_lowercase();
    let suelta = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    let letras = palabra.chars().any(char::is_alphanumeric);
    !palabra.is_empty() && frase.match_indices(&palabra).any(|(i, _)| !letras || suelta(frase.get(..i).and_then(|a| a.chars().next_back())) && suelta(frase.get(i + palabra.len()..).and_then(|d| d.chars().next())))
}

fn gesto_de(frase: &str) -> Option<u8> {
    let frase = frase.to_lowercase();
    // Las demas ordenes no son para nadie.
    if frase.starts_with('/') && !frase.starts_with("/dance") {
        return None;
    }
    palabras().into_iter().find(|(_, l)| l.iter().any(|p| lleva(&frase, p))).map(|(n, _)| n)
}

fn accion(numero: u8, mujer: bool) -> Option<usize> {
    if numero == MEJORA + 1 {
        return Some(SKILL_HP_UP_OURFORCES);
    }
    GESTOS.iter().find(|g| g.0 == numero).map(|g| if mujer { g.2 } else { g.1 })
}

fn mujer(j: &Jugador) -> bool {
    matches!(vestuario::clase(j.aspecto.clase).0, vestuario::Clase::Elfa | vestuario::Clase::Invocadora)
}

fn recibir(mut recibidos: MessageReader<Recibido>, red: Res<Red>, mut actores: Query<(&mut Actor, &Jugador)>, mut sueltos: ResMut<Sueltos>) {
    for Recibido(m) in recibidos.read() {
        let Some(s) = juego::ObjectAnimation::leer(m).filter(|s| s.object_id() & 0x7FFF != red.yo()) else { continue };
        let Some(e) = red.actor(s.object_id() & 0x7FFF) else { continue };
        let Ok((mut a, j)) = actores.get_mut(e) else { continue };
        if let Some(n) = accion(s.animation(), mujer(j)) {
            a.camino.clear();
            sueltos.acciones.push((e, n));
        }
    }
}

/// Solo de pie y quieto; montado, ni en la ciudad se baja.
fn saludar(mut dichos: MessageReader<Dicho>, red: Res<Red>, heroe: Query<(Entity, &Actor, &Jugador, &Gesto), With<Heroe>>, mut sueltos: ResMut<Sueltos>, mut antes: Local<usize>) {
    let Ok((e, actor, j, gesto)) = heroe.single() else { return };
    let direccion = ((actor.giro + 22.5).rem_euclid(360.0) / 45.0 + 1.0) as u8 % 8;
    for n in dichos.read().filter_map(|d| gesto_de(&d.0)) {
        let quieto = matches!(gesto.accion, STOP_MALE..=STOP_RIDE_WEAPON | STOP_TWO_HAND_SWORD_TWO | RAGE_UNI_STOP_ONE_RIGHT | STOP_RAGEFIGHTER) && gesto.repite;
        if let Some(a) = accion(n, mujer(j)).filter(|_| quieto && actor.camino.is_empty()) {
            sueltos.acciones.push((e, a));
            red.enviar(envio::animation_request(direccion, n));
        }
    }
    // Las mejoras del luchador eligen su gesto al azar: los demas solo lo saben si se les dice.
    if *antes != gesto.accion && matches!(gesto.accion, SKILL_ATT_UP_OURFORCES | SKILL_HP_UP_OURFORCES) {
        red.enviar(envio::animation_request(direccion, MEJORA + u8::from(gesto.accion == SKILL_HP_UP_OURFORCES)));
    }
    *antes = gesto.accion;
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_palabra_lleva_a_su_gesto() {
        // Dentro de otra palabra no cuenta, y las caras valen pegadas a lo que sea.
        assert!(lleva("pues hola, que tal", "Hola") && !lleva("caracolada", "cola") && lleva("vale^^", "^^"));
        assert_eq!(gesto_de("que risa ^_^"), Some(142));
        assert_eq!(gesto_de(""), None);
        for (n, l) in palabras() {
            assert!(l.iter().all(|p| !p.is_empty()), "{n}: {l:?}");
            assert!(accion(n, false).is_some() && accion(n, true).is_some());
        }
    }
}
