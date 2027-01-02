//! Los animales que rodean al heroe: pajaros, murcielagos, mariposas, cuervos, ratas, bichos y peces (`GOBoid.cpp`).
//!
//! No los conoce el servidor: nacen cerca, vuelan o nadan en bandada y desaparecen al quedar lejos.

use crate::{
    actores::{Actor, Heroe},
    efectos::{Animados, mundo_de},
    ejes::*,
    figuras::{Figurante, Gesto, Sombra},
    mapas::{Llegada, Terreno},
};
use bevy::prelude::*;
use mu_datos::{guiones::{Azar, Brillo, De, NaceEstela, guiones, matriz, rotar}, mapa::{CASILLA, SIN_SUELO, ZONA_SEGURA}};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Clase {
    Pajaro,
    Cuervo,
    Murcielago,
    Mariposa,
    /// Los peces que van en bandada, por el numero de su modelo.
    Banco(u8),
    /// Los que van sueltos por el fondo.
    Pez(u8),
    Rata,
    Cucaracha,
    /// El de Tarkan y Aida, del que solo se ve la estela y la sombra.
    Escarabajo,
    /// El de Icaro: una cinta de luz.
    Cinta,
    /// Los que vuelan muy por debajo en Icaro.
    Dragon,
}

/// Lo que hace un pajaro.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Vuelo {
    Vuela,
    Baja,
    Posado,
    Sube,
}

#[derive(Component, Debug)]
struct Animal {
    clase: Clase,
    /// En los ejes del MU, como todo lo demas.
    pos: Vec3,
    giro: f32,
    /// A donde va: los de su bandada lo siguen.
    rumbo: Vec2,
    sube: f32,
    velocidad: f32,
    /// Grados que puede girar por fotograma.
    vira: f32,
    reloj: f32,
    vida: f32,
    escala: f32,
    vuelo: Vuelo,
    /// Veces seguidas que se ha encontrado el paso cerrado.
    choques: u8,
    /// Lo que se ve: crece al aparecer.
    asoma: f32,
    vive: bool,
}

const BANDADA: usize = 40;
const SUELTOS: usize = 10;
const TW_PERSONAJE: u8 = 0x02;
const TW_AGUA: u8 = 0x10;

/// `CreateAngle`: de un punto a otro, en grados; cero mira hacia -y.
fn hacia(de: Vec2, a: Vec2) -> f32 {
    let d = a - de;
    if d == Vec2::ZERO { 0.0 } else { d.x.atan2(-d.y).to_degrees().rem_euclid(360.0) }
}

/// `TurnAngle2`: gira por el lado corto, como mucho `tope` grados.
fn virar(giro: f32, meta: f32, tope: f32) -> f32 {
    let falta = (meta - giro + 180.0).rem_euclid(360.0) - 180.0;
    (giro + falta.clamp(-tope, tope)).rem_euclid(360.0)
}

/// `MoveBoid`: se separa de los que tiene encima y sigue a los demas.
fn seguir(yo: usize, a: &Animal, todos: &[(usize, Vec3, Vec2)], paso: f32) -> f32 {
    let (mut suma, mut cuantos) = (Vec2::ZERO, 0.0);
    for (i, p, rumbo) in todos {
        let cerca = (a.pos - *p).length_squared();
        if *i == yo || cerca >= 400.0 * 400.0 {
            continue;
        }
        let mut d = *rumbo - p.truncate();
        let falta = *rumbo - a.pos.truncate();
        d += if cerca < 80.0 * 80.0 { -falta } else { falta };
        suma += d.normalize_or_zero();
        cuantos += 1.0;
    }
    if cuantos == 0.0 || suma == Vec2::ZERO {
        return a.giro;
    }
    let meta = hacia(Vec2::ZERO, suma / cuantos).round();
    virar(a.giro, meta, a.vira * paso)
}

/// Que nace en cada mapa: cuantos en bandada, y de que clase.
fn de_bandada(mundo: u16, i: usize, heroe: Vec3, segura: bool, azar: &mut Azar) -> Option<Clase> {
    let caben = match mundo {
        7 | 67 => BANDADA,
        10 => 13,
        // En Kalima nacen de tarde en tarde.
        24..=29 | 36 => if azar.unidad() < 0.1 { 2 } else { 0 },
        _ => 5,
    };
    if i >= caben {
        return None;
    }
    Some(match mundo {
        0 => Clase::Pajaro,
        1 | 4 => Clase::Murcielago,
        3 => Clase::Mariposa,
        11..=17 | 52 => Clase::Cuervo,
        10 => if i >= 3 { Clase::Cinta } else { Clase::Dragon },
        7 | 67 if !segura && heroe.y < 12_800.0 => Clase::Banco(2 + u8::from(azar.unidad() < 0.5)),
        _ => return None,
    })
}

fn archivo(c: Clase) -> Option<String> {
    Some(match c {
        Clase::Pajaro => "Object1/Bird01.glb".into(),
        Clase::Cuervo => "Object12/Crow01.glb".into(),
        Clase::Murcielago => "Object2/Bat01.glb".into(),
        Clase::Mariposa => "Object1/Butterfly01.glb#luz".into(),
        Clase::Banco(n) => format!("Object8/Fish{n:02}.glb#luz"),
        Clase::Pez(1) => "Object1/Fish01.glb".into(),
        Clase::Pez(n) => format!("Object8/Fish{n:02}.glb{}", if n >= 8 { "#suma" } else { "" }),
        Clase::Rata => "Object2/Rat01.glb".into(),
        Clase::Cucaracha => "Object7/Bug01.glb".into(),
        Clase::Escarabajo => "Object9/Bug02.glb".into(),
        Clase::Dragon => "Monster/Monster32.glb#icaro".into(),
        Clase::Cinta => return None,
    })
}

/// Los de la bandada que faltan y los sueltos que faltan nacen alrededor del heroe.
fn nacer(
    mut commands: Commands,
    (terreno, ajustes): (Res<Terreno>, Res<crate::ajustes::Ajustes>),
    heroe: Single<(&Actor, &Transform), With<Heroe>>,
    vivos: Query<&Animal>,
    mut azar: Local<Azar>,
    mut animados: ResMut<Animados>,
) {
    if ajustes.sin_animales {
        return;
    }
    let mundo = mundo_de(&terreno.lugar.mapas);
    let (actor, lugar) = *heroe;
    let centro = Vec3::new(actor.pos.x, actor.pos.y, lugar.translation.y / U);
    let atributo = |p: Vec2| terreno.mapa.atributo((p.x / CASILLA) as i32, (p.y / CASILLA) as i32);
    let segura = atributo(centro.truncate()) & ZONA_SEGURA != 0;
    let suelto = |c: Clase| matches!(c, Clase::Pez(_) | Clase::Rata | Clase::Cucaracha | Clase::Escarabajo);
    let (sueltos, bandada) = vivos.iter().fold((0, 0), |(s, b), a| if suelto(a.clase) { (s + 1, b) } else { (s, b + 1) });
    let r = &mut *azar;
    // Como `Rand() % n`.
    let mut al = |n: f32| (r.unidad() * n).floor();
    let base = Animal {
        clase: Clase::Pajaro, pos: centro, giro: 0.0, rumbo: Vec2::ZERO, sube: 0.0, velocidad: 1.0, vira: 13.0,
        reloj: al(314.0) * 0.01, vida: 0.0, escala: 0.8, vuelo: Vuelo::Vuela, choques: 0, asoma: 0.0, vive: true,
    };
    let mut nuevos = vec![];
    for i in bandada..BANDADA {
        let sitio = centro.truncate() + Vec2::new(al(1024.0) - 512.0, al(1024.0) - 512.0);
        let alto = al(200.0) + 150.0;
        let otro = al(100.0);
        let Some(clase) = de_bandada(mundo, i, centro, segura, &mut Azar::con(al(1e6) as u32 + 1)) else { break };
        let mut a = Animal { clase, pos: sitio.extend(terreno.mapa.altura(sitio.x, sitio.y) + alto), ..Animal { ..base } };
        match clase {
            Clase::Mariposa => a.velocidad = 0.3,
            Clase::Banco(_) => (a.velocidad, a.vira) = (if otro < 90.0 { 0.3 } else { 0.25 }, 15.0),
            Clase::Dragon => {
                a.pos = Vec3::new(centro.x + al(4000.0) - 2000.0, centro.y + al(4000.0) - 2000.0, centro.z - 600.0);
                (a.escala, a.velocidad, a.vira, a.giro) = ((al(3.0) + 6.0) * 0.05, (al(10.0) + 10.0) * 0.02, (al(10.0) + 10.0) * 0.05, al(360.0));
            }
            Clase::Cinta => (a.velocidad, a.vida, a.pos.z, a.giro, a.vuelo) = (2.2, 9600.0, centro.z, al(360.0), Vuelo::Posado),
            _ => {}
        }
        nuevos.push(a);
    }
    let caben = if matches!(mundo, 7 | 8 | 24..=29 | 36 | 34 | 67) { SUELTOS } else { 3 };
    for _ in sueltos..caben {
        let sitio = centro.truncate() + Vec2::new(al(1024.0) - 512.0, al(1024.0) - 512.0);
        let (t, suelo) = (atributo(sitio), terreno.mapa.capa1((sitio.x / CASILLA).max(0.0) as usize, (sitio.y / CASILLA).max(0.0) as usize));
        let libre = t == 0 || t == TW_PERSONAJE;
        let escala = (al(4.0) + 4.0) * 0.1;
        let base = Animal { pos: sitio.extend(terreno.mapa.altura(sitio.x, sitio.y)), vida: al(128.0), escala, velocidad: 0.6 / escala, ..Animal { ..base } };
        nuevos.push(match mundo {
            0 if suelo == 5 => Animal { clase: Clase::Pez(1), ..base },
            1 if t < SIN_SUELO => Animal { clase: Clase::Rata, ..base },
            6 if t < SIN_SUELO => Animal { clase: Clase::Cucaracha, ..base },
            8 | 33 if libre => {
                let escala = (al(4.0) + 8.0) * 0.1;
                Animal { clase: Clase::Escarabajo, escala, velocidad: 2.5 / escala, vira: 9.0, vida: 100.0, ..base }
            }
            7 | 67 if libre => {
                let escala = (al(2.0) + 8.0) * 0.1;
                let (clase, velocidad, vira) = if centro.y < 12_800.0 { (Clase::Pez(4 + al(4.0) as u8), 1.0, 2.0) } else { (Clase::Pez(8 + al(2.0) as u8), 0.5, 1.0) };
                Animal { clase, escala, velocidad: velocidad / escala, vira: vira + al(2.0), reloj: al(32.0) * 0.1, ..base }
            }
            _ => continue,
        });
    }
    for a in nuevos {
        let (clase, sitio, giro, velocidad) = (a.clase, a.pos, a.giro, a.velocidad);
        let mut e = commands.spawn((a, Transform::from_translation(pos(sitio.x, sitio.y, sitio.z)).with_scale(Vec3::splat(0.001)), Visibility::default()));
        if let Some(esqueleto) = archivo(clase) {
            let rapidez = match clase {
                Clase::Pez(_) | Clase::Rata | Clase::Cucaracha | Clase::Escarabajo => velocidad * 0.5,
                Clase::Dragon => 0.5,
                _ => 1.0,
            };
            let accion = match clase {
                Clase::Dragon => 7,
                Clase::Cucaracha => 1,
                _ => 0,
            };
            e.insert((Figurante { esqueleto, sombra: Sombra::Ninguna, ..default() }, Gesto { accion, velocidad: rapidez * 25.0, repite: true }));
        }
        let t = guiones().tipos;
        let estela = match clase {
            Clase::Cinta => Some((t.cinta, 1, 25.0)),
            Clase::Escarabajo => Some((t.energia, 4, 30.0)),
            _ => None,
        };
        if let Some((tipo, sub, escala)) = estela {
            let p = sitio.to_array();
            animados.sitios.insert(e.id(), p);
            animados.estelas.push((e.id(), NaceEstela { tipo, sub, pos: p, destino: p, angulo: [0.0, 0.0, giro], escala, clave: -1, de: De::Yo, color: None }));
        }
    }
}

/// Un fotograma de cada animal.
fn vivir(
    mut commands: Commands,
    tiempo: Res<Time>,
    terreno: Res<Terreno>,
    heroe: Single<&Actor, With<Heroe>>,
    mut animales: Query<(Entity, &mut Animal, &mut Transform, Option<&mut Gesto>)>,
    mut azar: Local<Azar>,
    mut animados: ResMut<Animados>,
) {
    let (mundo, t) = (mundo_de(&terreno.lugar.mapas), (tiempo.delta_secs() * 25.0).clamp(0.0, 1.0));
    let (segundos, agua) = (tiempo.elapsed_secs(), matches!(mundo, 7 | 67));
    let (centro, quieto) = (heroe.pos, !heroe.estado.anda);
    let r = &mut *azar;
    let atributo = |p: Vec3| terreno.mapa.atributo((p.x / CASILLA) as i32, (p.y / CASILLA) as i32);
    let altura = |p: Vec3| terreno.mapa.altura(p.x, p.y);
    let suelto = |c: Clase| matches!(c, Clase::Pez(_) | Clase::Rata | Clase::Cucaracha | Clase::Escarabajo);
    // Cada grupo solo mira a los suyos.
    let (sueltos, bandada): (Vec<_>, Vec<_>) = animales.iter().enumerate().map(|(i, (_, a, ..))| (suelto(a.clase), (i, a.pos, a.rumbo))).partition(|(s, _)| *s);
    let (sueltos, bandada): (Vec<_>, Vec<_>) = (sueltos.into_iter().map(|x| x.1).collect(), bandada.into_iter().map(|x| x.1).collect());
    for (i, (e, mut a, mut lugar, gesto)) in animales.iter_mut().enumerate() {
        let a = &mut *a;
        let mut al = |n: f32| (r.unidad() * n).floor();
        // Una vez de cada tantos fotogramas del original.
        let mut posa = None;
        if suelto(a.clase) {
            if matches!(a.clase, Clase::Pez(_)) || a.vida > 0.0 {
                a.giro = seguir(i, a, &sueltos, t);
                let d: Vec3 = rotar([a.velocidad * (al(4.0) + 6.0), 0.0, 0.0], &matriz([0.0, 0.0, a.giro])).into();
                a.pos += d * t;
                a.pos.z = altura(a.pos);
                a.rumbo = a.pos.truncate() + d.truncate() * 3.0;
                let (w, suelo) = (atributo(a.pos), terreno.mapa.capa1((a.pos.x / CASILLA).max(0.0) as usize, (a.pos.y / CASILLA).max(0.0) as usize));
                let cerrado = match a.clase {
                    Clase::Escarabajo => w == ZONA_SEGURA || w >= SIN_SUELO,
                    Clase::Pez(1) => suelo != 5,
                    Clase::Rata => w >= SIN_SUELO,
                    _ => agua && (w == ZONA_SEGURA || w >= SIN_SUELO),
                };
                if cerrado {
                    a.giro = (a.giro + 180.0) % 360.0;
                    a.choques += 1;
                } else {
                    a.choques = a.choques.saturating_sub(1);
                }
                a.vive &= a.choques < 2;
            }
            a.vida -= t;
            if a.vida <= 0.0 && a.clase != Clase::Cucaracha && al(64.0) < t {
                a.vida = al(128.0);
            }
        } else {
            match a.clase {
                Clase::Murcielago => {
                    a.pos.z = altura(a.pos) + 350.0 - a.reloj.sin().abs() * 150.0;
                    a.reloj += 0.2 * t;
                }
                Clase::Mariposa => {
                    if r.unidad() * 32.0 < t {
                        (a.giro, a.sube) = ((r.unidad() * 360.0).floor(), (r.unidad() * 15.0).floor() - 7.0);
                    }
                    a.sube += ((r.unidad() * 15.0).floor() - 7.0) * 0.2 * t;
                    let h = altura(a.pos);
                    for (fuera, tira) in [(a.pos.z < h + 50.0, 1.0), (a.pos.z > h + 300.0, -1.0)] {
                        if fuera {
                            a.sube = a.sube * 0.8_f32.powf(t) + tira * t;
                        }
                    }
                    a.pos.z += ((r.unidad() * 15.0).floor() - 7.0) * 0.3 * t;
                    let l = ((r.unidad() * 32.0).floor() + 64.0) * 0.01;
                    animados.brillos.push(Brillo { tipo: guiones().tipos.resplandor, sub: 0, pos: a.pos.to_array(), luz: [l * 0.2, l * 0.4, l * 0.4], escala: 1.0, giro: 0.0 });
                }
                Clase::Cinta => {
                    let (s, c) = a.giro.sin_cos();
                    a.pos += Vec3::new(s, -c, 0.0) * a.velocidad * t;
                    let f = segundos * 25.0;
                    a.giro += 0.01 * ((34_571.0 + f + i as f32 * 41_273.0) * 0.0003).cos() * ((17_732.0 + f + i as f32 * 5_161.0) * 0.0003).sin() * t;
                    a.vive &= r.unidad() * 5120.0 >= t;
                }
                Clase::Pajaro | Clase::Cuervo => posa = pajarear(a, t, segundos, centro, quieto, (atributo(a.pos), altura(a.pos)), r),
                _ => {}
            }
            if a.vuelo != Vuelo::Posado {
                // Las mariposas solo corrigen el rumbo de vez en cuando.
                let gira = if a.clase != Clase::Mariposa { t } else if r.unidad() * 4.0 < t { 1.0 } else { 0.0 };
                if gira > 0.0 {
                    a.giro = seguir(i, a, &bandada, gira);
                }
                let avanza = if agua {
                    let (rapido, lento) = ((r.unidad() * 32.0).floor() + 32.0, (r.unidad() * 16.0).floor() + if i < 35 { 8.0 } else { 16.0 });
                    let va = if a.reloj < 5.0 { (15.0, lento) } else { (5.0, rapido) };
                    a.vira = va.0;
                    a.reloj = if a.reloj + 0.1 * t >= 10.0 { 0.0 } else { a.reloj + 0.1 * t };
                    va.1
                } else {
                    25.0
                };
                let d: Vec3 = rotar([a.velocidad * avanza, 0.0, a.sube], &matriz([0.0, 0.0, a.giro])).into();
                a.pos += d * t;
                a.rumbo = a.pos.truncate() + d.truncate() * 3.0;
                a.vive &= a.clase == Clase::Dragon || r.unidad() * 512.0 >= t;
            }
            if agua && a.vida <= 0.0 && terreno.mapa.atributo(heroe.casilla().0, heroe.casilla().1) == ZONA_SEGURA {
                (a.giro, a.vida) = ((a.giro + 180.0) % 360.0, 10.0);
                a.choques += 1;
            }
            a.vive &= a.choques < 2;
            a.vida -= t;
        }
        a.vive &= a.pos.truncate().distance(centro) < if a.clase == Clase::Dragon { 4000.0 } else { 1500.0 };
        if let (Some(posado), Some(mut g)) = (posa, gesto) {
            g.set_if_neq(Gesto { accion: usize::from(posado), ..*g });
        }
        if animados.sitios.contains_key(&e) {
            animados.sitios.insert(e, a.pos.to_array());
        }
        if !a.vive {
            animados.sitios.remove(&e);
            commands.entity(e).try_despawn();
            continue;
        }
        // El original aclara su transparencia: aqui crece en lo mismo que tarda.
        a.asoma = (a.asoma + 0.1 * t).min(1.0);
        // Sus modelos miran de lado.
        *lugar = Transform { translation: pos(a.pos.x, a.pos.y, a.pos.z), rotation: rot([0.0, 0.0, a.giro + 90.0]), scale: Vec3::splat(a.escala * U * a.asoma.max(0.01)) };
    }
}

/// `MoveBird`: vuela, a ratos se posa cerca del heroe y huye si se mueve. Devuelve si cambia de gesto.
fn pajarear(a: &mut Animal, t: f32, segundos: f32, heroe: Vec2, quieto: bool, (suelo, altura): (u8, f32), r: &mut Azar) -> Option<bool> {
    let mut gesto = None;
    let mut despega = |a: &mut Animal| {
        (a.vuelo, a.velocidad, a.sube) = (Vuelo::Sube, 1.1, 20.0);
        gesto = Some(false);
    };
    if a.vuelo == Vuelo::Vuela {
        if segundos % 8.192 < 2.048 && (200.0..=400.0).contains(&a.pos.truncate().distance(heroe)) {
            a.vuelo = Vuelo::Baja;
        }
        a.velocidad = 1.0;
        a.pos.z += ((r.unidad() * 16.0).floor() - 8.0) * t;
        if a.pos.z < 200.0 {
            a.sube = 10.0;
        } else if a.pos.z > 600.0 {
            a.sube = -10.0;
        }
    }
    if a.vuelo == Vuelo::Baja {
        a.sube = -20.0;
        if a.pos.z < altura {
            if suelo & (TW_PERSONAJE | mu_datos::mapa::NO_PASAR | SIN_SUELO | TW_AGUA) == 0 && quieto {
                (a.pos.z, a.vuelo) = (altura, Vuelo::Posado);
                return Some(true);
            }
            despega(a);
        }
    }
    if a.vuelo == Vuelo::Posado && (!quieto || r.unidad() * 256.0 < t) {
        despega(a);
    }
    if a.vuelo == Vuelo::Sube {
        a.pos.z += ((r.unidad() * 16.0).floor() - 8.0) * t;
        a.velocidad -= 0.005 * t;
        if a.velocidad <= 1.0 {
            a.vuelo = Vuelo::Vuela;
        }
    }
    gesto
}

/// Al cambiar de mapa se quedan atras.
fn irse(mut commands: Commands, mut llegadas: MessageReader<Llegada>, ajustes: Res<crate::ajustes::Ajustes>, animales: Query<Entity, With<Animal>>, mut animados: ResMut<Animados>) {
    if llegadas.read().last().is_none() && !(ajustes.sin_animales && ajustes.is_changed()) {
        return;
    }
    *animados = Animados::default();
    for e in &animales {
        commands.entity(e).try_despawn();
    }
}

pub struct FaunaPlugin;

impl Plugin for FaunaPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (irse, (nacer, vivir).run_if(resource_exists::<Terreno>)).chain());
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_rumbos_son_los_del_original() {
        // Cero mira hacia -y y crece hacia +x.
        assert_eq!(hacia(Vec2::ZERO, Vec2::new(0.0, -5.0)), 0.0);
        assert!((hacia(Vec2::ZERO, Vec2::new(5.0, 0.0)) - 90.0).abs() < 0.001);
        assert!((virar(350.0, 20.0, 13.0) - 3.0).abs() < 0.001);
        assert!((virar(10.0, 350.0, 50.0) - 350.0).abs() < 0.001);
    }
}
