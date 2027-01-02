//! El cuadro que cuenta un objeto al senalarlo, con las lineas y los colores del juego original.

use crate::{
    actores::{Catalogos, Heroe, Jugador},
    bolsa::{Almacen, Bolsa, Hueco, PUESTOS, objeto_en},
    charla::Saberes,
    combate::Ficha,
    guion::{Orden, decir},
    idioma::{codigo, con, txt},
    mundo::{Fase, Recibido, Red},
    ventanas::fuente,
};
use bevy::{ecs::system::SystemParam, prelude::*, text::LineHeight, ui::UiSystems, window::PrimaryWindow};
use mu_datos::{detalle::mezclas::{Clase, Estado, Mezclas, Receta}, Detalles, detalle::{Calculo, Consulta, Ejemplar, Linea, Portador, Tono, Trato, con_comas}};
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
struct Tablas(Detalles, Mezclas);

pub struct DetallePlugin;

impl Plugin for DetallePlugin {
    fn build(&self, app: &mut App) {
        let datos = &app.world().resource::<crate::Datos>().0;
        let tablas = Detalles::cargar(datos).unwrap_or_else(|e| {
            error!("{e}");
            Detalles::default()
        });
        let mezclas = Mezclas::cargar(datos).unwrap_or_else(|e| {
            error!("{e}");
            Mezclas::default()
        });
        app.insert_resource(Tablas(tablas, mezclas)).add_observer(mirar)
            .add_systems(Update, (ordenes, mascotas.run_if(resource_exists::<Red>)).run_if(in_state(Fase::Mundo)))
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

pub fn ejemplar(o: &Objeto) -> Ejemplar {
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

/// El caballo y el cuervo del senor oscuro.
fn es_mascota(o: &Objeto) -> bool {
    o.grupo == 13 && matches!(o.numero, 4 | 5)
}

/// Pregunta el nivel de las mascotas que se ven, y guarda la respuesta.
fn mascotas(mut recibidos: MessageReader<Recibido>, red: Res<Red>, mut b: ResMut<Bolsa>, mut pedidas: Local<std::collections::HashMap<(Almacen, u8), Objeto>>) {
    // Aqui cada sitio tiene otro numero que al mover objetos.
    const TODOS: [(Almacen, u8); 7] = [(Almacen::Mochila, 0), (Almacen::Baul, 1), (Almacen::Trato, 2), (Almacen::Ajeno, 3), (Almacen::Mezcla, 4), (Almacen::Escaparate, 5), (Almacen::Tienda, 6)];
    for Recibido(m) in recibidos.read() {
        if let Some(r) = mu_red::paquetes::juego::PetInfoResponse::leer(m)
            && let Some(h) = TODOS.into_iter().find(|a| a.1 == r.storage()).map(|a| (a.0, r.item_slot())).filter(|h| pedidas.contains_key(h))
        {
            b.mascotas.insert(h, mu_datos::detalle::Mascota { nivel: r.level(), experiencia: r.experience(), vida: r.health() });
        }
    }
    if !b.is_changed() {
        return;
    }
    let hay: std::collections::HashMap<_, _> = TODOS.into_iter().flat_map(|(a, _)| b.ver(a).iter().filter(|(_, o)| es_mascota(o)).map(move |(i, o)| ((a, *i), o.clone()))).collect();
    if *pedidas == hay {
        return;
    }
    for (h, o) in hay.iter().filter(|(h, o)| pedidas.get(h) != Some(o)) {
        let sitio = TODOS.into_iter().find(|a| a.0 == h.0).map_or(0, |a| a.1);
        red.enviar(mu_red::paquetes::envio::pet_info_request(u8::from(o.numero == 4), sitio, h.1));
    }
    b.bypass_change_detection().mascotas.retain(|h, _| hay.contains_key(h));
    *pedidas = hay;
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
            caballo: self.bolsa.mascotas.get(&(Almacen::Mochila, 8)).map(|m| m.nivel),
        };
        let monstruo = |n| self.catalogos.monstruos.de(n).map(|m| m.nombre(codigo()).to_owned());
        let c = Consulta { objetos: &self.catalogos.objetos, habilidades: &self.saberes.0, monstruo: &monstruo, idioma: codigo(), de: &de, puesto };
        f(c)
    }

    /// El nombre de lo que hay en el suelo.
    pub fn etiqueta(&self, s: &crate::bolsa::EnSuelo) -> Option<mu_datos::detalle::Etiqueta> {
        match &s.objeto {
            Some(o) => self.con_consulta(false, |c| self.tablas.0.etiqueta(&ejemplar(o), c)),
            None => Some(self.tablas.0.etiqueta_de_zen(s.zen)),
        }
    }

    /// Lo que vale un objeto.
    pub fn valor(&self, o: &Objeto, para: Trato) -> i64 {
        self.catalogos.objetos.objeto(o.grupo, o.numero).map_or(0, |t| self.con_consulta(false, |c| self.tablas.0.precio(&ejemplar(o), t, para, c)))
    }

    fn puesto_en_la_mezcla(&self) -> Vec<Ejemplar> {
        self.bolsa.ver(Almacen::Mezcla).values().map(ejemplar).collect()
    }

    /// Que sale de lo que hay puesto en la mezcla, y que le falta.
    pub fn mezcla(&self, clase: Clase) -> Estado {
        self.con_consulta(false, |c| self.tablas.1.estado(clase, &self.tablas.0, &self.puesto_en_la_mezcla(), c))
    }

    pub fn entra_en_la_mezcla(&self, clase: Clase, o: &Objeto) -> bool {
        self.con_consulta(false, |c| self.tablas.1.admite(clase, &self.tablas.0, &self.puesto_en_la_mezcla(), &ejemplar(o), c))
    }

    pub fn clase_de_mezcla(&self) -> Clase {
        self.bolsa.clase_de_mezcla()
    }

    pub fn receta(&self, clase: Clase, id: u16) -> Option<&Receta> {
        self.tablas.1.de(clase, id)
    }

    pub fn engarces(&self, l: &[u8]) -> Vec<String> {
        self.con_consulta(false, |c| self.tablas.0.lista_de_engarces(l, c))
    }

    /// Lo que cuesta curar a una mascota del senor oscuro: nada si esta sana, y `None` si no se lleva puesta.
    pub fn curar(&self, hueco: u8, numero: u16) -> Option<i64> {
        let o = self.bolsa.mochila.get(&hueco).filter(|o| (o.grupo, o.numero) == (13, numero))?;
        let t = self.catalogos.objetos.objeto(13, numero)?;
        let nivel = self.bolsa.mascotas.get(&(Almacen::Mochila, hueco)).map_or(1, |m| m.nivel);
        Some(Detalles::curar(&ejemplar(o), t, Detalles::precio_de_mascota(numero, nivel, Trato::Comprar)))
    }

    /// Lo que costaria repararlo todo, lo puesto y lo guardado.
    pub fn todo_el_arreglo(&self, propio: bool) -> i64 {
        let b = &self.bolsa;
        b.mochila.iter().filter_map(|(_, o)| {
            let t = self.catalogos.objetos.objeto(o.grupo, o.numero).filter(|t| !t.es("luckyItem"))?;
            self.con_consulta(false, |c| self.tablas.0.arreglo(&ejemplar(o), t, propio, c))
        }).sum()
    }

    fn equipo(&self) -> mu_datos::detalle::Equipo {
        self.bolsa.mochila.range(..PUESTOS).map(|(h, o)| (*h, ejemplar(o))).collect()
    }

    /// El caballo y el cuervo del senor oscuro tienen su cuadro: sale cuando el servidor dice su nivel.
    fn de_mascota(&self, h: (Almacen, u8), o: &Objeto) -> Option<Vec<Linea>> {
        let t = self.catalogos.objetos.objeto(o.grupo, o.numero)?;
        let m = *self.bolsa.mascotas.get(&h)?;
        Some(self.con_consulta(true, |c| self.tablas.0.de_mascota(&ejemplar(o), t, m, self.tablas.0.atributos_de_mas(&self.equipo(), c), c)))
    }

    fn lineas(&self, o: &Objeto, puesto: bool) -> Vec<Linea> {
        self.con_consulta(puesto, |c| self.tablas.0.lineas(&ejemplar(o), c))
    }

    pub fn ficha(&self) -> &Ficha {
        &self.ficha
    }

    /// Los numeros de la ventana del personaje.
    pub fn calculo(&self, habilidad: Option<u16>) -> Calculo {
        self.con_consulta(true, |c| self.tablas.0.calcular(&self.equipo(), habilidad, c))
    }

    /// Lo que se cuenta de un hueco, con su precio si esta en una tienda personal.
    fn de_hueco(&self, h: Hueco) -> Option<Vec<Linea>> {
        let b = &self.bolsa;
        let i = objeto_en(b, h, &self.catalogos)?;
        let o = b.ver(h.0).get(&i)?;
        let t = self.catalogos.objetos.objeto(o.grupo, o.numero)?;
        let e = ejemplar(o);
        if let Some(propio) = b.repara.filter(|_| h.0 == Almacen::Mochila) {
            return Some(self.con_consulta(true, |c| self.tablas.0.cuadro_de_arreglo(&e, t, propio, c)));
        }
        let mascota = es_mascota(o);
        let mut l = if mascota { self.de_mascota((h.0, i), o)? } else { self.lineas(o, h.0 == Almacen::Mochila && i < PUESTOS) };
        let espacio = || Linea { texto: String::new(), tono: Tono::Blanco, negrita: false };
        let gruesa = |texto: String, tono| Linea { texto, tono, negrita: true };
        let mut delante = vec![];
        if b.abierto == Some(Almacen::Tienda) {
            let para = if h.0 == Almacen::Tienda { Trato::Comprar } else { Trato::Vender };
            if mascota {
                let nivel = b.mascotas.get(&(h.0, i)).map_or(0, |m| m.nivel);
                let v = Detalles::precio_de_mascota(o.numero, nivel, Trato::Vender);
                delante = vec![gruesa(con("SellingPriceS", &[&con_comas(v)]), Tono::Blanco), espacio()];
            } else if Detalles::se_vende(&e, t) {
                delante = self.con_consulta(false, |c| self.tablas.0.lineas_de_precio(&e, t, para, c));
            }
        }
        let precio = match h.0 {
            Almacen::Puesto => Some(b.precios.get(&i)),
            Almacen::Escaparate => Some(b.costes.get(&i)),
            _ => None,
        };
        match precio {
            Some(Some(p)) => {
                let en_zen = p.cuantos == 0 && !(0xFFF0..=0xFFF2).contains(&p.tipo);
                let tono = match p.zen {
                    _ if !en_zen => Tono::Amarillo,
                    10_000_000.. => Tono::Rojo,
                    1_000_000.. => Tono::Amarillo,
                    100_000.. => Tono::Verde,
                    _ => Tono::Blanco,
                };
                delante = vec![gruesa(con("SellingPriceS", &[&p.texto(&self.catalogos)]), tono), espacio()];
                if en_zen && h.0 == Almacen::Escaparate && self.ficha.zen < p.zen {
                    delante.extend([gruesa(txt("YouAreShortOfZen").into(), Tono::Rojo), espacio()]);
                }
            }
            Some(None) if h.0 == Almacen::Puesto => delante = vec![gruesa(txt("RightClickForPriceSetting").into(), Tono::Rojo), espacio()],
            _ => {}
        }
        // El precio va justo antes del nombre.
        let sitio = l.iter().position(|l| !l.texto.is_empty()).unwrap_or_default();
        l.splice(sitio..sitio, delante);
        Some(l)
    }
}

/// Donde empieza el cuadro del original para un punto del objeto.
fn altura(lineas: &[Linea], punto: f32, mascota: bool) -> f32 {
    if mascota {
        // Las mascotas lo ensenan por encima si cabe, y casi todas sus lineas cuentan la mitad.
        let enteras = lineas.iter().filter(|l| [txt("MinimumLevelRequirementD"), txt("CharismaRequirementD"), txt("LackingD"), txt("IncreaseDPossibleAttackDistance"), txt("SellingPriceS")].iter().any(|f| f.split('%').next().is_some_and(|f| l.texto.starts_with(f)))).count();
        let alto = (enteras * 10 + (lineas.len() - enteras) * 5) as f32;
        return if punto >= alto { punto - alto } else { punto };
    }
    // Cuenta asi el alto para no pasar de la barra de abajo.
    let alto: f32 = lineas.iter().map(|l| if l.texto.is_empty() { ESPACIO } else { AVANCE }).sum();
    (punto + CASILLA).min(420.0 - alto)
}

/// Escribe las lineas en el cuadro, que empieza en ese punto, centrado.
fn mostrar(commands: &mut Commands, cuadro: (Entity, &mut Detalle, &mut Node, &mut Visibility), lineas: &[Linea], punto: Vec2) {
    let (e, d, n, v) = cuadro;
    *d = Detalle(punto);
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
    // Con algo en la mano solo se cuenta lo que se lleva puesto.
    let Some(lineas) = contador.de_hueco(*h).filter(|_| !contador.bolsa.lleva() || (h.0 == Almacen::Mochila && h.1 < PUESTOS)) else {
        n.display = Display::None;
        return;
    };
    // El centro del objeto entero, aunque el raton este en una de sus casillas.
    let suyo = objeto_en(&contador.bolsa, *h, &contador.catalogos);
    let caja = sitios.iter().filter(|(s, ..)| s.0 == h.0 && objeto_en(&contador.bolsa, **s, &contador.catalogos) == suyo).fold(None::<Rect>, |r, (_, t, c)| {
        let suya = Rect::from_center_size(t.translation * c.inverse_scale_factor(), c.size() * c.inverse_scale_factor());
        Some(r.map_or(suya, |r| r.union(suya)))
    });
    // De lo puesto cuenta el centro; de lo guardado, el borde de arriba, o su centro si solo ocupa una casilla de alto.
    let puesto = h.0 == Almacen::Mochila && suyo.is_some_and(|i| i < PUESTOS);
    let punto = caja.map_or(Vec2::ZERO, |r| Vec2::new(r.center().x, if puesto || r.height() < 1.5 * CASILLA { r.center().y } else { r.min.y }));
    let mascota = contador.bolsa.repara.is_none() && suyo.and_then(|i| contador.bolsa.ver(h.0).get(&i)).is_some_and(es_mascota);
    let punto = Vec2::new(punto.x, altura(&lineas, punto.y, mascota));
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
        let l = contador.bolsa.mochila.get(&n).and_then(|o| if es_mascota(o) { contador.de_mascota((Almacen::Mochila, n), o) } else { Some(contador.lineas(o, n < PUESTOS)) }).unwrap_or_default();
        decir(&serde_json::json!({"detalle": n, "lineas": l.iter().map(|l| if l.texto.is_empty() { String::new() } else { format!("{:?}: {}", l.tono, l.texto) }).collect::<Vec<_>>()}));
        if let Ok((e, mut d, mut n, mut v)) = detalle.single_mut() {
            mostrar(&mut commands, (e, &mut d, &mut n, &mut v), &l, Vec2::new(320.0, 20.0));
        }
    }
}
