"""Extrae del codigo del cliente original las reglas propias de los objetos de cada mapa.

El original las reparte en `switch` por tipo de objeto en 26 archivos. Aqui se convierten en datos:
  python migracion/reglas.py   escribe crates/datos/reglas/objetos.json

Por carpeta de mapa y tipo: oculto, mallas ocultas, mallas que suman luz (por textura o por nombre), textura que
corre (vueltas por segundo en u y v, y la malla), fuegos (clase y lugar) y luz (color y radio en casillas).
Lo que no sabe convertir se cuenta en `sin_convertir`, para no perderlo de vista.
"""
import collections
import json
import math
import pathlib
import re

AQUI = pathlib.Path(__file__).resolve().parent
RAIZ = AQUI.parent.parent
CODIGO = RAIZ / "MuMain/src/source"
SALIDA = AQUI.parent / "crates/datos/reglas/objetos.json"

MUNDOS = {}
for n, v in re.findall(r"^\s+(WD_\w+) = ([^,]+),|^\s+(?:WD_\w+),", (CODIGO / "World/MapInfra/MapManager.h").read_text(encoding="utf-8", errors="replace"), re.M):
    pass
valor = -1
for linea in (CODIGO / "World/MapInfra/MapManager.h").read_text(encoding="utf-8", errors="replace").splitlines():
    m = re.match(r"\s+(WD_\w+)(?:\s*=\s*([^,/]+))?,", linea)
    if m:
        if m[2]:
            e = m[2].strip().replace("CHAOS_NUM", "6").replace("HELLAS_NUM", "7")
            try:
                valor = eval(e, {}, dict(MUNDOS))
            except Exception:
                valor += 1
        else:
            valor += 1
        MUNDOS[m[1]] = valor

TIPOS = {}
valor = -1
for linea in re.search(r"MODEL_WORLD_OBJECT = 0,.*?MAX_WORLD_OBJECTS", (CODIGO / "Core/Globals/_enum.h").read_text(encoding="utf-8", errors="replace"), re.S)[0].splitlines():
    m = re.match(r"\s*(MODEL_\w+)(?:\s*=\s*([^,/]+))?,", linea)
    if m:
        valor = eval(m[2], {}, dict(TIPOS)) if m[2] else valor + 1
        TIPOS[m[1]] = valor

carpetas = {}
for m in json.loads((RAIZ / "MuMain/src/bin/Data/Maps/Maps.json").read_text(encoding="utf-8"))["maps"]:
    for k in m["maps"]:
        carpetas[k] = m.get("filesFolder", k + 1)

ARCHIVOS = {
    "GMAida": [33], "GMBattleCastle": [30], "GMCryingWolf2nd": [35], "GMCrywolf1st": [34], "GMDoppelGanger1": [65],
    "GMDoppelGanger2": [66], "GMDoppelGanger3": [67], "GMDoppelGanger4": [68], "GMDuelArena": [64],
    "GMEmpireGuardian1": [69], "GMEmpireGuardian2": [70], "GMEmpireGuardian3": [71], "GMEmpireGuardian4": [72],
    "GMHellas": [24], "GMHuntingGround": [31], "GMKarutan1": [80, 81], "GMNewTown": [51], "GMSantaTown": [62],
    "GMSwampOfQuiet": [56], "GMUnitedMarketPlace": [79], "GM_Kanturu_1st": [37, 40], "GM_Kanturu_2nd": [38],
    "GM_Kanturu_3rd": [39], "GM_PK_Field": [63], "GM_Raklion": [57, 58],
}
# Los barracones de Balgass y el templo de la ilusion estan fuera de GameMaps. El castillo del caos tambien, pero
# sus reglas solo valen mientras se derrumba.
OTROS = [(p, w) for p, w in (("GameLogic/Quests/GM3rdChangeUp.cpp", [41, 42]),
                                      ("GameLogic/Events/w_CursedTemple.cpp", [45])) if (CODIGO / p).exists()]

reglas = collections.defaultdict(lambda: collections.defaultdict(lambda: collections.defaultdict(list)))
sin = collections.Counter()


def limpiar(s):
    s = re.sub(r"/\*.*?\*/", " ", s, flags=re.S)
    s = re.sub(r"//[^\n]*", " ", s)
    return re.sub(r"^\s*#.*$", " ", s, flags=re.M)


def fichas(s):
    """Corta en `{`, `}`, `;` y etiquetas de `case`, respetando parentesis y comillas."""
    out, act, prof, i = [], "", 0, 0
    while i < len(s):
        c = s[i]
        if c in "\"'":
            j = i + 1
            while j < len(s) and s[j] != c:
                j += 2 if s[j] == "\\" else 1
            act += s[i:j + 1]
            i = j + 1
            continue
        prof += (c == "(") - (c == ")")
        if prof <= 0 and c in "{};":
            if act.strip():
                out.append(act.strip())
            out.append(c)
            act, prof = "", 0
        elif prof <= 0 and c == ":" and re.match(r"\s*(case\b|default\s*$)", act) and s[i:i + 2] != "::" and s[i - 1] != ":":
            out.append(act.strip() + ":")
            act = ""
        else:
            act += c
        i += 1
    return out


def entero(e, tabla):
    try:
        return int(eval(e.strip(), {}, tabla))
    except Exception:
        return None


def tipos_de(cond):
    """Los tipos que nombra una condicion, o None si no habla de tipos."""
    t = set()
    for a, b in re.findall(r"->Type\s*>=\s*([\w+ ]+?)\s*&&\s*\w+->Type\s*<=\s*([\w+ ]+?)\s*(?=\)|\|)", cond):
        a, b = entero(a, TIPOS), entero(b, TIPOS)
        if a is not None and b is not None:
            t |= set(range(a, b + 1))
    for a in re.findall(r"->Type\s*==\s*([\w+ ]+?)\s*(?=\)|\||&|$)", cond):
        a = entero(a, TIPOS)
        if a is not None:
            t.add(a)
    return t or None


def mundos_de(cond):
    w = {entero(a, MUNDOS) for a in re.findall(r"WorldActive\s*==\s*([\w+ ]+?)\s*(?=\)|\||&|$)", cond)}
    for f, v in PREDICADOS.items():
        if f in cond and "!" + f not in cond.replace("g_", ""):
            w |= v
    return (w - {None}) or None


PREDICADOS = {
    "IsNewMap73_74()": {73, 74}, "IsPKField()": {63}, "IsDoppelGanger1()": {65}, "IsDoppelGanger2()": {66},
    "IsDoppelGanger3()": {67}, "IsDoppelGanger4()": {68}, "IsEmpireGuardian1()": {69}, "IsEmpireGuardian2()": {70},
    "IsEmpireGuardian3()": {71}, "IsEmpireGuardian4()": {72},
}


class Lector:
    def __init__(self, fs, mundos, dibuja=False):
        # `dibuja`: en una funcion de dibujo, salir con `true` sin haber dibujado nada es no dibujar el objeto.
        self.f, self.i, self.base, self.dibuja, self.dibujos = fs, 0, mundos, dibuja, 0

    def ver(self):
        return self.f[self.i] if self.i < len(self.f) else None

    def bloque(self, ctx):
        """Lee hasta su `}`; la ficha actual es la que sigue al `{`."""
        while self.ver() not in ("}", None):
            self.sentencia(ctx)
        self.i += 1

    def sentencia(self, ctx):
        t = self.ver()
        self.i += 1
        if t == "{":
            return self.bloque(ctx)
        if t in (";", "}"):
            return
        if t == "return true":
            self.salida(ctx, 0 if ctx is self.ctx_dibujado else self.dibujos)
            return
        m = re.match(r"(else\s+)?if\s*(?:constexpr)?\s*\((.*?)\)?$", t, re.S)
        if t.startswith(("if", "else")):
            cond, resto = self.condicion(t)
            tt, ww = tipos_de(cond), mundos_de(cond)
            sub = (ctx[0] & tt if ctx[0] and tt else tt or ctx[0], ctx[1] & ww if ww and ctx[1] else ww or ctx[1])
            if resto:
                self.anotar(resto, sub)
            elif self.ver() is not None:
                self.sentencia(sub)
            return
        if t.startswith("switch"):
            if self.ver() == "{":
                self.i += 1
                self.interruptor(ctx, t)
            return
        if re.match(r"(for|while|do)\b", t):
            _, resto = self.condicion(t)
            if resto:
                self.anotar(resto, ctx)
            elif self.ver() is not None:
                self.sentencia(ctx)
            return
        self.anotar(t, ctx)

    @staticmethod
    def condicion(t):
        a = t.find("(")
        if a < 0:
            return "", re.sub(r"^else\s*", "", t).strip()
        p = 0
        for k in range(a, len(t)):
            p += (t[k] == "(") - (t[k] == ")")
            if p == 0:
                return t[a:k + 1], t[k + 1:].strip()
        return t[a:], ""

    def interruptor(self, ctx, expr):
        por_mundo, por_tipo = "WorldActive" in expr, re.search(r"\bType\b", expr) is not None and "Sub" not in expr
        actuales, cerrado, antes_dibujos = set(), True, self.dibujos
        while self.ver() not in ("}", None):
            t = self.ver()
            m = re.match(r"case\s+(.*):$", t, re.S)
            if m or t == "default:":
                self.i += 1
                if cerrado:
                    actuales, cerrado, antes_dibujos = set(), False, self.dibujos
                if m:
                    actuales.add(entero(m[1], MUNDOS if por_mundo else TIPOS))
                continue
            vivos = {a for a in actuales if a is not None}
            if t == "break" or t.startswith("return"):
                if t == "return true" and por_tipo and vivos and self.dibujos == antes_dibujos:
                    self.salida((vivos, ctx[1]), 0)
                self.i += 1
                cerrado = True
                continue
            if por_mundo:
                sub = (ctx[0], vivos or {-1})
            elif por_tipo:
                sub = (vivos or {-1}, ctx[1])
            else:
                sub = ctx
            antes = self.i
            self.sentencia(sub)
            # Un `break` dentro del bloque del caso tambien lo cierra.
            if t == "{" and any(x == "break" for x in self.f[antes:self.i]):
                cerrado = True
        self.i += 1

    ctx_dibujado = None

    def salida(self, ctx, dibujos):
        """Un `return true`: si no se dibujo nada para estos tipos, estan ocultos."""
        if self.dibuja and dibujos == 0:
            self.anotar("o->HiddenMesh = -2", ctx)

    def anotar(self, s, ctx):
        if re.search(r"Render\w+\(|SendAfterCharacter", s):
            self.dibujos += 1
        tipos, mundos = ctx
        if not tipos:
            return
        for t in tipos:
            if t is None or not 0 <= t < 256:
                continue
            for w in mundos or self.base:
                if w in carpetas:
                    self.regla(s, reglas[carpetas[w]][t])

    def regla(self, s, r):
        def pon(k, v):
            if v not in r[k]:
                r[k].append(v)
        if m := re.search(r"HiddenMesh\s*=\s*(-?\d+)$", s):
            n = int(m[1])
            if n != -1:
                pon("ocultas", n)
        elif m := re.search(r"->BlendMesh\s*=\s*(-?\d+)$", s):
            if int(m[1]) >= 0:
                pon("suma_textura", int(m[1]))
        elif m := re.search(r"BlendMeshLight\s*=\s*(.*)$", s, re.S):
            if v := brillo(m[1], r):
                r["brillo"] = [v]
        elif m := re.search(r"StreamMesh\s*=\s*(\d+)$", s):
            pon("corre_malla", int(m[1]))
        elif m := re.search(r"BlendMeshTexCoord([UV])\s*(\+?-?=)\s*(.*)$", s, re.S):
            v = velocidad(m[2], m[3])
            if v is None:
                sin["textura que corre: " + m[3][:60]] += 1
            elif v:
                r["corre_" + m[1].lower()] = [v]
        elif m := re.match(r"CreateFire\((\d+),\s*\w+,\s*(-?[\d.]+)f?,\s*(-?[\d.]+)f?,\s*(-?[\d.]+)f?\)", s):
            pon("fuegos", [int(m[1]), float(m[2]), float(m[3]), float(m[4])])
        elif m := re.match(r"Luminosity\s*=\s*\(float\)\((?:Random::)?R?r?and\w*\(\)\s*%\s*(\d+)\s*\+\s*(\d+)\)\s*\*\s*([\d.]+)f", s):
            r["_lum"] = [(int(m[1]) / 2 + int(m[2])) * float(m[3])]
        elif m := re.match(r"Vector\((.*),\s*Light\)$", s, re.S):
            lum = r.get("_lum", [1.0])[0]
            try:
                r["_luz"] = [[round(float(eval(re.sub(r"(\d)f\b", r"\1", x), {}, {"Luminosity": lum, "fLumi": lum})), 3) for x in m[1].split(",")]]
            except Exception:
                sin["color de luz: " + m[1][:60]] += 1
        elif m := re.match(r"AddTerrainLight\([^;]*?Light,\s*(\d+),", s):
            if r.get("_luz"):
                r["luz"] = [[*r["_luz"][0], int(m[1])]]
        elif m := re.search(r"RenderMesh\((.*)\)$", s, re.S):
            a = m[1].split(",")
            quien = re.search(r'FindMesh\("([^"]+)"', m[1])
            n = quien[1] if quien and quien.start() < len(a[0]) + 4 else entero(a[0], {})
            banderas = re.findall(r"RENDER_\w+", m[1])
            if n is None:
                sin["malla calculada"] += 1
            elif any(b.startswith(("RENDER_CHROME", "RENDER_METAL", "RENDER_OIL")) for b in banderas):
                sin["reflejo metalico"] += 1
            else:
                pon("_brilla" if "RENDER_BRIGHT" in banderas else "_normal", n)
        elif "RenderBody(" in s:
            banderas = re.findall(r"RENDER_\w+", s)
            if any(b.startswith(("RENDER_CHROME", "RENDER_METAL", "RENDER_OIL")) for b in banderas):
                sin["reflejo metalico"] += 1
            else:
                pon("_cuerpo", "RENDER_BRIGHT" in banderas)
        elif m := re.search(r"(?:->|\.)Velocity\s*=\s*([\d.]+)f?$", s):
            r["velocidad"] = [float(m[1])]
        elif re.search(r"Create(Particle|Sprite|Effect|Joint)", s):
            m = re.search(r"Create\w+\(\s*(\w+(?:\s*\+\s*\d+)?)", s)
            pon("particulas_pendientes", m[1] if m else "?")


def brillo(e, r):
    """Como cambia lo que suma luz: entre dos valores al azar, [a, b, 0], o en una onda, [amplitud, centro, vueltas]."""
    e = re.sub(r"([\d.])f\b", r"\1", " ".join(e.split()))
    if m := re.match(r"\(float\)\(Random::Rand\(\)\s*%\s*(\d+)\s*\+\s*(\d+)\)\s*\*\s*([\d.]+)$", e):
        return [round(int(m[2]) * float(m[3]), 3), round((int(m[2]) + int(m[1]) - 1) * float(m[3]), 3), 0.0]
    if m := re.match(r"(?:\(float\))?\s*sinf\(WorldTime \* ([\d.]+)\)(?:\s*\*\s*([\d.]+))?\s*\+\s*([\d.]+)$", e):
        return [float(m[2] or 1), float(m[3]), round(float(m[1]) * 1000, 3)]
    if e == "sine":
        return [0.35, 0.65, 2.0]
    return None


def velocidad(op, e):
    """Vueltas por segundo de una expresion que depende del tiempo."""
    e = re.sub(r"([\d.])f\b", r"\1", " ".join(e.split()))
    if op == "+=" or op == "-=":
        try:
            v = float(eval(e, {}, {"FPS_ANIMATION_FACTOR": 1.0})) * 25
            return round(-v if op == "-=" else v, 4)
        except Exception:
            return None
    if "WorldTime" not in e:
        return 0.0
    e = re.sub(r"\((?:int|float|long)\)", "", e).replace("sinf", "math.sin")
    e = re.sub(r"static_cast<\w+>", "", e)
    if "math.sin" in e:
        return 0.0
    # En C++ el resto lleva el signo del tiempo; con tiempos cortos basta quitar el signo delante.
    try:
        neg = e.lstrip("( ").startswith("-")
        limpio = e.replace("-", "", 1) if neg else e
        a, b = (float(eval(limpio, {"math": math}, {"WorldTime": t})) for t in (100, 200))
        return round((a - b if neg else b - a) * 10, 4)
    except Exception:
        return None


def funciones(texto):
    """Las funciones que crean, mueven o dibujan objetos de mapa."""
    for m in re.finditer(r"^[\w:&*<> ]+?\b(?:\w+::)*((?:Create|Move|Render|Draw)\w*(?:Object|Visual)\w*)\s*\([^;{]*\)\s*(?:const\s*)?\{", texto, re.M):
        if re.search(r"Monster|Character|Part|Shadow|Item", m[1]):
            continue
        p, k = 1, m.end()
        while k < len(texto) and p:
            p += (texto[k] == "{") - (texto[k] == "}")
            k += 1
        yield m[1], texto[m.end():k]


def leer(archivo, mundos):
    texto = limpiar(archivo.read_text(encoding="utf-8", errors="replace"))
    for nombre, cuerpo in funciones(texto):
        dibuja = re.match(r"(Render|Draw)", nombre) is not None and "Mesh" in nombre
        Lector(fichas(cuerpo), mundos, dibuja).bloque((None, None))


for nombre, mundos in ARCHIVOS.items():
    leer(CODIGO / f"World/GameMaps/{nombre}.cpp", mundos)
for ruta, mundos in OTROS:
    leer(CODIGO / ruta, mundos)
leer(CODIGO / "Engine/Object/ZzzObject.cpp", [])

final, total = {}, collections.Counter()
for carpeta, tipos in sorted(reglas.items()):
    for tipo, r in sorted(tipos.items()):
        x = {}
        if -2 in r["ocultas"]:
            x["oculto"] = True
        if mallas := [n for n in r["ocultas"] if n >= 0]:
            x["mallas_ocultas"] = mallas
        if r["suma_textura"]:
            x["suma_textura"] = r["suma_textura"]
        solo = [n for n in r["_brilla"] if n not in r["_normal"]]
        if solo and True not in r["_cuerpo"]:
            x["suma_malla"] = solo
        if r["_cuerpo"] == [True] and not r["_normal"]:
            x["suma_todo"] = True
        for eje in "uv":
            if r["corre_" + eje]:
                x["corre_" + eje] = r["corre_" + eje][0]
        if r["corre_malla"]:
            x["corre_malla"] = r["corre_malla"][-1]
        for k in ("fuegos", "luz", "brillo", "velocidad", "particulas_pendientes"):
            if r[k]:
                x[k] = r[k] if k in ("fuegos", "particulas_pendientes") else r[k][0]
        if x:
            final.setdefault(str(carpeta), {})[str(tipo)] = x
            total.update(x.keys())

SALIDA.parent.mkdir(parents=True, exist_ok=True)
SALIDA.write_text(json.dumps(final, ensure_ascii=False, indent=1), encoding="utf-8")
print("carpetas con reglas:", len(final), "| tipos:", sum(len(t) for t in final.values()))
print("reglas:", dict(total))
print("sin convertir:", sin.most_common(12))
