"""Inventario de la migracion a Rust, generado desde el codigo y los datos del cliente original.

  python inventario.py              regenera inventario.json y muestra el resumen
  python inventario.py --verificar  comprueba ademas que nada falte ni este marcado sin prueba

El inventario sale siempre de las fuentes: si el original gana un paquete, una pantalla o un mapa, aparece aqui
como pendiente. Lo hecho se anota a mano en estado.json:

  {"paquete:C2S:LoginLongPassword": {"estado": "hecho", "prueba": "src/red/login.rs::entra_con_test0"}}

Estados: "hecho" (exige una prueba cuyo archivo exista), "parcial" (exige una nota) y "descartado" (exige el motivo).
"""
import collections
import json
import pathlib
import re
import sys

AQUI = pathlib.Path(__file__).resolve().parent
RAIZ = AQUI.parent.parent
CLIENTE = RAIZ / "MuMain"
DATOS = CLIENTE / "src/bin/Data"
CODIGO = CLIENTE / "src/source"
PAQUETES = RAIZ / "OpenMU/src/Network/Packets"

items = {}


def sin_mayusculas(p):
    """El orden de Windows, para que el inventario salga igual en Linux."""
    return [x.lower() for x in p.parts]


def poner(clave, nombre, area, fuente):
    if clave in items:
        n = 2
        while f"{clave}#{n}" in items:
            n += 1
        clave = f"{clave}#{n}"
    items[clave] = {"nombre": nombre, "area": area, "fuente": fuente}


def datos(ruta, lista):
    return json.loads((DATOS / ruta).read_text(encoding="utf-8"))[lista]


def nombre_en(x, defecto):
    n = x.get("name", defecto) if isinstance(x, dict) else x
    return n.get("en", defecto) if isinstance(n, dict) else str(n)


def paquetes():
    # Los sufijos 075, 095 y 097 son de clientes antiguos, que este no imita.
    for carpeta, area, corto in (
        ("ClientToServer", "Red: del cliente al servidor", "C2S"),
        ("ServerToClient", "Red: del servidor al cliente", "S2C"),
        ("ConnectServer", "Red: servidor de conexion", "CS"),
        ("ChatServer", "Red: servidor de chat", "CHAT"),
    ):
        archivo = PAQUETES / carpeta / f"{carpeta}Packets.xml"
        xml = archivo.read_text(encoding="utf-8-sig")
        for bloque in re.findall(r"<Packet>(.*?)</Packet>", xml, re.S):
            n = re.search(r"<Name>([^<]+)</Name>", bloque).group(1)
            if not re.search(r"0(75|95|97)[a-z]?$", n):
                poner(f"paquete:{corto}:{n}", n, area, archivo.name)


def pantallas():
    base = DATOS / "Interface/RmlUi"
    for n in sorted({p.stem for p in base.glob("*.rml")} | {p.stem for p in base.glob("themes/*/*.rml")}):
        poner(f"pantalla:{n}", n, "Interfaz: pantallas", f"Interface/RmlUi/{n}.rml")


def mundo():
    for m in datos("Maps/Maps.json", "maps"):
        poner(f"mapa:{m['maps'][0]}", nombre_en(m, "?"), "Mundo: mapas", "Maps/Maps.json")
    for f in sorted((CODIGO / "World/GameMaps").glob("*.cpp"), key=sin_mayusculas):
        poner(f"mapa-codigo:{f.stem}", f.stem, "Mundo: reglas propias de mapas", f"World/GameMaps/{f.name}")
    for e in ("terreno", "agua", "hierba", "objetos fijos", "objetos animados", "objetos con reglas propias",
              "fuegos y luces", "animales ambientales", "lluvia, hojas y nieve", "cielo y sol", "niebla",
              "camino y colisiones", "portales y listas de viaje", "sonidos de objetos", "minimapa"):
        poner(f"mundo:{e}", e, "Mundo: sistemas", "Render/Terrain, Engine/Object, World/MapInfra")


def contenido():
    for ruta, lista, area, corto in (
        ("Skills/Skills.json", "skills", "Contenido: habilidades", "habilidad"),
        ("Skills/MasterSkills.json", "masterSkills", "Contenido: habilidades master", "master"),
        ("Monsters/Monsters.json", "monsters", "Contenido: monstruos y NPC", "monstruo"),
        ("Monsters/Models.json", "models", "Contenido: modelos de monstruos", "modelo-monstruo"),
        ("Buffs/Buffs.json", "buffs", "Contenido: estados y mejoras", "buff"),
        ("Effects/EffectTypes.json", "types", "Efectos: efectos", "efecto"),
        ("Effects/ParticleTypes.json", "types", "Efectos: particulas", "particula"),
        ("Effects/JointTypes.json", "types", "Efectos: estelas", "estela"),
        ("Effects/SpriteTypes.json", "types", "Efectos: destellos", "destello"),
        ("Effects/RenderStyles.json", "looks", "Efectos: estilos de brillo", "estilo"),
        ("Mix/MixRecipes.json", "recipes", "Contenido: mezclas", "mezcla"),
        ("Input/KeyActions.json", "actions", "Entrada: acciones de teclado", "accion"),
        ("Audio/SoundFiles.json", "sounds", "Sonido: archivos", "sonido"),
    ):
        for i, x in enumerate(datos(ruta, lista)):
            d = x if isinstance(x, dict) else {}
            if corto == "monstruo":
                n = d["numbers"][0] if d.get("numbers") else {}
                n = n if isinstance(n, dict) else {"number": n}
                donde = "-".join(map(str, n.get("maps", [])[:2]))
                ident = f"{n.get('number', nombre_en(d, '?'))}" + (f"@{donde}" if donde else "")
            elif corto == "mezcla":
                ident = f"{d['mixType']}/{d['id']}"
            else:
                claves = ("id", "number", "skill", "type", "model", "code", "slot", "sound", "action", "look", "name")
                ident = next((d[k] for k in claves if isinstance(d.get(k), (str, int))), i)
            texto = d.get("displayName", {}).get("en") if isinstance(d.get("displayName"), dict) else None
            poner(f"{corto}:{ident}", texto or (nombre_en(x, str(ident)) if d else str(x)), area, ruta)
    for f in sorted((DATOS / "Items").glob("Group*.json")):
        for x in json.loads(f.read_text(encoding="utf-8"))["items"]:
            n = x.get("number", x.get("id"))
            poner(f"objeto:{f.stem[5:7]}:{n}", nombre_en(x, "?"), "Contenido: objetos", f"Items/{f.name}")


def modulos():
    """Cada archivo de codigo del cliente, para que ninguna regla se quede sin duenno."""
    for f in sorted(CODIGO.rglob("*.cpp"), key=sin_mayusculas):
        r = f.relative_to(CODIGO).as_posix()
        poner(f"modulo:{r}", r, "Codigo: " + r.split("/")[0], r)
    for f in sorted((CLIENTE / "ClientLibrary").rglob("*.cs"), key=sin_mayusculas):
        r = f.relative_to(CLIENTE).as_posix()
        if not re.search(r"/(obj|bin)/", r):
            poner(f"modulo:{r}", r, "Codigo: ClientLibrary", r)


def distribucion():
    for clave, n in (
        ("empaquetar", "Empaquetar el cliente y sus datos"),
        ("instalador", "Instalador para Windows con acceso directo y desinstalacion"),
        ("firma", "Firma del ejecutable y del instalador"),
        ("actualizador", "Actualizaciones que bajan solo lo que cambia"),
        ("direccion", "Direccion del servidor fija en el cliente, por nombre de dominio"),
        ("version", "Rechazo de clientes con una version vieja"),
        ("errores", "Informe de errores y registro para soporte"),
        ("equipos", "Prueba en equipos modestos y sin tarjeta grafica dedicada"),
        ("idiomas", "Idiomas de la interfaz y de los textos del juego"),
    ):
        poner(f"distribucion:{clave}", n, "Distribucion: cliente", "nuevo")
    for clave, n in (
        ("alojamiento", "Servidor siempre encendido con direccion publica"),
        ("ip", "Arranque sin -resolveIP:loopback, con la direccion publica"),
        ("postgresql", "PostgreSQL en lugar del modo demo"),
        ("puertos", "Puertos 44406, 45901 a 45906 y 45980 abiertos"),
        ("panel", "Panel de administracion con usuario, clave y sin acceso publico"),
        ("cuentas-prueba", "Cuentas de prueba y testgm eliminadas"),
        ("registro", "Registro de cuentas para los jugadores"),
        ("copias", "Copias de seguridad automaticas y restauracion probada"),
        ("ataques", "Proteccion contra saturacion y abuso"),
        ("trampas", "Reglas contra trampas en el servidor"),
        ("carga", "Prueba con muchos jugadores a la vez"),
        ("vigilancia", "Avisos si el servidor se cae"),
    ):
        poner(f"servidor:{clave}", n, "Distribucion: servidor", "OpenMU")


def main():
    for f in (paquetes, pantallas, mundo, contenido, modulos, distribucion):
        f()
    ruta_estado = AQUI / "estado.json"
    estado = json.loads(ruta_estado.read_text(encoding="utf-8")) if ruta_estado.exists() else {}
    problemas = [f"estado.json nombra algo que ya no existe: {k}" for k in estado if k not in items]
    for k, e in estado.items():
        if k not in items:
            continue
        items[k].update(e)
        tipo = e.get("estado")
        if tipo not in ("hecho", "parcial", "descartado"):
            problemas.append(f"{k}: estado desconocido {tipo!r}")
        if tipo == "hecho":
            prueba = e.get("prueba", "")
            archivo, _, funcion = prueba.partition("::")
            p = AQUI.parent / archivo
            if not prueba or not p.is_file():
                problemas.append(f"{k}: marcado hecho sin una prueba que exista")
            elif funcion and funcion not in p.read_text(encoding="utf-8"):
                problemas.append(f"{k}: {archivo} no contiene {funcion}")
        if tipo in ("parcial", "descartado") and not e.get("nota"):
            problemas.append(f"{k}: {tipo} sin explicar por que")
    areas = collections.OrderedDict()
    for i in items.values():
        a = areas.setdefault(i["area"], collections.Counter())
        a["total"] += 1
        a[i.get("estado", "pendiente")] += 1
    (AQUI / "inventario.json").write_text(
        json.dumps({"areas": areas, "items": items}, ensure_ascii=False, indent=1), encoding="utf-8")
    total = collections.Counter()
    print(f"{'Area':42}{'Total':>7}{'Hecho':>7}{'Parcial':>9}{'Descart.':>9}{'Pendiente':>11}")
    for a, c in areas.items():
        total.update(c)
        print(f"{a:42}{c['total']:7}{c['hecho']:7}{c['parcial']:9}{c['descartado']:9}{c['pendiente']:11}")
    print(f"{'TOTAL':42}{total['total']:7}{total['hecho']:7}{total['parcial']:9}{total['descartado']:9}{total['pendiente']:11}")
    if "--verificar" in sys.argv:
        for p in problemas:
            print("PROBLEMA", p)
        completo = not problemas and not total["pendiente"] and not total["parcial"]
        print("MIGRACION COMPLETA" if completo else f"INCOMPLETA: {len(problemas)} problemas")
        return 0 if completo else 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
