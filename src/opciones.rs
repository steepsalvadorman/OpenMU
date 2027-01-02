//! La ventana de opciones del original (`option_window`), con las filas de lo que aqui se puede elegir.

use crate::idioma::{Idioma, txt};
use crate::{
    ajustes::{Ajustes, Calidad, LIMITES, MEDIDAS, SUAVIZADOS},
    pantallas::{Abierta, Suceso},
    teclas::{self, ACCIONES, TECLAS, Tomadas, Traducir, letrero},
    ventanas::ConEscape,
};
use bevy::prelude::*;
use mu_rml::Valor;

/// Encima de las demas ventanas, tambien de las de la entrada.
const PLANO: i32 = 25;
const TECLAS_PESTANA: usize = 5;
const IDIOMAS: [(Idioma, &str); 2] = [(Idioma::Espanol, "Español"), (Idioma::Ingles, "English")];
const CALIDADES: [(Calidad, &str); 3] = [(Calidad::Baja, "GraphicsQualityLow"), (Calidad::Media, "GraphicsQualityMedium"), (Calidad::Alta, "GraphicsQualityHigh")];

/// Las listas que se despliegan, con los numeros que les da su pantalla.
mod lista {
    pub const MEDIDA: usize = 0;
    pub const LIMITE: usize = 1;
    pub const IDIOMA: usize = 3;
    pub const SUAVIZADO: usize = 6;
    pub const PANTALLA: usize = 11;
    pub const CALIDAD: usize = 12;
}

#[derive(Resource, Default)]
pub struct Opciones {
    pub abierta: bool,
    pestana: usize,
    /// La lista desplegada.
    lista: Option<usize>,
    /// La accion y la columna que esperan una tecla.
    espera: Option<(usize, usize)>,
    /// A quienes se la quito la ultima que se puso.
    quitada: Option<(usize, Vec<&'static str>)>,
}

impl Opciones {
    pub fn abrir(&mut self) {
        *self = Self { abierta: true, pestana: self.pestana, ..default() };
    }
}

#[derive(Component)]
struct Ventana;

pub struct OpcionesPlugin;

impl Plugin for OpcionesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Opciones>()
            // Mientras se espera una tecla, es de esta ventana y de nadie mas.
            .add_systems(PreUpdate, (capturar.before(teclas::traducir).after(bevy::input::InputSystems), cerrar.after(teclas::traducir)).in_set(Traducir).run_if(|o: Res<Opciones>| o.abierta))
            .add_systems(Update, (pulsar.run_if(|o: Res<Opciones>| o.abierta), pintar).chain());
    }
}

fn capturar(teclas: Res<ButtonInput<KeyCode>>, mut tomadas: ResMut<Tomadas>, mut o: ResMut<Opciones>, mut ajustes: ResMut<Ajustes>) {
    tomadas.0 = o.espera.is_some();
    let Some((accion, columna)) = o.espera else { return };
    let pulsada = TECLAS.iter().map(|t| t.0).find(|t| teclas.just_pressed(*t));
    if teclas.just_pressed(KeyCode::Escape) {
        o.espera = None;
    } else if pulsada.is_some() {
        let pierden = teclas::poner(&mut ajustes, accion, columna, pulsada);
        (o.espera, o.quitada) = (None, Some((accion, pierden)));
    }
}

/// Como las demas ventanas, se cierra con Esc.
fn cerrar(mut teclas: ResMut<ButtonInput<KeyCode>>, mut o: ResMut<Opciones>) {
    if teclas.just_pressed(KeyCode::Escape) {
        teclas.clear_just_pressed(KeyCode::Escape);
        o.abierta = false;
    }
}

fn pulsar(mut sucesos: MessageReader<Suceso>, mut o: ResMut<Opciones>, mut ajustes: ResMut<Ajustes>) {
    for s in sucesos.read().filter(|s| s.pantalla == "option_window") {
        let n = |i: usize| s.argumentos.get(i).map_or(0.0, Valor::numero);
        let (uno, dos) = (n(0) as usize, n(1) as usize);
        match s.nombre.as_str() {
            "option_click_close" => o.abierta = false,
            "option_select_tab" => (o.pestana, o.lista, o.espera) = (uno, None, None),
            "option_toggle_dropdown" => o.lista = if o.lista == Some(uno) { None } else { Some(uno) },
            "option_dropdown_option_click" => {
                elegir(&mut ajustes, uno, dos);
                o.lista = None;
            }
            // Cuanto se ha corrido el mando, de cero a uno: la barra empieza un poco antes de lo que se ve.
            "option_gauge" => {
                let v = (n(1) * 10.0).round().clamp(0.0, 10.0) as u8;
                let cual = if uno == 0 { &mut ajustes.sonido } else { &mut ajustes.musica };
                if *cual != v {
                    *cual = v;
                }
            }
            "option_toggle_vsync" => ajustes.vsync = !ajustes.vsync,
            "option_toggle_disable_particles" => ajustes.sin_particulas = !ajustes.sin_particulas,
            "option_toggle_disable_boids" => ajustes.sin_animales = !ajustes.sin_animales,
            "option_toggle_disable_body_shadows" => ajustes.sin_sombras = !ajustes.sin_sombras,
            "option_toggle_slide_help" => ajustes.sin_consejos = !ajustes.sin_consejos,
            "option_toggle_show_fps_counter" => ajustes.ver_fps = !ajustes.ver_fps,
            "option_capture_key" => {
                let nueva = Some((uno, dos)).filter(|e| Some(*e) != o.espera && uno < ACCIONES.len());
                (o.espera, o.quitada) = (nueva, None);
            }
            "option_clear_key" => {
                teclas::poner(&mut ajustes, uno, dos, None);
                (o.espera, o.quitada) = (None, None);
            }
            _ => {}
        }
    }
}

fn elegir(a: &mut Ajustes, cual: usize, n: usize) {
    match cual {
        lista::MEDIDA => a.medida = MEDIDAS.get(n).copied().unwrap_or(a.medida),
        lista::PANTALLA => a.completa = n == 1,
        lista::LIMITE => a.limite = LIMITES.get(n).copied().unwrap_or(a.limite),
        lista::SUAVIZADO => a.suavizado = SUAVIZADOS.get(n).copied().unwrap_or(a.suavizado),
        lista::CALIDAD => a.calidad = CALIDADES.get(n).map_or(a.calidad, |c| c.0),
        lista::IDIOMA => {
            a.idioma = IDIOMAS.get(n).map_or(a.idioma, |i| i.0);
            // Ya, para que esta misma ventana se pinte con el nuevo.
            crate::idioma::poner(a.idioma);
        }
        _ => {}
    }
}

fn pintar(mut commands: Commands, o: Res<Opciones>, a: Res<Ajustes>, mut ventana: Query<(Entity, &mut Abierta), With<Ventana>>) {
    if !(o.is_changed() || a.is_changed()) {
        return;
    }
    if !o.abierta {
        ventana.iter().for_each(|(e, _)| commands.entity(e).try_despawn());
        return;
    }
    let datos = datos(&o, &a);
    if let Ok((_, mut v)) = ventana.single_mut() {
        if v.datos != datos {
            v.datos = datos;
        }
        return;
    }
    commands.spawn((Ventana, ConEscape, GlobalZIndex(PLANO), Abierta { nombre: "option_window", datos }, Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }, Pickable::IGNORE));
}

/// Una fila con su lista: los nombres de sus campos empiezan igual.
fn fila(d: &mut Vec<(String, Valor)>, campo: &str, frase: &str, nombres: Vec<String>, elegida: Option<usize>) {
    d.push((format!("{campo}_row_label"), txt(frase).into()));
    d.push((format!("{campo}_value_label"), elegida.and_then(|i| nombres.get(i)).cloned().unwrap_or_default().into()));
    d.push((format!("{campo}_index"), elegida.map_or(-1.0, |i| i as f64).into()));
    d.push((format!("{campo}_labels"), nombres.into_iter().map(Valor::from).collect::<Vec<_>>().into()));
}

fn datos(o: &Opciones, a: &Ajustes) -> Valor {
    let mut d: Vec<(String, Valor)> = vec![];
    let fps = |n: &u16| if *n == 0 { txt("Uncapped").to_owned() } else { format!("{n} FPS") };
    let puntos = |n: &u8| if *n == 1 { txt("Off").to_owned() } else { format!("{n}x") };
    fila(&mut d, "resolution", "Resolution", MEDIDAS.iter().map(|(x, y)| format!("{x} x {y}")).collect(), MEDIDAS.iter().position(|m| *m == a.medida));
    fila(&mut d, "window_mode", "DisplayMode", vec![txt("Windowed").into(), txt("BorderlessFullscreen").into()], Some(a.completa.into()));
    fila(&mut d, "fps_cap", "FPSLimit", LIMITES.iter().map(fps).collect(), LIMITES.iter().position(|l| *l == a.limite));
    fila(&mut d, "antialiasing", "AntiAliasing", SUAVIZADOS.iter().map(puntos).collect(), SUAVIZADOS.iter().position(|s| *s == a.suavizado));
    fila(&mut d, "graphics_quality", "GraphicsQuality", CALIDADES.iter().map(|c| txt(c.1).to_owned()).collect(), CALIDADES.iter().position(|c| c.0 == a.calidad));
    fila(&mut d, "language", "Language", IDIOMAS.iter().map(|i| i.1.to_owned()).collect(), IDIOMAS.iter().position(|i| i.0 == a.idioma));
    let marcas: [(&str, &str, &str, bool); 6] = [
        ("vsync_label", "VSync", "vsync_enabled", a.vsync),
        ("disable_particles_label", "DisableParticles", "disable_particles", a.sin_particulas),
        ("disable_boids_label", "DisableAmbientWildlife", "disable_boids", a.sin_animales),
        ("disable_body_shadows_label", "DisableShadows", "disable_body_shadows", a.sin_sombras),
        ("slide_help_label", "SlideHelp", "slide_help", !a.sin_consejos),
        ("show_fps_counter_label", "ShowFPSCounter", "show_fps_counter", a.ver_fps),
    ];
    for (campo, frase, valor, puesta) in marcas {
        d.push((campo.into(), txt(frase).into()));
        d.push((valor.into(), puesta.into()));
    }
    for (campo, frase) in [
        ("tab_display_label", "Display"),
        ("tab_graphics_label", "Graphics"),
        ("tab_audio_label", "Audio"),
        ("tab_gameplay_label", "Gameplay"),
        ("tab_interface_label", "Interface"),
        ("tab_keys_label", "ControlsTab"),
        ("section_quality_label", "Quality"),
        ("section_effects_label", "Effects"),
        ("section_shadows_label", "Shadows"),
        ("sound_volume_label", "SoundVolume"),
        ("music_volume_label", "MusicVolume"),
        ("graphics_quality_tooltip", "GraphicsQualityTooltip"),
        ("antialiasing_tooltip", "AntiAliasingTooltip"),
        ("keys_hint", "ControlsTabHint"),
        ("key_action_column_label", "KeyBindingActionColumn"),
        ("key_primary_label", "KeyBindingPrimary"),
        ("key_secondary_label", "KeyBindingSecondary"),
    ] {
        d.push((campo.into(), txt(frase).into()));
    }
    d.extend([
        ("active_tab".to_owned(), (o.pestana as f64).into()),
        ("open_dropdown".into(), o.lista.map_or(-1.0, |l| l as f64).into()),
        ("resolution_shown".into(), true.into()),
        ("resolution_locked".into(), a.completa.into()),
        ("window_mode_shown".into(), true.into()),
        ("sound_volume".into(), f64::from(a.sonido).into()),
        ("music_volume".into(), f64::from(a.musica).into()),
        // Lo que aqui no se puede elegir no tiene frase, y su fila no sale.
        ("solo_con_frase".into(), true.into()),
    ]);
    if o.pestana == TECLAS_PESTANA {
        d.push(("key_rows".into(), filas_de_teclas(o, a).into()));
    }
    Valor::mapa(d)
}

fn filas_de_teclas(o: &Opciones, a: &Ajustes) -> Vec<Valor> {
    let mut filas = vec![];
    let mut grupo = "";
    for (i, accion) in ACCIONES.iter().enumerate() {
        if grupo != accion.grupo {
            grupo = accion.grupo;
            filas.push(Valor::mapa([("action", Valor::from(-1.0)), ("label", txt(grupo).into())]));
        }
        let espera = o.espera.filter(|e| e.0 == i).map(|e| e.1);
        let [una, otra] = teclas::de(accion, a);
        let tecla = |c: usize, t| if espera == Some(c) { txt("KeyBindingPress") } else { letrero(t) };
        let nota = match &o.quitada {
            Some((n, l)) if *n == i && !l.is_empty() => format!("{} {}", txt("KeyBindingRemovedFrom"), l.iter().map(|f| txt(f)).collect::<Vec<_>>().join(", ")),
            _ => String::new(),
        };
        filas.push(Valor::mapa([
            ("action", Valor::from(i as f64)),
            ("label", txt(accion.frase).into()),
            ("primary", tecla(0, una).into()),
            ("secondary", tecla(1, otra).into()),
            ("capturing", espera.map_or(-1.0, |c| c as f64).into()),
            ("note", nota.into()),
        ]));
    }
    filas
}
