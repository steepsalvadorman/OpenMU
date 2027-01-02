//! Elegir, crear y borrar personajes (`CCharSelMainWin`, `CCharInfoBalloonMng` y `CCharMakeWin`).

use super::{PLANO_MENU, entera, mensaje::{Botones, Contestado, MenuEscena, Mensaje, SinMenu, Uno, Vuelve, renglones}};
use crate::idioma::{con, txt};
use crate::{
    actores::{Actor, Catalogos, Jugador},
    combate::bajo_el_raton,
    escenas::{Elegido, EnFila, SITIOS},
    guion::Orden,
    mapas::Terreno,
    mundo::{BorrarPersonaje, CrearPersonaje, ElegirPersonaje, Fase, Ficha, Noticia, Permitidas, Personajes, SIN_GREMIO},
    nombres::{Que, Senalado},
    pantallas::{Abierta, PIXEL, Suceso},
    ventanas::{Cuadro, Tapa},
    vestuario::{self, Estado},
};
use bevy::{input_focus::{FocusCause, InputFocus}, prelude::*, text::EditableText, window::PrimaryWindow};
use mu_red::paquetes::juego::character_creation_unlock_flags as permiso;
use mu_rml::Valor;

/// Cuantos caben en una cuenta.
const CABEN: usize = SITIOS.len();
/// Lo que se tarda como mucho entre los dos clics de un doble clic.
const DOBLE: f32 = 0.4;
/// Las letras de un nombre, y las que caben en un renglon de lo que cuenta cada clase.
const LETRAS: std::ops::RangeInclusive<usize> = 4..=10;
const RENGLON: usize = 74;

/// Las clases en el orden del original: como la llaman sus pantallas, como se llama, que se cuenta de ella y con cuanto
/// empieza de fuerza, agilidad, vitalidad y energia.
const CLASES: [(&str, &str, &str, [u8; 4]); 7] = [
    ("wizard", "DarkWizard", "KingdomOfWizardsDescendantOfArka", [18, 18, 15, 30]),
    ("knight", "DarkKnight", "KingdomOfKnightsDescendantOfLorencia", [28, 20, 25, 10]),
    ("elf", "Elf", "KingdomOfElvesDescendantsOfNoria", [22, 25, 20, 15]),
    ("dark", "MagicGladiator", "ComplexCharacterThatHasACharacteristics", [26, 26, 26, 26]),
    ("dark-lord", "DarkLord", "CharismaticCharacterThatCanCommandThe", [26, 20, 20, 15]),
    ("summoner", "Summoner", "StrongMentalityAndExcellentInsightCreates", [21, 21, 18, 23]),
    ("rage-fighter", "RageFighter", "LegitimateBearersOfTheKarutanRoyal", [32, 27, 25, 20]),
];
/// Lo que hace falta que el servidor permita para cada clase (`CharacterClassCreationUnlock`). El original deja pedir un
/// luchador aunque el servidor no lo vaya a crear.
const PERMISOS: [u8; 7] = [0, 0, 0, permiso::MAGIC_GLADIATOR, permiso::DARK_LORD, permiso::SUMMONER, permiso::RAGE_FIGHTER];
const CABALLERO: usize = 1;
const SENOR: usize = 4;

/// La clase y el nombre del que se esta creando, mientras su ventana esta abierta.
#[derive(Resource, Default)]
pub struct Creando {
    pub clase: Option<usize>,
    nombre: String,
}

#[derive(Component)]
struct Globos;

#[derive(Component)]
struct Barra;

#[derive(Component)]
struct VentanaCrear;

pub struct PersonajesPlugin;

impl Plugin for PersonajesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Creando>()
            .add_systems(OnEnter(Fase::Personajes), empezar)
            .add_systems(OnExit(Fase::Personajes), |mut c: ResMut<Creando>, mut s: ResMut<SinMenu>, mut b: ResMut<Senalado>| {
                b.0 = None;
                c.clase = None;
                s.0 = false;
            })
            .add_systems(
                Update,
                (alinear.run_if(resource_exists::<Terreno>), leer_noticias, contestar, senalar, pulsar, escribir, pintar_barra, pintar_crear, globos)
                    .chain()
                    .run_if(in_state(Fase::Personajes)),
            );
    }
}

fn empezar(mut commands: Commands, mut elegido: ResMut<Elegido>, mut creando: ResMut<Creando>, personajes: Res<Personajes>, mut mensaje: ResMut<Mensaje>) {
    elegido.0 = None;
    mensaje.0 = None;
    // Quien no tiene ninguno empieza por crear uno.
    *creando = Creando { clase: personajes.0.is_empty().then_some(CABALLERO), ..default() };
    commands.spawn((DespawnOnExit(Fase::Personajes), Globos, Abierta { nombre: "char_info_balloon", datos: Valor::Nulo }, entera(), Pickable::IGNORE));
    commands.spawn((DespawnOnExit(Fase::Personajes), Barra, Abierta { nombre: "char_sel_main", datos: Valor::Nulo }, entera(), Pickable::IGNORE));
}

fn en_puesto(personajes: &Personajes, n: usize) -> Option<&Ficha> {
    personajes.0.iter().find(|p| usize::from(p.puesto) == n)
}

/// Los personajes de la cuenta, cada uno en su sitio.
fn alinear(mut commands: Commands, personajes: Res<Personajes>, terreno: Res<Terreno>, catalogos: Res<Catalogos>, fila: Query<(Entity, &EnFila)>) {
    if terreno.lugar.carpeta != mu_datos::catalogo::PERSONAJES || (!personajes.is_changed() && fila.iter().count() == personajes.0.len()) {
        return;
    }
    for (e, _) in &fila {
        commands.entity(e).despawn();
    }
    for p in &personajes.0 {
        let Some(&(lugar, giro)) = SITIOS.get(usize::from(p.puesto)) else { continue };
        let (clase, _) = vestuario::clase(p.aspecto.clase);
        let estado = Estado::default();
        let mut actor = Actor::en(p.puesto.into(), 0, 0, 1);
        (actor.pos, actor.giro, actor.posa) = (lugar.into(), giro, true);
        commands.spawn((
            DespawnOnExit(Fase::Personajes),
            EnFila(p.puesto.into()),
            vestuario::jugador(&p.aspecto, estado, &catalogos.objetos),
            vestuario::postura(&p.aspecto, estado, &catalogos.objetos),
            actor,
            Jugador { nombre: p.nombre.clone(), aspecto: p.aspecto.clone() },
            Transform { rotation: Quat::from_rotation_y(giro.to_radians()), scale: Vec3::splat(vestuario::escala_en_fila(clase) * crate::ejes::U), ..default() },
            Visibility::default(),
        ));
    }
}

/// Lo que responde el servidor al crear y al borrar.
fn leer_noticias(mut noticias: MessageReader<Noticia>, mut mensaje: ResMut<Mensaje>, mut creando: ResMut<Creando>, mut personajes: ResMut<Personajes>, mut elegido: ResMut<Elegido>) {
    for n in noticias.read() {
        let texto = match n {
            Noticia::Creado => {
                mensaje.0 = None;
                continue;
            }
            Noticia::NoCreado => {
                creando.clase = Some(creando.clase.unwrap_or(CABALLERO));
                txt("IncorrectCharacterNameWasEnteredOrSameCharacterNameExists")
            }
            Noticia::Borrado(1) => {
                let cual = elegido.0.take();
                personajes.0.retain(|p| Some(usize::from(p.puesto)) != cual);
                if personajes.0.is_empty() {
                    creando.clase = Some(CABALLERO);
                }
                txt("CharacterWasDeletedSuccessfully")
            }
            Noticia::Borrado(0) => txt("YouCanTDeleteTheCharacterThatBelongsToTheGuild"),
            Noticia::Borrado(3) => txt("TheCharacterIsItemBlocked"),
            Noticia::Borrado(_) => txt("ThePasswordYouHaveEnteredIsIncorrect"),
            Noticia::SinServidor | Noticia::Cuenta(_) | Noticia::Corte => continue,
        };
        mensaje.0 = Some(Uno::nuevo(texto, Botones::Vale, Vuelve::Nada));
    }
}

/// Borrar pide que se confirme, y despues la clave de la cuenta.
fn contestar(mut contestados: MessageReader<Contestado>, elegido: Res<Elegido>, personajes: Res<Personajes>, mut mensaje: ResMut<Mensaje>, mut borrar: MessageWriter<BorrarPersonaje>) {
    for c in contestados.read().filter(|c| c.si) {
        match c.vuelve {
            Vuelve::Borrar => mensaje.0 = Some(Uno::nuevo(txt("PleaseEnterYourWEBZENCOMPassword"), Botones::Clave, Vuelve::BorrarConClave)),
            Vuelve::BorrarConClave => {
                if let Some(p) = elegido.0.and_then(|n| en_puesto(&personajes, n)) {
                    borrar.write(BorrarPersonaje { nombre: p.nombre.clone(), clave: c.texto.clone() });
                    mensaje.0 = Some(Uno::nuevo(txt("PleaseWait"), Botones::Ninguno, Vuelve::Nada));
                }
            }
            _ => {}
        }
    }
}

/// Un clic elige a un personaje, y en ninguna parte, a nadie; dos seguidos entran con el.
fn senalar(
    (botones, tiempo): (Res<ButtonInput<MouseButton>>, Res<Time<Real>>),
    encima: Res<crate::actores::RatonEnVentana>,
    ventana: Single<&Window, With<PrimaryWindow>>,
    camara: Single<(&Camera, &GlobalTransform), With<crate::camara::CamaraMapa>>,
    (creando, mensaje, menu): (Res<Creando>, Res<Mensaje>, Res<MenuEscena>),
    fila: Query<(Entity, &Actor, &GlobalTransform), With<EnFila>>,
    (mut elegido, mut senalado): (ResMut<Elegido>, ResMut<Senalado>),
    mut sucesos: MessageWriter<Suceso>,
    mut ultimo: Local<Option<(usize, f32)>>,
) {
    let libre = !encima.0 && creando.clase.is_none() && mensaje.0.is_none() && !menu.0;
    let quien = libre.then(|| bajo_el_raton(&ventana, *camara, fila.iter().map(|(_, a, t)| (a, t)))).flatten();
    // El que se senala lleva su borde de luz.
    senalado.0 = fila.iter().find(|f| Some(f.1.id) == quien).map(|f| (f.0, Que::Jugador));
    if !botones.just_pressed(MouseButton::Left) || !libre {
        return;
    }
    let quien = quien.map(usize::from);
    let ahora = tiempo.elapsed_secs();
    if quien.is_some_and(|q| ultimo.is_some_and(|(u, t)| u == q && ahora - t < DOBLE)) {
        sucesos.write(Suceso { pantalla: "char_sel_main", nombre: "charsel_connect_click".into(), argumentos: vec![] });
    }
    *ultimo = quien.map(|q| (q, ahora));
    elegido.set_if_neq(Elegido(quien));
}

fn pulsar(
    teclas: Res<ButtonInput<KeyCode>>,
    mut sucesos: MessageReader<Suceso>,
    mut ordenes: MessageReader<Orden>,
    (personajes, elegido): (Res<Personajes>, ResMut<Elegido>),
    (mut mensaje, mut menu, mut creando): (ResMut<Mensaje>, ResMut<MenuEscena>, ResMut<Creando>),
    mut elegir: MessageWriter<ElegirPersonaje>,
    mut crear: MessageWriter<CrearPersonaje>,
) {
    // `elegir nombre` senala a un personaje sin buscarlo con el raton.
    let mut elegido = elegido;
    for o in ordenes.read().filter(|o| o.nombre == "elegir") {
        elegido.0 = personajes.0.iter().find(|p| p.nombre == o.resto.trim()).map(|p| p.puesto.into());
    }
    let tapada = mensaje.0.is_some() || menu.0;
    let suyo = elegido.0.and_then(|n| en_puesto(&personajes, n));
    let enter = teclas.just_pressed(KeyCode::Enter) && !tapada && !mensaje.is_changed();
    let (mut entra, mut acepta) = (enter && creando.clase.is_none(), enter && creando.clase.is_some());
    let mut cancela = teclas.just_pressed(KeyCode::Escape) && !tapada && !mensaje.is_changed();
    for s in sucesos.read() {
        match (s.pantalla, s.nombre.as_str()) {
            ("char_sel_main", "charsel_connect_click") => entra = true,
            ("char_sel_main", "charsel_menu_click") => menu.0 = true,
            ("char_sel_main", "charsel_create_click") => *creando = Creando { clase: Some(CABALLERO), ..default() },
            ("char_sel_main", "charsel_delete_click") => {
                let Some(p) = suyo else { continue };
                mensaje.0 = Some(if p.rango != SIN_GREMIO {
                    Uno::nuevo(txt("YouCanTDeleteTheCharacterThatBelongsToTheGuild"), Botones::Vale, Vuelve::Nada)
                } else if p.sin_objetos {
                    Uno::nuevo(txt("ThisAccountIsBlocked"), Botones::Vale, Vuelve::Nada)
                } else {
                    Uno::nuevo(con("WouldYouLikeToDeleteSCharacter", &[&p.nombre]), Botones::Ambos, Vuelve::Borrar)
                });
            }
            ("char_make", "charmake_select_job") => {
                let n = s.argumentos.first().map_or(-1.0, Valor::numero);
                creando.clase = Some(n as usize).filter(|n| *n < CLASES.len()).or(creando.clase);
            }
            ("char_make", "charmake_ok_click") => acepta = true,
            ("char_make", "charmake_cancel_click") => cancela = true,
            _ => {}
        }
    }
    if entra && let Some(p) = suyo {
        if p.bloqueado {
            mensaje.0 = Some(Uno::nuevo(txt("ThisIsABlockedCharacter"), Botones::Vale, Vuelve::Nada));
        } else {
            elegir.write(ElegirPersonaje(p.nombre.clone()));
        }
    }
    let Some(clase) = creando.clase else { return };
    if acepta {
        let nombre = creando.nombre.trim().to_owned();
        if !LETRAS.contains(&nombre.chars().count()) {
            mensaje.0 = Some(Uno::nuevo(txt("TypeMoreThan4Letters"), Botones::Vale, Vuelve::Nada));
        } else if !nombre.chars().all(|c| c.is_ascii_alphanumeric()) {
            mensaje.0 = Some(Uno::nuevo(txt("CannotUseSymbols"), Botones::Vale, Vuelve::Nada));
        } else {
            // Las clases van de cuatro en cuatro: entre una y otra estan sus evoluciones.
            crear.write(CrearPersonaje { nombre, clase: clase as u8 * 4 });
            *creando = Creando::default();
            mensaje.0 = Some(Uno::nuevo(txt("PleaseWait"), Botones::Ninguno, Vuelve::Nada));
        }
    } else if cancela {
        *creando = Creando::default();
    }
}

fn escribir(campos: Query<(&EditableText, &ChildOf), (With<Cuadro>, Changed<EditableText>)>, padres: Query<&ChildOf>, ventanas: Query<(), With<VentanaCrear>>, mut creando: ResMut<Creando>) {
    if let Some((t, _)) = campos.iter().find(|(_, p)| padres.iter_ancestors(p.parent()).any(|e| ventanas.contains(e))) {
        creando.bypass_change_detection().nombre = t.value().into_iter().collect();
    }
}

fn pintar_barra(personajes: Res<Personajes>, elegido: Res<Elegido>, mut barra: Query<&mut Abierta, With<Barra>>, mut idioma: Local<&'static str>) {
    let ahora = crate::idioma::codigo();
    if !(personajes.is_changed() || elegido.is_changed()) && *idioma == ahora {
        return;
    }
    *idioma = ahora;
    let nadie = elegido.0.is_none();
    for mut b in &mut barra {
        b.datos = Valor::mapa([
            ("create_label", Valor::from(txt("Create"))),
            ("menu_label", txt("Menu").into()),
            ("connect_label", txt("Connect").into()),
            ("delete_label", txt("Delete").into()),
            ("create_disabled", (personajes.0.len() >= CABEN).into()),
            ("connect_disabled", nadie.into()),
            ("delete_disabled", nadie.into()),
            ("account_block_hidden", (!personajes.0.iter().any(|p| p.sin_objetos)).into()),
            ("account_block_line1", txt("ThisAccountIsItemBlocked").into()),
            ("account_block_line2", txt("PleaseCheckOnHttpMuonlineWebzenComSite").into()),
        ]);
    }
}

/// El nombre, el rango, la clase y el nivel sobre cada cabeza.
fn globos(
    camara: Single<(&Camera, &GlobalTransform), With<crate::camara::CamaraMapa>>,
    escala: Res<UiScale>,
    personajes: Res<Personajes>,
    fila: Query<(&GlobalTransform, &EnFila)>,
    mut globos: Query<&mut Abierta, With<Globos>>,
) {
    let mut l: Vec<(usize, Valor)> = fila
        .iter()
        .filter_map(|(t, n)| {
            let p = en_puesto(&personajes, n.0)?;
            // Sus medidas van en pixeles de una ventana de 1024x768, y se apoya en el centro de su lado de abajo.
            let en = camara.0.world_to_viewport(camara.1, t.translation() + Vec3::Y * 3.5).ok()? / escala.0 / PIXEL;
            let rango = match p.rango {
                0 => "Members",
                32 => "BattleM",
                64 => "AssistM",
                128 => "Master",
                SIN_GREMIO => "Commoner",
                _ => "",
            };
            Some((n.0, Valor::mapa([
                ("name", Valor::from(p.nombre.as_str())),
                ("name_status", if p.bloqueado { "blocked-character" } else if p.sin_objetos { "blocked-items" } else { "normal" }.into()),
                ("guild", if rango.is_empty() { String::new() } else { format!("({})", txt(rango)) }.into()),
                ("klass", format!("{} {}", vestuario::nombre_clase(p.aspecto.clase), p.nivel).into()),
                ("screen_x", f64::from((en.x - 59.0).round()).into()),
                ("screen_y", f64::from((en.y - 54.0).round()).into()),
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

fn puede(permitidas: u8, clase: usize) -> bool {
    PERMISOS.get(clase).is_some_and(|p| permitidas & p == *p)
}

fn pintar_crear(mut commands: Commands, (creando, permitidas): (Res<Creando>, Res<Permitidas>), mut sin_menu: ResMut<SinMenu>, viejas: Query<Entity, With<VentanaCrear>>, nuevos: Query<Entity, Added<Cuadro>>, padres: Query<&ChildOf>, mut foco: ResMut<InputFocus>) {
    if let Some(e) = nuevos.iter().find(|e| padres.iter_ancestors(*e).any(|p| viejas.contains(p))) {
        foco.set(e, FocusCause::Navigated);
    }
    // Se entera un fotograma despues, para que el Esc que la cierra no abra el menu.
    sin_menu.0 = !viejas.is_empty() || creando.clase.is_some();
    if !creando.is_changed() {
        return;
    }
    for e in &viejas {
        commands.entity(e).try_despawn();
    }
    let Some(elegida) = creando.clase else { return };
    let Some((_, nombre, cuenta, [fuerza, agilidad, vitalidad, energia])) = CLASES.get(elegida).copied() else { return };
    let clases = CLASES.iter().enumerate().map(|(i, (clave, nombre, ..))| Valor::mapa([("key", Valor::from(*clave)), ("checked", (i == elegida).into()), ("disabled", (!puede(permitidas.0, i)).into()), ("label", txt(nombre).into())])).collect::<Vec<_>>();
    let [uno, dos] = renglones(txt(cuenta), RENGLON);
    let datos = Valor::mapa([
        ("jobs", Valor::from(clases)),
        ("dark_lord_extra", (elegida == SENOR).into()),
        ("stat_label0", txt("Strength").into()),
        ("stat_label1", txt("Agility").into()),
        ("stat_label2", txt("Vitality").into()),
        ("stat_label3", txt("Energy").into()),
        ("stat_label4", txt("Command").into()),
        ("stat_value0", fuerza.to_string().into()),
        ("stat_value1", agilidad.to_string().into()),
        ("stat_value2", vitalidad.to_string().into()),
        ("stat_value3", energia.to_string().into()),
        ("desc_title", txt(nombre).into()),
        ("desc_line1", uno.into()),
        ("desc_line2", dos.into()),
        ("name_label", txt("Name").into()),
        ("ok_label", txt("OK").into()),
        ("cancel_label", txt("Cancel").into()),
        ("char_name", creando.nombre.as_str().into()),
        ("max_char_name", f64::from(*LETRAS.end() as u32).into()),
        ("llena", true.into()),
    ]);
    // Mide 454 por 406 pixeles, en el centro, y oscurece todo lo demas.
    let (ancho, alto) = (454.0 * PIXEL, 406.0 * PIXEL);
    let nodo = Node { position_type: PositionType::Absolute, left: px((640.0 - ancho) / 2.0), top: px((480.0 - alto) / 2.0), width: px(ancho), height: px(alto), ..default() };
    commands.spawn((DespawnOnExit(Fase::Personajes), VentanaCrear, GlobalZIndex(PLANO_MENU - 1), BackgroundColor(Color::BLACK.with_alpha(0.5)), Tapa, entera())).with_child((Abierta { nombre: "char_make", datos }, nodo));
}
