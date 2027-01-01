"""Traduce a datos el codigo de efectos del cliente original: particulas, clima y lo que hace cada objeto de cada mapa.

  python migracion/efectos.py   escribe crates/datos/reglas/efectos.json

Para cada mapa y tipo de objeto se evalua por adelantado lo que ya se sabe (el mapa, el tipo) y queda un programa corto,
que `crates/datos/src/guiones.rs` ejecuta. Lo que no sabe traducir se salta y se cuenta al final.
"""
import collections
import json
import math
import pathlib
import re
import sys

import cpp
from cpp import NoSe

AQUI = pathlib.Path(__file__).resolve().parent
RAIZ = AQUI.parent.parent
CODIGO = RAIZ / "MuMain/src/source"
DATOS = RAIZ / "MuMain/src/bin/Data"
SALIDA = AQUI.parent / "crates/datos/reglas/efectos.json"
sys.setrecursionlimit(20000)

DEFINIDOS = set(re.findall(r"^\s*#define\s+(\w+)", (CODIGO / "Core/Globals/Defined_Global.h").read_text(encoding="utf-8", errors="replace"), re.M))
TEXTOS = {str(f.relative_to(CODIGO)): cpp.limpiar(f.read_text(encoding="utf-8", errors="replace"), DEFINIDOS) for f in sorted(CODIGO.rglob("*")) if f.suffix in (".cpp", ".h")}
# Las preguntas sobre el mapa valen siempre por el mapa activo.
_m = "World/MapInfra/MapManager.cpp"
TEXTOS[_m] = re.sub(r"if \(iMap == -1\)\s*(?:\{\s*iMap = this->WorldActive;\s*\}|iMap = this->WorldActive;)", "", TEXTOS[_m]).replace("this->WorldActive", "gMapManager.WorldActive")
FUNCIONES = cpp.indice(TEXTOS)
ARBOLES = {}

# Ambitos de las variables: las del programa, las de quien lo ejecuta, las de su dueno, las del heroe y las globales.
LOCAL, YO, DUENO, HEROE, GLOBAL = range(5)
ENTEROS = {"int", "bool", "BYTE", "WORD", "DWORD", "BOOL", "short", "long", "char", "unsigned", "wchar_t", "uint32_t", "std::uint32_t", "int32_t", "std::int32_t", "std::uint8_t", "std::uint16_t"}


# --- Constantes -------------------------------------------------------------------------------------------------------
CTES = {"true": 1, "false": 0, "TRUE": 1, "FALSE": 0, "NULL": 0, "nullptr": 0, "Q_PI": math.pi, "M_PI": math.pi, "EDIT_NONE": 0, "EditFlag": 0}


def cte(e):
    """El valor de una expresion constante, o None."""
    k = e[0]
    if k == "n":
        return e[1]
    if k == "id":
        return CTES.get(e[1], CTES.get(e[1].split("::")[-1]))
    if k == "un" and e[1] in "-+~":
        a = cte(e[2])
        return None if a is None else {"-": lambda: -a, "+": lambda: a, "~": lambda: ~a}[e[1]]()
    if k == "molde":
        a = cte(e[2])
        return None if a is None else (int(a) if e[1][-1] in ENTEROS else float(a))
    if k == "bin":
        a, b = cte(e[2]), cte(e[3])
        return None if a is None or b is None else operar(e[1], a, b)
    return None


def operar(op, a, b):
    try:
        if op in "+-*":
            return {"+": a + b, "-": a - b, "*": a * b}[op]
        if op == "/":
            return int(math.trunc(a / b)) if isinstance(a, int) and isinstance(b, int) else a / b
        if op == "%":
            return int(math.fmod(a, b))
        return {"==": lambda: int(a == b), "!=": lambda: int(a != b), "<": lambda: int(a < b), ">": lambda: int(a > b), "<=": lambda: int(a <= b), ">=": lambda: int(a >= b),
                "&&": lambda: int(bool(a) and bool(b)), "||": lambda: int(bool(a) or bool(b)), "&": lambda: int(a) & int(b), "|": lambda: int(a) | int(b), "^": lambda: int(a) ^ int(b),
                "<<": lambda: int(a) << int(b), ">>": lambda: int(a) >> int(b)}[op]()
    except (ZeroDivisionError, OverflowError) as e:
        raise NoSe("cuenta") from e


def leer_constantes():
    enums = []
    for s in TEXTOS.values():
        for m in re.finditer(r"^[ \t]*#define[ \t]+(\w+)[ \t]+([^\n\\]+)$", s, re.M):
            enums.append((None, [(m[1], m[2])]))
        for m in re.finditer(r"\b(?:inline\s+|static\s+)?const(?:expr)?\s+(?:static\s+)?(?:int|float|double|std::int32_t|unsigned int)\s+(\w+)\s*=\s*([^;{]+);", s):
            enums.append((None, [(m[1], m[2])]))
        for m in re.finditer(r"\benum\b[^;{}()]*\{([^{}]*)\}", s):
            enums.append((1, [tuple((x.split("=", 1) + [None])[:2]) for x in m[1].split(",") if x.strip()]))
    for _ in range(4):
        for es, lista in enums:
            valor = -1
            for n, e in lista:
                n = n.strip()
                if not re.fullmatch(r"\w+", n):
                    break
                if e is not None:
                    try:
                        a = cpp.Analizador(e)
                        valor = cte(a.expresion()) if a.f else None
                        if a.ve() is not None:
                            valor = None
                    except NoSe:
                        valor = None
                elif valor is not None:
                    valor += 1
                if valor is None:
                    if es:
                        break
                    continue
                CTES.setdefault(n, valor)


# Los `#define` se pierden al limpiar: se leen antes de quitarlos.
for _f in CODIGO.rglob("*.h"):
    for _m in re.finditer(r"^[ \t]*#define[ \t]+(\w+)[ \t]+([^\n\\/]+?)[ \t]*(?://.*|/\*.*)?$", _f.read_text(encoding="utf-8", errors="replace"), re.M):
        try:
            _v = cte(cpp.Analizador(_m[2]).expresion())
            if _v is not None:
                CTES.setdefault(_m[1], _v)
        except NoSe:
            pass
leer_constantes()
CTES["SceneFlag"] = CTES.get("MAIN_SCENE", 5)


# --- Campos de las estructuras ----------------------------------------------------------------------------------------
def campos(cuerpo):
    r, n = {}, 0
    for m in re.finditer(r"^\s*(?:unsigned\s+)?(\w+)\s+(\w+)((?:\[\w+\])*)\s*;", cuerpo, re.M):
        if m[1] in ("float", "vec3_t", "vec34_t") or m[1] in ENTEROS:
            dims = [3] if m[1] == "vec3_t" else [3, 4] if m[1] == "vec34_t" else []
            dims = [CTES.get(d, None) or int(d) for d in re.findall(r"\[(\w+)\]", m[3])] + dims
            r[m[2]] = (n, int(m[1] in ENTEROS), dims)
            n += math.prod(dims)
    return r


_s = TEXTOS["Core/Globals/_struct.h"]
_i = _s.index("} PARTICLE;")
PARTICULA = campos(_s[_s.rindex("typedef struct", 0, _i):_i])
_s = TEXTOS["Engine/Object/w_ObjectInfo.h"]
OBJETO = campos(_s[_s.index("class OBJECT"):])
_s = TEXTOS["Core/Globals/_struct.h"]
_i = _s.index("} JOINT;")
ESTELA = campos(_s[_s.rindex("typedef struct", 0, _i):_i])
CAPAS = {"PARTICLE": PARTICULA, "OBJECT": OBJETO, "JOINT": ESTELA}

SUELTAS = {}
GLOBALES = {}
INICIALES = []
FALTAN = collections.Counter()
MUDAS = {"PlayBuffer", "StopBuffer", "SetAction", "Alpha", "PlayAnimation", "VectorNormalizeNada", "CheckSkull", "Note", "AddWaterWave", "DeleteEffect", "DeleteJoint", "DeleteParticle", "ScopedSoundPlace", "OnObjectDrawn",
         "RenderBodyShadow", "BeginRender", "EndRender", "RenderMeshAlternative", "RenderMeshTranslate", "CreateBlur", "CreateObjectBlur", "StopMusic", "PlayMp3", "StopMp3", "Play"}


def nueva_global(nombre, entero, dims, inicial=0):
    if nombre not in GLOBALES:
        GLOBALES[nombre] = (len(INICIALES), entero, dims)
        INICIALES.extend([float(inicial or 0)] * math.prod(dims))
    return GLOBALES[nombre]


for _n, _e, _d in (("WorldTime", 0, []), ("FPS_ANIMATION_FACTOR", 0, []), ("HeroTile", 1, []), ("weather", 1, []), ("Camara", 0, [3]), ("Time_Effect", 0, []), ("BodyLight", 0, [3]), ("StreamMesh", 1, []), ("s_layTails", 1, [])):
    nueva_global(_n, _e, _d)


class Lugar:
    def __init__(self, ambito, base, entero, dims, resto=None):
        self.ambito, self.base, self.entero, self.dims, self.resto = ambito, base, entero, dims, resto

    def indice(self, i):
        if not self.dims:
            raise NoSe("indice de mas")
        paso = math.prod(self.dims[1:])
        if isinstance(i, (int, float)):
            return Lugar(self.ambito, self.base + int(i) * paso, self.entero, self.dims[1:], self.resto)
        d = i if paso == 1 else ["*", i, paso]
        return Lugar(self.ambito, self.base, self.entero, self.dims[1:], d if self.resto is None else ["+", self.resto, d])

    def leer(self):
        if self.dims:
            raise NoSe("matriz como numero")
        return ["v", self.ambito, self.base, self.entero] + ([] if self.resto is None else [self.resto])

    def ref(self):
        return [self.ambito, self.base] + ([] if self.resto is None else [self.resto])


class Obj:
    def __init__(self, ambito, capa):
        self.ambito, self.capa = ambito, capa


class Modelo:
    pass


class Aspecto:
    """`DrawLook`: como se dibuja un objeto esta vez."""

    def __init__(self, campos):
        self.campos = campos


class Armas:
    def __init__(self, cual=None):
        self.cual = cual


# De un personaje que no es jugador solo se sabe esto de antemano; lo demas que tenga no se usa aqui.
PERSONAJE = {"Dead": 0, "SafeZone": 0, "Class": 0, "ExtendState": 0, "GuildTeam": 0, "MonsterSkill": -1, "armas": (33, 42)}


class Imagen:
    def __init__(self, tex):
        self.tex = tex


# El tipo de un objeto mientras se busca de cuales se ocupa un mapa.
TIPO = ["tipo"]
VISIBLES = {"part", "sprite", "luz", "junta", "efecto", "dib", "velo"}


ASPECTO = {OBJETO[c][0] for c in ("BlendMesh", "BlendMeshLight", "BlendMeshTexCoordU", "BlendMeshTexCoordV", "HiddenMesh")}


def viste(x):
    """Si cambia como se dibuja quien lo ejecuta."""
    if not isinstance(x, list):
        return False
    return (len(x) > 1 and x[0] == "=" and ((x[1][1] == YO and x[1][2] in ASPECTO) or (x[1][1] == GLOBAL and x[1][2] == GLOBALES["StreamMesh"][0]))) or any(viste(y) for y in x)


def puro(x):
    """Si calcularlo no cambia nada."""
    return not isinstance(x, list) or (x[0] not in ("=", "++", "llama", "sec") and all(puro(y) for y in x[1:])) if x else True


def util(x):
    if isinstance(x, list):
        return (bool(x) and isinstance(x[0], str) and x[0] in VISIBLES) or any(util(y) for y in x)
    return False


class Traductor:
    """Un programa: se crea con lo que se sabe de antemano."""

    def __init__(self, sabidas=None, tipo=None, capa="OBJECT", mundo=None):
        self.ambitos = [{}]
        self.n = 0
        self.tope = 0
        self.sabidas = dict(sabidas or {})
        self.tipo, self.capa, self.mundo = tipo, capa, mundo
        self.hondo = 0
        self.archivo = []
        self.vistos = set()
        self.personaje = {}
        self.cargadas = {}
        # Dentro de lo que un objeto suelta una sola vez, cuando empieza a verse: nace entero, como a 25 fotogramas.
        self.rafaga = False

    # Variables
    def local(self, nombre, entero, dims):
        v = Lugar(LOCAL, self.n, entero, dims)
        self.n += max(1, math.prod(dims))
        self.tope = max(self.tope, self.n)
        self.ambitos[-1][nombre] = v
        return v

    def busca(self, nombre):
        for a in reversed(self.ambitos):
            if nombre in a:
                return a[nombre]
            if "#funcion" in a:
                break
        if nombre in self.sabidas:
            return self.sabidas[nombre]
        corto = nombre.split("::")[-1]
        if corto in GLOBALES:
            return Lugar(GLOBAL, *GLOBALES[corto])
        c = cte(["id", nombre])
        if c is not None:
            return c
        if corto == "b" or corto == "Models":
            return Modelo()
        # Un vector constante del archivo.
        for archivo in reversed(self.archivo):
            if m := re.search(rf"\bvec3_t\s+{re.escape(corto)}\s*=\s*\{{([^{{}}]*)\}}\s*;", TEXTOS[archivo]) if re.match(r"k[A-Z]|[vg]_", corto) else None:
                v = [cte(cpp.Analizador(x).expresion()) for x in m[1].split(",") if x.strip()]
                if corto not in GLOBALES:
                    g = nueva_global(corto, 0, [3])
                    INICIALES[g[0]:g[0] + 3] = [float(x) for x in v]
                return Lugar(GLOBAL, *GLOBALES[corto])
        # Una lista de numeros del archivo.
        for archivo in reversed(self.archivo):
            if (archivo, corto, 1) not in SUELTAS:
                SUELTAS[archivo, corto, 1] = re.search(r"^[ \t]*(?:static\s+)?(?:constexpr\s+|const\s+)?(float|int|char|BYTE|wchar_t|unsigned char|short)\s+" + re.escape(corto) + r"\s*\[[^\]]*\]\s*=\s*\{([^{}]*)\}\s*;", TEXTOS[archivo], re.M)
            if m := SUELTAS[archivo, corto, 1]:
                v = [cte(cpp.Analizador(x).expresion()) for x in m[2].split(",") if x.strip()]
                if corto not in GLOBALES:
                    g = nueva_global(corto, int(m[1] != "float"), [len(v)])
                    INICIALES[g[0]:g[0] + len(v)] = [float(x) for x in v]
                return Lugar(GLOBAL, *GLOBALES[corto])
        # Lo que guarda la clase de un mapa.
        if corto.startswith("m_") and (m := next((m for f, s in TEXTOS.items() if f.endswith(".h") and "GameMaps" in f and (m := re.search(rf"^\s*(int|float|bool|DWORD)\s+{corto}\s*;", s, re.M))), None)):
            return Lugar(GLOBAL, *nueva_global(corto, int(m[1] in ENTEROS), []))
        # Una variable del archivo donde esta la funcion.
        for archivo in reversed(self.archivo):
            if (archivo, corto) not in SUELTAS:
                SUELTAS[archivo, corto] = re.search(r"^[ \t]*(?:static\s+)?(float|int|vec3_t|bool)\s+" + re.escape(corto) + r"\s*(?:=\s*(-?[\d.]+)f?)?\s*;", TEXTOS[archivo], re.M)
            if m := SUELTAS[archivo, corto]:
                return Lugar(GLOBAL, *nueva_global(corto, int(m[1] in ENTEROS), [3] if m[1] == "vec3_t" else [], float(m[2] or 0)))
        FALTAN[f"variable {nombre}"] += 1
        if corto.startswith("MODEL_"):
            # Un modelo sin numero conocido no es el de ningun objeto: una cadena de `else if` sigue adelante.
            return -99999
        raise NoSe(f"variable {nombre}")

    # Cosas que no son numeros
    def cosa(self, e):
        """Un `Lugar`, un `Obj`, un `Modelo`, una `Imagen` o un numero ya sabido."""
        k = e[0]
        if k == "id":
            if e[1] == "Hero":
                return Obj(HEROE, "CHARACTER")
            return self.busca(e[1])
        if k == "un" and e[1] in "&*":
            return self.cosa(e[2])
        if k == "molde":
            return self.cosa(e[2])
        if k == "[]":
            a = self.cosa(e[1])
            if isinstance(a, Modelo):
                return a
            if isinstance(a, Armas):
                return Armas(int(self.val(e[2])))
            if isinstance(a, Lugar):
                return a.indice(self.val(e[2]))
            raise NoSe("indice")
        if k == ".":
            if e[1] == ["id", "gMapManager"] and e[2] == "WorldActive":
                return self.mundo
            if e[1] == ["id", "g_Camera"] and e[2] == "Position":
                return Lugar(GLOBAL, *GLOBALES["Camara"])
            if e[1] == ["id", "TheMapProcess"]:
                raise NoSe("mapas")
            a = self.cosa(e[1])
            if isinstance(a, Obj):
                if a.capa == "CHARACTER":
                    if e[2] == "Object":
                        return Obj(a.ambito, "OBJECT")
                    if a.ambito == YO and e[2] in self.personaje:
                        return self.personaje[e[2]]
                    if a.ambito == YO and e[2] == "Weapon":
                        return Armas()
                    raise NoSe(f"heroe.{e[2]}")
                if e[2] in ("Target", "Owner"):
                    if a.ambito == YO:
                        return Obj(DUENO, "OBJECT")
                    raise NoSe("dueno del dueno")
                if a.ambito == YO and e[2] == "Type" and self.tipo is not None:
                    return self.tipo
                if a.ambito == YO and e[2] in ("SubType", "Kind") and e[2] in self.personaje:
                    return self.personaje[e[2]]
                c = CAPAS[a.capa].get(e[2])
                if c is None:
                    raise NoSe(f"campo {e[2]}")
                return Lugar(a.ambito, *c)
            if isinstance(a, Armas) and e[2] == "LinkBone" and a.cual is not None:
                return self.personaje["armas"][a.cual]
            if isinstance(a, Modelo) and e[2] == "NumBones":
                return ["nhuesos"]
            if isinstance(a, Modelo) and e[2] in ("BodyLight", "StreamMesh"):
                return Lugar(GLOBAL, *GLOBALES[e[2]])
            if isinstance(a, Aspecto) and e[2] in a.campos:
                return a.campos[e[2]]
            if isinstance(a, Imagen):
                return ["ancho" if e[2] == "Width" else "alto", a.tex]
            raise NoSe(f"miembro {e[2]}")
        if k == "llama":
            n = self.nombre(e[1])
            if n in ("GetTexture", "FindTexture"):
                return Imagen(self.val(e[2][0]))
            v = self.val(e)
            if isinstance(v, (int, float)):
                return v
        raise NoSe(f"cosa {k}")

    @staticmethod
    def nombre(f):
        return f[1].split("::")[-1] if f[0] == "id" else f[2] if f[0] == "." else ""

    def lugar(self, e):
        c = self.cosa(e)
        if not isinstance(c, Lugar):
            raise NoSe("no es una variable")
        return c

    def ref(self, e):
        c = self.cosa(e)
        if isinstance(c, Lugar) and len(c.dims) >= 1:
            return c.ref()
        raise NoSe("no es un vector")

    # Numeros
    def val(self, e):
        k = e[0]
        if k == "n":
            return e[1]
        if k in ("id", ".", "[]"):
            c = self.cosa(e)
            if isinstance(c, Lugar):
                return c.leer()
            if isinstance(c, Obj):
                return ["hay"] if c.ambito == DUENO else 1
            if isinstance(c, (Modelo, Imagen)):
                return 1
            return c
        if k == "un":
            if e[1] in "&*":
                return self.val(e[2])
            a = self.val(e[2])
            if isinstance(a, (int, float)):
                return {"-": lambda: -a, "+": lambda: a, "!": lambda: int(not a), "~": lambda: ~int(a)}[e[1]]()
            return a if e[1] == "+" else ["neg", a] if e[1] == "-" else ["no", a] if e[1] == "!" else ["^", a, -1]
        if k == "molde":
            if "*" in e[1]:
                return self.val(e[2])
            a = self.val(e[2])
            ent = e[1][-1] in ENTEROS
            if isinstance(a, (int, float)):
                return int(a) if ent else float(a)
            return ["int" if ent else "f", a]
        if k == "bin":
            return self.binaria(e)
        if k == "?:":
            c = self.val(e[1])
            if isinstance(c, (int, float)):
                return self.val(e[2] if c else e[3])
            return ["?", c, self.val(e[2]), self.val(e[3])]
        if k == "asigna":
            return self.asignar(e)
        if k == "mas":
            p = self.lugar(e[2])
            return ["++", p.leer(), 1 if e[1] == "++" else -1, int(e[3])]
        if k == "coma":
            return ["sec", self.val(e[1]), self.val(e[2])]
        if k == "llama":
            return self.llamar(e)
        raise NoSe(f"expresion {k}")

    def binaria(self, e):
        op = e[1]
        a = self.val(e[2])
        if op in ("&&", "||") and isinstance(a, (int, float)):
            if bool(a) == (op == "||"):
                return int(op == "||")
            b = self.val(e[3])
            return int(bool(b)) if isinstance(b, (int, float)) else b
        b = self.val(e[3])
        if a == TIPO and isinstance(b, int):
            self.vistos.update([b] if op in ("==", "!=") else range(160))
        if isinstance(a, (int, float)) and isinstance(b, (int, float)):
            return operar(op, a, b)
        if op in ("&&", "||") and isinstance(b, (int, float)):
            # Lo de la izquierda se calcula igual si tiene consecuencias.
            return a if bool(b) == (op == "&&") else int(bool(b)) if puro(a) else ["sec", a, int(bool(b))]
        return [op, a, b]

    def asignar(self, e):
        op, destino, valor = e[1], e[2], e[3]
        if destino[0] == "." and destino[2] in ("Target", "Owner"):
            raise NoSe("cambia de dueno")
        c = self.cosa(destino)
        if destino[0] == "." and destino[2] == "Type" and not isinstance(c, Lugar):
            raise NoSe("cambia de tipo")
        if not isinstance(c, Lugar):
            raise NoSe("asigna a algo que no es variable")
        v = self.val(valor)
        return ["=", c.leer(), v if op == "=" else [op[:-1], c.leer(), v]]

    # Llamadas
    def llamar(self, e):
        n, a = self.nombre(e[1]), e[2]
        f = getattr(self, "f_" + n, None)
        if f:
            return f(a)
        if n in MATES and (e[1][0] == "id"):
            v = [self.val(x) for x in a]
            if all(isinstance(x, (int, float)) for x in v) and n in PURAS:
                return PURAS[n](*v)
            return [MATES[n], *v]
        if n in MUDAS:
            return 0
        if e[1][0] == "." and e[1][1] == ["llama", ["id", "TheMapProcess"], []]:
            return self.mapas(n, a)
        return self.dentro(n, e[1], a)

    def mapas(self, n, a):
        """`MapProcess` pregunta a cada mapa registrado hasta que uno responde."""
        r = []
        for q, *_ in FUNCIONES.get(n, []):
            clase = q.rsplit("::", 2)[-2] if "::" in q else ""
            if self.mundo in MAPAS_DE.get(clase, ()):
                v = self.dentro(n, ["id", f"{clase}::{n}"], a)
                if v != 0:
                    r.append(["si", v, [["ret", 1]], []])
        return ["llama", r] if r else 0

    def dentro(self, n, quien, a):
        """Mete en este programa el cuerpo de otra funcion del original."""
        c = FUNCIONES.get(n, [])
        if len(c) > 1:
            clase = quien[1].split("::")[-2] if quien[0] == "id" and "::" in quien[1] else None
            if quien[0] == "." and quien[1][0] == "id":
                clase = INSTANCIAS.get(quien[1][1], clase)
            elif quien[0] == "." and quien[1][0] == "llama" and quien[1][1][0] == "id" and "::" in quien[1][1][1]:
                clase = quien[1][1][1].split("::")[-2]
            con = [x for x in c if clase and (f"{clase}::" in x[0] or en_espacio(clase, x[1]))]
            suyas = [x for x in c if self.archivo and x[1] == self.archivo[-1]]
            c = con or suyas or [x for x in c if "::" not in x[0]]
            c = [x for x in c if len(partes(x[2])) >= len(a)] or c
        if len(c) != 1:
            raise NoSe(f"funcion {n}")
        q, archivo, params, cuerpo = c[0]
        if self.hondo > 12:
            raise NoSe("demasiado hondo")
        nuevo = {"#funcion": 1}
        antes = self.n
        previos = []
        for i, p in enumerate(partes(params)):
            m = re.fullmatch(r"\s*(.*?)([*&\s]+)(\w+)\s*((?:\[\w*\])*)\s*(?:=\s*(.+))?", p, re.S)
            if not m:
                raise NoSe(f"parametro {p}")
            tipo, pun, nombre, dims, defecto = m[1].split()[-1], m[2].strip(), m[3], m[4], m[5]
            arg = a[i] if i < len(a) else None
            if arg is None:
                defecto = defecto or por_defecto(n, i)
                if defecto is None:
                    raise NoSe(f"falta {nombre}")
                if nombre == "iMap":
                    defecto = "gMapManager.WorldActive"
                arg = cpp.Analizador(defecto).expresion()
            if tipo in ("vec3_t", "OBJECT", "BMD", "PARTICLE", "JOINT", "CHARACTER", "DrawLook") or pun or dims:
                try:
                    nuevo[nombre] = self.cosa(arg)
                except NoSe:
                    if tipo in ("BMD",):
                        nuevo[nombre] = Modelo()
                    elif cte(arg) == 0:
                        nuevo[nombre] = 0
                    else:
                        raise
            else:
                v = self.val(arg)
                v = (int(v) if tipo in ENTEROS else float(v)) if isinstance(v, (int, float)) else v
                if isinstance(v, (int, float)) and not re.search(rf"\b{nombre}\s*(?:[-+*/%|&]?=(?!=)|\+\+|--)|(?:\+\+|--)\s*{nombre}\b", cuerpo):
                    nuevo[nombre] = v
                else:
                    l = Lugar(LOCAL, self.n, int(tipo in ENTEROS), [])
                    self.n += 1
                    self.tope = max(self.tope, self.n)
                    nuevo[nombre] = l
                    previos.append(["=", l.leer(), v])
        if (q, cuerpo) not in ARBOLES:
            ARBOLES[q, cuerpo] = cpp.analizar(cuerpo)
        self.ambitos.append(nuevo)
        self.archivo.append(archivo)
        self.hondo += 1
        r = []
        try:
            self.bloque(ARBOLES[q, cuerpo], r)
        finally:
            self.hondo -= 1
            self.archivo.pop()
            self.ambitos.pop()
            self.n = antes
        if not r:
            return 0
        if len(r) == 1 and r[0][0] == "ret":
            return r[0][1]
        return ["llama", previos + r]

    # Vectores
    def f_Vector(self, a):
        return ["vec", *[self.val(x) for x in a[:3]], self.ref(a[3])]

    def f_VectorCopy(self, a):
        return ["cp", self.ref(a[0]), self.ref(a[1])]

    def f_VectorScale(self, a):
        return ["esc", self.ref(a[0]), self.val(a[1]), self.ref(a[2])]

    def f_VectorAdd(self, a):
        return ["sum", self.ref(a[0]), self.ref(a[1]), 1, self.ref(a[2])]

    def f_VectorSubtract(self, a):
        return ["sum", self.ref(a[0]), self.ref(a[1]), -1, self.ref(a[2])]

    def f_VectorAddScaled(self, a):
        return ["sum", self.ref(a[0]), self.ref(a[1]), self.val(a[3]) if len(a) > 3 else 1, self.ref(a[2])]

    def f_VectorSubtractScaled(self, a):
        return ["sum", self.ref(a[0]), self.ref(a[1]), ["neg", self.val(a[3])], self.ref(a[2])]

    def f_VectorMA(self, a):
        return ["sum", self.ref(a[0]), self.ref(a[2]), self.val(a[1]), self.ref(a[3])]

    def f_VectorNormalize(self, a):
        return ["norma", self.ref(a[0])]

    def f_VectorLength(self, a):
        return ["largo", self.ref(a[0])]

    def f_AngleMatrix(self, a):
        return ["mat", self.ref(a[0]), self.ref(a[1])]

    def f_VectorRotate(self, a):
        return ["rot", self.ref(a[0]), self.ref(a[1]), self.ref(a[2])]

    def f_MovePosition(self, a):
        return ["mueve", self.ref(a[0]), self.ref(a[1]), self.ref(a[2])]

    # Las colas de las estelas: lo que se mueve la ultima punta y si deja otra nueva.
    def cola(self, a, siempre, eje):
        return ["cola", self.ref(a[1]), siempre, eje, self.val(a[2]) if eje == 2 and len(a) > 2 else 0]

    def f_FollowTail(self, a):
        return self.cola(a, 0, 2)

    def f_CreateTail(self, a):
        return self.cola(a, 1, 2)

    def eje(self, a):
        v = self.val(a[2])
        if not isinstance(v, int):
            raise NoSe("eje de la cola")
        return 2 if v == 0 else 1

    def f_FollowTailAxis(self, a):
        return self.cola(a[:2], 0, self.eje(a))

    def f_CreateTailAxis(self, a):
        return self.cola(a[:2], 1, self.eje(a))

    # Lo que hace el juego
    def dueno(self, e):
        if e is None or cte(e) == 0:
            return 0
        c = self.cosa(e)
        return (1 if c.ambito == YO else 2) if isinstance(c, Obj) and c.ambito in (YO, DUENO) else 0

    def f_CreateParticle(self, a, siempre=1):
        return ["part", self.val(a[0]), self.ref(a[1]), self.ref(a[2]), self.ref(a[3]), self.val(a[4]) if len(a) > 4 else 0, self.val(a[5]) if len(a) > 5 else 1.0, self.dueno(a[6] if len(a) > 6 else None), siempre]

    def f_CreateParticleFpsChecked(self, a):
        return self.f_CreateParticle(a, int(self.rafaga))

    def f_CreateSprite(self, a):
        return ["sprite", self.val(a[0]), self.ref(a[1]), self.val(a[2]), self.ref(a[3]), self.val(a[5]) if len(a) > 5 else 0.0, self.val(a[6]) if len(a) > 6 else 0]

    def f_AddTerrainLight(self, a):
        if a[4] != ["id", "PrimaryTerrainLight"]:
            return 0
        return ["luz", self.val(a[0]), self.val(a[1]), self.ref(a[2]), self.val(a[3])]

    def f_CreateJoint(self, a):
        return ["junta", self.val(a[0]), self.ref(a[1]), self.ref(a[2]), self.ref(a[3]), self.val(a[4]) if len(a) > 4 else 0, self.dueno(a[5] if len(a) > 5 else None), self.val(a[6]) if len(a) > 6 else 10.0, self.val(a[7]) if len(a) > 7 else -1]

    def f_CreateJointFpsChecked(self, a):
        return ["y", ["fps", 1], self.f_CreateJoint(a)]

    def f_CreateEffect(self, a):
        return ["efecto", self.val(a[0]), self.ref(a[1]), self.ref(a[2]), self.ref(a[3]), self.val(a[4]) if len(a) > 4 else 0, self.dueno(a[5] if len(a) > 5 else None)]

    def f_CreateEffectFpsChecked(self, a):
        return ["y", ["fps", 1], self.f_CreateEffect(a)]

    def f_timeGetTime(self, a):
        return ["int", Lugar(GLOBAL, *GLOBALES["WorldTime"]).leer()]

    f_GetTickCount = f_timeGetTime

    def f_rand_fps_check(self, a):
        return ["fps", self.val(a[0])]

    def f_RequestTerrainHeight(self, a):
        return ["suelo", self.val(a[0]), self.val(a[1])]

    def f_TERRAIN_ATTRIBUTE(self, a):
        return ["atributo", self.val(a[0]), self.val(a[1])]

    def hueso(self, e):
        if e[0] == "[]":
            x = e[1]
            if (x[0] == "llama" and self.nombre(x[1]) in ("bones", "World")) or (x[0] == "." and x[2] == "BoneTransform") or x == ["id", "BoneTransform"]:
                return self.val(e[2])
        raise NoSe("hueso")

    def f_TransformPosition(self, a):
        return ["hueso", self.hueso(a[0]), self.ref(a[1]), self.ref(a[2]), self.quien(a[0])]

    def quien(self, e):
        x = e[1]
        x = x[2][0] if x[0] == "llama" and x[2] else x[1] if x[0] == "." else None
        return 2 if x and isinstance(c := self.cosa(x), Obj) and c.ambito == DUENO else 1

    def f_TransformByObjectBone(self, a):
        q = self.cosa(a[1])
        return ["hueso", self.val(a[2]), self.ref(a[3]) if len(a) > 3 else 0, self.ref(a[0]), 2 if isinstance(q, Obj) and q.ambito == DUENO else 1]

    def f_FindBoneOrRoot(self, a):
        return self.llamado(a[0])

    def f_GetBonePosition(self, a):
        # El modelo de quien lo pide, el nombre del hueso, a veces un desplazamiento, y donde dejarlo.
        q = self.cosa(a[0])
        return ["hueso", self.llamado(a[1]), self.ref(a[2]) if len(a) > 3 else 0, self.ref(a[-1]), 2 if isinstance(q, Obj) and q.ambito == DUENO else 1]

    def llamado(self, e):
        """Un hueso por el nombre que le da `Models.json` o por el suyo."""
        if e[0] != "txt" or '"' not in e[1]:
            raise NoSe("nombre de hueso")
        n = json.loads(e[1].lstrip("L"))
        n = CON_NOMBRE.get(n, n)
        return ["hnom", n] if isinstance(n, str) else n

    def f_g_isCharacterBuff(self, a):
        return 0

    def f_FindMesh(self, a):
        return 0

    def f_HandPosition(self, a):
        raise NoSe("mano")

    def f_FullEffectsEnabled(self, a):
        return 1

    def f_IsUnderwater(self, a):
        return 0

    def f_Sprite(self, a):
        raise NoSe("sprite suelto")

    def f_DrawSprite(self, a):
        v = a[0][2]
        r = ["dib", self.val(v[0]), self.ref(v[1]), self.val(v[2]), self.val(v[3]), self.ref(v[4])]
        return r + [self.val(x) for x in v[5:]] + [0.0, 0.0, 0.0, 1.0, 1.0][len(v) - 5:]

    def f_EnableAlphaTest(self, a):
        return ["mezcla", 2]

    def f_EnableAlphaBlend(self, a):
        return ["mezcla", 4]

    def f_EnableAlphaBlendMinus(self, a):
        return ["mezcla", 5]

    def f_EnableAlphaBlend2(self, a):
        return ["mezcla", 6]

    def f_EnableAlphaBlend3(self, a):
        return ["mezcla", 7]

    def f_DisableAlphaBlend(self, a):
        return ["mezcla", 1]

    def f_RGBA(self, a):
        r, g, b = (int(cte(x)) for x in a[:3])
        return r | g << 8 | b << 16

    def f_RenderBitmapUV(self, a):
        # Todas las que pinta el original sobre el mundo ocupan la pantalla entera.
        return ["velo", self.val(a[0]), *[self.val(x) for x in a[5:9]], self.val(a[9]) if len(a) > 9 else 0xFFFFFF]

    def malla(self, e):
        if e[0] == "llama" and self.nombre(e[1]) in ("FindMesh", "FindMeshOrFirst"):
            return ["mnom", json.loads(e[2][0][1].lstrip("L"))]
        return self.val(e)

    def paso_malla(self, malla, banderas, resto, oculta, textura):
        """`RenderMesh` y `RenderBody`: que malla (-1 todas), como, su opacidad, la que brilla y cuanto, y lo que corre."""
        v = [self.val(x) if i != 1 else self.malla(x) for i, x in enumerate(resto)]
        v += [1.0, -1, 1.0, 0.0, 0.0][len(v):]
        return ["malla", malla, banderas, *v, oculta, textura]

    def f_RenderMesh(self, a):
        return self.paso_malla(self.malla(a[0]), self.val(a[1]), a[2:7], -1, self.val(a[7]) if len(a) > 7 else -1)

    def f_RenderBody(self, a):
        return self.paso_malla(-1, self.val(a[0]), a[1:6], self.val(a[6]) if len(a) > 6 else -1, self.val(a[7]) if len(a) > 7 else -1)

    def f_SendAfterCharacter(self, a):
        return self.dentro("Draw_RenderObject_AfterCharacter", ["id", "Draw_RenderObject_AfterCharacter"], [["id", "o"], ["n", 1], ["n", 0]])

    def f_EffectOf(self, a):
        return 0

    def f_RenderStyleOf(self, a):
        return 0

    def f_LoadBitmap(self, a):
        if a[0][0] == "txt" and isinstance(t := self.val(a[1]), int):
            self.cargadas[t] = json.loads(a[0][1].lstrip("L")).replace("\\", "/")
        return 0

    def f_SetState(self, a):
        for c in a[0][1]:
            if c[0] == "blend":
                return ["mezcla", MEZCLAS.index(c[1][1].split("::")[-1])]
            if c[0] == "texture":
                return 0
        return 0

    # Sentencias
    def bloque(self, lista, r):
        """Traduce una lista de sentencias. Devuelve si el resto ya no se alcanza."""
        self.ambitos.append({})
        antes = self.n
        try:
            return any(self.sentencia(s, r) for s in lista)
        finally:
            self.ambitos.pop()
            self.n = antes if not self.fija else self.n

    fija = False

    def sentencia(self, s, r):
        try:
            return self._sentencia(s, r)
        except NoSe as e:
            FALTAN[str(e)] += 1
            return False
        except (IndexError, TypeError, AttributeError, KeyError) as e:
            FALTAN[f"{type(e).__name__}: {e}"] += 1
            return False

    def expr(self, v, r):
        if isinstance(v, list) and v[0] not in ("v", "hay", "fps"):
            r.append(v)

    def _sentencia(self, s, r):
        k = s[0]
        if k == "nose":
            raise NoSe(s[1])
        if k == "bloque":
            return self.bloque(s[1], r)
        if k == "expr":
            self.expr(self.val(s[1]), r)
        elif k == "decl":
            for v in s[1]:
                self.declarar(*v, r)
        elif k == "si":
            c = self.val(s[1])
            if isinstance(c, (int, float)):
                return self.sentencia(s[2] if c else s[3], r)
            a, b = [], []
            antes, self.rafaga = self.rafaga, self.rafaga or s[1] == ["bin", "!=", [".", ["id", "o"], "HiddenMesh"], ["un", "-", ["n", 2]]]
            fa = self.sentencia(s[2], a)
            self.rafaga = antes
            fb = self.sentencia(s[3], b)
            if a or b:
                r.append(["si", c, a, b])
            elif not puro(c):
                r.append(c)
            return fa and fb
        elif k == "while":
            a = []
            c = self.val(s[1])
            if c != 0:
                self.sentencia(s[2], a)
                r.append(["para", c, [], a])
        elif k == "for":
            self.ambitos.append({})
            self.fija, antes, n = True, self.fija, self.n
            try:
                self._sentencia(s[1], r)
                c = 1 if s[2] is None else self.val(s[2])
                p, a = [], []
                if s[3] is not None:
                    self.expr(self.val(s[3]), p)
                self.fija = antes
                self.sentencia(s[4], a)
                if a:
                    r.append(["para", c, p, a])
            finally:
                self.fija, self.n = antes, n
                self.ambitos.pop()
        elif k == "switch":
            return self.elegir(s, r)
        elif k == "break":
            r.append(["salir"])
            return True
        elif k == "continue":
            r.append(["seguir"])
            return True
        elif k == "return":
            v = 0 if s[1] is None else self.val(s[1])
            r.append(["ret", v])
            return True
        elif k != "case":
            raise NoSe(k)
        return False

    def declarar(self, nombre, puntero, dims, ini, tipo, r):
        t = tipo[-1]
        if "*" in puntero or "&" in puntero:
            if ini is None:
                raise NoSe("puntero suelto")
            if t == "BMD":
                self.ambitos[-1][nombre] = Modelo()
            else:
                self.ambitos[-1][nombre] = self.cosa(ini)
            return
        if t == "auto" and ini is not None and ini[0] != "n":
            try:
                self.ambitos[-1][nombre] = Modelo() if nombre == "b" else self.cosa(ini)
                if not isinstance(self.ambitos[-1][nombre], (int, float)):
                    return
            except NoSe:
                pass
        if t.endswith("DrawLook"):
            # `DrawLook::Of(*o)`: empieza como el objeto.
            campos = {}
            for n, c in (("alpha", "Alpha"), ("blendMesh", "BlendMesh"), ("blendMeshLight", "BlendMeshLight"), ("blendMeshU", "BlendMeshTexCoordU"), ("blendMeshV", "BlendMeshTexCoordV"), ("hiddenMesh", "HiddenMesh")):
                campos[n] = self.local("look." + n, OBJETO[c][1], [])
                r.append(["=", campos[n].leer(), Lugar(YO, *OBJETO[c]).leer()])
            self.ambitos[-1][nombre] = Aspecto(campos)
            return
        if t not in ("float", "double", "vec3_t", "vec34_t", "auto") and t not in ENTEROS:
            return
        dims = [len(ini[1]) if d is None else cte(d) for d in dims] + ([3] if t == "vec3_t" else [3, 4] if t == "vec34_t" else [])
        ent = int(t in ENTEROS)
        if "static" in tipo:
            v = cte(ini) if ini else 0
            self.ambitos[-1][nombre] = Lugar(GLOBAL, *nueva_global(f"{self.archivo[-1:]}{nombre}", ent, dims, v if isinstance(v, (int, float)) else 0))
            return
        if t == "auto":
            v = self.val(ini)
            ent = int(isinstance(v, int) or (isinstance(v, list) and v[0] in ("int", "azar")))
        if "const" in tipo and not dims and ini is not None:
            v = self.val(ini)
            if isinstance(v, (int, float)):
                self.ambitos[-1][nombre] = int(v) if ent else float(v)
                return
        v = self.local(nombre, ent, dims)
        if ini is None:
            return
        if dims:
            plana = []

            def aplana(x):
                for y in x[1]:
                    aplana(y) if y[0] == "lista" else plana.append(y)
            if ini[0] != "lista":
                raise NoSe("matriz sin lista")
            aplana(ini)
            for i in range(math.prod(dims)):
                r.append(["=", ["v", LOCAL, v.base + i, ent], self.val(plana[i]) if i < len(plana) else 0])
        else:
            r.append(["=", v.leer(), self.val(ini)])

    def elegir(self, s, r):
        c = self.val(s[1])
        cuerpo = s[2][1]
        # Las etiquetas y desde donde se ejecuta cada una.
        if isinstance(c, (int, float)):
            marcas = {}
            for i, x in enumerate(cuerpo):
                if x[0] == "case":
                    v = None if x[1] is None else self.val(x[1])
                    marcas.setdefault(v, i)
            i = marcas.get(int(c), marcas.get(None))
            if i is None:
                return False
            a = []
            self.ambitos.append({})
            fin = any(self.sentencia(x, a) for x in cuerpo[i:])
            self.ambitos.pop()
            if a and a[-1] == ["salir"]:
                a.pop()
                fin = False
            if tiene_salida(a):
                r.append(["una", a])
                return False
            r.extend(a)
            return fin and bool(a) and a[-1][0] in ("ret", "seguir")
        casos, a, pos = [], [], []
        self.ambitos.append({})
        for x in cuerpo:
            if x[0] == "case":
                casos.append([None if x[1] is None else self.val(x[1]), len(a)])
                if c == TIPO and x[1]:
                    self.vistos.add(casos[-1][0])
            else:
                self.sentencia(x, a)
        self.ambitos.pop()
        if a:
            r.append(["segun", c, casos, a])
        return False


def tiene_salida(a):
    """Si hay un `break` que sale de este bloque y no de un bucle de dentro."""
    return any(x == ["salir"] or (x[0] == "si" and (tiene_salida(x[2]) or tiene_salida(x[3]))) for x in a if isinstance(x, list))


_espacios = {}


def en_espacio(clase, archivo):
    if (clase, archivo) not in _espacios:
        _espacios[clase, archivo] = bool(re.search(rf"\bnamespace\s+(?:\w+::)*{clase}\b", TEXTOS[archivo]))
    return _espacios[clase, archivo]


def partes(s):
    r, n, a = [], 0, ""
    for c in s:
        n += (c in "([{<") - (c in ")]}>")
        if c == "," and n == 0:
            r.append(a)
            a = ""
        else:
            a += c
    return [x for x in [*r, a] if x.strip() and x.strip() != "void"]


_defectos = {}


def por_defecto(n, i):
    """El valor por defecto de un parametro, que esta en la declaracion."""
    if n not in _defectos:
        _defectos[n] = [partes(m[1]) for s in TEXTOS.values() for m in re.finditer(rf"\b{n}\s*\(([^;{{}}]*?)\)\s*(?:const\s*)?;", s) if "=" in m[1]]
    for p in _defectos[n]:
        if i < len(p) and "=" in p[i]:
            return p[i].split("=", 1)[1].strip()
    return None


MATES = {"sinf": "sin", "sin": "sin", "cosf": "cos", "cos": "cos", "powf": "pow", "pow": "pow", "sqrtf": "raiz", "sqrt": "raiz", "fabs": "abs", "fabsf": "abs", "absf": "abs", "abs": "abs", "min": "min", "max": "max", "fmodf": "mod",
         "fmod": "mod", "atan2f": "atan2", "atan2": "atan2", "Rand": "azar", "rand": "azar", "RangeFloat": "entre", "RangeInt": "entrei", "Unit": "unidad", "hypot": "hipo", "CreateAngle2D": "giro2d", "clamp": "clamp", "floorf": "suelo1"}
PURAS = {"sinf": math.sin, "sin": math.sin, "cosf": math.cos, "cos": math.cos, "powf": lambda a, b: float(a) ** b, "pow": lambda a, b: float(a) ** b, "sqrtf": math.sqrt, "sqrt": math.sqrt, "fabs": abs, "absf": abs, "abs": abs, "min": min, "max": max}
MEZCLAS = ["Unchanged", "Off", "AlphaTest", "AlphaTestKeepDepthMask", "Glow", "Subtract", "Blend2", "Blend3"]
INSTANCIAS = {"gMapManager": "CMapManager", "g_Raklion": "CGM_Raklion", "g_SantaTown": "CGMSantaTown", "g_PKField": "CGM_PK_Field", "g_DoppelGanger1": "CGMDoppelGanger1", "g_DoppelGanger2": "CGMDoppelGanger2",
              "g_EmpireGuardian1": "GMEmpireGuardian1", "g_EmpireGuardian2": "GMEmpireGuardian2", "g_EmpireGuardian3": "GMEmpireGuardian3", "g_EmpireGuardian4": "GMEmpireGuardian4",
              "g_UnitedMarketPlace": "GMUnitedMarketPlace", "g_CursedTemple": "CursedTemple"}
# En que mapas pregunta `MapProcess` a cada clase.
MAPAS_DE = {}
for _s in TEXTOS.values():
    for _m in re.finditer(r"AddMapIndex\((\w+)\)", _s):
        _c = [m[1] for m in re.finditer(r"(\w+)::Make\(", _s[:_m.start()])]
        if _c:
            MAPAS_DE.setdefault(_c[-1], set()).add(CTES[_m[1]])


def arbol(n, clase=None):
    q = [x for x in FUNCIONES[n] if clase is None or clase in x[0]][0]
    if (q[0], q[3]) not in ARBOLES:
        ARBOLES[q[0], q[3]] = cpp.analizar(q[3])
    return ARBOLES[q[0], q[3]], q[1]


def buscar(a, f):
    if isinstance(a, list):
        if a and f(a):
            return a
        for x in a:
            if y := buscar(x, f):
                return y
    return None


PROGRAMAS, NUMERO = [], {}


def guardar(r, tope):
    """Cada programa una sola vez."""
    if not r:
        return None
    k = json.dumps([tope, r])
    if k not in NUMERO:
        NUMERO[k] = len(PROGRAMAS)
        PROGRAMAS.append([tope, r])
    return NUMERO[k]


def particulas():
    crear, archivo = arbol("CreateParticle")
    dentro = buscar(crear, lambda a: a[0] == "si" and a[1] == ["un", "!", [".", ["id", "o"], "Live"]])[2]
    mover = buscar(arbol("MoveParticles")[0], lambda a: a[0] == "si" and buscar(a[1], lambda b: b == [".", ["id", "o"], "Live"]) and buscar(a[2], lambda b: b[0] == "switch"))[2]
    pintar = arbol("DescribeParticle")[0]
    tipos = set()
    for s in (buscar(dentro, lambda a: a[0] == "switch"), buscar(mover, lambda a: a[0] == "switch"), buscar(pintar, lambda a: a[0] == "switch")):
        tipos |= {v for x in s[2][1] if x[0] == "case" and x[1] and (v := cte(x[1])) is not None}
    r = {}
    for t in sorted(tipos):
        ps = []
        for cuerpo, que in ((dentro, 0), (mover, 1), (pintar, 2)):
            T = Traductor(tipo=t, capa="PARTICLE", mundo=Lugar(GLOBAL, *nueva_global("Mundo", 1, [])).leer())
            T.archivo.append(archivo)
            yo = Obj(YO, "PARTICLE")
            T.sabidas |= {"o": yo, "particle": yo, "Owner": Obj(DUENO, "OBJECT"), "Type": t}
            if que == 0:
                for n, e, d in (("Position", 0, [3]), ("Angle", 0, [3]), ("Light", 0, [3]), ("SubType", 1, []), ("Scale", 0, []), ("i", 1, [])):
                    T.local(n, e, d)
            elif que == 2:
                for n, e in (("i", 1), ("Width", 0), ("Height", 0)):
                    T.local(n, e, [])
            a = []
            T.sentencia(cuerpo if cuerpo[0] == "bloque" else ["bloque", cuerpo], a)
            ps.append(guardar(a, T.tope))
        r[t] = ps
    return r


CON_NOMBRE = {n: h for m in json.loads((DATOS / "Monsters/Models.json").read_text(encoding="utf-8-sig"))["models"] for n, h in m.get("namedBones", {}).items()}

def estelas():
    """{tipo: [crear, mover]} de las estelas y los rayos."""
    crear, archivo = arbol("CreateJoint")
    dentro = buscar(crear, lambda a: a[0] == "si" and a[1] == ["un", "!", [".", ["id", "o"], "Live"]])[2]
    mover = [x for x in FUNCIONES["MoveJoint"] if x[0] == "MoveJoint"][0]
    mover = cpp.analizar(mover[3])
    tipos = set()
    for arb in (dentro, mover):
        def mira(a):
            if isinstance(a, list):
                if a and a[0] == "switch":
                    tipos.update(v for x in (a[2][1] if a[2][0] == "bloque" else []) if x[0] == "case" and x[1] and re.search(r"'(BITMAP|MODEL)_", str(x[1])) and (v := cte(x[1])) is not None)
                for x in a:
                    mira(x)
        mira(arb)
    r = {}
    for t in sorted(tipos):
        ps = []
        for cuerpo, que in ((dentro, 0), (mover, 1)):
            T = Traductor(tipo=t, capa="JOINT", mundo=Lugar(GLOBAL, *GLOBALES["Mundo"]).leer())
            T.archivo.append(archivo)
            yo = Obj(YO, "JOINT")
            T.sabidas |= {"o": yo, "Target": Obj(DUENO, "OBJECT"), "Type": t, "vPriorColor": 0, "SkillIndex": 0, "SkillSerialNum": 0, "sTargetindex": -1, "iChaIndex": -1}
            if que == 0:
                for n, e, d in (("Position", 0, [3]), ("TargetPosition", 0, [3]), ("Angle", 0, [3]), ("SubType", 1, []), ("Scale", 0, []), ("PKKey", 1, []), ("i", 1, [])):
                    T.local(n, e, d)
            else:
                T.local("iIndex", 1, [])
            a = []
            T.sentencia(["bloque", cuerpo[1] if cuerpo[0] == "bloque" else cuerpo], a)
            ps.append(guardar(a, T.tope))
        r[t] = ps
    return r


# Lo que hace `MoveLeaves` con cada hoja: crearla o moverla, y `RenderLeaves` al pintarla.
CLIMA = {
    "crear": """Vector(1.f, 1.f, 1.f, o->Light); if (CreateDevilSquareRain(o, i)) return 1; if (CreateChaosCastleRain(o, i)) return 1; if (CreateLorenciaLeaf(o)) return 1; if (CreateHeavenRain(o, i)) return 1;
        if (CreateDeviasSnow(o)) return 1; if (CreateAtlanseLeaf(o)) return 1; if (battleCastle::CreateFireSnuff(o)) return 1; if (M31HuntingGround::CreateMist(o)) return 1; if (M33Aida::CreateMist(o)) return 1;
        if (weather == 2) { if (M34CryWolf1st::CreateMist(o)) return 1; } if (SEASON3A::CGM3rdChangeUp::CreateFireSnuff(o)) return 1; if (CGM_Raklion::CreateSnow(o)) return 1; if (CGMSantaTown::CreateSnow(o)) return 1;
        if (CGM_PK_Field::CreateFireSpark(o)) return 1; if (CGMDoppelGanger2::CreateFireSpark(o)) return 1; if (GMEmpireGuardian1::CreateRain(o)) return 1; if (GMEmpireGuardian2::CreateRain(o)) return 1;
        if (GMEmpireGuardian3::CreateRain(o)) return 1; if (GMUnitedMarketPlace::CreateRain(o)) return 1; return 0;""",
    "mover": "if (MoveDevilSquareRain(o)) return; if (MoveChaosCastleRain(o)) return; if (MoveHeavenRain(o)) return; if (GMUnitedMarketPlace::MoveRain(o)) return; MoveEtcLeaf(o);",
}


def clima(mundo):
    r = []
    for que, texto in CLIMA.items():
        T = Traductor(capa="PARTICLE", mundo=mundo)
        T.archivo.append("Render/Effects/ZzzEffectFireLeave.cpp")
        T.sabidas["o"] = Obj(YO, "PARTICLE")
        T.local("i", 1, [])
        a = []
        T.bloque(cpp.analizar(texto), a)
        # La hoja que nace en un mapa sin clima no recibe ni textura.
        if que == "crear" and not util(a) and f'["v", {YO}, {PARTICULA["Type"][0]}, 1]' not in json.dumps(a):
            return None
        r.append(guardar(a, T.tope))
    return r


def velo(mundo):
    """Lo que `RenderOutSides` pinta delante de todo, y las texturas que este mapa cambia."""
    r = []
    for n in ("RenderOutSides", "LoadMapModels"):
        cuerpo, archivo = arbol(n)
        T = Traductor(mundo=mundo)
        T.archivo.append(archivo)
        a = []
        T.bloque(cuerpo, a)
        r.append(guardar(a, T.tope) if n == "RenderOutSides" and util(a) else T.cargadas if n == "LoadMapModels" else None)
    return r


def dibujos(mundo, tipos):
    """Como se dibuja cada objeto que no se dibuja sin mas."""
    def uno(t):
        T = Traductor(tipo=t, mundo=mundo)
        T.archivo.append("Engine/Object/ZzzObject.cpp")
        T.sabidas |= {"o": Obj(YO, "OBJECT"), "b": Modelo(), "Translate": 1, "Select": 0, "cloakedOutline": 0, "ghost": 0, "EditFlag": 0}
        a = []
        T.bloque(DIBUJAR, a)
        while a and a[-1][0] == "ret":
            a.pop()
        return a, T
    normal = json.dumps(uno(159)[0])
    vistos = {x for x in uno(TIPO)[1].vistos if isinstance(x, int) and 0 <= x < tipos}
    return {t: guardar(a, T.tope) for t in sorted(vistos) for a, T in [uno(t)] if json.dumps(a) != normal and '"malla"' in json.dumps(a)}, guardar(uno(159)[0], 40)


def objetos(mundo, tipos):
    r, vistos = {}, set()
    # Primero, de que tipos se ocupa este mapa.
    for n in ("MoveObject", "UpdateObjectVisual"):
        T = Traductor(tipo=TIPO, mundo=mundo)
        T.archivo.append("Engine/Object/ZzzObject.cpp")
        T.sabidas["o"] = Obj(YO, "OBJECT")
        T.bloque(LIBRE_MOVER if n == "MoveObject" else arbol(n)[0], [])
        vistos |= T.vistos
    for t in sorted(x for x in vistos if isinstance(x, int) and 0 <= x < tipos):
        par = []
        for n in ("MoveObject", "UpdateObjectVisual"):
            cuerpo, archivo = arbol(n, None) if n != "MoveObject" else (LIBRE_MOVER, "Engine/Object/ZzzObject.cpp")
            T = Traductor(tipo=t, mundo=mundo)
            T.archivo.append(archivo)
            T.sabidas["o"] = Obj(YO, "OBJECT")
            a = []
            T.bloque(cuerpo, a)
            while a and a[-1][0] == "ret":
                a.pop()
            par.append((a, T.tope))
        (mover, tm), (ver, tv) = par
        T = Traductor(mundo=mundo)
        T.archivo.append("Engine/Object/ZzzObject.cpp")
        T.sabidas |= {"o": Obj(YO, "OBJECT"), "Type": t}
        T.tipo = t
        for n, d in (("Position", [3]), ("Angle", [3]), ("Scale", [])):
            T.local(n, 0, d)
        crear = []
        T.bloque(CREAR, crear)
        if util(mover) or util(ver) or viste(mover) or viste(crear):
            r[t] = [guardar(mover, tm), guardar(ver, tv) if util(ver) else None, guardar(crear, T.tope)]
    return r


# Lo que `UpdateDrawnCharacterEffects` y `MoveCharactersClient` hacen con un monstruo, sin lo que es solo de jugadores.
DE_MONSTRUO = """MoveCharacterVisual(c, o); UpdateMonsterBodyEffects(c, o, b); UpdateCharacterBodyEffects(c, o); UpdateEventCharacterEffects(o); UpdateRenderObjectEffects(o); UpdateTypeAndMapMonsterEffects(c, o, b);"""


def monstruos():
    """{numero: {mapa: programa}}; el mapa 255 vale para los demas."""
    cuerpo = cpp.analizar(DE_MONSTRUO)
    r = {}
    for m in json.loads((DATOS / "Monsters/Monsters.json").read_text(encoding="utf-8-sig"))["monsters"]:
        if m.get("model") in (None, "player"):
            continue
        modelo = CTES.get(m["model"])
        if modelo is None:
            continue
        sub = m.get("subType", 0)
        for n in m["numbers"]:
            for w in [*n.get("maps", []), 255]:
                T = Traductor(tipo=CTES["MODEL_MONSTER01"] + modelo, mundo=w)
                T.archivo.append("Engine/Object/ZzzCharacter.cpp")
                T.sabidas |= {"o": Obj(YO, "OBJECT"), "c": Obj(YO, "CHARACTER"), "b": Modelo()}
                T.personaje = PERSONAJE | {"MonsterIndex": n["number"], "Level": m.get("lookLevel", 0), "SubType": sub if isinstance(sub, int) else CTES.get(sub, 0), "Kind": CTES["KIND_NPC" if m["kind"] == "npc" else "KIND_MONSTER"]}
                a = []
                T.bloque(cuerpo, a)
                if util(a):
                    r.setdefault(n["number"], {})[w] = guardar(a, T.tope)
    return r


def texturas():
    r = {}
    for s in TEXTOS.values():
        for m in re.finditer(r'LoadBitmap\(\s*L"([^"%]+)"\s*,\s*(BITMAP_\w+(?:\s*\+\s*\d+)?)', s):
            t = cte(cpp.Analizador(m[2]).expresion())
            if t is not None:
                r.setdefault(t, m[1].replace("\\\\", "/").replace("\\", "/"))
    # Las del mapa: `*` es su carpeta.
    for n, mas, a in (("BITMAP_LEAF1", 0, "World*/leaf01.tga"), ("BITMAP_LEAF2", 0, "World*/leaf02.jpg"), ("BITMAP_RAIN", 0, "World1/rain01.tga"), ("BITMAP_RAIN_CIRCLE", 0, "World1/rain02.tga"), ("BITMAP_RAIN_CIRCLE", 1, "World10/rain03.tga")):
        r[CTES[n] + mas] = a
    return r


LIBRE_MOVER = None
DIBUJAR = cpp.analizar([x for x in FUNCIONES["Draw_RenderObject"] if x[0] == "Draw_RenderObject"][0][3] + " RenderObjectVisual(o);")
CREAR = cpp.analizar([x for x in FUNCIONES["CreateObject"] if x[0] == "CreateObject"][0][3])
if __name__ == "__main__":
    LIBRE_MOVER = cpp.analizar([x for x in FUNCIONES["MoveObject"] if x[0] == "MoveObject"][0][3])
    p = particulas()
    print("particulas", len(p), "programas", len(PROGRAMAS), file=sys.stderr)
    mapas, climas, velos, propias, mallas = {}, {}, {}, {}, {}
    tabla = json.loads((DATOS / "Maps/Maps.json").read_text(encoding="utf-8"))["maps"]
    for m in tabla:
        for w in m["maps"]:
            if w == 32:
                continue
            o = objetos(w, int(m.get("objectTypes", 160)))
            if o:
                mapas[w] = o
            d, _ = dibujos(w, int(m.get("objectTypes", 160)))
            if d:
                mallas[w] = d
            c = clima(w)
            if c:
                climas[w] = c
            v, suyas = velo(w)
            if v is not None:
                velos[w] = v
            if suyas:
                propias[w] = suyas
    print("dibujos", {k: len(v) for k, v in mallas.items()}, file=sys.stderr)
    print("mapas", len(mapas), "climas", sorted(climas), "velos", sorted(velos), "programas", len(PROGRAMAS), file=sys.stderr)
    colas = estelas()
    print("estelas", len(colas), "programas", len(PROGRAMAS), file=sys.stderr)
    bichos = monstruos()
    print("monstruos", len(bichos), "programas", len(PROGRAMAS), file=sys.stderr)
    usadas = {t: a for t, a in texturas().items()}
    tipos = {n: CTES[t] + mas for n, t, mas in (("rayo", "BITMAP_JOINT_THUNDER", 0), ("rayo_alto", "BITMAP_JOINT_THUNDER", 1), ("fuerza", "BITMAP_JOINT_FORCE", 0), ("llamarada", "BITMAP_FLARE_FORCE", 0), ("gota", "BITMAP_RAIN", 0), ("chispa", "BITMAP_FIRE_SNUFF", 0), ("cinta", "MODEL_SPEARSKILL", 0), ("energia", "BITMAP_JOINT_ENERGY", 0), ("resplandor", "BITMAP_LIGHT", 0), ("cifras", "BITMAP_FONT", 1))}
    salida = {"tipos": tipos, "campos": {"particula": {k: v[0] for k, v in PARTICULA.items()}, "objeto": {k: v[0] for k, v in OBJETO.items()}, "estela": {k: v[0] for k, v in ESTELA.items()}}, "tamano": {"particula": max(v[0] + math.prod(v[2]) for v in PARTICULA.values()), "objeto": max(v[0] + math.prod(v[2]) for v in OBJETO.values()), "estela": max(v[0] + math.prod(v[2]) for v in ESTELA.values())},
              "globales": {k: v[0] for k, v in GLOBALES.items() if "'" not in k}, "iniciales": INICIALES, "texturas": usadas, "particulas": p, "mapas": mapas, "clima": climas, "velos": velos, "propias": propias, "dibujos": mallas, "monstruos": bichos, "estelas": colas, "programas": PROGRAMAS}
    SALIDA.write_text(json.dumps(salida, separators=(",", ":")), encoding="utf-8")
    print(SALIDA, SALIDA.stat().st_size, file=sys.stderr)
    for k, n in FALTAN.most_common(70):
        print(n, k, file=sys.stderr)
