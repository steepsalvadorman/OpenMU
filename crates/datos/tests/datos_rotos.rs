//! Archivos recortados, alterados o aleatorios: se aceptan o dan un error, pero nunca cierran el programa.
//!
//! Con `MU_ROTOS=100000` se alarga la prueba.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use mu_datos::{Figura, Mapa, Modelo, Textura};
use std::{fs, path::PathBuf};

/// Numeros repetibles: un fallo se puede volver a provocar.
struct Azar(u64);

impl Azar {
    fn hasta(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }

    fn estropear(&mut self, bueno: &[u8]) -> Vec<u8> {
        let mut b = bueno.to_vec();
        match self.hasta(5) {
            0 => b.truncate(self.hasta(bueno.len())),
            1 => b.extend((0..self.hasta(4096)).map(|i| i as u8)),
            2 => b = (0..self.hasta(2048)).map(|_| self.hasta(256) as u8).collect(),
            _ => {}
        }
        for _ in 0..=self.hasta(12) {
            if !b.is_empty() {
                // Casi siempre en la cabecera, que es donde estan los tamanos.
                let zona = if self.hasta(3) > 0 { b.len().min(6000) } else { b.len() };
                let i = self.hasta(zona);
                b[i] = [0, 0xFF, 0x7F, 0x80, self.hasta(256) as u8][self.hasta(5)];
            }
        }
        b
    }
}

fn datos(r: &str) -> PathBuf {
    std::env::var_os("MU_DATA")
        .map_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../../MuMain/src/bin/Data").into(), PathBuf::from)
        .join(r)
}

fn veces(n: usize) -> usize {
    std::env::var("MU_ROTOS").ok().and_then(|v| v.parse().ok()).unwrap_or(n)
}

fn carpeta(nombre: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(nombre);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn modelos_rotos() {
    let buenos = ["Object1/Tree01.glb", "Object1/House04.glb", "Object1/Light01.glb", "Object1/Waterspout01.glb"]
        .map(|r| fs::read(datos(r)).unwrap());
    let mut azar = Azar(0x1234_5678_9ABC_DEF1);
    let mut aceptados = 0;
    for i in 0..veces(6000) {
        let bueno = &buenos[i % buenos.len()];
        let mut b = azar.estropear(bueno);
        if i % 2 == 0 {
            // Con el JSON intacto, para llegar a los datos binarios.
            b = bueno.clone();
            for _ in 0..=azar.hasta(30) {
                let n = azar.hasta(b.len() / 2);
                b[bueno.len() - 1 - n] = azar.hasta(256) as u8;
            }
        }
        if let Ok(m) = Modelo::de_bytes(&b, "roto.glb".as_ref()) {
            aceptados += 1;
            // Lo aceptado es seguro para la tarjeta grafica.
            for p in m.piezas {
                assert!(p.indices.iter().all(|&i| (i as usize) < p.posiciones.len()));
                assert_eq!(p.posiciones.len(), p.uv.len());
            }
        }
    }
    println!("{aceptados} modelos alterados seguian siendo validos");
}

#[test]
fn figuras_rotas() {
    let buenos = ["Player/ArmorMale46.glb", "Player/HelmClass01.glb", "Item/Sword_27.glb", "Item/wing08.glb"]
        .map(|r| fs::read(datos(r)).unwrap());
    let mut azar = Azar(0x0DDB_A11C_0FFE_E123);
    for i in 0..veces(6000) {
        let bueno = &buenos[i % buenos.len()];
        let mut b = azar.estropear(bueno);
        if i % 2 == 0 {
            b = bueno.clone();
            for _ in 0..=azar.hasta(30) {
                let n = azar.hasta(b.len() / 2);
                b[bueno.len() - 1 - n] = azar.hasta(256) as u8;
            }
        }
        if let Ok(f) = Figura::de_bytes(&b, "rota.glb".as_ref()) {
            for m in &f.mallas {
                assert!(m.indices.iter().all(|&i| (i as usize) < m.posiciones.len()));
                assert!(m.huesos.iter().flatten().all(|&h| usize::from(h) < f.huesos.len()));
            }
            for a in 0..f.acciones.len() {
                assert_eq!(f.matrices(Some((a, azar.hasta(40) as f32 * 0.37))).len(), f.huesos.len());
            }
        }
    }
}

#[test]
fn mapas_rotos() {
    let dir = carpeta("mapas_rotos");
    let w = dir.join("World1");
    fs::create_dir_all(&w).unwrap();
    let archivos = ["EncTerrain1.map", "EncTerrain1.att", "EncTerrain1.obj", "TerrainHeight.OZB", "TerrainLight.jpg"];
    let buenos = archivos.map(|a| fs::read(datos(&format!("World1/{a}"))).unwrap());
    for (a, b) in archivos.iter().zip(&buenos) {
        fs::write(w.join(a), b).unwrap();
    }
    let mut azar = Azar(0xFEED_FACE_CAFE_BEEF);
    for i in 0..veces(1200) {
        let k = i % archivos.len();
        fs::write(w.join(archivos[k]), azar.estropear(&buenos[k])).unwrap();
        if let Ok(m) = Mapa::cargar(&dir, 1, 160) {
            assert!(m.objetos.iter().all(|o| o.tipo < 160 && o.pos.iter().all(|p| p.is_finite())));
            let (x, y) = (azar.hasta(300) as i32 - 20, azar.hasta(300) as i32 - 20);
            assert!(m.altura(x as f32 * 100.0, f32::NAN).is_finite());
            if i % 40 == 0 {
                let _ = (m.entrada(), m.camino((x, y), (y, x)));
            }
        }
        fs::write(w.join(archivos[k]), &buenos[k]).unwrap();
    }
}

#[test]
fn texturas_rotas() {
    let dir = carpeta("texturas_rotas");
    let buenas = ["World1/TileGrass01.png", "World1/TileGround02.jpg", "World1/TileGrass01.tga"];
    let mut azar = Azar(0xABCD_EF01_2345_6789);
    for i in 0..veces(1500) {
        let r = buenas[i % buenas.len()];
        let roto = dir.join(r.replace('/', "_"));
        fs::write(&roto, azar.estropear(&fs::read(datos(r)).unwrap())).unwrap();
        if let Ok(t) = Textura::leer(&roto) {
            assert!(t.ancho <= 4096 && t.alto <= 4096);
        }
    }
}

#[test]
fn una_imagen_que_promete_un_tamano_enorme_se_rechaza() {
    // Un PNG de 60000 x 60000 puede ocupar unos bytes en disco y 14 GB en memoria.
    let mut png = fs::read(datos("World1/TileGrass01.png")).unwrap();
    png[16..24].copy_from_slice(&[0, 0, 0xEA, 0x60, 0, 0, 0xEA, 0x60]);
    let ruta = carpeta("bomba").join("bomba.png");
    fs::write(&ruta, png).unwrap();
    assert!(Textura::leer(&ruta).is_err());
}

#[test]
fn marcas_del_mapa() {
    let dir = std::env::var_os("MU_DATA").map_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../../MuMain/src/bin/Data").into(), std::path::PathBuf::from);
    let bueno = dir.join("Local/Spn/Minimap/Minimap_World1_spn.bmd");
    let l = mu_datos::minimapa::marcas(&bueno).unwrap();
    assert!(l.len() > 5 && l.iter().all(|m| (0..256).contains(&m.casilla.0) && (0..256).contains(&m.casilla.1) && !m.nombre.is_empty()));
    // Cortado o con cualquier cosa dentro, da un error o marcas raras, pero no falla.
    let bytes = std::fs::read(&bueno).unwrap();
    let roto = std::env::temp_dir().join(format!("mu_marcas_{}.bmd", std::process::id()));
    for i in 0..200_usize {
        let mut b = bytes.clone();
        b.truncate(bytes.len() - (i * 61) % bytes.len());
        for (k, x) in b.iter_mut().enumerate().skip(i).step_by(7) {
            *x = x.wrapping_add((i * 31 + k) as u8);
        }
        std::fs::write(&roto, &b).unwrap();
        let _ = mu_datos::minimapa::marcas(&roto);
    }
    std::fs::remove_file(&roto).unwrap();
}
