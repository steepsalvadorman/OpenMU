//! Los dos idiomas del programa. Cada texto se escribe junto a su traduccion, para que no falte ninguna.

use crate::{Datos, ajustes::Ajustes, bolsa::Bolsa, charla::Panel, comunidad::Grupo, gremio::Gremio, mapas::{Lugares, Terreno}, misiones::{Encargos, Textos}};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Idioma {
    Espanol,
    Ingles,
}

impl Default for Idioma {
    /// El de Windows, si es uno de los dos; para los demas, ingles.
    fn default() -> Self {
        if sys_locale::get_locale().is_none_or(|l| l.to_lowercase().starts_with("es")) { Self::Espanol } else { Self::Ingles }
    }
}

static INGLES: AtomicBool = AtomicBool::new(false);

pub fn poner(i: Idioma) {
    INGLES.store(i == Idioma::Ingles, Ordering::Relaxed);
}

pub fn ingles() -> bool {
    INGLES.load(Ordering::Relaxed)
}

/// Como llaman a este idioma los archivos de datos.
pub fn codigo() -> &'static str {
    di("es", "en")
}

pub fn di(es: &'static str, en: &'static str) -> &'static str {
    if ingles() { en } else { es }
}

/// Una frase del cliente original, tal cual, por su nombre en `textos.json`.
pub fn txt(nombre: &str) -> &'static str {
    mu_datos::detalle::frase(nombre, codigo())
}

/// Una frase del original con sus huecos rellenos.
pub fn con(nombre: &str, huecos: &[&dyn std::fmt::Display]) -> String {
    mu_datos::detalle::rellena(nombre, codigo(), huecos)
}

/// Un `format!` con sus dos idiomas.
macro_rules! frase {
    ($es:literal, $en:literal $($resto:tt)*) => {
        if $crate::idioma::ingles() { format!($en $($resto)*) } else { format!($es $($resto)*) }
    };
}
pub(crate) use frase;

pub struct IdiomaPlugin;

impl Plugin for IdiomaPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreUpdate, cambiar.run_if(resource_changed::<Ajustes>));
    }
}

/// Al cambiar de idioma se vuelven a leer los textos del juego y se pintan de nuevo las ventanas abiertas.
#[allow(clippy::too_many_arguments)]
fn cambiar(
    ajustes: Res<Ajustes>,
    datos: Res<Datos>,
    mut antes: Local<Option<Idioma>>,
    mut lugares: ResMut<Lugares>,
    terreno: Option<ResMut<Terreno>>,
    mut textos: ResMut<Textos>,
    mut bolsa: ResMut<Bolsa>,
    mut panel: ResMut<Panel>,
    mut encargos: ResMut<Encargos>,
    mut gremios: ResMut<Gremio>,
    mut party: ResMut<Grupo>,
) {
    // Al arrancar ya se leyo todo en el idioma elegido.
    if antes.replace(ajustes.idioma).is_none_or(|a| a == ajustes.idioma) {
        return;
    }
    poner(ajustes.idioma);
    *textos = Textos::cargar(&datos.0);
    if let Ok(nuevos) = mu_datos::catalogo::lugares(&datos.0, codigo()) {
        let nombre = |carpeta: u16| nuevos.iter().find(|l| l.carpeta == carpeta).map(|l| l.nombre.clone());
        // Solo cambia el nombre: avisar del cambio volveria a cargar el mapa.
        for l in &mut lugares.bypass_change_detection().todos {
            l.nombre = nombre(l.carpeta).unwrap_or_default();
        }
        if let Some(mut t) = terreno {
            let l = &mut t.bypass_change_detection().lugar;
            l.nombre = nombre(l.carpeta).unwrap_or_default();
        }
    }
    bolsa.set_changed();
    panel.set_changed();
    encargos.set_changed();
    gremios.set_changed();
    party.set_changed();
}
