//! Lo que elige el jugador: volumen, calidad y pantalla completa. Se guarda en su carpeta de datos de programa.

use crate::idioma::{Idioma, di, frase};
use bevy::{prelude::*, render::view::Msaa, window::{MonitorSelection, PrimaryWindow, WindowMode}};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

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
    /// Si se guarda la cuenta entre una vez y otra, y la que es.
    pub recordar: bool,
    pub cuenta: String,
}

impl Default for Ajustes {
    fn default() -> Self {
        Self { sonido: 6, musica: 4, calidad: Calidad::Alta, completa: false, idioma: Idioma::default(), recordar: false, cuenta: String::new() }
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

    /// Pasa al siguiente valor del ajuste `n`, en el orden de [`Self::filas`].
    pub fn girar(&mut self, n: usize) {
        let subir = |v: u8| if v >= 10 { 0 } else { v + 2 - v % 2 };
        match n {
            0 => self.sonido = subir(self.sonido),
            1 => self.musica = subir(self.musica),
            2 => {
                self.calidad = match self.calidad {
                    Calidad::Baja => Calidad::Media,
                    Calidad::Media => Calidad::Alta,
                    Calidad::Alta => Calidad::Baja,
                }
            }
            3 => self.completa = !self.completa,
            4 => self.idioma = if self.idioma == Idioma::Ingles { Idioma::Espanol } else { Idioma::Ingles },
            _ => {}
        }
    }

    pub fn filas(&self) -> [String; 5] {
        let volumen = |v: u8| if v == 0 { "no".to_owned() } else { v.to_string() };
        [
            frase!("Sonido: {}", "Sound: {}", volumen(self.sonido)),
            frase!("Música: {}", "Music: {}", volumen(self.musica)),
            frase!("Calidad: {}", "Quality: {}", match self.calidad {
                Calidad::Baja => di("baja", "low"),
                Calidad::Media => di("media", "medium"),
                Calidad::Alta => di("alta", "high"),
            }),
            frase!("Pantalla completa: {}", "Full screen: {}", if self.completa { di("sí", "yes") } else { "no" }),
            frase!("Idioma: {}", "Language: {}", di("español", "English")),
        ]
    }
}

/// Las sombras del sol y la hierba dependen de la calidad.
#[derive(Component)]
pub struct Hierba;

pub struct AjustesPlugin;

impl Plugin for AjustesPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Ajustes::leer())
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
    *puesto = Some(a.clone());
    commands.entity(c).insert(if a.calidad == Calidad::Alta { Msaa::Sample4 } else { Msaa::Off });
    let modo = if a.completa { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed };
    if ventana.mode != modo {
        ventana.mode = modo;
    }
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
            v.set_if_neq(if sin || a.calidad == Calidad::Baja { Visibility::Hidden } else { Visibility::Inherited });
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_ajuste_da_la_vuelta() {
        let inicio = Ajustes { sonido: 6, musica: 0, calidad: Calidad::Alta, completa: false, idioma: Idioma::Espanol, ..Ajustes::default() };
        for (n, vueltas) in [(0, 6), (1, 6), (2, 3), (3, 2), (4, 2)] {
            let mut a = inicio.clone();
            (0..vueltas).for_each(|_| a.girar(n));
            assert_eq!(a, inicio, "{n}");
        }
        assert_eq!(serde_json::from_str::<Ajustes>("{\"musica\": 2}").unwrap_or_default().musica, 2);
    }
}
