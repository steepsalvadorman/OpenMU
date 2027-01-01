//! Todas las pantallas del cliente original, con sus tres temas.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use mu_rml::{Caja, Elemento, Pantalla, Valor, recortes_usados};
use std::{collections::BTreeMap, path::{Path, PathBuf}};

fn carpeta() -> PathBuf {
    std::env::var_os("MU_DATA")
        .map_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../../MuMain/src/bin/Data").into(), PathBuf::from)
        .join("Interface/RmlUi")
}

fn pantallas() -> Vec<String> {
    let mut l: Vec<String> = std::fs::read_dir(carpeta()).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "rml")).map(|p| p.file_stem().unwrap().to_str().unwrap().to_owned()).collect();
    l.sort();
    l
}

fn recorrer(c: &Caja, f: &mut dyn FnMut(&Caja)) {
    f(c);
    c.cajas().for_each(|h| recorrer(h, f));
}

/// La imagen de un recorte: un `.tga` puede estar guardado como `.png` o `.jpg`.
fn existe(p: &Path) -> bool {
    [p.to_path_buf(), p.with_extension("png"), p.with_extension("jpg")].iter().any(|p| mu_datos::hallar(p).is_some())
}

#[test]
fn todas_las_pantallas_se_leen_y_se_montan() {
    let nombres = pantallas();
    assert!(nombres.len() >= 102, "{}", nombres.len());
    let mut problemas: BTreeMap<String, usize> = BTreeMap::new();
    let (mut cajas, mut con_imagen, mut datos) = (0, 0, std::collections::BTreeSet::new());
    for tema in ["legacy", "classic", "modern"] {
        for n in &nombres {
            let p = Pantalla::cargar(&carpeta(), n, tema).unwrap_or_else(|e| panic!("{e}"));
            for a in &p.avisos {
                *problemas.entry(format!("{tema}: {a}")).or_default() += 1;
            }
            datos.extend(p.nombres());
            // Con todo a cierto y dos elementos por lista se montan casi todas las ramas.
            for lleno in [false, true] {
                let m = if lleno { Valor::mapa(p.nombres().into_iter().map(|k| (k, Valor::Lista(vec![Valor::Numero(1.0), Valor::Numero(2.0)])))) } else { Valor::Nulo };
                let (c, avisos) = p.montar(&m);
                for a in avisos {
                    *problemas.entry(format!("{n}: {a}")).or_default() += 1;
                }
                recorrer(&c, &mut |c| {
                    cajas += 1;
                    for (r, hay) in recortes_usados(&p.hoja, &c.estilo) {
                        con_imagen += 1;
                        // Un nombre que acaba en guion lo completa un dato que aqui falta, y `#` es un color.
                        if !hay && !r.contains(['/', '.', '#']) && !r.is_empty() && !r.ends_with('-') {
                            *problemas.entry(format!("{tema}: recorte desconocido {r}")).or_default() += 1;
                        }
                    }
                });
            }
            for (r, x) in &p.hoja.recortes {
                if !existe(&x.archivo) {
                    *problemas.entry(format!("{tema}: falta la imagen de {r}: {}", x.archivo.file_name().unwrap().to_str().unwrap())).or_default() += 1;
                }
            }
        }
    }
    println!("{} pantallas por 3 temas: {cajas} cajas, {con_imagen} imagenes, {} datos distintos", nombres.len(), datos.len());
    for (p, n) in &problemas {
        println!("{n:4} {p}");
    }
    assert!(problemas.is_empty(), "{} problemas", problemas.len());
}

#[test]
fn lo_roto_es_un_error_y_no_cierra_el_programa() {
    let bueno = std::fs::read_to_string(carpeta().join("character_info.rml")).unwrap();
    let mut semilla = 99_u64;
    let mut azar = |n: usize| {
        semilla = semilla.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (semilla >> 33) as usize % n.max(1)
    };
    for _ in 0..3000 {
        let mut b: Vec<char> = bueno.chars().collect();
        for _ in 0..=azar(6) {
            let i = azar(b.len());
            if b.len() < 2 {
                break;
            }
            match azar(3) {
                0 => b.truncate(i.max(1)),
                1 => b[i] = ['<', '>', '"', '{', '&', '/'][azar(6)],
                _ => {
                    b.remove(i);
                }
            }
        }
        let _ = Elemento::leer(&b.into_iter().collect::<String>());
    }
}
