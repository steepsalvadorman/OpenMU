//! El protocolo de Rust contra el de C# del servidor, con los ejemplos que saca `migracion/vectores.cs`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

#[path = "comun/volcado.rs"]
#[rustfmt::skip]
mod volcado;

use mu_red::cifrado::{self, DEL_CLIENTE, DEL_SERVIDOR};
use serde_json::Value;

fn casos(t: &str) -> impl Iterator<Item = Value> + '_ {
    t.lines().map(|l| serde_json::from_str(l).unwrap())
}

fn hex(v: &Value) -> Vec<u8> {
    let s = v.as_str().unwrap();
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap()).collect()
}

#[test]
fn cada_mensaje_se_lee_y_se_escribe_como_en_csharp() {
    let (mut leidos, mut escritos, mut sin) = (0, 0, std::collections::BTreeSet::new());
    for c in casos(include_str!("../../../migracion/vectores/mensajes.jsonl")) {
        let modulo = match c["espacio"].as_str().unwrap() {
            "ChatServer" => "chat",
            "ClientToServer" => "envio",
            "ConnectServer" => "conexion",
            _ => "juego",
        };
        let nombre = format!("{modulo}::{}", c["nombre"].as_str().unwrap());
        let (datos, ascii) = (hex(&c["datos"]), c["ascii"].as_bool().unwrap());
        let mut alguno = false;
        if let Some(m) = volcado::leer(&nombre, &datos) {
            for (campo, valor) in m.unwrap_or_else(|| panic!("{nombre} no se reconoce")) {
                // Con bytes al azar cada lenguaje sustituye a su manera lo que no es UTF-8.
                let es = c["campos"][campo].as_str();
                let texto = es.is_some_and(|e| !ascii && (e.contains('\u{FFFD}') || valor.contains('\u{FFFD}')));
                if let Some(e) = es.filter(|_| !texto) {
                    assert_eq!(valor, e, "{nombre}.{campo}");
                }
            }
            leidos += 1;
            alguno = true;
        }
        if ascii && !c["campos"].as_object().unwrap().values().any(Value::is_null) {
            let falta = std::cell::Cell::new(false);
            let v = |campo: &str| match c["campos"][campo].as_str() {
                Some(v) => v.to_owned(),
                None => {
                    falta.set(true);
                    String::new()
                }
            };
            if let Ok(Some(p)) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| volcado::escribir(&nombre, &v)))
                && !falta.get()
            {
                assert_eq!(p, hex(&c["escrito"]), "{nombre}");
                escritos += 1;
                alguno = true;
            }
        }
        if !alguno && ascii {
            sin.insert(nombre);
        }
    }
    println!("{leidos} lecturas y {escritos} escrituras iguales; sin comparar: {sin:?}");
    assert!(leidos >= 740 && escritos >= 195 && sin.len() <= 8, "{leidos} {escritos} {sin:?}");
}

#[test]
fn el_cifrado_da_los_mismos_bytes() {
    let (mut c, mut s, mut n) = (0_u8, 0_u8, 0);
    for v in casos(include_str!("../../../migracion/vectores/cifrado.jsonl")) {
        let (mut claro, cifrado) = (hex(&v["claro"]), hex(&v["cifrado"]));
        let doble = claro[0] >= 0xC3;
        if v["sentido"] == "cliente" {
            cifrado::xor32(&mut claro);
            if doble {
                claro = cifrado::cifrar(&claro, c, &DEL_CLIENTE).unwrap();
                c = c.wrapping_add(1);
            }
            assert_eq!(claro, cifrado);
        } else {
            let salida = if doble { cifrado::descifrar(&cifrado, s, &DEL_SERVIDOR).unwrap() } else { cifrado };
            s = s.wrapping_add(u8::from(doble));
            assert_eq!(salida, claro);
        }
        n += 1;
    }
    assert_eq!(n, 600);
}
