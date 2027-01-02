//! Lo que elige el jugador: volumen, calidad y pantalla completa. Se guarda en su carpeta de datos de programa.

use crate::idioma::Idioma;
use bevy::{prelude::*, render::view::Msaa, window::{MonitorSelection, PresentMode, PrimaryWindow, WindowMode}};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf, time::{Duration, Instant}};

/// Lo que se puede elegir en cada lista de la ventana de opciones.
pub const MEDIDAS: [(u16, u16); 9] = [(800, 600), (1024, 768), (1280, 720), (1280, 1024), (1366, 768), (1600, 900), (1920, 1080), (2560, 1440), (3840, 2160)];
pub const LIMITES: [u16; 6] = [24, 30, 60, 120, 144, 0];
/// Las que valen en cualquier tarjeta.
pub const SUAVIZADOS: [u8; 2] = [1, 4];

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Calidad {
    /// Sin sombras, hierba ni brillo de pantalla: para graficas integradas.
    Baja,
    Media,
    #[default]
    Alta,
}

#[derive(Resource, Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Ajustes {
    /// De 0 a 10.
    pub sonido: u8,
    pub musica: u8,
    pub calidad: Calidad,
    pub completa: bool,
    pub idioma: Idioma,
    /// La ventana, si no ocupa toda la pantalla.
    pub medida: (u16, u16),
    pub vsync: bool,
    /// Imagenes por segundo como mucho; cero, sin limite.
    pub limite: u16,
    /// Las muestras de cada punto; con una, los bordes salen a escalones.
    pub suavizado: u8,
    pub sin_particulas: bool,
    pub sin_animales: bool,
    pub sin_sombras: bool,
    /// Sin la tira de consejos de arriba.
    pub sin_consejos: bool,
    pub ver_fps: bool,
    /// Las teclas que no son las de fabrica, por accion: la primera y la segunda.
    pub teclas: BTreeMap<String, [String; 2]>,
    /// Si se guarda la cuenta entre una vez y otra, y la que es.
    pub recordar: bool,
    pub cuenta: String,
}

impl Default for Ajustes {
    fn default() -> Self {
        Self {
            sonido: 6,
            musica: 4,
            calidad: Calidad::Alta,
            completa: false,
            idioma: Idioma::default(),
            medida: (1024, 768),
            vsync: true,
            limite: 0,
            suavizado: 4,
            sin_particulas: false,
            sin_animales: false,
            sin_sombras: false,
            sin_consejos: false,
            ver_fps: false,
            teclas: BTreeMap::new(),
            recordar: false,
            cuenta: String::new(),
        }
    }
}

/// La carpeta del jugador: sus ajustes y el registro.
pub fn carpeta() -> Option<PathBuf> {
    let de = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    // En Windows, `%APPDATA%`; en Linux, `~/.config` si no se dice otra.
    let base = if cfg!(windows) { de("APPDATA") } else { de("XDG_CONFIG_HOME").or_else(|| Some(de("HOME")?.join(".config"))) };
    Some(base?.join("mu-rust"))
}

/// Donde va la clave de la cuenta, si el jugador pide que se recuerde. Aparte de los ajustes, y solo la puede leer el.
fn archivo_clave() -> Option<PathBuf> {
    Some(carpeta()?.join("clave.txt"))
}

pub fn leer_clave() -> Option<String> {
    std::fs::read_to_string(archivo_clave()?).ok().filter(|c| !c.is_empty())
}

/// Sin clave, olvida la que hubiera.
pub fn guardar_clave(clave: Option<&str>) {
    let Some(a) = archivo_clave() else { return };
    let Some(clave) = clave else {
        // Si no habia ninguna, no hay nada que borrar.
        let _ = std::fs::remove_file(a);
        return;
    };
    let escribir = || -> std::io::Result<()> {
        use std::io::Write;
        if let Some(d) = a.parent() {
            std::fs::create_dir_all(d)?;
        }
        let mut como = std::fs::OpenOptions::new();
        como.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut como, 0o600);
        como.open(&a)?.write_all(clave.as_bytes())
    };
    if let Err(e) = escribir() {
        warn!("No se pudo guardar la clave: {e}");
    }
}

fn archivo() -> Option<PathBuf> {
    Some(carpeta()?.join("ajustes.json"))
}

impl Ajustes {
    /// Un archivo roto o que falta da los ajustes de fabrica.
    pub fn leer() -> Self {
        archivo().and_then(|a| serde_json::from_slice(&std::fs::read(a).ok()?).ok()).unwrap_or_default()
    }

    fn guardar(&self) {
        let Some(a) = archivo() else { return };
        let escribir = || -> std::io::Result<()> {
            if let Some(d) = a.parent() {
                std::fs::create_dir_all(d)?;
            }
            std::fs::write(&a, serde_json::to_vec_pretty(self)?)
        };
        if let Err(e) = escribir() {
            warn!("No se pudieron guardar los ajustes en {}: {e}", a.display());
        }
    }
}

/// Las sombras del sol y la hierba dependen de la calidad.
#[derive(Component)]
pub struct Hierba;

pub struct AjustesPlugin;

impl Plugin for AjustesPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Ajustes::leer())
            .add_systems(Last, esperar)
            .add_systems(Update, (guardar.run_if(resource_changed::<Ajustes>), aplicar, (esconder_hierba, apagar_sombras)));
    }
}

fn guardar(a: Res<Ajustes>) {
    if !a.is_added() {
        a.guardar();
    }
}

fn aplicar(
    mut commands: Commands,
    a: Res<Ajustes>,
    mut ventana: Single<&mut Window, With<PrimaryWindow>>,
    camara: Query<Entity, With<crate::camara::CamaraMapa>>,
    mut puesto: Local<Option<Ajustes>>,
) {
    let Ok(c) = camara.single() else { return };
    if puesto.as_ref() == Some(&*a) {
        return;
    }
    let antes = puesto.replace(a.clone());
    commands.entity(c).insert(if a.calidad == Calidad::Alta && a.suavizado > 1 { Msaa::Sample4 } else { Msaa::Off });
    // Al arrancar mandan las medidas y la sincronia con las que se abrio, que pueden venir de fuera.
    let Some(antes) = antes else {
        if a.completa {
            ventana.mode = WindowMode::BorderlessFullscreen(MonitorSelection::Current);
        }
        return;
    };
    if antes.vsync != a.vsync {
        ventana.present_mode = if a.vsync { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync };
    }
    if antes.medida != a.medida && !a.completa {
        let (x, y) = a.medida;
        ventana.resolution.set(x.into(), y.into());
    }
    let modo = if a.completa { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed };
    if ventana.mode != modo {
        ventana.mode = modo;
    }
}

/// El limite de imagenes por segundo: lo que sobra de cada una se duerme.
fn esperar(a: Res<Ajustes>, mut antes: Local<Option<Instant>>) {
    if a.limite > 0 && let Some(t) = *antes {
        let dura = Duration::from_secs_f64(1.0 / f64::from(a.limite));
        std::thread::sleep(dura.saturating_sub(t.elapsed()));
    }
    *antes = Some(Instant::now());
}

fn esconder_hierba(a: Res<Ajustes>, nuevas: Query<(), Added<Hierba>>, mut hierba: Query<&mut Visibility, With<Hierba>>) {
    if a.is_changed() || !nuevas.is_empty() {
        for mut v in &mut hierba {
            v.set_if_neq(if a.calidad == Calidad::Baja { Visibility::Hidden } else { Visibility::Inherited });
        }
    }
}

/// Con calidad baja los cuerpos no dejan sombra en el suelo; en Icaro y en Kalima, nunca.
fn apagar_sombras(a: Res<Ajustes>, terreno: Option<Res<crate::mapas::Terreno>>, nuevas: Query<(), Added<crate::figuras::EnElSuelo>>, mut sombras: Query<&mut Visibility, With<crate::figuras::EnElSuelo>>) {
    if a.is_changed() || !nuevas.is_empty() || terreno.as_ref().is_some_and(|t| t.is_changed()) {
        let sin = terreno.is_some_and(|t| t.lugar.mapas.iter().any(|m| matches!(m, 10 | 24..=29 | 36)));
        for mut v in &mut sombras {
            v.set_if_neq(if sin || a.sin_sombras || a.calidad == Calidad::Baja { Visibility::Hidden } else { Visibility::Inherited });
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_que_falta_es_lo_de_fabrica() {
        let a: Ajustes = serde_json::from_str("{\"musica\": 2}").unwrap_or_default();
        assert_eq!(a, Ajustes { musica: 2, ..Ajustes::default() });
        assert!(LIMITES.contains(&a.limite) && SUAVIZADOS.contains(&a.suavizado) && MEDIDAS.contains(&a.medida));
    }
}
