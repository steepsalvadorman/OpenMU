//! Que tecla hace cada cosa (`Data/Input/KeyActions.json` en el original). Los demas modulos preguntan siempre por la tecla
//! de fabrica: aqui, antes que nadie, se cambia la que se pulsa por la de la accion que tenga puesta.

use crate::{ajustes::Ajustes, ventanas::Cuadro};
use bevy::{input::{InputSystems, keyboard::{KeyboardFocusLost, KeyboardInput}}, prelude::*};
use std::collections::HashMap;

/// Una accion: su nombre en los ajustes, su frase, y sus teclas de fabrica. La primera es la que esperan los demas modulos.
pub struct Accion {
    pub id: &'static str,
    pub frase: &'static str,
    pub grupo: &'static str,
    pub de_fabrica: [Option<KeyCode>; 2],
}

const fn una(id: &'static str, frase: &'static str, grupo: &'static str, tecla: KeyCode) -> Accion {
    Accion { id, frase, grupo, de_fabrica: [Some(tecla), None] }
}

const VENTANAS: &str = "KeyCategoryWindows";
const OBJETOS: &str = "KeyCategoryItems";
const HABILIDADES: &str = "KeyCategorySkills";
const CHAT: &str = "KeyCategoryChat";
const SISTEMA: &str = "KeyCategorySystem";

pub const ACCIONES: &[Accion] = &[
    Accion { id: "Inventory", frase: "KeyActionInventory", grupo: VENTANAS, de_fabrica: [Some(KeyCode::KeyI), Some(KeyCode::KeyV)] },
    una("Character", "KeyActionCharacter", VENTANAS, KeyCode::KeyC),
    una("Quest", "KeyActionQuest", VENTANAS, KeyCode::KeyT),
    una("Party", "KeyActionParty", VENTANAS, KeyCode::KeyP),
    una("Guild", "KeyActionGuild", VENTANAS, KeyCode::KeyG),
    una("WindowMenu", "KeyActionWindowMenu", VENTANAS, KeyCode::KeyU),
    una("CommandWindow", "KeyActionCommandWindow", VENTANAS, KeyCode::KeyD),
    una("Friends", "KeyActionFriends", VENTANAS, KeyCode::KeyF),
    una("MoveMap", "KeyActionMoveMap", VENTANAS, KeyCode::KeyM),
    una("MiniMap", "KeyActionMiniMap", VENTANAS, KeyCode::Tab),
    una("ItemHotKey1", "KeyActionItemHotkey1", OBJETOS, KeyCode::KeyQ),
    una("ItemHotKey2", "KeyActionItemHotkey2", OBJETOS, KeyCode::KeyW),
    una("ItemHotKey3", "KeyActionItemHotkey3", OBJETOS, KeyCode::KeyE),
    una("ItemHotKey4", "KeyActionItemHotkey4", OBJETOS, KeyCode::KeyR),
    una("PickUpItems", "KeyActionPickUpItems", OBJETOS, KeyCode::Space),
    una("RepairMode", "KeyActionRepairMode", OBJETOS, KeyCode::KeyL),
    una("PersonalShop", "KeyActionPersonalShop", OBJETOS, KeyCode::KeyS),
    una("SkillSlot1", "KeyActionSkillSlot1", HABILIDADES, KeyCode::Digit1),
    una("SkillSlot2", "KeyActionSkillSlot2", HABILIDADES, KeyCode::Digit2),
    una("SkillSlot3", "KeyActionSkillSlot3", HABILIDADES, KeyCode::Digit3),
    una("SkillSlot4", "KeyActionSkillSlot4", HABILIDADES, KeyCode::Digit4),
    una("SkillSlot5", "KeyActionSkillSlot5", HABILIDADES, KeyCode::Digit5),
    una("SkillSlot6", "KeyActionSkillSlot6", HABILIDADES, KeyCode::Digit6),
    una("SkillSlot7", "KeyActionSkillSlot7", HABILIDADES, KeyCode::Digit7),
    una("SkillSlot8", "KeyActionSkillSlot8", HABILIDADES, KeyCode::Digit8),
    una("SkillSlot9", "KeyActionSkillSlot9", HABILIDADES, KeyCode::Digit9),
    una("SkillSlot10", "KeyActionSkillSlot10", HABILIDADES, KeyCode::Digit0),
    una("ChatMessagesOnly", "KeyActionChatMessagesOnly", CHAT, KeyCode::F2),
    una("ChatWhisperLock", "KeyActionChatWhisperLock", CHAT, KeyCode::F3),
    una("ChatResize", "KeyActionChatResize", CHAT, KeyCode::F4),
    una("ChatFrame", "KeyActionChatFrame", CHAT, KeyCode::F5),
    una("ChatScrollUp", "KeyActionChatScrollUp", CHAT, KeyCode::PageUp),
    una("ChatScrollDown", "KeyActionChatScrollDown", CHAT, KeyCode::PageDown),
    una("MonsterHealthBars", "KeyActionMonsterHealthBars", SISTEMA, KeyCode::F8),
];

/// Las que se pueden poner, y como se escriben. Esc y Enter no: cierran y escriben.
pub const TECLAS: &[(KeyCode, &str)] = &[
    (KeyCode::KeyA, "A"), (KeyCode::KeyB, "B"), (KeyCode::KeyC, "C"), (KeyCode::KeyD, "D"), (KeyCode::KeyE, "E"), (KeyCode::KeyF, "F"), (KeyCode::KeyG, "G"),
    (KeyCode::KeyH, "H"), (KeyCode::KeyI, "I"), (KeyCode::KeyJ, "J"), (KeyCode::KeyK, "K"), (KeyCode::KeyL, "L"), (KeyCode::KeyM, "M"), (KeyCode::KeyN, "N"),
    (KeyCode::KeyO, "O"), (KeyCode::KeyP, "P"), (KeyCode::KeyQ, "Q"), (KeyCode::KeyR, "R"), (KeyCode::KeyS, "S"), (KeyCode::KeyT, "T"), (KeyCode::KeyU, "U"),
    (KeyCode::KeyV, "V"), (KeyCode::KeyW, "W"), (KeyCode::KeyX, "X"), (KeyCode::KeyY, "Y"), (KeyCode::KeyZ, "Z"),
    (KeyCode::Digit0, "0"), (KeyCode::Digit1, "1"), (KeyCode::Digit2, "2"), (KeyCode::Digit3, "3"), (KeyCode::Digit4, "4"),
    (KeyCode::Digit5, "5"), (KeyCode::Digit6, "6"), (KeyCode::Digit7, "7"), (KeyCode::Digit8, "8"), (KeyCode::Digit9, "9"),
    (KeyCode::F1, "F1"), (KeyCode::F2, "F2"), (KeyCode::F3, "F3"), (KeyCode::F4, "F4"), (KeyCode::F5, "F5"), (KeyCode::F6, "F6"),
    (KeyCode::F7, "F7"), (KeyCode::F8, "F8"), (KeyCode::F9, "F9"), (KeyCode::F10, "F10"), (KeyCode::F11, "F11"), (KeyCode::F12, "F12"),
    (KeyCode::Tab, "Tab"), (KeyCode::Space, "Space"), (KeyCode::Home, "Home"), (KeyCode::End, "End"), (KeyCode::PageUp, "PageUp"), (KeyCode::PageDown, "PageDown"),
    (KeyCode::Insert, "Insert"), (KeyCode::Delete, "Delete"), (KeyCode::ArrowUp, "Up"), (KeyCode::ArrowDown, "Down"), (KeyCode::ArrowLeft, "Left"), (KeyCode::ArrowRight, "Right"),
    (KeyCode::Numpad0, "Num 0"), (KeyCode::Numpad1, "Num 1"), (KeyCode::Numpad2, "Num 2"), (KeyCode::Numpad3, "Num 3"), (KeyCode::Numpad4, "Num 4"),
    (KeyCode::Numpad5, "Num 5"), (KeyCode::Numpad6, "Num 6"), (KeyCode::Numpad7, "Num 7"), (KeyCode::Numpad8, "Num 8"), (KeyCode::Numpad9, "Num 9"),
];

pub fn letrero(t: Option<KeyCode>) -> &'static str {
    TECLAS.iter().find(|(c, _)| Some(*c) == t).map_or("", |t| t.1)
}

/// Las dos teclas de una accion: las que eligio el jugador, o las de fabrica.
pub fn de(a: &Accion, ajustes: &Ajustes) -> [Option<KeyCode>; 2] {
    match ajustes.teclas.get(a.id) {
        Some(l) => l.each_ref().map(|n| TECLAS.iter().find(|(_, t)| t == n).map(|t| t.0)),
        None => a.de_fabrica,
    }
}

/// Pone una tecla, o ninguna, en una accion, y se la quita a las demas. Devuelve a quienes.
pub fn poner(ajustes: &mut Ajustes, accion: usize, columna: usize, tecla: Option<KeyCode>) -> Vec<&'static str> {
    let mut pierden = vec![];
    for (i, a) in ACCIONES.iter().enumerate() {
        let antes = de(a, ajustes);
        let mut t = antes;
        for (c, hueco) in t.iter_mut().enumerate() {
            if (i, c) == (accion, columna) {
                *hueco = tecla;
            } else if tecla.is_some() && *hueco == tecla {
                *hueco = None;
                if i != accion {
                    pierden.push(a.frase);
                }
            }
        }
        if t == a.de_fabrica {
            ajustes.teclas.remove(a.id);
        } else if t != antes {
            ajustes.teclas.insert(a.id.to_owned(), t.map(|t| letrero(t).to_owned()));
        }
    }
    pierden
}

/// Lo que significa cada tecla que no es de fabrica: la que esperan los demas modulos, o nada.
fn cambios(ajustes: &Ajustes) -> HashMap<KeyCode, Option<KeyCode>> {
    if ajustes.teclas.is_empty() {
        return HashMap::new();
    }
    // Las de fabrica no hacen nada, hasta que se vea que alguna accion las conserva.
    let mut m: HashMap<KeyCode, Option<KeyCode>> = ACCIONES.iter().flat_map(|a| a.de_fabrica.into_iter().flatten()).map(|t| (t, None)).collect();
    for a in ACCIONES {
        let [primera, _] = a.de_fabrica;
        m.extend(de(a, ajustes).into_iter().flatten().map(|t| (t, primera)));
    }
    m
}

/// Otro las esta leyendo: para los demas, no hay ninguna pulsada.
#[derive(Resource, Default)]
pub struct Tomadas(pub bool);

pub struct TeclasPlugin;

impl Plugin for TeclasPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Tomadas>().add_systems(PreUpdate, traducir.in_set(Traducir).after(InputSystems));
    }
}

/// Cuando las teclas ya significan lo que ha elegido el jugador.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Traducir;

pub fn traducir(
    ajustes: Res<Ajustes>,
    (escribe, tomadas): (Query<(), With<Cuadro>>, Res<Tomadas>),
    mut sucesos: MessageReader<KeyboardInput>,
    mut perdido: MessageReader<KeyboardFocusLost>,
    mut teclas: ResMut<ButtonInput<KeyCode>>,
    mut crudas: Local<ButtonInput<KeyCode>>,
    mut tabla: Local<HashMap<KeyCode, Option<KeyCode>>>,
) {
    crudas.clear();
    for s in sucesos.read() {
        if s.state.is_pressed() { crudas.press(s.key_code) } else { crudas.release(s.key_code) }
    }
    if perdido.read().count() > 0 {
        crudas.release_all();
    }
    if ajustes.is_changed() {
        let antes = std::mem::replace(&mut *tabla, cambios(&ajustes));
        if tabla.is_empty() && !antes.is_empty() {
            teclas.reset_all();
        }
    }
    if tomadas.0 {
        teclas.reset_all();
        return;
    }
    if tabla.is_empty() {
        return;
    }
    // Escribiendo, cada tecla es la que es.
    let es = |k: KeyCode| if escribe.is_empty() { tabla.get(&k).copied().unwrap_or(Some(k)) } else { Some(k) };
    teclas.reset_all();
    for k in crudas.get_pressed() {
        let Some(t) = es(*k) else { continue };
        teclas.press(t);
        if !crudas.just_pressed(*k) {
            teclas.clear_just_pressed(t);
        }
    }
    for k in crudas.get_just_released() {
        if let Some(t) = es(*k) && !teclas.pressed(t) {
            teclas.press(t);
            teclas.release(t);
            // Un toque muy corto empieza y acaba en el mismo fotograma.
            if !crudas.just_pressed(*k) {
                teclas.clear_just_pressed(t);
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn accion(id: &str) -> usize {
        ACCIONES.iter().position(|a| a.id == id).unwrap_or(usize::MAX)
    }

    #[test]
    fn una_tecla_hace_una_sola_cosa() {
        let mut a = Ajustes::default();
        assert!(cambios(&a).is_empty());
        // La del grupo pasa a ser la del personaje.
        assert_eq!(poner(&mut a, accion("Character"), 0, Some(KeyCode::KeyP)), ["KeyActionParty"]);
        let m = cambios(&a);
        assert_eq!([KeyCode::KeyP, KeyCode::KeyC, KeyCode::KeyI, KeyCode::KeyV].map(|t| m.get(&t).copied()), [Some(Some(KeyCode::KeyC)), Some(None), Some(Some(KeyCode::KeyI)), Some(Some(KeyCode::KeyI))]);
        // De vuelta a las de fabrica no queda nada guardado.
        poner(&mut a, accion("Character"), 0, Some(KeyCode::KeyC));
        poner(&mut a, accion("Party"), 0, Some(KeyCode::KeyP));
        assert!(a.teclas.is_empty());
    }

    #[test]
    fn todas_las_de_fabrica_se_pueden_escribir() {
        for a in ACCIONES {
            for t in a.de_fabrica.into_iter().flatten() {
                assert!(!letrero(Some(t)).is_empty(), "{}", a.id);
            }
        }
    }
}
