//! Las pantallas antes del mundo: la cuenta y la eleccion de personaje, con sus pantallas originales.

use crate::idioma::{di, frase};
use crate::{
    actores::{Actor, Catalogos, Jugador, centro},
    combate::bajo_el_raton,
    figuras::Gesto,
    mapas::Terreno,
    mundo::{Aviso, CrearPersonaje, ElegirPersonaje, Fase, PedirEntrada, Personajes, Servidor},
    pantallas::{Abierta, Suceso},
    ventanas::{CLARO, Cuadro, ORO, Tapa, boton, cuadro, letra, panel},
    vestuario::{self, CUADROS, Estado},
};
use bevy::{input_focus::{FocusCause, InputFocus}, prelude::*, text::EditableText, window::PrimaryWindow};
use mu_rml::Valor;

pub struct EntradaPlugin;

impl Plugin for EntradaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Elegido>()
            .add_observer(pulsar)
            .add_systems(OnEnter(Fase::Entrada), crear_entrada)
            .add_systems(OnEnter(Fase::Personajes), crear_personajes)
            .add_systems(
                Update,
                (
                    mostrar_aviso,
                    (enfocar_cuenta, enviar_entrada).run_if(in_state(Fase::Entrada)),
                    (
                        alinear.run_if(resource_exists::<Terreno>),
                        senalar,
                        globos,
                        botones,
                    )
                        .chain()
                        .run_if(in_state(Fase::Personajes)),
                ),
            );
    }
}

#[derive(Component)]
struct TextoAviso;

#[derive(Component)]
struct BotonCrear(u8);

/// La ventana para crear un personaje.
#[derive(Component)]
struct Creacion;

/// Un personaje de la cuenta, de pie delante de la camara.
#[derive(Component)]
struct EnFila(usize);

#[derive(Component)]
struct Globos;

#[derive(Component)]
struct BarraPersonajes;

/// El personaje senalado en la lista.
#[derive(Resource, Default)]
struct Elegido(Option<usize>);

fn entera() -> Node {
    Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }
}

fn crear_entrada(mut commands: Commands, servidor: Res<Servidor>) {
    let datos = Valor::mapa([
        ("server_name", Valor::from(frase!("Servidor: {}", "Server: {}", servidor.direccion))),
        ("account_label", di("Cuenta", "Account").into()),
        ("password_label", di("Clave", "Password").into()),
        ("remember_me_label", di("Recordar cuenta", "Remember account").into()),
        ("save_password_label", di("Guardar clave", "Save password").into()),
        ("ok_label", di("Entrar", "Enter").into()),
        ("cancel_label", di("Salir", "Leave").into()),
    ]);
    // El panel original mide 329 por 245 de sus pixeles; el juego lo coloca en el centro.
    let (ancho, alto) = (329.0 * crate::pantallas::PIXEL, 245.0 * crate::pantallas::PIXEL);
    commands.spawn((DespawnOnExit(Fase::Entrada), Abierta { nombre: "login", datos }, Node {
        position_type: PositionType::Absolute,
        left: percent(50),
        top: percent(50),
        margin: UiRect { left: px(-ancho / 2.0), top: px(-alto / 2.0), ..default() },
        width: px(ancho),
        height: px(alto),
        ..default()
    }));
    aviso(&mut commands, Fase::Entrada, percent(72));
}

/// Una linea para lo que responde el servidor.
fn aviso(commands: &mut Commands, fase: Fase, arriba: Val) {
    commands.spawn((DespawnOnExit(fase), TextoAviso, letra("", 9.0, Color::srgb(1.0, 0.75, 0.5)), TextShadow::default(), Node { position_type: PositionType::Absolute, top: arriba, justify_self: JustifySelf::Center, ..default() }, Pickable::IGNORE));
}

fn enfocar_cuenta(nuevos: Query<(Entity, &Cuadro), Added<Cuadro>>, mut foco: ResMut<InputFocus>) {
    if let Some((e, _)) = nuevos.iter().find(|(_, c)| c.orden == 0) {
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
    mut sucesos: MessageReader<Suceso>,
    cuadros: Query<(&Cuadro, &EditableText)>,
    mut pedir: MessageWriter<PedirEntrada>,
    mut salir: MessageWriter<AppExit>,
) {
    let mut envia = teclas.just_pressed(KeyCode::Enter);
    for s in sucesos.read().filter(|s| s.pantalla == "login") {
        match s.nombre.as_str() {
            "login_ok_click" => envia = true,
            "login_cancel_click" => {
                salir.write(AppExit::Success);
            }
            _ => {}
        }
    }
    if !envia {
        return;
    }
    let de = |orden: u8| cuadros.iter().find(|(c, _)| c.orden == orden).map(|(_, t)| valor(t)).unwrap_or_default();
    let (usuario, clave) = (de(0).trim().to_owned(), de(1));
    if !usuario.is_empty() && !clave.is_empty() {
        pedir.write(PedirEntrada { usuario, clave });
    }
}

/// Lo que dice la barra de abajo: sin nadie elegido no se puede entrar.
fn datos_barra(alguno: bool, caben: bool) -> Valor {
    Valor::mapa([
        ("create_label", Valor::from(di("Crear", "Create"))),
        ("menu_label", di("Salir", "Leave").into()),
        ("connect_label", di("Entrar", "Enter").into()),
        ("delete_label", di("Borrar", "Delete").into()),
        ("create_disabled", (!caben).into()),
        ("connect_disabled", (!alguno).into()),
        ("delete_disabled", true.into()),
        ("account_block_hidden", true.into()),
    ])
}

fn crear_personajes(mut commands: Commands, personajes: Res<Personajes>, mut elegido: ResMut<Elegido>) {
    elegido.0 = None;
    commands.spawn((DespawnOnExit(Fase::Personajes), BarraPersonajes, Abierta { nombre: "char_sel_main", datos: datos_barra(false, personajes.0.len() < 5) }, entera(), Pickable::IGNORE));
    commands.spawn((DespawnOnExit(Fase::Personajes), Globos, Abierta { nombre: "char_info_balloon", datos: Valor::Nulo }, entera(), Pickable::IGNORE));
    aviso(&mut commands, Fase::Personajes, percent(4));
}

/// Los personajes de la cuenta, en fila delante de la camara.
fn alinear(mut commands: Commands, personajes: Res<Personajes>, terreno: Res<Terreno>, catalogos: Res<Catalogos>, fila: Query<(Entity, &EnFila)>) {
    if !personajes.is_changed() && !terreno.is_changed() && !fila.is_empty() {
        return;
    }
    if fila.iter().count() == personajes.0.len() && !personajes.is_changed() {
        return;
    }
    for (e, _) in &fila {
        commands.entity(e).despawn();
    }
    let medio = centro(terreno.mapa.entrada().unwrap_or((128, 128)));
    let n = personajes.0.len() as f32;
    for (i, p) in personajes.0.iter().enumerate() {
        // La camara mira en diagonal: su derecha es (1, 1) en el mapa.
        let lado = (i as f32 - (n - 1.0) / 2.0) * 205.0;
        let pos = medio + Vec2::splat(lado * std::f32::consts::FRAC_1_SQRT_2);
        let (clase, _) = vestuario::clase(p.aspecto.clase);
        // Como en el original, el caballo oscuro no sale en la fila y los Fenrir si.
        let montado = p.aspecto.mascota.is_some_and(|m| (m.grupo, m.numero) == (13, 37));
        let estado = Estado { segura: !montado, ..default() };
        let mut actor = Actor::en(i as u16, 0, 0, 1);
        (actor.pos, actor.giro, actor.posa) = (pos, 45.0, montado);
        commands.spawn((
            DespawnOnExit(Fase::Personajes),
            EnFila(i),
            vestuario::jugador(&p.aspecto, estado, &catalogos.objetos),
            vestuario::postura(&p.aspecto, estado, &catalogos.objetos),
            actor,
            Jugador { nombre: p.nombre.clone(), aspecto: p.aspecto.clone() },
            Transform::from_scale(Vec3::splat(vestuario::escala(clase) * 1.3 * crate::ejes::U)),
            Visibility::default(),
        ));
    }
}

/// Un clic elige a un personaje; otro sobre el mismo entra con el.
fn senalar(
    botones: Res<ButtonInput<MouseButton>>,
    encima: Res<crate::actores::RatonEnVentana>,
    ventana: Single<&Window, With<PrimaryWindow>>,
    camara: Single<(&Camera, &GlobalTransform), With<crate::camara::CamaraMapa>>,
    creando: Query<(), With<Creacion>>,
    personajes: Res<Personajes>,
    mut commands: Commands,
    mut fila: Query<(&Actor, &GlobalTransform, &EnFila, &mut Gesto, Entity)>,
    mut elegido: ResMut<Elegido>,
    mut elegir: MessageWriter<ElegirPersonaje>,
    mut barra: Query<&mut Abierta, With<BarraPersonajes>>,
) {
    if botones.just_pressed(MouseButton::Left) && !encima.0 && creando.is_empty() {
        let quien = bajo_el_raton(&ventana, *camara, fila.iter().map(|(a, t, ..)| (a, t))).map(usize::from);
        if let (Some(q), true) = (quien, quien == elegido.0) {
            if let Some(p) = personajes.0.get(q) {
                elegir.write(ElegirPersonaje(p.nombre.clone()));
            }
        } else if quien.is_some() {
            elegido.0 = quien;
        }
    }
    if elegido.is_changed() || personajes.is_changed() {
        for mut b in &mut barra {
            b.datos = datos_barra(elegido.0.is_some(), personajes.0.len() < 5);
        }
        // El elegido saluda.
        for (_, _, n, mut g, e) in &mut fila {
            if elegido.0 == Some(n.0) {
                commands.entity(e).try_insert(crate::actores::Una);
                *g = Gesto { accion: crate::acciones::GREETING1, velocidad: 0.3 * CUADROS, repite: false };
            }
        }
    }
}

/// El nombre, el nivel y la clase sobre cada cabeza.
fn globos(
    camara: Single<(&Camera, &GlobalTransform), With<crate::camara::CamaraMapa>>,
    escala: Res<UiScale>,
    personajes: Res<Personajes>,
    elegido: Res<Elegido>,
    fila: Query<(&GlobalTransform, &EnFila)>,
    mut globos: Query<&mut Abierta, With<Globos>>,
) {
    let mut l: Vec<(usize, Valor)> = fila
        .iter()
        .filter_map(|(t, n)| {
            let p = personajes.0.get(n.0)?;
            let en = camara.0.world_to_viewport(camara.1, t.translation() + Vec3::Y * 2.9).ok()? / escala.0;
            let nombre = if elegido.0 == Some(n.0) { format!("> {} <", p.nombre) } else { p.nombre.clone() };
            Some((n.0, Valor::mapa([
                ("name", Valor::from(nombre)),
                ("guild", frase!("Nivel {}", "Level {}", p.nivel).into()),
                ("klass", vestuario::nombre_clase(p.aspecto.clase).into()),
                ("screen_x", f64::from((en.x - 59.0).round()).into()),
                ("screen_y", f64::from((en.y - 27.0).round()).into()),
                ("hidden", false.into()),
            ])))
        })
        .collect();
    l.sort_by_key(|(n, _)| *n);
    let datos = Valor::mapa([("balloons", Valor::from(l.into_iter().map(|(_, v)| v).collect::<Vec<_>>()))]);
    for mut g in &mut globos {
        if g.datos != datos {
            g.datos = datos.clone();
        }
    }
}

fn botones(
    mut commands: Commands,
    teclas: Res<ButtonInput<KeyCode>>,
    mut sucesos: MessageReader<Suceso>,
    personajes: Res<Personajes>,
    elegido: Res<Elegido>,
    creando: Query<Entity, With<Creacion>>,
    mut elegir: MessageWriter<ElegirPersonaje>,
    mut salir: MessageWriter<AppExit>,
) {
    let mut entra = teclas.just_pressed(KeyCode::Enter) && creando.is_empty();
    // Un personaje recien creado cierra la ventana.
    let cierra = teclas.just_pressed(KeyCode::Escape) || personajes.is_changed();
    for s in sucesos.read().filter(|s| s.pantalla == "char_sel_main") {
        match s.nombre.as_str() {
            "charsel_connect_click" => entra = true,
            "charsel_menu_click" => {
                salir.write(AppExit::Success);
            }
            "charsel_create_click" if creando.is_empty() => crear_ventana(&mut commands),
            _ => {}
        }
    }
    if cierra {
        for c in &creando {
            commands.entity(c).despawn();
        }
    }
    if entra && let Some(p) = elegido.0.and_then(|i| personajes.0.get(i)) {
        elegir.write(ElegirPersonaje(p.nombre.clone()));
    }
}

fn crear_ventana(commands: &mut Commands) {
    let fondo = Node { justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..entera() };
    commands.spawn((Creacion, DespawnOnExit(Fase::Personajes), fondo, Pickable::IGNORE)).with_children(|f| {
        f.spawn(panel(Node { width: px(300), align_items: AlignItems::Center, ..default() })).with_children(|p| {
            p.spawn(letra(di("Crear un personaje", "Create a character"), 13.0, ORO));
            p.spawn(letra(di("Escribe su nombre y elige la clase. Esc cancela.", "Type its name and choose the class. Esc cancels."), 8.0, CLARO));
            cuadro(p, 0, 10, false, "");
            p.spawn((Tapa, Node { flex_wrap: FlexWrap::Wrap, justify_content: JustifyContent::Center, row_gap: px(3), column_gap: px(3), ..default() })).with_children(|c| {
                for clase in [0, 4, 8, 12, 16, 20, 24] {
                    c.spawn((BotonCrear(clase), boton(88.0))).with_child((letra(vestuario::nombre_clase(clase), 8.0, CLARO), Pickable::IGNORE));
                }
            });
        });
    });
}

fn pulsar(clic: On<PointerClick>, clases: Query<&BotonCrear>, cuadros: Query<&EditableText, With<Cuadro>>, mut crear: MessageWriter<CrearPersonaje>) {
    if let Ok(b) = clases.get(clic.entity) {
        let nombre = cuadros.iter().next().map(valor).unwrap_or_default().trim().to_owned();
        if !nombre.is_empty() {
            crear.write(CrearPersonaje { nombre, clase: b.0 });
        }
    }
}
