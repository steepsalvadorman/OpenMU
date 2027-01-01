//! Captura de pantalla y medidas automaticas.
//!
//! `--captura archivo.png --segundos 12` mide un mapa. `--recorrer carpeta --vueltas 2` visita todos: en la primera vuelta
//! guarda una captura de cada uno, y en todas anota tiempos y memoria en `medidas.csv`.

use crate::mapas::{Carga, Lugares, Viajar};
use bevy::{
    ecs::system::SystemParam,
    diagnostic::{DiagnosticsStore, SystemInformationDiagnosticsPlugin},
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
use std::{fmt::Write, path::PathBuf};

pub struct MedirPlugin;

impl Plugin for MedirPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(SystemInformationDiagnosticsPlugin).add_systems(Update, (medir, recorrer));
    }
}

/// Media y percentil 99, en milisegundos.
fn resumen(muestras: &mut [f32]) -> (f32, f32) {
    muestras.sort_by(f32::total_cmp);
    let media = muestras.iter().sum::<f32>() / muestras.len().max(1) as f32;
    (media, muestras.get(muestras.len() * 99 / 100).copied().unwrap_or_default())
}

fn medir(
    mut commands: Commands,
    opciones: Res<crate::Opciones>,
    tiempo: Res<Time<Real>>,
    mut muestras: Local<Vec<f32>>,
    mut hecha: Local<Option<f32>>,
    mut salir: MessageWriter<AppExit>,
) {
    let Some(archivo) = &opciones.captura else { return };
    let t = tiempo.elapsed_secs();
    // Los primeros segundos son de carga.
    if t > opciones.segundos * 0.5 {
        muestras.push(tiempo.delta_secs() * 1000.0);
    }
    match *hecha {
        None if t >= opciones.segundos => {
            let (media, p99) = resumen(&mut muestras);
            info!("MEDIDA fotogramas={} media={:.0} FPS ({media:.2} ms) p99={p99:.2} ms", muestras.len(), 1000.0 / media);
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(archivo.clone()));
            *hecha = Some(t);
        }
        Some(cuando) if t > cuando + 1.5 => {
            salir.write(AppExit::Success);
        }
        _ => {}
    }
}

/// Lo que hay cargado: si sube de una vuelta a otra, algo no se suelta.
#[derive(SystemParam)]
struct Vivos<'w, 's> {
    imagenes: Res<'w, Assets<Image>>,
    mallas: Res<'w, Assets<Mesh>>,
    materiales: Res<'w, Assets<StandardMaterial>>,
    entidades: Query<'w, 's, Entity>,
}

#[derive(Default)]
struct Recorrido {
    visitados: u32,
    llegada: f32,
    muestras: Vec<f32>,
    capturado: bool,
    tabla: String,
}

fn recorrer(
    mut commands: Commands,
    opciones: Res<crate::Opciones>,
    tiempo: Res<Time<Real>>,
    carga: Res<Carga>,
    lugares: Res<Lugares>,
    diagnosticos: Res<DiagnosticsStore>,
    vivos: Vivos,
    mut r: Local<Recorrido>,
    mut viajar: MessageWriter<Viajar>,
    mut salir: MessageWriter<AppExit>,
) {
    // Segundos para que todo este en la tarjeta grafica, y segundos de medida.
    let (reposo, medida) = if opciones.prisa { (0.12, 0.03) } else { (0.9, 0.9) };
    let Some(carpeta): Option<&PathBuf> = opciones.recorrer.as_ref() else { return };
    let (t, n) = (tiempo.elapsed_secs(), lugares.todos.len());
    if carga.numero == r.visitados {
        r.llegada = t;
        return;
    }
    let vuelta = r.visitados as usize / n.max(1);
    let pasado = t - r.llegada;
    if carga.error.is_none() && pasado < reposo + medida {
        if pasado > reposo {
            r.muestras.push(tiempo.delta_secs() * 1000.0);
        }
        if pasado > reposo * 0.9 && vuelta == 0 && !opciones.prisa && !r.capturado {
            r.capturado = true;
            let c = lugares.todos.get(lugares.elegido).map_or(0, |l| l.carpeta);
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(carpeta.join(format!("mapa_{c:02}.png"))));
        }
        return;
    }
    let (media, p99) = resumen(&mut r.muestras);
    let memoria = diagnosticos
        .get(&SystemInformationDiagnosticsPlugin::PROCESS_MEM_USAGE)
        .and_then(|d| d.value())
        .unwrap_or_default();
    if r.tabla.is_empty() {
        r.tabla.push_str("vuelta;carpeta;mapa;piezas;carga_ms;fotograma_ms;p99_ms;memoria_mb;recursos;error\n");
    }
    if let Some(l) = lugares.todos.get(lugares.elegido) {
        let recursos =
            format!("{}i {}m {}s {}e", vivos.imagenes.len(), vivos.mallas.len(), vivos.materiales.len(), vivos.entidades.iter().count());
        let error = carga.error.as_deref().unwrap_or_default();
        // Escribir en un texto no falla.
        let _ = writeln!(
            r.tabla,
            "{vuelta};{};{};{};{:.0};{media:.2};{p99:.2};{:.0};{};{error}",
            l.carpeta, l.nombre, carga.ejemplares, carga.milisegundos, memoria * 1024.0, recursos
        );
    }
    r.visitados += 1;
    r.muestras.clear();
    r.capturado = false;
    if r.visitados as usize >= n * opciones.vueltas.max(1) {
        if let Err(e) = std::fs::write(carpeta.join("medidas.csv"), &r.tabla) {
            error!("No se pudieron guardar las medidas: {e}");
        }
        salir.write(AppExit::Success);
        return;
    }
    viajar.write(Viajar((lugares.elegido + 1) % n.max(1)));
}
