//! Piezas comunes de las ventanas: botones, paneles y cuadros de texto.

use bevy::{input_focus::{InputFocus, tab_navigation::TabIndex}, picking::hover::Hovered, prelude::*, ui_widgets::TextInput, text::{EditableText, EditableTextFilter}};

/// Una ventana que tapa el mapa: un clic sobre ella no hace caminar.
#[derive(Component)]
pub struct Tapa;

/// Una ventana que se cierra con Escape: mientras este, esa tecla no abre el menu.
#[derive(Component)]
pub struct ConEscape;

pub const ORO: Color = Color::srgb(0.93, 0.78, 0.45);
pub const CLARO: Color = Color::srgb(0.9, 0.88, 0.82);
const FONDO: Color = Color::srgba(0.04, 0.035, 0.03, 0.88);
const BORDE: Color = Color::srgb(0.42, 0.33, 0.18);
const BOTON: Color = Color::srgb(0.16, 0.12, 0.08);
const BOTON_ENCIMA: Color = Color::srgb(0.3, 0.22, 0.12);

/// El tamano de la letra normal del original: 13 pixeles con la ventana a 1024.
pub const NATIVA: f64 = 8.125;
/// La letra gruesa del juego.
pub const NEGRITA: Handle<Font> = bevy::asset::uuid_handle!("6f0b9c1e-52d4-4a8e-9c37-1d2f5b7a8e90");

/// Una letra con su grosor.
pub fn fuente(tamano: f32, negrita: bool) -> TextFont {
    let f = TextFont::from_font_size(FontSize::Px(tamano));
    if negrita { TextFont { font: NEGRITA.into(), ..f } } else { f }
}

pub fn letra(t: impl Into<String>, tamano: f32, color: Color) -> impl Bundle {
    (Text::new(t), TextFont::from_font_size(FontSize::Px(tamano)), TextColor(color))
}

pub fn panel(n: Node) -> impl Bundle {
    (
        Tapa,
        Node { flex_direction: FlexDirection::Column, border: UiRect::all(px(1)), padding: UiRect::all(px(12)), row_gap: px(6), ..n },
        BackgroundColor(FONDO),
        BorderColor::all(BORDE),
    )
}

/// Un boton que cambia de color al pasar por encima.
#[derive(Component)]
pub struct Boton;

pub fn boton(ancho: f32) -> impl Bundle {
    (
        Boton,
        Tapa,
        Hovered::default(),
        Node {
            width: px(ancho),
            padding: UiRect::axes(px(8), px(4)),
            border: UiRect::all(px(1)),
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(BOTON),
        BorderColor::all(BORDE),
    )
}

/// Un cuadro para escribir.
#[derive(Component)]
pub struct Cuadro {
    pub orden: u8,
}

#[derive(Component)]
struct Asteriscos(Entity);

/// Convierte un nodo en un cuadro para escribir.
pub fn campo(e: &mut EntityCommands, orden: u8, maximo: usize, secreto: bool, texto: &str, letra_px: f32, color: Color) {
    let este = e.id();
    e.insert((
        Cuadro { orden },
        Tapa,
        TextInput,
        // Sin esto, el motor quita el foco al pulsarlo.
        TabIndex(orden.into()),
        EditableText { max_characters: Some(maximo), ..EditableText::new(texto) },
        EditableTextFilter::new(|c| !c.is_control()),
        TextFont::from_font_size(FontSize::Px(letra_px)),
        TextColor(if secreto { Color::NONE } else { color }),
    ));
    if secreto {
        // Las letras no se ven; encima van los asteriscos.
        e.with_child((Asteriscos(este), letra("", letra_px, color), Node { position_type: PositionType::Absolute, left: px(0), top: px(0), ..default() }, Pickable::IGNORE));
    }
}

pub fn cuadro(padre: &mut ChildSpawnerCommands, orden: u8, maximo: usize, secreto: bool, texto: &str) -> Entity {
    let mut dentro = Entity::PLACEHOLDER;
    padre
        .spawn((
            Tapa,
            Node { width: px(170), height: px(20), border: UiRect::all(px(1)), padding: UiRect::axes(px(5), px(2)), ..default() },
            BackgroundColor(Color::srgb(0.02, 0.02, 0.02)),
            BorderColor::all(BORDE),
        ))
        .with_children(|c| {
            let mut e = c.spawn(Node { width: percent(100), height: percent(100), ..default() });
            campo(&mut e, orden, maximo, secreto, texto, 10.0, CLARO);
            dentro = e.id();
        });
    dentro
}

pub struct VentanasPlugin;

impl Plugin for VentanasPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (resaltar, tapar_clave, pasar_de_cuadro)).add_observer(enfocar);
    }
}

/// Pulsar un cuadro, o su borde, deja escribir en el.
fn enfocar(clic: On<PointerPress>, cuadros: Query<(), With<Cuadro>>, hijos: Query<&Children>, mut foco: ResMut<InputFocus>) {
    let suyo = hijos.get(clic.entity).into_iter().flatten().copied().find(|h| cuadros.contains(*h));
    let campo = if cuadros.contains(clic.entity) { Some(clic.entity) } else { suyo };
    if let Some(c) = campo {
        foco.set(c, bevy::input_focus::FocusCause::Navigated);
    }
}

fn resaltar(mut botones: Query<(&Hovered, &mut BackgroundColor), (Changed<Hovered>, With<Boton>)>) {
    for (h, mut f) in &mut botones {
        f.0 = if h.0 { BOTON_ENCIMA } else { BOTON };
    }
}

fn tapar_clave(cuadros: Query<&EditableText, Changed<EditableText>>, mut capas: Query<(&Asteriscos, &mut Text)>) {
    for (a, mut t) in &mut capas {
        if let Ok(c) = cuadros.get(a.0) {
            let nuevo = "*".repeat(c.value().into_iter().flat_map(str::chars).count());
            if t.0 != nuevo {
                t.0 = nuevo;
            }
        }
    }
}

/// El tabulador pasa al siguiente cuadro.
fn pasar_de_cuadro(teclas: Res<ButtonInput<KeyCode>>, cuadros: Query<(Entity, &Cuadro)>, mut foco: ResMut<InputFocus>) {
    if !teclas.just_pressed(KeyCode::Tab) || cuadros.is_empty() {
        return;
    }
    let mut lista: Vec<_> = cuadros.iter().collect();
    lista.sort_by_key(|(_, c)| c.orden);
    let i = lista.iter().position(|(e, _)| foco.get() == Some(*e)).map_or(0, |i| (i + 1) % lista.len());
    if let Some((e, _)) = lista.get(i) {
        foco.set(*e, bevy::input_focus::FocusCause::Navigated);
    }
}
