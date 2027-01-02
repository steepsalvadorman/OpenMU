//! Piezas comunes de las ventanas: letras y cuadros de texto.

use bevy::{input_focus::{InputFocus, tab_navigation::TabIndex}, prelude::*, ui_widgets::TextInput, text::{EditableText, EditableTextFilter}};

/// Una ventana que tapa el mapa: un clic sobre ella no hace caminar.
#[derive(Component)]
pub struct Tapa;

/// Una ventana que se cierra con Escape: mientras este, esa tecla no abre el menu.
#[derive(Component)]
pub struct ConEscape;

pub const CLARO: Color = Color::srgb(0.9, 0.88, 0.82);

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

/// Un cuadro para escribir.
#[derive(Component)]
pub struct Cuadro {
    pub orden: u8,
}

#[derive(Component)]
struct Asteriscos(Entity);

/// Convierte un nodo en un cuadro para escribir.
pub fn campo(e: &mut EntityCommands, orden: u8, maximo: usize, secreto: bool, texto: &str, letra_px: f32, color: Color, alto: Option<f32>) {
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
    // Con el alto de su renglon, lo escrito queda en el medio.
    let alto = alto.map(bevy::text::LineHeight::Px);
    if let Some(a) = alto {
        e.insert(a);
    }
    if secreto {
        // Las letras no se ven; encima van los asteriscos.
        e.with_child((Asteriscos(este), letra("", letra_px, color), alto.unwrap_or_default(), Node { position_type: PositionType::Absolute, left: px(0), top: px(0), ..default() }, Pickable::IGNORE));
    }
}

pub struct VentanasPlugin;

impl Plugin for VentanasPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (tapar_clave, pasar_de_cuadro)).add_observer(enfocar);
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
