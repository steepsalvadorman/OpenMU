//! Volver a entrar solo cuando se corta la conexion: la misma cuenta y el mismo personaje.

use crate::{
    idioma::{di, frase},
    mundo::{Aviso, ElegirPersonaje, Fase, PedirEntrada, Personajes, Red, Conectando, dejar_de_conectar},
    pantallas::{Abierta, Suceso},
};
use bevy::prelude::*;
use mu_rml::Valor;

/// Las esperas entre un intento y el siguiente, en segundos: unos tres minutos en total.
const ESPERAS: [f32; 10] = [2.0, 5.0, 10.0, 15.0, 20.0, 20.0, 25.0, 25.0, 30.0, 30.0];
/// Lo que puede tardar una entrada antes de darla por perdida.
const PACIENCIA: f32 = 25.0;

/// La clave solo vive en la memoria, mientras dura la partida.
#[derive(Resource)]
pub struct Volver {
    acceso: (String, String),
    personaje: String,
    intento: usize,
    espera: f32,
    /// Cuanto hace que se pidio entrar.
    pedido: Option<f32>,
    elegido: bool,
}

impl Volver {
    pub fn nuevo(acceso: (String, String), personaje: String) -> Self {
        Self { acceso, personaje, intento: 0, espera: ESPERAS[0], pedido: None, elegido: false }
    }

    /// Pasa al siguiente intento. Dice si queda alguno.
    fn otro(&mut self) -> bool {
        self.intento += 1;
        (self.pedido, self.elegido) = (None, false);
        ESPERAS.get(self.intento).map(|e| self.espera = *e).is_some()
    }
}

#[derive(Component)]
struct Ventana;

pub struct VolverPlugin;

impl Plugin for VolverPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (seguir.run_if(resource_exists::<Volver>), pintar.run_if(resource_exists::<Volver>)).chain())
            .add_systems(Update, |mut commands: Commands, v: Query<Entity, With<Ventana>>, hay: Option<Res<Volver>>| {
                if hay.is_none() {
                    v.iter().for_each(|e| commands.entity(e).try_despawn());
                }
            });
    }
}

fn seguir(
    mut commands: Commands,
    mut v: ResMut<Volver>,
    tiempo: Res<Time<Real>>,
    fase: Res<State<Fase>>,
    personajes: Res<Personajes>,
    (red, tarea): (Option<Res<Red>>, Option<Res<Conectando>>),
    teclas: Res<ButtonInput<KeyCode>>,
    mut sucesos: MessageReader<Suceso>,
    mut pedir: MessageWriter<PedirEntrada>,
    mut elegir: MessageWriter<ElegirPersonaje>,
    mut aviso: ResMut<Aviso>,
) {
    if *fase.get() == Fase::Mundo && red.is_some() {
        commands.remove_resource::<Volver>();
        return;
    }
    if teclas.just_pressed(KeyCode::Escape) || sucesos.read().any(|s| s.nombre == "reconnect_cancel") {
        aviso.0.clear();
        dejar_de_conectar(&mut commands);
        commands.remove_resource::<Volver>();
        return;
    }
    let Some(hace) = &mut v.pedido else {
        v.espera -= tiempo.delta_secs();
        if v.espera <= 0.0 {
            v.pedido = Some(0.0);
            pedir.write(PedirEntrada { usuario: v.acceso.0.clone(), clave: v.acceso.1.clone() });
        }
        return;
    };
    *hace += tiempo.delta_secs();
    let hace = *hace;
    // La peticion tarda un fotograma en empezar.
    let fallo = hace > 0.5 && red.is_none() && tarea.is_none();
    if fallo || hace > PACIENCIA {
        dejar_de_conectar(&mut commands);
        if !v.otro() {
            commands.remove_resource::<Volver>();
        }
    } else if *fase.get() == Fase::Personajes && !v.elegido && !personajes.0.is_empty() {
        v.elegido = true;
        elegir.write(ElegirPersonaje(v.personaje.clone()));
    }
}

fn pintar(mut commands: Commands, v: Res<Volver>, aviso: Res<Aviso>, mut ventana: Query<&mut Abierta, With<Ventana>>) {
    let total: f32 = ESPERAS.get(v.intento).copied().unwrap_or(1.0);
    let (paso, cuenta, lleno) = match v.pedido {
        None => (aviso.0.clone(), frase!("Otro intento en {:.0} s", "Trying again in {:.0} s", v.espera.max(0.0).ceil()), 1.0 - v.espera.max(0.0) / total),
        Some(_) => (di("Entrando...", "Entering...").into(), String::new(), 1.0),
    };
    let datos = Valor::mapa([
        ("root_x", Valor::Numero(205.0)),
        ("root_y", 179.0.into()),
        ("root_scale", 1.0.into()),
        ("dim_alpha", 0.45.into()),
        ("text_px", 8.0.into()),
        ("bold_text_px", 9.0.into()),
        ("progress_width", f64::from((lleno * 30.0).round() * 5.0).into()),
        ("title_text", frase!("Se cortó la conexión ({}/{})", "Connection lost ({}/{})", v.intento + 1, ESPERAS.len()).into()),
        ("step_text", paso.chars().take(48).collect::<String>().into()),
        ("countdown_text", cuenta.into()),
    ]);
    if let Ok(mut a) = ventana.single_mut() {
        if a.datos != datos {
            a.datos = datos;
        }
        return;
    }
    commands.spawn((
        Ventana,
        Abierta { nombre: "reconnect_dialog", datos },
        Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: percent(100), height: percent(100), ..default() },
        GlobalZIndex(50),
        Pickable::IGNORE,
    ));
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_intentos_se_acaban() {
        let mut v = Volver::nuevo(("a".into(), "b".into()), "c".into());
        let mut n = 1;
        while v.otro() {
            n += 1;
        }
        assert_eq!(n, ESPERAS.len());
    }
}
