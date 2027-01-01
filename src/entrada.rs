//! Las pantallas antes del mundo: la cuenta y la eleccion de personaje.

use crate::{
    mundo::{Aviso, CrearPersonaje, ElegirPersonaje, Fase, PedirEntrada, Personajes, Servidor},
    ventanas::{CLARO, Cuadro, ORO, boton, cuadro, letra, panel},
    vestuario,
};
use bevy::{input_focus::{FocusCause, InputFocus}, prelude::*, text::EditableText};

pub struct EntradaPlugin;

impl Plugin for EntradaPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<PulsarEntrar>()
            .add_observer(pulsar)
            .add_systems(OnEnter(Fase::Entrada), crear_entrada)
            .add_systems(OnEnter(Fase::Personajes), crear_personajes)
            .add_systems(
                Update,
                (
                    mostrar_aviso,
                    enviar_entrada.run_if(in_state(Fase::Entrada)),
                    crear_personajes.run_if(resource_changed::<Personajes>).run_if(in_state(Fase::Personajes)),
                ),
            );
    }
}

#[derive(Component)]
struct TextoAviso;

#[derive(Message)]
struct PulsarEntrar;

#[derive(Component)]
struct BotonEntrar;

#[derive(Component)]
struct BotonPersonaje(String);

#[derive(Component)]
struct BotonCrear(u8);

#[derive(Component)]
struct PantallaPersonajes;

fn fondo() -> Node {
    Node { width: percent(100), height: percent(100), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }
}

fn crear_entrada(mut commands: Commands, servidor: Res<Servidor>, mut foco: ResMut<InputFocus>) {
    let mut primero = None;
    commands.spawn((DespawnOnExit(Fase::Entrada), fondo())).with_children(|f| {
        f.spawn(panel(Node { width: px(220), align_items: AlignItems::Center, ..default() })).with_children(|p| {
            p.spawn(letra("MU en Rust", 15.0, ORO));
            p.spawn(letra(format!("Servidor: {}", servidor.direccion), 8.0, CLARO));
            p.spawn(letra("Cuenta", 9.0, CLARO));
            primero = Some(cuadro(p, 0, 10, false, ""));
            p.spawn(letra("Clave", 9.0, CLARO));
            cuadro(p, 1, 20, true, "");
            p.spawn((BotonEntrar, boton(170.0))).with_child(letra("Entrar", 10.0, ORO));
            p.spawn((TextoAviso, letra("", 8.0, Color::srgb(1.0, 0.7, 0.5))));
        });
    });
    if let Some(e) = primero {
        foco.set(e, FocusCause::Navigated);
    }
}

fn mostrar_aviso(aviso: Res<Aviso>, mut textos: Query<&mut Text, With<TextoAviso>>) {
    for mut t in &mut textos {
        if t.0 != aviso.0 {
            t.0.clone_from(&aviso.0);
        }
    }
}

fn valor(t: &EditableText) -> String {
    t.value().into_iter().collect()
}

/// Enter o el boton envian la cuenta.
fn enviar_entrada(
    teclas: Res<ButtonInput<KeyCode>>,
    mut pulsado: MessageReader<PulsarEntrar>,
    cuadros: Query<(&Cuadro, &EditableText)>,
    mut pedir: MessageWriter<PedirEntrada>,
) {
    if pulsado.read().last().is_none() && !teclas.just_pressed(KeyCode::Enter) {
        return;
    }
    let de = |orden: u8| cuadros.iter().find(|(c, _)| c.orden == orden).map(|(_, t)| valor(t)).unwrap_or_default();
    let (usuario, clave) = (de(0), de(1));
    if !usuario.is_empty() && !clave.is_empty() {
        pedir.write(PedirEntrada { usuario, clave });
    }
}

fn crear_personajes(mut commands: Commands, personajes: Res<Personajes>, viejas: Query<Entity, With<PantallaPersonajes>>) {
    for v in &viejas {
        commands.entity(v).despawn();
    }
    commands.spawn((PantallaPersonajes, DespawnOnExit(Fase::Personajes), fondo())).with_children(|f| {
        f.spawn(panel(Node { width: px(300), align_items: AlignItems::Center, ..default() })).with_children(|p| {
            p.spawn(letra("Elige un personaje", 13.0, ORO));
            for x in &personajes.0 {
                let t = format!("{}   {}   nivel {}", x.nombre, vestuario::nombre_clase(x.aspecto.clase), x.nivel);
                p.spawn((BotonPersonaje(x.nombre.clone()), boton(270.0))).with_child(letra(t, 9.0, CLARO));
            }
            if personajes.0.len() < 5 {
                p.spawn(letra("Crear uno nuevo: escribe su nombre y elige la clase", 8.0, CLARO));
                cuadro(p, 0, 10, false, "");
                p.spawn(Node { flex_wrap: FlexWrap::Wrap, justify_content: JustifyContent::Center, row_gap: px(3), column_gap: px(3), ..default() }).with_children(|c| {
                    for clase in [0, 4, 8, 12, 16, 20, 24] {
                        c.spawn((BotonCrear(clase), boton(88.0))).with_child(letra(vestuario::nombre_clase(clase), 8.0, CLARO));
                    }
                });
            }
            p.spawn((TextoAviso, letra("", 8.0, Color::srgb(1.0, 0.7, 0.5))));
        });
    });
}

/// Los botones de estas pantallas.
fn pulsar(
    clic: On<PointerClick>,
    entrar: Query<(), With<BotonEntrar>>,
    personajes: Query<&BotonPersonaje>,
    clases: Query<&BotonCrear>,
    cuadros: Query<&EditableText, With<Cuadro>>,
    mut pedir: MessageWriter<PulsarEntrar>,
    mut elegir: MessageWriter<ElegirPersonaje>,
    mut crear: MessageWriter<CrearPersonaje>,
) {
    if entrar.contains(clic.entity) {
        pedir.write(PulsarEntrar);
    } else if let Ok(b) = personajes.get(clic.entity) {
        elegir.write(ElegirPersonaje(b.0.clone()));
    } else if let Ok(b) = clases.get(clic.entity) {
        let nombre = cuadros.iter().next().map(valor).unwrap_or_default();
        if !nombre.is_empty() {
            crear.write(CrearPersonaje { nombre, clase: b.0 });
        }
    }
}
