//! Todos los modelos con esqueleto del cliente original se leen, y en reposo coinciden con el otro lector.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use glam::{Mat4, Vec3};
use mu_datos::{Figura, Modelo};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

fn datos() -> PathBuf {
    std::env::var_os("MU_DATA")
        .map_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../../MuMain/src/bin/Data").into(), PathBuf::from)
}

fn modelos(dir: &Path, salida: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            modelos(&p, salida);
        } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("glb")) {
            salida.push(p);
        }
    }
}

fn posar(f: &Figura, m: usize, matrices: &[Mat4]) -> Vec<Vec3> {
    let m = &f.mallas[m];
    let uno = |i: usize| {
        let p = Vec3::from(m.posiciones[i]);
        (0..4).map(|k| matrices[usize::from(m.huesos[i][k])].transform_point3(p) * m.pesos[i][k]).sum()
    };
    (0..m.posiciones.len()).map(uno).collect()
}

#[test]
fn todas_las_figuras_se_leen_igual_que_con_el_otro_lector() {
    let mut rutas = vec![];
    for c in ["Player", "Item", "Monster", "NPC", "Skill", "Effect"] {
        let d = datos().join(c);
        if d.is_dir() {
            modelos(&d, &mut rutas);
        }
    }
    let (sin_malla, comparadas, siguiente) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
    let errores = std::sync::Mutex::new(vec![]);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, usize::from).min(12) {
            s.spawn(|| {
                while let Some(r) = rutas.get(siguiente.fetch_add(1, Ordering::Relaxed)) {
                    let f = match Figura::leer(r) {
                        Ok(f) => f,
                        Err(e) => {
                            errores.lock().unwrap().push(format!("{e}"));
                            continue;
                        }
                    };
                    assert!(f.huesos.iter().enumerate().all(|(i, h)| h.padre.is_none_or(|p| p < i)));
                    if f.mallas.is_empty() {
                        sin_malla.fetch_add(1, Ordering::Relaxed);
                        continue;
                    }
                    // El otro lector, ya comparado con el cliente original, da la primera accion en su primer fotograma.
                    let Ok(m) = Modelo::leer(r) else { continue };
                    assert_eq!(m.piezas.len(), f.mallas.len(), "{}", r.display());
                    let matrices = f.matrices((m.fotogramas > 1).then_some((0, 0.0)));
                    for (i, p) in m.piezas.iter().enumerate() {
                        for (a, b) in posar(&f, i, &matrices).iter().zip(&p.posiciones) {
                            assert!(a.distance(Vec3::from(*b)) < 0.02 + a.length() * 1e-3, "{} {a} {b:?}", r.display());
                        }
                    }
                    comparadas.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
    });
    let errores = errores.into_inner().unwrap();
    println!("{} modelos, {comparadas:?} comparados, {sin_malla:?} sin malla, errores: {errores:#?}", rutas.len());
    assert!(rutas.len() >= 1771 && comparadas.into_inner() >= 1755 && errores.is_empty());
}

#[test]
fn el_jugador_tiene_sus_huesos_y_acciones() {
    let f = Figura::leer(&datos().join("Player/Player.glb")).unwrap();
    assert_eq!((f.huesos.len(), f.acciones.len()), (60, 284));
    assert_eq!(f.huesos[47].nombre, "Bone05");
    assert_eq!(f.acciones[4].claves, 7);
    // Andando, la raiz no se mueve del sitio y la clave que cierra la vuelta es como la primera.
    let anda = &f.acciones[15];
    assert_eq!(anda.claves, 6);
    assert!((0..=6).all(|k| anda.postura(0, k as f32).unwrap().mover.truncate().distance(anda.postura(0, 0.0).unwrap().mover.truncate()) < 1e-3));
    assert!((1..40).all(|h| anda.postura(h, 6.0).unwrap().girar.dot(anda.postura(h, 0.0).unwrap().girar).abs() > 0.995));
    // Cada accion vuelve al principio, y un instante imposible no la rompe.
    let a = &f.acciones[1];
    assert!(a.postura(20, 6.0).unwrap().girar.dot(a.postura(20, 0.0).unwrap().girar).abs() > 0.9999);
    assert!(a.postura(20, f32::NAN).is_some() && a.postura(20, 1e9).is_some() && a.postura(60, 0.0).is_none());
}

#[test]
fn cada_objeto_y_cada_monstruo_encuentra_su_modelo() {
    use mu_datos::{Monstruos, Objetos, monstruos::Cuerpo};
    let objetos = Objetos::cargar(&datos()).unwrap();
    let (mut n, mut sin) = (0, vec![]);
    for (g, o) in objetos.todos() {
        n += 1;
        match objetos.modelo(g, o.number).and_then(|m| m.archivo()) {
            Some(a) if datos().join(a).is_file() => {}
            otro => sin.push(format!("{g}/{} {} {otro:?}", o.number, o.nombre("es"))),
        }
    }
    sin.sort();
    println!("{n} objetos; sin modelo: {sin:#?}");
    let monstruos = Monstruos::cargar(&datos()).unwrap();
    let (mut m, mut faltan, mut ninguno) = (0, vec![], 0);
    for (i, x) in monstruos.todos() {
        m += 1;
        match &x.cuerpo {
            Cuerpo::Archivo(a) if !datos().join(a).is_file() => faltan.push(format!("{i} {a}")),
            Cuerpo::Ninguno => ninguno += 1,
            _ => {}
        }
    }
    println!("{m} numeros de monstruo; sin archivo: {faltan:?}; sin modelo propio: {ninguno}");
    assert!(n >= 840 && m >= 500 && ninguno <= 30);
    assert!(objetos.objeto(0, 26).is_some_and(|o| !o.nombre("es").is_empty()));
}

#[test]
fn todos_los_estilos_se_entienden() {
    use mu_datos::{Estilos, Monstruos, Objetos, estilos::Numero};
    let estilos = Estilos::cargar(&datos()).unwrap();
    assert!(estilos.nombres().count() >= 228);
    let vacio = serde_json::Map::new();
    for n in estilos.nombres() {
        for c in estilos.de(n, &vacio).unwrap().capas {
            for v in c.luz.iter().chain(&c.corre).chain([&c.opacidad, &c.fuerza]) {
                assert!([0.0, 0.3, 17.9, 86_400.0].iter().all(|t| v.en(*t).is_finite()), "{n}");
            }
        }
    }
    let (o, m) = (Objetos::cargar(&datos()).unwrap(), Monstruos::cargar(&datos()).unwrap());
    for (a, x) in o.con_estilo() {
        let n = x.render_style.as_ref().unwrap();
        // El unico que el original dibuja con codigo propio.
        assert!(estilos.de(n, &x.render_style_values).is_some() || n == "helperNpcPlate", "{a}");
    }
    assert!(m.con_estilo().all(|(_, e)| estilos.de(e, &vacio).is_some()));
    // La espada de fuego pasa los cuatro cuadros de su llama, y su malla `gra` se suma en rojo.
    let f = estilos.de("flamberge", &vacio).unwrap();
    assert_eq!(f.capas.len(), 5);
    assert!(f.capas[1].suma_malla(1, "gra") && f.capas[1].luz[1] == Numero::Fijo(0.0));
    assert_eq!([0.0, 0.1, 0.17, 0.25, 0.33].map(|t| f.capas[4].corre[1].en(t)), [0.0, 0.25, 0.5, 0.75, 0.0]);
}

#[test]
fn cada_objeto_brilla_segun_su_nivel() {
    use mu_datos::{brillo::Lustre, estilos::Numero};
    let o = mu_datos::Objetos::cargar(&datos()).unwrap();
    let movimientos = |l: Lustre| -> Vec<Option<String>> { o.encima(l).map_or(vec![], |e| e.capas.into_iter().map(|c| c.movimiento).collect()) };
    // El hacha pequena no cambia ninguna regla.
    let hacha = |nivel| Lustre { grupo: 1, numero: 0, nivel, ..Default::default() };
    assert_eq!(o.encima(hacha(2)), None);
    assert!(o.encima(hacha(3)).unwrap().cuerpo[0].cambia());
    assert_eq!(o.encima(hacha(7)).unwrap().cuerpo, [Numero::Fijo(0.8); 3]);
    let cuantas = [(0, 0), (4, 0), (6, 0), (7, 1), (8, 1), (9, 2), (10, 2), (11, 3), (12, 3), (13, 3), (15, 3)];
    for (nivel, n) in cuantas {
        assert_eq!(movimientos(hacha(nivel)).len(), n, "+{nivel}");
    }
    assert_eq!(movimientos(hacha(11))[0].as_deref(), Some("fastSweep"));
    assert_eq!(movimientos(hacha(13))[0].as_deref(), Some("swirl"));
    assert_eq!(movimientos(Lustre { excelente: true, ..hacha(0) }), [None]);
    assert_eq!(movimientos(Lustre { antiguo: true, ..hacha(0) })[0].as_deref(), Some("followsLight"));
    // Ningun objeto ni nivel, aunque no exista, falla.
    for (grupo, x) in o.todos() {
        for nivel in [0, 3, 7, 15, 255] {
            o.encima(Lustre { grupo, numero: x.number, nivel, excelente: true, antiguo: true });
        }
    }
}

#[test]
fn los_efectos_de_los_objetos_encuentran_sus_huesos_e_imagenes() {
    use mu_datos::{brillo::Lustre, estilos::Donde};
    let d = datos();
    let (o, e) = (mu_datos::Objetos::cargar(&d).unwrap(), mu_datos::Estilos::cargar(&d).unwrap());
    let mut luces = 0;
    for (archivo, efecto, m) in o.con_efecto() {
        e.de_efecto(efecto, &m.effect_values);
        let destellos = e.destellos(efecto);
        if destellos.is_empty() {
            continue;
        }
        let f = Figura::leer(&d.join(archivo)).unwrap();
        for x in destellos {
            assert!(mu_datos::hallar(&d.join(&x.imagen)).is_some(), "{efecto}: {}", x.imagen);
            for h in x.donde {
                let hay = match &h {
                    Donde::Origen => true,
                    Donde::Numero(n) => *n < f.huesos.len(),
                    Donde::Nombre(n) => f.huesos.iter().any(|h| h.nombre.eq_ignore_ascii_case(n)),
                };
                assert!(hay, "{archivo}: {h:?}");
                luces += 1;
            }
        }
    }
    assert!(luces > 100, "{luces}");
    // La pocion de asedio ensena una malla u otra segun su nivel.
    let pocion = |nivel| o.oculta(Lustre { grupo: 14, numero: 7, nivel, ..Default::default() });
    assert_eq!((pocion(0), pocion(1)), (Some("SpecialPotion"), Some("SpecialPotion2")));
}
