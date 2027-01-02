//! El cartel que explica lo que hay debajo del raton: los botones de las pantallas y las habilidades de la barra.

use crate::{
    charla::{MisHabilidades, Saberes, lanzables},
    idioma::{codigo, frase},
    pantallas::{Pista, Suceso},
    ventanas::{CLARO, letra},
};
use bevy::{prelude::*, window::PrimaryWindow};

#[derive(Resource, Default)]
pub struct Ayuda {
    texto: String,
    /// La pieza que lo pidio: si desaparece, su cartel tambien.
    de: Option<Entity>,
}

impl Ayuda {
    pub fn poner(&mut self, texto: String) {
        (self.texto, self.de) = (texto, None);
    }

    pub fn quitar(&mut self) {
        *self = Self::default();
    }
}

#[derive(Component)]
struct Cartel;

pub struct AyudaPlugin;

impl Plugin for AyudaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Ayuda>()
            .add_observer(entrar)
            .add_observer(salir)
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn((
                    Cartel,
                    Node { position_type: PositionType::Absolute, display: Display::None, padding: UiRect::axes(px(5), px(3)), max_width: px(200), ..default() },
                    BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.88)),
                    GlobalZIndex(40),
                    Pickable::IGNORE,
                    letra("", 8.0, CLARO),
                ));
            })
            .add_systems(Update, (habilidades, pintar).chain());
    }
}

fn entrar(sobre: On<PointerOver>, pistas: Query<&Pista>, mut ayuda: ResMut<Ayuda>) {
    if let Ok(p) = pistas.get(sobre.entity) {
        *ayuda = Ayuda { texto: p.0.clone(), de: Some(sobre.entity) };
    }
}

fn salir(fuera: On<PointerOut>, mut ayuda: ResMut<Ayuda>) {
    if ayuda.de == Some(fuera.entity) {
        ayuda.quitar();
    }
}

/// Las habilidades de la barra y de su lista.
fn habilidades(mut sucesos: MessageReader<Suceso>, mias: Res<MisHabilidades>, saberes: Res<Saberes>, mut ayuda: ResMut<Ayuda>) {
    for s in sucesos.read().filter(|s| s.pantalla == "main_frame") {
        let n = s.argumentos.first().map_or(0, |a| a.numero() as usize);
        let cual = match s.nombre.as_str() {
            "skill_hotkey_hover" | "skill_grid_hover" => lanzables(&mias, &saberes).nth(n),
            "skill_current_hover" => mias.elegida.or_else(|| lanzables(&mias, &saberes).next()),
            "skill_pet_hover" => Some(n as u16),
            "skill_unhover" => None,
            _ => continue,
        };
        if let Some([nombre, que]) = cual.and_then(crate::cuervo::orden) {
            ayuda.poner(format!("{nombre}\n{que}"));
            continue;
        }
        match cual.and_then(|n| saberes.0.de(n)) {
            Some(h) => {
                let mut t = h.nombre(codigo()).to_owned();
                if h.mana > 0 {
                    t += &frase!("\nManá: {}", "\nMana: {}", h.mana);
                }
                if h.ability_gauge > 0 {
                    t += &format!("\nAG: {}", h.ability_gauge);
                }
                ayuda.poner(t);
            }
            None => ayuda.quitar(),
        }
    }
}

fn pintar(mut ayuda: ResMut<Ayuda>, vivas: Query<(), With<Pista>>, ventana: Single<&Window, With<PrimaryWindow>>, escala: Res<UiScale>, mut cartel: Single<(&mut Text, &mut Node, &ComputedNode), With<Cartel>>) {
    if ayuda.de.is_some_and(|e| !vivas.contains(e)) {
        ayuda.quitar();
    }
    let (texto, nodo, caja) = &mut *cartel;
    let Some(p) = ventana.cursor_position().filter(|_| !ayuda.texto.is_empty()) else {
        if nodo.display != Display::None {
            nodo.display = Display::None;
        }
        return;
    };
    if texto.0 != ayuda.texto {
        texto.0.clone_from(&ayuda.texto);
    }
    nodo.display = Display::Flex;
    // Encima del raton y siempre dentro de la ventana.
    let (p, caja) = (p / escala.0, caja.size * caja.inverse_scale_factor);
    let (ancho, alto) = (ventana.width() / escala.0, ventana.height() / escala.0);
    let arriba = if p.y - caja.y - 6.0 < 0.0 { p.y + 18.0 } else { p.y - caja.y - 6.0 };
    (nodo.left, nodo.top) = (px((p.x - caja.x / 2.0).clamp(0.0, (ancho - caja.x).max(0.0))), px(arriba.clamp(0.0, (alto - caja.y).max(0.0))));
}
