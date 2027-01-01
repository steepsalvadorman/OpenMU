"""Genera los mensajes de red desde los XML del servidor (OpenMU/src/Network/Packets).

  python migracion/paquetes.py             escribe crates/red/src/paquetes.rs y crates/red/tests/comun/volcado.rs
  python migracion/paquetes.py --comprobar falla si los archivos no corresponden a los XML

El codigo generado no se edita. Las versiones para clientes antiguos (075, 095, 097) se omiten, como en el inventario.
"""
import pathlib
import re
import sys
import xml.etree.ElementTree as ET

AQUI = pathlib.Path(__file__).resolve().parent
XML = AQUI.parent.parent / "OpenMU/src/Network/Packets"
SALIDA = AQUI.parent / "crates/red/src/paquetes.rs"
PRUEBA = AQUI.parent / "crates/red/tests/comun/volcado.rs"
NS = "{http://www.munique.net/OpenMU/PacketDefinitions}"
ANCHO = {"ShortLittleEndian": ("u16", 2, "le"), "ShortBigEndian": ("u16", 2, "be"), "IntegerLittleEndian": ("u32", 4, "le"),
         "IntegerBigEndian": ("u32", 4, "be"), "LongLittleEndian": ("u64", 8, "le"), "LongBigEndian": ("u64", 8, "be"),
         "Float": ("f32", 4, "le"), "Double": ("f64", 8, "le")}
# Campos que el servidor lee y escribe con codigo propio.
A_MANO = {("MoneyDropped", "Amount"): "u32::from_be_bytes([0, byte(self.0, 10), byte(self.0, 11), byte(self.0, 13)])"}
RESERVADAS = {"type", "match", "move", "ref", "self", "use", "loop", "in", "fn", "mod", "where", "final", "box", "leer"}


def serpiente(n):
    n = re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", re.sub(r"([A-Z]+)([A-Z][a-z])", r"\1_\2", n)).lower()
    return n + "_" if n in RESERVADAS else n


def hijo(e, n):
    h = e.find(NS + n)
    return h.text.strip() if h is not None and h.text else None


def campos(e):
    fs = e.find(NS + "Fields")
    for f in ([] if fs is None else fs.findall(NS + "Field")):
        yield {k: hijo(f, k) for k in ("Index", "Type", "Name", "Length", "LeftShifted", "TypeName", "ItemCountField")}


def estructuras(e):
    ss = e.find(NS + "Structures")
    return {} if ss is None else {hijo(s, "Name"): s for s in ss.findall(NS + "Structure")}


def bits(f):
    """Cuantos bits y desde cual, o None si ocupa el byte entero."""
    if f["Type"] == "Boolean":
        return 1, int(f["LeftShifted"] or 0)
    if f["LeftShifted"] or (f["Length"] and int(f["Length"]) < 8):
        return int(f["Length"] or 8), int(f["LeftShifted"] or 0)
    return None


def fin(f):
    i, t = int(f["Index"]), f["Type"]
    if t in ANCHO:
        return i + ANCHO[t][1]
    if t in ("String", "Binary"):
        return i + int(f["Length"] or 0)
    return i if t == "Structure[]" else i + 1


def vista(nombre, e, globales, minimo, doc, codigo=None):
    """Una estructura que lee los campos de un mensaje ya recibido."""
    locales = estructuras(e)
    fs, extra, volcado = [], [], []
    for f in campos(e):
        n, i, t = serpiente(f["Name"]), int(f["Index"]), f["Type"]
        if (nombre, f["Name"]) in A_MANO:
            fs.append(f"pub fn {n}(&self) -> u32 {{ {A_MANO[nombre, f['Name']]} }}")
            volcado.append((f["Name"], "num", n))
        elif t in ANCHO:
            r, ancho, orden = ANCHO[t]
            fs.append(f"pub fn {n}(&self) -> {r} {{ {r}::from_{orden}_bytes(trozo(self.0, {i})) }}")
            volcado.append((f["Name"], "real" if t in ("Float", "Double") else "num", n))
        elif t == "Boolean":
            fs.append(f"pub fn {n}(&self) -> bool {{ bits(self.0, {i}, 1, {bits(f)[1]}) == 1 }}")
            volcado.append((f["Name"], "num", n))
        elif t in ("Byte", "Enum"):
            b = bits(f)
            fs.append(f"pub fn {n}(&self) -> u8 {{ " + (f"bits(self.0, {i}, {b[0]}, {b[1]})" if b else f"byte(self.0, {i})") + " }")
            volcado.append((f["Name"], "num", n))
        elif t in ("String", "Binary"):
            largo = f["Length"] or "usize::MAX"
            r, funcion = ("String", "texto") if t == "String" else ("&'a [u8]", "parte")
            fs.append(f"pub fn {n}(&self) -> {r} {{ {funcion}(self.0, {i}, {largo}) }}")
            volcado.append((f["Name"], "texto" if t == "String" else "bytes", n))
        elif t == "Structure[]":
            propia = f["TypeName"] in locales
            s = locales.get(f["TypeName"], globales.get(f["TypeName"]))
            largo = hijo(s, "Length") if s is not None else None
            if not largo:
                fs.append(f"/// Elementos de tamano variable, sin interpretar.\n    pub fn {n}(&self) -> &'a [u8] {{ parte(self.0, {i}, usize::MAX) }}")
                continue
            tipo = (nombre if propia else "") + f["TypeName"]
            cuantos = f"usize::from(self.{serpiente(f['ItemCountField'])}())" if f["ItemCountField"] else (f["Length"] if f["Length"] and f["Length"] != "0" else "usize::MAX")
            if f["ItemCountField"] and any(c["Name"] == f["ItemCountField"] and c["Type"] in ANCHO for c in campos(e)):
                c = next(c for c in campos(e) if c["Name"] == f["ItemCountField"])
                if ANCHO[c["Type"]][0] != "u16":
                    cuantos = f"usize::try_from(self.{serpiente(f['ItemCountField'])}()).unwrap_or(0)"
            fs.append(f"pub fn {n}(&self) -> impl Iterator<Item = {tipo}<'a>> + use<'a> {{ parte(self.0, {i}, usize::MAX).as_chunks::<{largo}>().0.iter().take({cuantos}).map(|e| {tipo}(e)) }}")
            if propia:
                extra.append(vista(tipo, s, globales, None, f"Un elemento de [`{nombre}`]."))
    o = [f"/// {doc or nombre}", "#[derive(Clone, Copy)]", f"pub struct {nombre}<'a>(&'a [u8]);", "", f"impl<'a> {nombre}<'a> {{"]
    if codigo:
        tipo, c, s = codigo
        o += [f"    pub const CODIGO: (u8, Option<u8>) = (0x{c}, {f'Some(0x{s})' if s else 'None'});",
              "    /// `None` si es otro mensaje o si esta cortado.",
              f"    pub fn leer(p: &'a [u8]) -> Option<Self> {{ (p.len() >= {minimo} && codigo(p, {str(s is not None).lower()}) == Some(Self::CODIGO)).then_some(Self(p)) }}"]
    o += ["    " + x for x in fs] + ["}", ""]
    if codigo:
        VOLCADO.append((MODULO, nombre, volcado))
    return "\n".join(o) + "\n" + "\n".join(extra)


def constructor(nombre, e, tipo, codigo, sub):
    """Una funcion que escribe el mensaje que se envia."""
    cab = (3 if tipo[:2] in ("C1", "C3") else 4) + (sub is not None)
    fs = list(campos(e))
    largo = int(hijo(e, "Length") or 0)
    minimo = max([cab, largo] + [fin(f) for f in fs])
    args, cuerpo, variable, llamada = [], [], False, []
    for f in fs:
        n, i, t = serpiente(f["Name"]), int(f["Index"]), f["Type"]
        if i < cab:
            continue
        if t in ANCHO:
            r, _, orden = ANCHO[t]
            args.append(f"{n}: {r}")
            cuerpo.append(f"poner(&mut p, {i}, &{n}.to_{orden}_bytes());")
        elif t in ("Byte", "Enum", "Boolean"):
            args.append(f"{n}: {'bool' if t == 'Boolean' else 'u8'}")
            b = bits(f)
            v = f"u8::from({n})" if t == "Boolean" else n
            cuerpo.append(f"poner_bits(&mut p, {i}, {v}, {b[0]}, {b[1]});" if b else f"poner(&mut p, {i}, &[{v}]);")
        elif f["Length"] and t in ("String", "Binary"):
            args.append(f"{n}: &str" if t == "String" else f"{n}: &[u8; {f['Length']}]")
            cuerpo.append(f"poner(&mut p, {i}, hasta({n}, {f['Length']}));" if t == "String" else f"poner(&mut p, {i}, {n});")
        else:
            variable = True
            args.append(f"{n}: &str" if t == "String" else f"{n}: &[u8]")
            cuerpo.append(f"p.extend_from_slice({n}{'.as_bytes()' if t == 'String' else ''});")
        llamada.append((f["Name"], t, f["Length"]))
    # Un texto final sin largo fijo lleva su cero, como en el servidor.
    if variable and fs[-1]["Type"] == "String":
        cuerpo.append("p.push(0);")
    fijo = minimo if not variable else max([cab] + [fin(f) for f in fs])
    o = [f"/// {limpio(hijo(e, 'SentWhen')) or nombre}", f"pub fn {serpiente(nombre)}({', '.join(args)}) -> Vec<u8> {{",
         f"    let mut p = cabecera(0x{tipo[:2]}, 0x{codigo}, {f'Some(0x{sub})' if sub else 'None'}, {fijo});"]
    if not cuerpo:
        o[-1] = o[-1].replace("let mut p", "let p")
    o += ["    " + c for c in cuerpo] + ["    cerrar(p)", "}", ""]
    ENVIOS.append((MODULO, nombre, llamada))
    return "\n".join(o)


def limpio(t):
    return re.sub(r"\s+", " ", t or "").strip()


def enumeracion(nombre, e):
    o = [f"pub mod {serpiente(nombre)} {{"]
    vistos = set()
    for v in e.find(NS + "Values"):
        n = serpiente(hijo(v, "Name")).rstrip("_").upper()
        n = "N" + n if n[0].isdigit() else n
        if n not in vistos:
            vistos.add(n)
            x = int(hijo(v, "Value"), 0)
            o.append(f"    pub const {n}: u8 = {x};" if 0 <= x < 256 else f"    pub const {n}: i32 = {x};")
    return "\n".join(o + ["}", ""])


VOLCADO, ENVIOS = [], []
MODULO = ""


def generar():
    global MODULO
    o = ["//! Mensajes de red, generados por `migracion/paquetes.py` desde los XML del servidor. No editar.",
         "#![allow(dead_code, clippy::too_many_arguments, clippy::wrong_self_convention)]", "#![cfg_attr(rustfmt, rustfmt_skip)]", ""]
    comunes = ET.parse(XML / "CommonEnums.xml").getroot()
    enums = {hijo(e, "Name"): e for e in comunes.iter(NS + "Enum")}
    for carpeta, modulo in (("ConnectServer", "conexion"), ("ClientToServer", "envio"), ("ServerToClient", "juego"), ("ChatServer", "chat")):
        MODULO = modulo
        raiz = ET.parse(XML / carpeta / f"{carpeta}Packets.xml").getroot()
        globales = estructuras(raiz)
        es = raiz.find(NS + "Enums")
        propias = {hijo(e, "Name"): e for e in ([] if es is None else es)}
        o += [f"pub mod {modulo} {{", "use super::super::campos::*;", ""]
        for n, e in propias.items():
            o.append(enumeracion(n, e))
        usadas = set(propias)
        for s, e in globales.items():
            if hijo(e, "Length"):
                o.append(vista(s, e, globales, None, f"La estructura `{s}`, comun a varios mensajes."))
        for p in raiz.iter(NS + "Packet"):
            n = hijo(p, "Name")
            if re.search(r"0(75|95|97)[a-z]?$", n):
                continue
            tipo, c, s = hijo(p, "HeaderType"), hijo(p, "Code"), hijo(p, "SubCode")
            direccion = hijo(p, "Direction")
            if direccion != "ClientToServer":
                cab = (3 if tipo[:2] in ("C1", "C3") else 4) + (s is not None)
                minimo = max([cab] + [fin(f) for f in campos(p)])
                o.append(vista(n, p, globales, minimo, limpio(hijo(p, "SentWhen")), (tipo, c, s)))
            if direccion != "ServerToClient":
                o.append(constructor(n, p, tipo, c, s))
            es = p.find(NS + "Enums")
            for e in [] if es is None else es:
                if (m := hijo(e, "Name")) not in usadas:
                    usadas.add(m)
                    o.append(enumeracion(m, e))
        o += ["}", ""]
    o += ["/// Valores comunes a las dos direcciones.", "pub mod comun {"] + [enumeracion(n, e) for n, e in enums.items()] + ["}", ""]
    return "\n".join(o)


def generar_prueba():
    o = ["// Generado por `migracion/paquetes.py`: lee cada mensaje por su nombre, para compararlo con la biblioteca de C#.",
         "use mu_red::paquetes::*;", "", "pub type Campos = Vec<(&'static str, String)>;", "",
         "fn hex(b: &[u8]) -> String { b.iter().map(|b| format!(\"{b:02X}\")).collect() }", "",
         "pub fn leer(nombre: &str, p: &[u8]) -> Option<Option<Campos>> {", "    Some(match nombre {"]
    for m, n, fs in VOLCADO:
        x = []
        for campo, clase, f in fs:
            x.append(f'("{campo}", ' + {"num": f"m.{f}().to_string()", "real": f"m.{f}().to_bits().to_string()", "texto": f"m.{f}()", "bytes": f"hex(m.{f}())"}[clase] + ")")
        o.append(f'        "{m}::{n}" => {m}::{n}::leer(p).map(|{"m" if x else "_"}| vec![{", ".join(x)}]),')
    o += ["        _ => return None,", "    })", "}", "",
          "/// Vuelve a escribir un mensaje de envio desde los valores que dio C#.",
          "pub fn escribir(nombre: &str, v: &dyn Fn(&str) -> String) -> Option<Vec<u8>> {",
          "    fn n<T: std::str::FromStr>(s: String) -> T { s.parse().ok().expect(\"numero\") }",
          "    fn b(s: String) -> Vec<u8> { (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).expect(\"hex\")).collect() }",
          "    Some(match nombre {"]
    for m, n, args in ENVIOS:
        x = []
        for a, t, largo in args:
            if t == "String":
                x.append(f'&v("{a}")')
            elif t in ("Binary", "Structure[]"):
                x.append(f'&b(v("{a}"))' + (f"[..].try_into().expect(\"largo\")" if largo and t == "Binary" else ""))
            else:
                x.append(f'n(v("{a}"))')
        x = [a if "try_into" not in a else a.replace("&b(", "b(", 1) for a in x]
        o.append(f'        "{m}::{n}" => {m}::{serpiente(n)}({", ".join(x)}),')
    return "\n".join(o + ["        _ => return None,", "    })", "}", ""])


if __name__ == "__main__":
    for ruta, texto in ((SALIDA, generar()), (PRUEBA, generar_prueba())):
        if "--comprobar" in sys.argv:
            if ruta.read_text(encoding="utf-8") != texto:
                sys.exit(f"{ruta.name} no corresponde a los XML: ejecuta migracion/paquetes.py")
        else:
            ruta.parent.mkdir(parents=True, exist_ok=True)
            ruta.write_text(texto, encoding="utf-8", newline="\n")
    print(f"{len(VOLCADO)} mensajes de lectura y {len(ENVIOS)} de envio")
