//! Los creditos del juego (`CCreditWin`), con sus nombres de `Local/credit.bmd`.

use crate::{mundo::Fase, pantallas::{Abierta, Adornar, Pieza, Suceso}};
use bevy::prelude::*;
use mu_rml::Valor;

const CLAVE: [u8; 3] = [0xFC, 0xCF, 0xAB];
const NOMBRE: usize = 32;
const LAMINAS: usize = 8;
/// Lo que corren, en segundos: el original cuenta cinco veces mas deprisa de lo que dicen sus tiempos.
const APARECE: f32 = 1.0 / 5.0;
const SE_VEN: f32 = 2.3 / 5.0;
const LAMINA_APARECE: f32 = 2.0 / 5.0;
const LAMINA_SE_VE: f32 = 22.0 / 5.0;

/// Un grupo de nombres que salen a la vez, con su departamento y su equipo.
#[derive(Clone, PartialEq, Debug, Default)]
struct Grupo {
    departamento: String,
    equipo: String,
    nombres: Vec<String>,
}

/// Los creditos que se estan viendo, y cuanto llevan.
#[derive(Resource)]
pub struct Creditos {
    grupos: Vec<Grupo>,
    lleva: f32,
    /// Cuanto se ve ahora cada pieza.
    luces: [(&'static str, f32); 5],
}

#[derive(Component)]
struct Ventana;

pub struct CreditosPlugin;

impl Plugin for CreditosPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (pasar.run_if(resource_exists::<Creditos>), quitar.run_if(resource_removed::<Creditos>)).run_if(in_state(Fase::Entrada)))
            .add_systems(PostUpdate, encender.in_set(Adornar).run_if(resource_exists::<Creditos>))
            .add_systems(OnExit(Fase::Entrada), |mut commands: Commands| commands.remove_resource::<Creditos>());
    }
}

/// Cada uno lleva delante su clase: uno el departamento, dos el equipo, tres un nombre y cero el final.
fn leer(b: &[u8]) -> Vec<Grupo> {
    let claro: Vec<u8> = b.iter().zip(CLAVE.iter().cycle()).map(|(b, c)| b ^ c).collect();
    let (items, _) = claro.as_chunks::<{ NOMBRE + 1 }>();
    let mut grupos = vec![];
    let mut g = Grupo::default();
    for [clase, nombre @ ..] in items {
        let t = String::from_utf8_lossy(nombre.split(|b| *b == 0).next().unwrap_or_default()).trim().to_owned();
        // De cuatro en cuatro como mucho, y de tres en los del original, que se salta el cuarto.
        if !g.nombres.is_empty() && (*clase != 3 || g.nombres.len() == 3) {
            grupos.push(g.clone());
            g.nombres.clear();
        }
        match clase {
            1 => (g.departamento, g.equipo) = (t, String::new()),
            2 => g.equipo = t,
            3 => g.nombres.push(t),
            _ => break,
        }
    }
    grupos
}

pub fn abrir(commands: &mut Commands, datos: &std::path::Path) {
    let grupos = mu_datos::hallar(&datos.join("Local/credit.bmd")).and_then(|r| std::fs::read(r).ok()).map(|b| leer(&b)).unwrap_or_default();
    if grupos.is_empty() {
        warn!("No se han podido leer los creditos");
        return;
    }
    commands.insert_resource(Creditos { grupos, lleva: 0.0, luces: [("", 0.0); 5] });
}

/// Cuanto se ve algo que aparece, se queda y se va.
fn luz(t: f32, aparece: f32, queda: f32) -> f32 {
    (t / aparece).min((2.0 * aparece + queda - t) / aparece).clamp(0.0, 1.0)
}

fn pasar(mut commands: Commands, tiempo: Res<Time<Real>>, mut teclas: ResMut<ButtonInput<KeyCode>>, mut sucesos: MessageReader<Suceso>, mut c: ResMut<Creditos>, mut ventana: Query<&mut Abierta, With<Ventana>>) {
    c.lleva += tiempo.delta_secs();
    let dura = 2.0 * APARECE + SE_VEN;
    let n = (c.lleva / dura) as usize;
    let cierra = teclas.just_pressed(KeyCode::Escape);
    if cierra || sucesos.read().any(|s| s.nombre == "creditwin_close_click") || n >= c.grupos.len() {
        // Este Esc no abre tambien el menu.
        teclas.clear_just_pressed(KeyCode::Escape);
        commands.remove_resource::<Creditos>();
        return;
    }
    let Some(g) = c.grupos.get(n) else { return };
    let t = c.lleva - n as f32 * dura;
    let brilla = luz(t, APARECE, SE_VEN);
    // El departamento y el equipo se quedan mientras no cambien.
    let fijo = |de: fn(&Grupo) -> &String| {
        let igual = |i: Option<usize>| i.and_then(|i| c.grupos.get(i)).is_some_and(|o| de(o) == de(g));
        let (antes, despues) = (igual(n.checked_sub(1)), igual(Some(n + 1)));
        if (antes && t < APARECE) || (despues && t > APARECE) { 1.0 } else { brilla }
    };
    let una = 2.0 * LAMINA_APARECE + LAMINA_SE_VE;
    let lamina = (c.lleva / una) as usize % LAMINAS + 1;
    let datos = Valor::mapa([
        ("department", Valor::from(g.departamento.as_str())),
        ("team", g.equipo.as_str().into()),
        ("names", g.nombres.iter().map(|n| Valor::mapa([("text", n.as_str())])).collect::<Vec<_>>().into()),
        ("illust_left_decorator", format!("image(illust-im{lamina}-1)").into()),
        ("illust_right_decorator", format!("image(illust-im{lamina}-2)").into()),
    ]);
    // La luz de cada pieza cambia sin volver a montar la pantalla.
    c.luces = [("credit_department", fijo(|g| &g.departamento)), ("credit_team", fijo(|g| &g.equipo)), ("credit_names", brilla), ("illust_left", luz(c.lleva % una, LAMINA_APARECE, LAMINA_SE_VE)), ("illust_right", luz(c.lleva % una, LAMINA_APARECE, LAMINA_SE_VE))];
    match ventana.single_mut() {
        Ok(mut v) => {
            if v.datos != datos {
                v.datos = datos;
            }
        }
        Err(_) => _ = commands.spawn((Ventana, DespawnOnExit(Fase::Entrada), GlobalZIndex(super::PLANO_MENSAJE - 1), BackgroundColor(Color::BLACK), Abierta { nombre: "credit_win", datos }, crate::ventanas::Tapa, super::entera())),
    }
}

fn encender(c: Res<Creditos>, piezas: Query<(Entity, &Pieza)>, hijos: Query<&Children>, mut imagenes: Query<&mut ImageNode>, mut letras: Query<&mut TextColor>) {
    for (e, p) in piezas.iter().filter(|(_, p)| p.pantalla == "credit_win") {
        let Some(&(_, v)) = c.luces.iter().find(|l| l.0 == p.id) else { continue };
        if let Ok(mut i) = imagenes.get_mut(e) {
            i.color.set_alpha(v);
        }
        for h in hijos.iter_descendants(e) {
            if let Ok(mut l) = letras.get_mut(h) {
                l.0.set_alpha(v);
            }
        }
    }
}

fn quitar(mut commands: Commands, ventana: Query<Entity, With<Ventana>>) {
    ventana.iter().for_each(|e| commands.entity(e).try_despawn());
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_los_grupos() {
        let item = |clase: u8, n: &str| {
            let mut v = vec![clase];
            v.extend(n.bytes());
            v.resize(NOMBRE + 1, 0);
            v
        };
        let claro: Vec<u8> = [item(1, "Arte"), item(2, "3D"), item(3, "a"), item(3, "b"), item(2, "2D"), item(3, "c"), item(0, "")].concat();
        let cifrado: Vec<u8> = claro.iter().zip(CLAVE.iter().cycle()).map(|(b, c)| b ^ c).collect();
        let g = leer(&cifrado);
        assert_eq!(g.len(), 2);
        assert_eq!(g.last(), Some(&Grupo { departamento: "Arte".into(), equipo: "2D".into(), nombres: vec!["c".into()] }));
    }

    #[test]
    fn la_luz_sube_y_baja() {
        assert_eq!([0.0, 0.5, 1.0, 2.0, 3.5, 4.0].map(|t| luz(t, 1.0, 2.0)), [0.0, 0.5, 1.0, 1.0, 0.5, 0.0]);
    }
}
