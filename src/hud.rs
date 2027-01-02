//! La barra inferior original, el nombre del mapa y los fotogramas por segundo.

use crate::idioma::{con, di, frase, txt};
use crate::{mapas::{Carga, Lugares, Terreno}, actores::{Actor, Heroe}, combate::Ficha, mundo::Fase, bolsa::Bolsa, atajos::{Atajos, disponible}, actores::Catalogos, charla::{MisHabilidades, Saberes, icono, lanzables}, iconos::Iconos, pantallas::{Abierta, HuecoIcono, Suceso}};
use mu_rml::Valor;
use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    window::PrimaryWindow,
};

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        // La fuente de Bevy no tiene tildes ni enes.
        let fuente = Font::from_bytes(include_bytes!("../recursos/DejaVuSans.ttf").to_vec());
        if let Err(e) = app.world_mut().resource_mut::<Assets<Font>>().insert(AssetId::default(), fuente) {
            error!("No se pudo cargar la fuente: {e}");
        }
        let gruesa = Font::from_bytes(include_bytes!("../recursos/DejaVuSans-Bold.ttf").to_vec());
        if let Err(e) = app.world_mut().resource_mut::<Assets<Font>>().insert(&crate::ventanas::NEGRITA, gruesa) {
            error!("No se pudo cargar la negrita: {e}");
        }
        app.add_plugins(FrameTimeDiagnosticsPlugin::default())
            .add_systems(Startup, crear)
            .add_systems(Update, (escalar, escribir, medir, esconder))
            .add_systems(PostUpdate, iconos_de_la_barra.in_set(crate::pantallas::Adornar))
            // Antes de que los demas miren las teclas de este fotograma.
            .add_systems(PreUpdate, botones.after(bevy::input::InputSystems));
    }
}

#[derive(Component)]
struct Barra;

#[derive(Component)]
struct Lugar;

#[derive(Component)]
struct Fps;

fn crear(mut commands: Commands, mias: Res<MisHabilidades>, saberes: Res<Saberes>, atajos: Res<Atajos>, catalogos: Res<Catalogos>, ajustes: Res<crate::ajustes::Ajustes>) {
    let texto = |t: &str| (Text::new(t), TextFont::from_font_size(FontSize::Px(9.0)));
    // La barra del juego, de su pantalla original.
    commands.spawn((
        Barra,
        Abierta { nombre: "main_frame", datos: datos(&Ficha::default(), &Bolsa::default(), false, (&mias, &saberes, &atajos, &catalogos)) },
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
        Pickable::IGNORE,
        GlobalZIndex(-1),
    ));
    let fondo = BackgroundColor(Color::BLACK.with_alpha(0.55));
    commands.spawn((Lugar, Visibility::Hidden, texto(""), Node { position_type: PositionType::Absolute, left: px(8), top: px(6), padding: UiRect::axes(px(6), px(2)), ..default() }, fondo));
    // Solo para quien mide: el original no los ensena.
    let fps = if ajustes.ver_fps || std::env::args().any(|a| a == "--fps") { Visibility::Inherited } else { Visibility::Hidden };
    commands.spawn((Fps, fps, texto(""), Node { position_type: PositionType::Absolute, right: px(8), top: px(6), padding: UiRect::axes(px(6), px(2)), ..default() }, fondo));
}

/// La experiencia total que pide cada nivel, como la calcula el original.
pub fn experiencia_de(nivel: u16) -> u64 {
    let n = u64::from(nivel);
    let extra = n.saturating_sub(255);
    (9 + n) * n * n * 10 + if extra > 0 { (9 + extra) * extra * extra * 1000 } else { 0 }
}

/// El estado que pone verde la vida.
pub const VENENO: u8 = 55;

/// Lo que ensena la barra.
fn datos(f: &Ficha, b: &Bolsa, veneno: bool, habilidades: (&MisHabilidades, &Saberes, &Atajos, &Catalogos)) -> Valor {
    let (mias, saberes, atajos, catalogos) = habilidades;
    let base = experiencia_de(f.nivel.saturating_sub(1));
    let tramo = f.siguiente.saturating_sub(base).max(1);
    let exp = (f.experiencia.saturating_sub(base) as f64 / tramo as f64).clamp(0.0, 1.0);
    let mut m: Vec<(String, Valor)> = vec![
        // La barra se llena diez veces por nivel, y el numero dice cuantas van.
        ("poisoned".into(), veneno.into()),
        ("exp_fraction".into(), (exp * 10.0).fract().into()),
        ("exp_digit".into(), ((exp * 10.0).floor().min(9.0).to_string()).into()),
    ];
    for (k, (hay, tope)) in [("hp", f.vida), ("mp", f.mana), ("sd", f.escudo), ("ag", f.energia)] {
        m.push((format!("{k}_fraction"), (f64::from(hay) / f64::from(tope.max(1))).clamp(0.0, 1.0).into()));
        m.push((format!("{k}_current_text"), if tope == 0 { String::new() } else { hay.to_string() }.into()));
        m.push((format!("{k}_text"), format!("{hay}/{tope}").into()));
    }
    for i in 0..4 {
        let cuantas = atajos.cuantas(i, b);
        m.push((format!("item_slot_{i}_count"), if cuantas == 0 { String::new() } else { cuantas.to_string() }.into()));
    }
    for (k, t) in [
        ("myinven", txt("InventoryIV")),
        ("chainfo", txt("CharacterC")),
        ("window", txt("MenuU")),
        ("friend", txt("FriendF")),
    ] {
        m.push((format!("{k}_tooltip"), t.into()));
    }
    for (k, t, (hay, tope)) in [("hp", di("Vida", "HP"), f.vida), ("mp", di("Maná", "Mana"), f.mana), ("sd", "SD", f.escudo), ("ag", "AG", f.energia)] {
        m.push((format!("{k}_tooltip"), format!("{t}: {hay} / {tope}").into()));
    }
    m.push(("exp_tooltip".into(), con("EXPI64dI64d", &[&f.experiencia, &f.siguiente]).into()));
    let elegida = mias.elegida.or_else(|| lanzables(mias, saberes).next());
    let imagen = |n: Option<u16>| n.map_or(String::new(), |n| icono(saberes.0.base(n), disponible(saberes.0.base(n), b, catalogos)));
    let sabida = |n: &u16| mias.lista.iter().any(|l| l.1 == *n);
    for (i, tecla) in atajos.fila().into_iter().enumerate() {
        let n = atajos.de(tecla).filter(sabida);
        m.push((format!("skill_slot_{i}_icon"), imagen(n).into()));
        m.push((format!("skill_slot_{i}_hotkey"), if n.is_some() { tecla.to_string() } else { String::new() }.into()));
        m.push((format!("skill_slot_{i}_selected"), (n.is_some() && n == elegida).into()));
        m.push((format!("skill_slot_{i}_cooldown"), 0.0.into()));
    }
    m.push(("skill_list_up".into(), atajos.arriba.into()));
    let tecla_de = |n: u16| atajos.habilidades.iter().position(|h| *h == Some(n)).map_or(String::new(), |i| i.to_string());
    m.push(("current_skill_icon".into(), imagen(elegida).into()));
    m.push(("current_skill_cooldown".into(), 0.0.into()));
    m.push(("skill_grid_open".into(), mias.abierta.into()));
    let celdas = lanzables(mias, saberes).enumerate().map(|(i, n)| {
        Valor::mapa([
            ("skill_index", Valor::from(i as u32)),
            ("icon", imagen(Some(n)).into()),
            ("is_current", (Some(n) == elegida).into()),
            ("hotkey", tecla_de(n).into()),
            ("cooldown_fraction", 0.0.into()),
        ])
    });
    let ordenes = crate::cuervo::ORDENES.filter(|_| crate::cuervo::lo_lleva(b)).map(|n| {
        Valor::mapa([("skill_index", Valor::from(u32::from(n))), ("icon", imagen(Some(n)).into()), ("is_current", (Some(n) == elegida).into()), ("hotkey", String::new().into()), ("cooldown_fraction", 0.0.into())])
    });
    m.push(("pet_skill_cells".into(), ordenes.collect::<Vec<_>>().into()));
    m.push(("skill_grid_cells".into(), celdas.collect::<Vec<_>>().into()));
    Valor::mapa(m)
}

#[allow(clippy::too_many_arguments)]
fn medir(activos: Res<crate::estados::Activos>, f: Res<Ficha>, b: Res<Bolsa>, mias: Res<MisHabilidades>, saberes: Res<Saberes>, atajos: Res<Atajos>, catalogos: Res<Catalogos>, mut barra: Single<&mut Abierta, With<Barra>>) {
    if f.is_changed() || activos.is_changed() || b.is_changed() || mias.is_changed() || atajos.is_changed() {
        let nuevos = datos(&f, &b, activos.tiene(VENENO), (&mias, &saberes, &atajos, &catalogos));
        if barra.datos != nuevos {
            barra.datos = nuevos;
        }
    }
}

/// El dibujo de la pocion que beberia cada tecla.
fn iconos_de_la_barra(
    mut commands: Commands,
    b: Res<Bolsa>,
    atajos: Res<Atajos>,
    huecos: Query<(Entity, Ref<HuecoIcono>)>,
    mut iconos: Iconos,
) {
    for (e, h) in huecos.iter().filter(|(_, h)| h.0 == "main_frame" && (h.is_added() || b.is_changed() || atajos.is_changed())) {
        let hay = atajos.bebida(h.1, &b);
        commands.entity(e).despawn_related::<Children>();
        if let Some((_, o)) = hay {
            commands.spawn((iconos.de(crate::bolsa::lustre(o), false, (0.0, 0.0), (20.0, 20.0)), ChildOf(e)));
        }
    }
}

/// La barra es del mundo: en la entrada y al elegir personaje no esta.
fn esconder(fase: Res<State<Fase>>, mut barra: Single<&mut Visibility, With<Barra>>) {
    let nueva = if matches!(fase.get(), Fase::Mundo | Fase::SinConexion) { Visibility::Inherited } else { Visibility::Hidden };
    barra.set_if_neq(nueva);
}

/// Los botones de la barra hacen lo mismo que sus teclas.
fn botones(mut sucesos: MessageReader<Suceso>, mut teclas: ResMut<ButtonInput<KeyCode>>, mut soltar: Local<Vec<KeyCode>>) {
    for t in soltar.drain(..) {
        teclas.release(t);
    }
    for s in sucesos.read().filter(|s| s.pantalla == "main_frame") {
        let t = match s.nombre.as_str() {
            "mainframe_myinven_click" => KeyCode::KeyI,
            "mainframe_chainfo_click" => KeyCode::KeyC,
            "mainframe_window_click" => KeyCode::KeyU,
            "mainframe_friend_click" => KeyCode::KeyF,
            "mainframe_guild_click" => KeyCode::KeyG,
            "mainframe_party_click" => KeyCode::KeyP,
            _ => continue,
        };
        teclas.press(t);
        soltar.push(t);
    }
}

fn escalar(ventana: Single<&Window, With<PrimaryWindow>>, mut escala: ResMut<UiScale>) {
    let e = ventana.height() / 480.0;
    if e > 0.0 && (escala.0 - e).abs() > 0.001 {
        escala.0 = e;
    }
}

#[allow(clippy::too_many_arguments)]
fn escribir(
    fase: Res<State<Fase>>,
    heroe: Query<&Actor, With<Heroe>>,
    terreno: Option<Res<Terreno>>,
    lugares: Res<Lugares>,
    carga: Res<Carga>,
    diagnosticos: Res<DiagnosticsStore>,
    lugar: Single<(&mut Text, &mut Visibility), (With<Lugar>, Without<Fps>)>,
    fps: Single<(&mut Text, &mut Visibility), With<Fps>>,
    ajustes: Res<crate::ajustes::Ajustes>,
) {
    let en_mundo = terreno.is_some() && *fase.get() == Fase::Mundo;
    let nuevo = match (terreno, &carga.error) {
        (Some(t), _) => {
            let donde = heroe.single().map_or(String::new(), |h| format!(" {:?}", h.casilla()));
            format!("{}{donde}", t.lugar.nombre)
        }
        (None, Some(e)) => e.clone(),
        (None, None) => frase!("Cargando {}...", "Loading {}...", lugares.todos.get(lugares.elegido).map_or("", |l| &l.nombre)),
    };
    // En el mundo lo dice el cartel del juego; aqui, solo lo que se esta cargando.
    let (mut texto, mut visto) = lugar.into_inner();
    visto.set_if_neq(if en_mundo || nuevo.is_empty() { Visibility::Hidden } else { Visibility::Inherited });
    if texto.0 != nuevo {
        texto.0 = nuevo;
    }
    let (mut fps, mut se_ve) = fps.into_inner();
    if ajustes.is_changed() && !ajustes.is_added() {
        se_ve.set_if_neq(if ajustes.ver_fps { Visibility::Inherited } else { Visibility::Hidden });
    }
    if let Some(f) = diagnosticos.get(&FrameTimeDiagnosticsPlugin::FPS).and_then(|d| d.smoothed()) {
        let nuevo = format!("{f:.0} FPS");
        if fps.0 != nuevo {
            fps.0 = nuevo;
        }
    }
}
