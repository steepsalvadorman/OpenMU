//! El cuadro que cuenta un objeto al senalarlo, con las lineas y los colores del juego original.

use crate::{
    actores::{Catalogos, Heroe, Jugador},
    bolsa::{Almacen, Bolsa, Hueco, PUESTOS, objeto_en},
    charla::Saberes,
    combate::Ficha,
    guion::{Orden, decir},
    idioma::{codigo, di, frase},
    mundo::Fase,
    ventanas::letra,
};
use bevy::{ecs::system::SystemParam, prelude::*, window::PrimaryWindow};
use mu_datos::{Detalles, detalle::{Consulta, Ejemplar, Linea, Portador, Tono}};
use mu_red::Objeto;

const LETRA: f32 = 8.0;
/// Lo que ocupan una linea y un espacio, para que el cuadro no se salga por abajo.
const ALTO: f32 = 10.0;
const ESPACIO: f32 = 5.0;

#[derive(Component)]
pub struct Detalle;

#[derive(Resource)]
struct Tablas(Detalles);

pub struct DetallePlugin;

impl Plugin for DetallePlugin {
    fn build(&self, app: &mut App) {
        let datos = &app.world().resource::<crate::Datos>().0;
        let tablas = Detalles::cargar(datos).unwrap_or_else(|e| {
            error!("{e}");
            Detalles::default()
        });
        app.insert_resource(Tablas(tablas)).add_observer(mirar).add_systems(Update, ordenes.run_if(in_state(Fase::Mundo)));
    }
}

/// El cuadro, aun vacio.
pub fn cuadro() -> impl Bundle {
    (
        Detalle,
        Node {
            position_type: PositionType::Absolute,
            display: Display::None,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect::axes(px(5), px(4)),
            max_width: px(300),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.85)),
        GlobalZIndex(10),
        Pickable::IGNORE,
    )
}

/// El color de la letra y, en algunas lineas, el del fondo.
fn colores(t: Tono) -> (Color, Option<Color>) {
    let c = Color::srgb_u8;
    match t {
        Tono::Blanco => (Color::WHITE, None),
        Tono::Azul => (c(0x80, 0xB3, 0xFF), None),
        Tono::Gris => (c(0x66, 0x66, 0x66), None),
        Tono::Rojo => (c(0xFF, 0x33, 0x1A), None),
        Tono::Amarillo => (c(0xFF, 0xCC, 0x1A), None),
        Tono::Verde => (c(0x1A, 0xFF, 0x80), None),
        Tono::Morado => (c(0xFF, 0x1A, 0xFF), None),
        Tono::Malva => (c(0xCC, 0x80, 0xCC), None),
        Tono::Violeta => (c(0xB3, 0x66, 0xFF), None),
        Tono::Naranja => (c(0xE6, 0x6B, 0x0A), None),
        Tono::FondoRojo => (Color::WHITE, Some(c(160, 0, 0))),
        Tono::FondoAzul => (Color::WHITE, Some(c(0, 0, 160))),
        Tono::FondoAmarillo => (Color::WHITE, Some(c(160, 102, 0))),
        Tono::FondoVerde => (c(0, 255, 0), Some(c(60, 60, 200))),
    }
}

/// Todo lo que hace falta para describir un objeto.
#[derive(SystemParam)]
struct Contador<'w, 's> {
    tablas: Res<'w, Tablas>,
    catalogos: Res<'w, Catalogos>,
    saberes: Res<'w, Saberes>,
    ficha: Res<'w, Ficha>,
    bolsa: Res<'w, Bolsa>,
    heroe: Query<'w, 's, &'static Jugador, With<Heroe>>,
}

fn ejemplar(o: &Objeto) -> Ejemplar {
    Ejemplar {
        grupo: o.grupo,
        numero: o.numero,
        nivel: o.nivel,
        durabilidad: o.durabilidad,
        suerte: o.suerte,
        habilidad: o.habilidad,
        opcion: o.opcion,
        excelentes: o.excelentes,
        antiguo: o.antiguo,
        armonia: (o.armonia > 0).then_some((o.armonia >> 4, o.armonia & 0xF)),
        guardian: o.guardian,
        // El servidor manda 15 cuando no hay bono.
        bono_engarces: (!o.engarces.is_empty() && o.bono_engarces < 15).then_some(o.bono_engarces),
        engarces: o.engarces.clone(),
        caduca: o.caduca,
        caducado: o.caducado,
    }
}

impl Contador<'_, '_> {
    fn lineas(&self, o: &Objeto, puesto: bool) -> Vec<Linea> {
        let (clase, grado) = self.heroe.single().map_or((crate::vestuario::Clase::Mago, 0), |j| crate::vestuario::clase(j.aspecto.clase));
        let f = &self.ficha;
        let de = Portador {
            clase: clase as usize,
            grado: grado + 1,
            nivel: f.nivel.into(),
            atributos: f.atributos,
            vida: f.vida.1,
            mana: f.mana.1,
            puesto: self.bolsa.mochila.range(..PUESTOS).filter(|(_, o)| o.durabilidad > 0).filter_map(|(_, o)| Some((o.grupo, o.numero, o.antiguo?.0))).collect(),
        };
        let monstruo = |n| self.catalogos.monstruos.de(n).map(|m| m.nombre(codigo()).to_owned());
        let c = Consulta { objetos: &self.catalogos.objetos, habilidades: &self.saberes.0, monstruo: &monstruo, idioma: codigo(), de: &de, puesto };
        self.tablas.0.lineas(&ejemplar(o), c)
    }

    /// Lo que se cuenta de un hueco, con su precio si esta en una tienda personal.
    fn de_hueco(&self, h: Hueco) -> Option<Vec<Linea>> {
        let b = &self.bolsa;
        let i = objeto_en(b, h, &self.catalogos)?;
        let mut l = self.lineas(b.ver(h.0).get(&i)?, h.0 == Almacen::Mochila && i < PUESTOS);
        let precio = match h.0 {
            Almacen::Puesto => Some(b.precios.get(&i)),
            Almacen::Escaparate => Some(b.costes.get(&i)),
            _ => None,
        };
        if let Some(p) = precio {
            let p = p.map_or_else(|| di("¿? (botón derecho para ponerlo)", "? (right click to set it)").to_owned(), |p| p.texto(&self.catalogos));
            l.insert(0, Linea { texto: frase!("Precio: {p}", "Price: {p}"), tono: Tono::Amarillo, negrita: true });
        }
        Some(l)
    }
}

/// Escribe las lineas en el cuadro y lo pone a la izquierda del punto: las ventanas estan a la derecha.
fn mostrar(commands: &mut Commands, (cuadro, n): (Entity, &mut Node), lineas: &[Linea], punto: Vec2, pantalla: Vec2) {
    let alto: f32 = lineas.iter().map(|l| if l.texto.is_empty() { ESPACIO } else { ALTO }).sum::<f32>() + 8.0;
    n.display = Display::Flex;
    (n.right, n.top) = (px(pantalla.x - punto.x + 12.0), px((punto.y - 10.0).min(pantalla.y - alto).max(0.0)));
    commands.entity(cuadro).despawn_related::<Children>().with_children(|c| {
        for l in lineas {
            if l.texto.is_empty() {
                c.spawn((Node { height: px(ESPACIO), ..default() }, Pickable::IGNORE));
                continue;
            }
            let (color, fondo) = colores(l.tono);
            let mut e = c.spawn((letra(l.texto.clone(), LETRA, color), TextLayout::justify(Justify::Center), Pickable::IGNORE));
            if let Some(f) = fondo {
                e.insert(BackgroundColor(f));
            }
        }
    });
}

fn mirar(
    sobre: On<PointerOver>,
    mut commands: Commands,
    huecos: Query<&Hueco>,
    contador: Contador,
    ventana: Single<&Window, With<PrimaryWindow>>,
    escala: Res<UiScale>,
    mut detalle: Query<(Entity, &mut Node), With<Detalle>>,
) {
    let (Ok(h), Ok((cuadro, mut n))) = (huecos.get(sobre.entity), detalle.single_mut()) else { return };
    let Some((lineas, p)) = contador.de_hueco(*h).zip(ventana.cursor_position()) else {
        n.display = Display::None;
        return;
    };
    mostrar(&mut commands, (cuadro, &mut n), &lineas, p / escala.0, ventana.size() / escala.0);
}

/// `detalle n` escribe lo que se cuenta de un hueco; con la mochila abierta, tambien lo ensena.
fn ordenes(
    mut recibidas: MessageReader<Orden>,
    mut commands: Commands,
    contador: Contador,
    ventana: Single<&Window, With<PrimaryWindow>>,
    escala: Res<UiScale>,
    mut detalle: Query<(Entity, &mut Node), With<Detalle>>,
) {
    for o in recibidas.read().filter(|o| o.nombre == "detalle") {
        let n = o.resto.trim().parse::<u8>().unwrap_or_default();
        let l = contador.bolsa.mochila.get(&n).map(|o| contador.lineas(o, n < PUESTOS)).unwrap_or_default();
        decir(&serde_json::json!({"detalle": n, "lineas": l.iter().map(|l| if l.texto.is_empty() { String::new() } else { format!("{:?}: {}", l.tono, l.texto) }).collect::<Vec<_>>()}));
        if let Ok((cuadro, mut n)) = detalle.single_mut() {
            let pantalla = ventana.size() / escala.0;
            mostrar(&mut commands, (cuadro, &mut n), &l, Vec2::new(pantalla.x - 200.0, 20.0), pantalla);
        }
    }
}
