//! El mapa grande (Tab): la imagen del lugar girada 45 grados con el heroe en el centro, como la coloca el original.

use crate::idioma::{codigo, di, txt};
use crate::{
    actores::{Actor, Heroe},
    charla::Panel,
    mapas::Terreno,
    mundo::Fase,
    pantallas::{Abierta, Suceso},
};
use bevy::prelude::*;
use mu_datos::minimapa::{Marca, marcas};
use mu_rml::Valor;

/// El lado del mapa y la pantalla de referencia del original.
const LADO: f32 = 800.0;
const PANTALLA: Vec2 = Vec2::new(640.0, 480.0);
/// El original corre todas las marcas a la derecha despues de girarlas. Esto y su tamano son pixeles de la ventana.
const CORRE: f32 = 25.0;

#[derive(Resource, Default)]
struct Plano {
    abierto: bool,
    carpeta: u16,
    idioma: &'static str,
    marcas: Vec<Marca>,
}

#[derive(Component)]
struct Ventana;

pub struct MapaPlugin;

impl Plugin for MapaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Plano>()
            .add_systems(OnExit(Fase::Mundo), |mut p: ResMut<Plano>| p.abierto = false)
            .add_systems(Update, (abrir, pintar).chain().run_if(in_state(Fase::Mundo)).run_if(resource_exists::<Terreno>));
    }
}

fn girar(v: Vec2, grados: f32) -> Vec2 {
    Vec2::from_angle(grados.to_radians()).rotate(v)
}

/// De un punto con el centro en la pantalla y la vertical hacia arriba, a la pantalla.
fn en_pantalla(p: Vec2) -> Vec2 {
    Vec2::new(p.x + PANTALLA.x / 2.0, PANTALLA.y / 2.0 - p.y)
}

/// La matriz de un cuadrado de ese lado, girado, cuya esquina de arriba a la izquierda cae en `esquina`.
fn matriz(esquina: Vec2, grados: f32) -> String {
    let (s, c) = grados.to_radians().sin_cos();
    format!("matrix({c}, {}, {s}, {c}, {}, {})", -s, esquina.x, esquina.y)
}

/// El lugar de un punto del mapa respecto al heroe, antes de girar.
fn desde(heroe: Vec2, (x, y): (f32, f32)) -> Vec2 {
    // En la imagen, el eje x del juego baja y el y va a la derecha.
    let p = Vec2::new(y, x) / 256.0 * LADO;
    Vec2::new(p.x - heroe.x, heroe.y - p.y)
}

fn datos(p: &Plano, (x, y): (i32, i32), escala: f32) -> Valor {
    let heroe = Vec2::new(y as f32, x as f32) / 256.0 * LADO;
    let esquina = en_pantalla(girar(desde(heroe, (0.0, 0.0)), 45.0));
    let marcas = p.marcas.iter().map(|m| {
        let lado = if m.puerta { 30.0 } else { 15.0 } / escala;
        let centro = girar(desde(heroe, (m.casilla.0 as f32, m.casilla.1 as f32)), 45.0) + Vec2::X * CORRE / escala;
        let esquina = en_pantalla(centro + girar(Vec2::new(-lado, lado) / 2.0, m.giro));
        Valor::mapa([("portal", Valor::from(m.puerta)), ("size", Valor::Numero(lado.into())), ("transform", matriz(esquina, m.giro).into())])
    });
    let clip = Valor::mapa([("left", 0.0), ("top", 0.0), ("width", 640.0), ("height", 430.0), ("world_left", 0.0), ("world_top", 0.0)].map(|(k, v)| (k, Valor::Numero(v))));
    Valor::mapa([
        ("clips", vec![clip].into()),
        ("map_source", format!("../../../../World{}/mini_map.tga", p.carpeta).into()),
        ("map_transform", matriz(esquina, 45.0).into()),
        ("markers", marcas.collect::<Vec<_>>().into()),
        ("side_lines", lados().into()),
        ("close_hint", txt("Close388").into()),
        ("hint_visible", false.into()),
        ("text_px", Valor::Numero(crate::ventanas::NATIVA)),
    ])
}

/// Los bordes de los lados: la misma franja de arriba, puesta de pie.
fn lados() -> Vec<Valor> {
    let (w, h) = (35.0, 6.0);
    let (ew, eh) = (41.7, 8.0);
    (0..14)
        .flat_map(|i| {
            let y = i as f32 * (w - 3.0);
            [(h / 2.0, -90.0_f32), (PANTALLA.x - h / 2.0, 90.0)].map(|(x, g)| {
                let esquina = girar(Vec2::new(-w / 2.0, h / 2.0), g);
                let (s, c) = g.to_radians().sin_cos();
                let (e, f) = (x + esquina.x, y - esquina.y);
                Valor::from(format!("matrix({}, {}, {}, {}, {e}, {f})", c * w / ew, -s * w / ew, s * h / eh, c * h / eh))
            })
        })
        .collect()
}

fn abrir(
    teclas: Res<ButtonInput<KeyCode>>,
    escribe: Query<(), With<crate::ventanas::Cuadro>>,
    mut sucesos: MessageReader<Suceso>,
    terreno: Res<Terreno>,
    datos: Res<crate::Datos>,
    mut panel: ResMut<Panel>,
    mut p: ResMut<Plano>,
) {
    let cerrar = sucesos.read().any(|s| s.nombre == "minimap_close") || teclas.just_pressed(KeyCode::Escape);
    let pedido = *panel == Panel::Mapa;
    if pedido {
        *panel = Panel::Ninguno;
    }
    let alternar = pedido || (teclas.just_pressed(KeyCode::Tab) && escribe.is_empty());
    let carpeta = terreno.lugar.carpeta;
    if (p.carpeta, p.idioma) != (carpeta, codigo()) {
        (p.carpeta, p.idioma) = (carpeta, codigo());
        let (dir, fin) = (di("Spn", "Eng"), di("spn", "eng"));
        let ruta = datos.0.join(format!("Local/{dir}/Minimap/Minimap_World{carpeta}_{fin}.bmd"));
        // No todos los mapas tienen marcas.
        p.marcas = marcas(&ruta).unwrap_or_default();
    }
    if (p.abierto && cerrar) || (alternar && (p.abierto || mu_datos::hallar(&datos.0.join(format!("World{carpeta}/mini_map.png"))).is_some())) {
        p.abierto = !p.abierto && !cerrar;
    }
}

fn pintar(mut commands: Commands, p: Res<Plano>, escala: Res<UiScale>, heroe: Single<&Actor, With<Heroe>>, mut antes: Local<Option<(i32, i32)>>, mut ventana: Query<(Entity, &mut Abierta), With<Ventana>>) {
    let ahora = p.abierto.then(|| heroe.casilla());
    if ahora == *antes && !p.is_changed() && !escala.is_changed() {
        return;
    }
    *antes = ahora;
    match (ahora, ventana.single_mut()) {
        (Some(c), Ok((_, mut a))) => a.datos = datos(&p, c, escala.0),
        (Some(c), Err(_)) => {
            commands.spawn((
                Ventana,
                crate::ventanas::ConEscape,
                DespawnOnExit(Fase::Mundo),
                Abierta { nombre: "mini_map", datos: datos(&p, c, escala.0) },
                Node { position_type: PositionType::Absolute, left: percent(50), margin: UiRect::left(px(-320)), top: px(0), width: px(640), height: px(480), ..default() },
                Pickable::IGNORE,
            ));
        }
        (None, Ok((e, _))) => commands.entity(e).try_despawn(),
        _ => {}
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_heroe_cae_en_el_centro() {
        // La esquina del mapa mas el lugar del heroe dentro de la imagen, girado, es el centro de la pantalla.
        let (x, y) = (133.0, 86.0);
        let heroe = Vec2::new(y, x) / 256.0 * LADO;
        let p = en_pantalla(girar(desde(heroe, (x, y)), 45.0));
        assert!((p - PANTALLA / 2.0).length() < 1e-3);
        let esquina = en_pantalla(girar(desde(heroe, (0.0, 0.0)), 45.0));
        let dentro = Vec2::from_angle(-45_f32.to_radians()).rotate(heroe);
        assert!((esquina + dentro - PANTALLA / 2.0).length() < 1e-2);
    }
}
