//! El cuadro que cuenta un objeto al senalarlo, con las lineas y los colores del juego original.

use crate::{
    actores::{Catalogos, Heroe, Jugador},
    bolsa::{Almacen, Bolsa, Hueco, PUESTOS, objeto_en},
    charla::Saberes,
    combate::Ficha,
    guion::{Orden, decir},
    idioma::{codigo, di, frase},
    mundo::Fase,
    ventanas::fuente,
};
use bevy::{ecs::system::SystemParam, prelude::*, text::LineHeight, ui::UiSystems, window::PrimaryWindow};
use mu_datos::{Detalles, detalle::{Calculo, Consulta, Ejemplar, Linea, Portador, Tono}};
use mu_red::Objeto;

/// Las medidas del original, en sus 640 puntos de ancho: la letra, el alto de una linea, lo que avanza y un espacio.
const LETRA: f32 = 8.125;
const LINEA: f32 = 10.0;
const AVANCE: f32 = 11.0;
const ESPACIO: f32 = 5.5;
/// Empieza una casilla por debajo de donde empieza el objeto.
const CASILLA: f32 = 20.0;

/// El punto de arriba en el centro del cuadro.
#[derive(Component, Default)]
pub struct Detalle(Vec2);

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
        app.insert_resource(Tablas(tablas)).add_observer(mirar)
            .add_systems(Update, ordenes.run_if(in_state(Fase::Mundo)))
            .add_systems(PostUpdate, colocar.after(UiSystems::Layout));
    }
}

/// El cuadro, aun vacio.
pub fn cuadro() -> impl Bundle {
    (
        Detalle::default(),
        Node {
            position_type: PositionType::Absolute,
            display: Display::None,
            flex_direction: FlexDirection::Column,
            padding: UiRect::horizontal(px(2)),
            border: UiRect::all(px(1)),
            ..default()
        },
        BackgroundColor(Color::BLACK.with_alpha(0.8)),
        BorderColor::all(Color::BLACK),
        Visibility::Hidden,
        GlobalZIndex(10),
        Pickable::IGNORE,
    )
}

/// Centra el cuadro en su punto sin que se salga de la pantalla. Su tamano se sabe despues de montarlo, y hasta entonces no se ve.
fn colocar(mut cuadros: Query<(&Detalle, &ComputedNode, &mut Node, &mut Visibility), Changed<ComputedNode>>, ventana: Single<&Window, With<PrimaryWindow>>, escala: Res<UiScale>) {
    let pantalla = ventana.size() / escala.0;
    for (d, c, mut n, mut v) in &mut cuadros {
        let t = c.size() * c.inverse_scale_factor();
        if t.y <= 0.0 {
            continue;
        }
        n.left = px((d.0.x - t.x / 2.0).min(pantalla.x - t.x).max(0.0));
        n.top = px(d.0.y.min(pantalla.y - t.y).max(0.0));
        *v = Visibility::Inherited;
    }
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
pub struct Contador<'w, 's> {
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

/// La durabilidad maxima de un objeto.
pub fn maxima(o: &Objeto, objetos: &mu_datos::Objetos) -> f32 {
    objetos.objeto(o.grupo, o.numero).map_or(0.0, |t| mu_datos::detalle::maxima(&ejemplar(o), t, o.excelentes > 0 && o.grupo < 12) as f32)
}

impl Contador<'_, '_> {
    fn con_consulta<T>(&self, puesto: bool, f: impl FnOnce(Consulta) -> T) -> T {
        let (clase, grado) = self.heroe.single().map_or((crate::vestuario::Clase::Mago, 0), |j| crate::vestuario::clase(j.aspecto.clase));
        let ficha = &self.ficha;
        let de = Portador {
            clase: clase as usize,
            grado: grado + 1,
            nivel: ficha.nivel.into(),
            maestro: 0,
            atributos: ficha.atributos,
            vida: ficha.vida.1,
            mana: ficha.mana.1,
            puesto: self.bolsa.mochila.range(..PUESTOS).filter(|(_, o)| o.durabilidad > 0).filter_map(|(_, o)| Some((o.grupo, o.numero, o.antiguo?.0))).collect(),
        };
        let monstruo = |n| self.catalogos.monstruos.de(n).map(|m| m.nombre(codigo()).to_owned());
        let c = Consulta { objetos: &self.catalogos.objetos, habilidades: &self.saberes.0, monstruo: &monstruo, idioma: codigo(), de: &de, puesto };
        f(c)
    }

    fn lineas(&self, o: &Objeto, puesto: bool) -> Vec<Linea> {
        self.con_consulta(puesto, |c| self.tablas.0.lineas(&ejemplar(o), c))
    }

    pub fn ficha(&self) -> &Ficha {
        &self.ficha
    }

    /// Los numeros de la ventana del personaje.
    pub fn calculo(&self, habilidad: Option<u16>) -> Calculo {
        let equipo = self.bolsa.mochila.range(..PUESTOS).map(|(h, o)| (*h, ejemplar(o))).collect();
        self.con_consulta(true, |c| self.tablas.0.calcular(&equipo, habilidad, c))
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

/// Escribe las lineas en el cuadro. El punto es el centro del borde de arriba del objeto.
fn mostrar(commands: &mut Commands, cuadro: (Entity, &mut Detalle, &mut Node, &mut Visibility), lineas: &[Linea], punto: Vec2) {
    let (e, d, n, v) = cuadro;
    // El original cuenta asi el alto para no pasar de la barra de abajo.
    let alto: f32 = lineas.iter().map(|l| if l.texto.is_empty() { ESPACIO } else { AVANCE }).sum();
    *d = Detalle(Vec2::new(punto.x, (punto.y + CASILLA).min(420.0 - alto)));
    n.display = Display::Flex;
    *v = Visibility::Hidden;
    commands.entity(e).despawn_related::<Children>().with_children(|c| {
        for l in lineas {
            let alto = if l.texto.is_empty() { ESPACIO } else { AVANCE };
            let mut fila = c.spawn((Node { height: px(alto), flex_shrink: 0.0, justify_content: JustifyContent::Center, align_items: AlignItems::Start, ..default() }, Pickable::IGNORE));
            if l.texto.is_empty() {
                continue;
            }
            let (color, fondo) = colores(l.tono);
            fila.with_children(|f| {
                // El fondo de color ocupa toda la linea, sin la separacion.
                let mut caja = f.spawn((Node { height: px(LINEA), flex_grow: 1.0, justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, Pickable::IGNORE));
                if let Some(f) = fondo {
                    caja.insert(BackgroundColor(f));
                }
                caja.with_child((Text::new(l.texto.clone()), fuente(LETRA, l.negrita), LineHeight::Px(LINEA), TextLayout::linebreak(LineBreak::NoWrap), TextColor(color), Pickable::IGNORE));
            });
        }
    });
}

type Cuadro<'w, 's> = Query<'w, 's, (Entity, &'static mut Detalle, &'static mut Node, &'static mut Visibility)>;

fn mirar(
    sobre: On<PointerOver>,
    mut commands: Commands,
    huecos: Query<(&Hueco, &UiGlobalTransform, &ComputedNode)>,
    contador: Contador,
    sitios: Query<(&Hueco, &UiGlobalTransform, &ComputedNode), Without<Detalle>>,
    mut detalle: Cuadro,
) {
    let (Ok((h, ..)), Ok((e, mut d, mut n, mut v))) = (huecos.get(sobre.entity), detalle.single_mut()) else { return };
    let Some(lineas) = contador.de_hueco(*h) else {
        n.display = Display::None;
        return;
    };
    // El centro del objeto entero, aunque el raton este en una de sus casillas.
    let suyo = objeto_en(&contador.bolsa, *h, &contador.catalogos);
    let caja = sitios.iter().filter(|(s, ..)| s.0 == h.0 && objeto_en(&contador.bolsa, **s, &contador.catalogos) == suyo).fold(None::<Rect>, |r, (_, t, c)| {
        let suya = Rect::from_center_size(t.translation * c.inverse_scale_factor(), c.size() * c.inverse_scale_factor());
        Some(r.map_or(suya, |r| r.union(suya)))
    });
    let punto = caja.map_or(Vec2::ZERO, |r| Vec2::new(r.center().x, r.min.y));
    mostrar(&mut commands, (e, &mut d, &mut n, &mut v), &lineas, punto);
}

/// `detalle n` escribe lo que se cuenta de un hueco; con la mochila abierta, tambien lo ensena.
fn ordenes(
    mut recibidas: MessageReader<Orden>,
    mut commands: Commands,
    contador: Contador,
    mut detalle: Cuadro,
) {
    for o in recibidas.read().filter(|o| o.nombre == "detalle") {
        let n = o.resto.trim().parse::<u8>().unwrap_or_default();
        let l = contador.bolsa.mochila.get(&n).map(|o| contador.lineas(o, n < PUESTOS)).unwrap_or_default();
        decir(&serde_json::json!({"detalle": n, "lineas": l.iter().map(|l| if l.texto.is_empty() { String::new() } else { format!("{:?}: {}", l.tono, l.texto) }).collect::<Vec<_>>()}));
        if let Ok((e, mut d, mut n, mut v)) = detalle.single_mut() {
            mostrar(&mut commands, (e, &mut d, &mut n, &mut v), &l, Vec2::new(320.0, 20.0));
        }
    }
}
