//! Ordenes en cadena para las pruebas: `--guion "esperar 3; andar 140,120; estado; captura a.png; salir"`.
//!
//! Cada respuesta es una linea JSON en la salida, para compararla con la del cliente original.

use crate::{
    actores::{Actor, Andar, Criatura, Heroe, Jugador},
    mapas::Terreno,
    mundo::{Fase, Red},
};
use bevy::{
    ecs::system::SystemParam,
    input::{ButtonState, keyboard::{Key, KeyboardInput}, mouse::{MouseButtonInput, MouseScrollUnit, MouseWheel}, touch::TouchPhase},
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    window::{CursorMoved, PrimaryWindow, WindowEvent},
};
use std::collections::VecDeque;

#[derive(Resource, Default)]
pub struct Guion {
    ordenes: VecDeque<String>,
    espera: f32,
    /// Fotogramas que le quedan al clic en marcha.
    clic: u8,
}

impl Guion {
    pub fn nuevo(texto: &str) -> Self {
        Self { ordenes: texto.split(';').map(|o| o.trim().to_owned()).filter(|o| !o.is_empty()).collect(), espera: 0.0, clic: 0 }
    }
}

/// Una orden que otro modulo sabe cumplir.
#[derive(Message, Clone)]
pub struct Orden {
    pub nombre: String,
    pub resto: String,
}

pub struct GuionPlugin;

impl Plugin for GuionPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Orden>()
            .add_systems(Update, seguir.run_if(resource_exists::<Guion>))
            .add_systems(PreUpdate, soltar.run_if(resource_exists::<Guion>));
    }
}

/// Entradas como las que mandaria la ventana.
#[derive(SystemParam)]
struct Manos<'w, 's> {
    ventana: Single<'w, 's, (Entity, &'static mut Window), With<PrimaryWindow>>,
    sucesos: MessageWriter<'w, WindowEvent>,
    teclado: MessageWriter<'w, KeyboardInput>,
    botones: MessageWriter<'w, MouseButtonInput>,
    rueda: MessageWriter<'w, MouseWheel>,
}

impl Manos<'_, '_> {
    fn tecla(&mut self, logica: Key, key_code: KeyCode) {
        let window = self.ventana.0;
        let text = if let Key::Character(c) = &logica { Some(c.clone()) } else { None };
        for state in [ButtonState::Pressed, ButtonState::Released] {
            let k = KeyboardInput { key_code, logical_key: logica.clone(), state, text: text.clone(), repeat: false, window };
            self.teclado.write(k.clone());
            self.sucesos.write(k.into());
        }
    }

    fn boton(&mut self, state: ButtonState) {
        let b = MouseButtonInput { button: MouseButton::Left, state, window: self.ventana.0 };
        self.botones.write(b);
        self.sucesos.write(b.into());
    }

    fn mover(&mut self, position: Vec2) {
        let window = self.ventana.0;
        self.ventana.1.set_cursor_position(Some(position));
        self.sucesos.write(CursorMoved { window, position, delta: None }.into());
    }
}

/// Un clic son tres momentos: llegar, pulsar y soltar.
fn soltar(mut g: ResMut<Guion>, mut manos: Manos) {
    match g.clic {
        3 => manos.boton(ButtonState::Pressed),
        1 => manos.boton(ButtonState::Released),
        _ => {}
    }
    g.clic = g.clic.saturating_sub(1);
}

pub fn decir(v: &serde_json::Value) {
    use std::io::Write;
    // Si nadie lee la salida no hay a quien avisar.
    let _ = writeln!(std::io::stdout(), "GUION {v}");
}

fn seguir(
    mut commands: Commands,
    tiempo: Res<Time<Real>>,
    mut g: ResMut<Guion>,
    fase: Res<State<Fase>>,
    red: Option<Res<Red>>,
    terreno: Option<Res<Terreno>>,
    mut heroe: Query<&mut Actor, With<Heroe>>,
    actores: Query<(&Actor, Option<&Jugador>, Option<&Criatura>), Without<Heroe>>,
    mut andar: MessageWriter<Andar>,
    mut ordenes: MessageWriter<Orden>,
    mut salir: MessageWriter<AppExit>,
    mut manos: Manos,
) {
    g.espera -= tiempo.delta_secs();
    if g.espera > 0.0 {
        return;
    }
    let Some(orden) = g.ordenes.pop_front() else { return };
    let (nombre, resto) = orden.split_once(' ').unwrap_or((&orden, ""));
    match nombre {
        "esperar" => g.espera = resto.parse().unwrap_or(1.0),
        // Hasta estar en el mundo con el mapa cargado.
        "mundo" if *fase.get() != Fase::Mundo || terreno.is_none() => g.ordenes.push_front(orden),
        "mundo" => {}
        // Hasta que una fase de antes tenga su escenario: `hasta Entrada` o `hasta Personajes`.
        "hasta" if format!("{:?}", fase.get()) != resto || terreno.is_none() => g.ordenes.push_front(orden),
        "hasta" => {}
        "andar" => {
            let destino = resto.split_once(',').and_then(|(x, y)| Some((x.trim().parse().ok()?, y.trim().parse().ok()?)));
            if let (Some(d), Ok(mut h), Some(t)) = (destino, heroe.single_mut(), &terreno) {
                let camino = t.mapa.camino(h.apoyo(), d);
                decir(&serde_json::json!({"orden": "andar", "pasos": camino.len()}));
                if !camino.is_empty() {
                    h.caminar_a(t, d);
                    andar.write(Andar);
                }
            }
        }
        // Sin esperar a que se guarde, para tomar varias seguidas.
        "foto" => {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(resto.to_owned()));
        }
        "mirar" => {
            if let (Ok(grados), Ok(mut h)) = (resto.parse(), heroe.single_mut()) {
                h.giro = grados;
            }
        }
        "captura" => {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(resto.to_owned()));
            g.espera = 0.5;
        }
        "estado" => {
            let uno = |(a, j, c): (&Actor, Option<&Jugador>, Option<&Criatura>)| {
                let (x, y) = a.casilla();
                serde_json::json!({
                    "id": a.id, "x": x, "y": y, "anda": !a.camino.is_empty(),
                    "nombre": j.map(|j| j.nombre.clone()), "clase": j.map(|j| j.aspecto.clase), "monstruo": c.map(|c| c.numero),
                })
            };
            let h = heroe.single().ok().map(|a| uno((a, None, None)));
            let todos: Vec<_> = actores.iter().map(uno).collect();
            decir(&serde_json::json!({
                "fase": format!("{:?}", fase.get()), "red": red.is_some(), "mapa": terreno.as_ref().map(|t| t.lugar.mapas.clone()),
                "heroe": h, "actores": todos,
            }));
        }
        "teclear" => {
            for c in resto.chars() {
                manos.tecla(Key::Character(c.to_string().into()), KeyCode::KeyA);
            }
            g.espera = 0.2;
        }
        "tecla" => {
            match resto {
                "tab" => manos.tecla(Key::Tab, KeyCode::Tab),
                "enter" => manos.tecla(Key::Enter, KeyCode::Enter),
                "c" => manos.tecla(Key::Character("c".into()), KeyCode::KeyC),
                "i" => manos.tecla(Key::Character("i".into()), KeyCode::KeyI),
                "p" => manos.tecla(Key::Character("p".into()), KeyCode::KeyP),
                "g" => manos.tecla(Key::Character("g".into()), KeyCode::KeyG),
                "f" => manos.tecla(Key::Character("f".into()), KeyCode::KeyF),
                "t" => manos.tecla(Key::Character("t".into()), KeyCode::KeyT),
                "u" => manos.tecla(Key::Character("u".into()), KeyCode::KeyU),
                "m" => manos.tecla(Key::Character("m".into()), KeyCode::KeyM),
                "esc" => manos.tecla(Key::Escape, KeyCode::Escape),
                "arriba" => manos.tecla(Key::ArrowUp, KeyCode::ArrowUp),
                "abajo" => manos.tecla(Key::ArrowDown, KeyCode::ArrowDown),
                "repag" => manos.tecla(Key::PageUp, KeyCode::PageUp),
                "avpag" => manos.tecla(Key::PageDown, KeyCode::PageDown),
                "espacio" => manos.tecla(Key::Space, KeyCode::Space),
                "f2" => manos.tecla(Key::F2, KeyCode::F2),
                "f4" => manos.tecla(Key::F4, KeyCode::F4),
                "f5" => manos.tecla(Key::F5, KeyCode::F5),
                "f8" => manos.tecla(Key::F8, KeyCode::F8),
                "l" => manos.tecla(Key::Character("l".into()), KeyCode::KeyL),
                "s" => manos.tecla(Key::Character("s".into()), KeyCode::KeyS),
                "d" => manos.tecla(Key::Character("d".into()), KeyCode::KeyD),
                _ => warn!("Tecla desconocida: {resto}"),
            }
            g.espera = 0.2;
        }
        "rueda" => {
            let window = manos.ventana.0;
            manos.rueda.write(MouseWheel { unit: MouseScrollUnit::Line, x: 0.0, y: resto.parse().unwrap_or(-1.0), window, phase: TouchPhase::Moved });
        }
        "raton" => {
            if let Some((x, y)) = resto.split_once(',').and_then(|(x, y)| Some((x.trim().parse().ok()?, y.trim().parse().ok()?))) {
                manos.mover(Vec2::new(x, y));
            }
        }
        "clic" => {
            if let Some((x, y)) = resto.split_once(',').and_then(|(x, y)| Some((x.trim().parse().ok()?, y.trim().parse().ok()?))) {
                manos.mover(Vec2::new(x, y));
                g.clic = 5;
                g.espera = 0.4;
            }
        }
        "salir" => {
            salir.write(AppExit::Success);
        }
        _ => {
            ordenes.write(Orden { nombre: nombre.to_owned(), resto: resto.to_owned() });
        }
    }
}
