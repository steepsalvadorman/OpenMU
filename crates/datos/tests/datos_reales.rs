//! Todos los mapas, modelos y texturas del cliente original se leen, y lo que falta es lo que ya se sabe.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use mu_datos::{Error, Mapa, Modelo, Textura, catalogo, reglas, textura::Marcas};
use std::{collections::BTreeSet, path::PathBuf};

fn datos() -> PathBuf {
    std::env::var_os("MU_DATA")
        .map_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../../MuMain/src/bin/Data").into(), PathBuf::from)
}

/// El cliente original no trae los archivos de Crywolf despues de la fortaleza (mapa 35).
const SIN_CARPETA: u16 = 36;
/// "A place of exile" solo trae texturas y atributos: el original muestra un error al entrar.
const INCOMPLETA: u16 = 6;

fn mapas() -> Vec<(catalogo::Lugar, Mapa)> {
    let d = datos();
    catalogo::lugares(&d, "es")
        .unwrap()
        .into_iter()
        .filter(|l| l.carpeta != SIN_CARPETA)
        .map(|l| {
            let m = Mapa::cargar(&d, l.carpeta, l.tipos_objeto).unwrap_or_else(|e| panic!("{}: {e}", l.nombre));
            (l, m)
        })
        .collect()
}

fn modelo(carpeta: u16, tipo: u8) -> Option<PathBuf> {
    // Lorencia llama a sus modelos por nombre; el programa tiene la tabla.
    (carpeta != 1).then(|| datos().join(format!("Object{carpeta}/Object{:02}.glb", u16::from(tipo) + 1)))
}

#[test]
fn todos_los_mapas_se_cargan() {
    let lugares = catalogo::lugares(&datos(), "es").unwrap();
    assert_eq!(lugares.len(), 44);
    let falta = lugares.iter().find(|l| l.carpeta == SIN_CARPETA).unwrap();
    assert!(matches!(Mapa::cargar(&datos(), SIN_CARPETA, falta.tipos_objeto), Err(Error::Falta(_))));
    for (l, m) in mapas() {
        if l.carpeta == INCOMPLETA {
            assert_eq!(m.avisos.len(), 3, "{:?}", m.avisos);
            continue;
        }
        // Arena tiene un objeto con el tipo -515, y otros mapas alguno por encima de los suyos.
        assert!(m.avisos.iter().all(|a| a.contains("descartados")), "{}: {:?}", l.nombre, m.avisos);
        assert!(m.objetos.len() > 100, "{}", l.nombre);
        let (x, y) = m.entrada().unwrap_or_else(|| panic!("{} no tiene donde aparecer", l.nombre));
        assert!(m.se_puede_pisar(x, y));
    }
}

#[test]
fn lorencia_tiene_los_datos_originales() {
    let m = Mapa::cargar(&datos(), 1, 160).unwrap();
    assert_eq!(m.objetos.len(), 2870);
    // Atlans tiene objetos reflejados, con escala negativa.
    assert!(Mapa::cargar(&datos(), 8, 160).unwrap().objetos.iter().any(|o| o.escala < 0.0));
    // El cliente original comprueba estas mismas casillas para saber que el archivo es bueno.
    assert_eq!(m.atributo(135, 123), 5);
    assert_eq!(Mapa::cargar(&datos(), 2, 160).unwrap().atributo(227, 120), 4);
    assert_eq!(Mapa::cargar(&datos(), 3, 160).unwrap().atributo(208, 55), 5);
    assert_eq!(Mapa::cargar(&datos(), 4, 160).unwrap().atributo(186, 119), 5);
    assert_eq!(Mapa::cargar(&datos(), 5, 160).unwrap().atributo(193, 75), 5);
}

#[test]
fn la_luz_se_lee_de_abajo_arriba() {
    // Comparado con el cliente original: la entrada de Devias es azulada y la de Atlans, verdosa.
    let luz = |carpeta, x, y| Mapa::cargar(&datos(), carpeta, 160).unwrap().luz(x, y);
    let [r, _, b] = luz(3, 213, 36);
    assert!(b > r, "Devias");
    let [r, g, b] = luz(8, 21, 16);
    assert!(g > 200 && g > r && g >= b, "Atlans: {r} {g} {b}");
}

#[test]
fn todos_los_modelos_se_leen() {
    let (mut leidos, mut faltan, mut animados, mut bytes) = (0, BTreeSet::new(), 0, 0);
    for (l, m) in mapas() {
        let tipos: BTreeSet<u8> = m.objetos.iter().map(|o| o.tipo).collect();
        for t in tipos {
            let Some(ruta) = modelo(l.carpeta, t) else { continue };
            match Modelo::leer(&ruta) {
                Ok(x) => {
                    leidos += 1;
                    animados += usize::from(x.fotogramas > 1);
                    for p in &x.piezas {
                        bytes += p.poses.len() * 16;
                        let n = if x.fotogramas > 1 { p.posiciones.len() * x.fotogramas as usize } else { 0 };
                        assert_eq!(p.poses.len(), n);
                    }
                }
                Err(Error::Falta(_)) => {
                    faltan.insert((l.carpeta, t));
                }
                Err(e) => panic!("{e}"),
            }
        }
    }
    println!("{leidos} modelos, {animados} animados, {} MB de poses; faltan {}: {faltan:?}", bytes >> 20, faltan.len());
    assert!(leidos > 2000);
    // El cliente original tampoco los tiene, y no dibuja esos objetos.
    assert!(faltan.len() < 60);
}

#[test]
fn todas_las_texturas_de_los_modelos_se_leen() {
    let mut vistas = BTreeSet::new();
    let mut faltan = BTreeSet::new();
    for (l, m) in mapas() {
        for t in m.objetos.iter().map(|o| o.tipo).collect::<BTreeSet<_>>() {
            let Some(Ok(x)) = modelo(l.carpeta, t).map(|r| Modelo::leer(&r)) else { continue };
            for p in x.piezas {
                if let Some(t) = p.textura {
                    vistas.insert(datos().join(format!("Object{}/{t}", l.carpeta)));
                }
            }
        }
    }
    for v in &vistas {
        match Textura::leer(v) {
            Ok(t) => assert!(t.niveles >= 1 && t.datos.len() >= (t.ancho * t.alto * 4) as usize),
            Err(Error::Falta(r)) => {
                faltan.insert(r);
            }
            Err(e) => panic!("{e}"),
        }
    }
    println!("{} texturas; faltan {}: {faltan:?}", vistas.len(), faltan.len());
    assert!(faltan.len() < 20);
}

#[test]
fn las_reglas_van_dentro_del_programa() {
    assert!(reglas::carpetas() >= 40);
    let fuente = reglas::de(1, 105);
    assert_eq!(fuente.suma_textura, [3]);
    assert!(reglas::de(1, 130).oculto);
    assert_eq!(reglas::de(200, 0), reglas::Regla::default());
    assert_eq!(reglas::mezclas()["goblinNormal"][&3].nombre("es"), "Objeto +10");
}

#[test]
fn las_marcas_de_las_texturas_son_las_del_original() {
    let suma = |n: &str| Marcas::de(n).suma_luz;
    assert!(suma("Mcloud_R.jpg") && suma("agua_RS.jpg"));
    assert!(Marcas::de("agua_RS.jpg").corre && Marcas::de("x_H.tga").oculta);
    // Otras letras anulan la marca, y solo cuenta el primer guion bajo.
    assert!(!suma("cr_stonewolf.jpg") && !suma("cho_scarp_01_r.jpg") && !suma("sin.jpg") && !suma("piedra_.jpg"));
}

#[test]
fn el_camino_es_continuo_y_pisable() {
    let m = Mapa::cargar(&datos(), 1, 160).unwrap();
    let camino = m.camino((139, 133), (179, 128));
    assert_eq!(camino.last(), Some(&(179, 128)));
    let mut previo = (139, 133);
    for p in camino {
        assert!((p.0 - previo.0).abs() <= 1 && (p.1 - previo.1).abs() <= 1 && m.se_puede_pisar(p.0, p.1));
        previo = p;
    }
    assert!(m.camino((139, 133), (-5, 900)).is_empty() && m.camino((i32::MIN, i32::MAX), (179, 128)).is_empty());
}

#[test]
fn las_misiones_tienen_sus_textos() {
    let m = mu_datos::misiones::Misiones::cargar(&datos(), "es").unwrap();
    assert_eq!(m.cuantos(), (2288, 58, 915));
    let saludo = m.texto(1);
    assert!(saludo.contains("un héroe como tú"), "{saludo}");
    // El soldado de las sombras ofrece algo nada mas hablarle.
    let (dice, respuestas) = m.dialogo(257, 0).unwrap();
    assert!(!dice.is_empty() && !respuestas.is_empty());
}

#[test]
fn cada_sonido_esta_en_su_tabla() {
    use mu_datos::sonidos::{self, Momento};
    let d = datos();
    let s = sonidos::Sonidos::cargar(&d).unwrap();
    assert_eq!(s.cuantos(), (391, 157));
    for mapa in 0..100 {
        for suelo in 0..30 {
            assert!(s.archivo(sonidos::paso(mapa, suelo, false)).is_some());
            assert!(sonidos::ambiente(mapa, suelo).is_none_or(|id| s.archivo(id).is_some()), "{mapa}");
        }
    }
    for id in ["SOUND_CLICK01", "SOUND_GET_ITEM01", "SOUND_DROP_ITEM01", "SOUND_DROP_GOLD01", "SOUND_LEVEL_UP", "SOUND_MIX01", "SOUND_WHISPER", "SOUND_INTERFACE01", "SOUND_BOW01", "SOUND_CROSSBOW01"] {
        assert!(s.archivo(id).is_some(), "{id}");
    }
    // El toro de Lorencia suena al atacar y al morir.
    let m = mu_datos::Monstruos::cargar(&d).unwrap();
    let toro = m.de(0).unwrap().sonidos.as_deref().unwrap();
    assert!(!s.monstruo(toro, Momento::Ataque).is_empty() && !s.monstruo(toro, Momento::Muerte).is_empty());
}

#[test]
fn los_estados_tienen_nombre_en_los_dos_idiomas() {
    let e = mu_datos::estados::Estados::cargar(&datos()).unwrap();
    assert!(e.todos().count() > 150);
    for (n, x) in e.todos().filter(|(_, x)| !x.hidden) {
        assert!(!x.nombre("es").is_empty() && !x.nombre("en").is_empty(), "{n}");
    }
    assert!(e.de(1).is_some_and(|x| !x.malo()));
    assert_eq!((mu_datos::estados::recorte(1), mu_datos::estados::recorte(81)), ("atlas1-0".into(), "atlas2-0".into()));
}
