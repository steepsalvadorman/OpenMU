//! Cliente de MU en Rust: los mapas del juego con un personaje, sobre los datos originales.
//!
//! Clic para caminar, rueda para acercar la camara, AvPag y RePag para cambiar de mapa.

mod acciones;
mod actores;
mod bolsa;
mod camara;
mod charla;
mod comunidad;
mod dialogos;
mod combate;
mod efectos;
mod ejes;
mod entrada;
mod figuras;
mod gremio;
mod guion;
mod hud;
mod iconos;
mod mapa;
mod mapas;
mod medir;
mod misiones;
mod mundo;
mod pantallas;
mod preparar;
mod ventanas;
mod vestuario;

use bevy::{asset::AssetPlugin, prelude::*, window::PresentMode};
use std::{collections::HashSet, path::{Path, PathBuf}};

/// La carpeta `Data` del juego.
#[derive(Resource)]
pub struct Datos(pub PathBuf);

/// Los mapas del servidor que son interiores, sin sol.
#[derive(Resource)]
pub struct Interiores(pub HashSet<u8>);

#[derive(Resource)]
pub struct Opciones {
    pub casilla: Option<(i32, i32)>,
    pub destino: Option<(i32, i32)>,
    pub captura: Option<PathBuf>,
    pub segundos: f32,
    pub recorrer: Option<PathBuf>,
    pub vueltas: usize,
    /// Sin parar en cada mapa, para buscar fugas.
    pub prisa: bool,
}

/// `MU_DATA`, la carpeta `Data` junto al programa o, en desarrollo, la del cliente original.
fn carpeta_datos() -> PathBuf {
    let junto = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("Data")));
    std::env::var_os("MU_DATA")
        .map(PathBuf::from)
        .or(junto.filter(|p| p.is_dir()))
        .unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../MuMain/src/bin/Data")))
}

/// Los interiores segun la tabla de aspecto del cliente original. Sin ella, todos los mapas tienen sol.
fn interiores(datos: &Path) -> HashSet<u8> {
    let tabla: serde_json::Value = std::fs::read(datos.join("Render/Look.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let mapas = tabla.get("maps").and_then(|m| m.as_array()).cloned().unwrap_or_default();
    mapas
        .iter()
        .filter(|m| matches!(m.get("environment").and_then(|e| e.as_str()), Some("enclosed" | "underwater")))
        .filter_map(|m| m.get("maps")?.as_array())
        .flatten()
        .filter_map(|n| u8::try_from(n.as_u64()?).ok())
        .collect()
}

fn main() -> AppExit {
    let argumentos: Vec<String> = std::env::args().collect();
    let valor = |clave: &str| argumentos.iter().position(|a| a == clave).and_then(|i| argumentos.get(i + 1));
    let numero = |clave: &str| valor(clave).and_then(|v| v.parse::<usize>().ok());
    let casilla = |clave: &str| {
        let (x, y) = valor(clave)?.split_once(',')?;
        Some((x.parse().ok()?, y.parse().ok()?))
    };
    let mapa = numero("--mapa").unwrap_or(0);
    let opciones = Opciones {
        casilla: casilla("--casilla").or((mapa == 0).then_some((139, 133))),
        destino: casilla("--destino"),
        captura: valor("--captura").map(PathBuf::from),
        segundos: valor("--segundos").and_then(|s| s.parse().ok()).unwrap_or(12.0),
        recorrer: valor("--recorrer").map(PathBuf::from),
        vueltas: numero("--vueltas").unwrap_or(1),
        prisa: argumentos.iter().any(|a| a == "--prisa"),
    };
    // `--mapa`, `--recorrer` o `--sin-red` miran los mapas sin servidor.
    let sin_red = argumentos.iter().any(|a| matches!(a.as_str(), "--sin-red" | "--mapa" | "--recorrer" | "--casilla"));
    let servidor = mundo::Servidor {
        direccion: valor("--servidor").cloned().unwrap_or_else(|| "localhost".into()),
        puerto: valor("--puerto").and_then(|p| p.parse().ok()).unwrap_or(mu_red::sesion::PUERTO),
    };
    let automatico = mundo::Automatico {
        // La clave no va en la linea de ordenes, donde la veria cualquier programa.
        cuenta: valor("--cuenta").map(|c| (c.clone(), std::env::var("MU_CLAVE").unwrap_or_else(|_| c.clone()))),
        personaje: valor("--personaje").cloned(),
    };
    let vsync = !argumentos.iter().any(|a| a == "--sin-vsync");

    let datos = carpeta_datos();
    let datos = std::path::absolute(&datos).unwrap_or(datos);
    let todos = match mu_datos::catalogo::lugares(&datos, "es") {
        Ok(l) => l,
        Err(e) => {
            eprintln!("No se encuentran los datos del juego: {e}");
            return AppExit::error();
        }
    };
    let elegido = todos.iter().position(|l| l.mapas.iter().any(|&m| usize::from(m) == mapa)).unwrap_or(0);

    let mut app = App::new();
    if let Some(g) = valor("--guion") {
        app.insert_resource(guion::Guion::nuevo(g));
    }
    if !cfg!(debug_assertions) {
        // Al jugador, el fallo de un sistema le queda en el registro; al desarrollar, cierra el programa para verlo.
        app.set_error_handler(bevy::ecs::error::error);
    }
    app.add_plugins(
            DefaultPlugins
                .set(AssetPlugin { file_path: datos.to_string_lossy().into_owned(), ..default() })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "MU en Rust".into(),
                        resolution: (1024, 768).into(),
                        present_mode: if vsync { PresentMode::AutoVsync } else { PresentMode::Immediate },
                        ..default()
                    }),
                    ..default()
                }),
        )
        .insert_resource(Interiores(interiores(&datos)))
        .insert_resource(Datos(datos))
        .insert_resource(opciones)
        .insert_resource(mapas::Lugares { todos, elegido })
        .add_plugins((
            mundo::MundoPlugin,
            entrada::EntradaPlugin,
            ventanas::VentanasPlugin,
            efectos::EfectosPlugin,
            mapas::MapasPlugin,
            actores::ActoresPlugin,
            figuras::FigurasPlugin,
            camara::CamaraPlugin,
            hud::HudPlugin,
            medir::MedirPlugin,
            guion::GuionPlugin,
            combate::CombatePlugin,
            (bolsa::BolsaPlugin, iconos::IconosPlugin, charla::CharlaPlugin, comunidad::ComunidadPlugin, dialogos::DialogosPlugin, gremio::GremioPlugin, misiones::MisionesPlugin, mapa::MapaPlugin, pantallas::PantallasPlugin),
        ))
        .insert_resource(servidor)
        .insert_resource(automatico)
        .add_systems(Startup, move |mut commands: Commands, mut fase: ResMut<NextState<mundo::Fase>>| {
            if sin_red {
                commands.spawn((
                    actores::Heroe,
                    actores::Actor::en(0, 128, 128, 1),
                    actores::de_muestra(),
                    Transform::from_scale(Vec3::splat(0.9 * ejes::U)),
                    Visibility::default(),
                ));
            } else {
                fase.set(mundo::Fase::Entrada);
            }
        })
        .run()
}
