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
# Lo que `EffectRegistry` decide por su tipo se sustituye por una marca, y `efectos` pone ahi lo de cada uno.
_m = "Render/Effects/ZzzEffect.cpp"
TEXTOS[_m], _n = re.subn(r"if \(const Render::Effects::EffectDescriptor\* desc = Render::Effects::Lookup\(Type\).*?\n            \}\n", "MARCA();\n", TEXTOS[_m], count=1, flags=re.S)
TEXTOS[_m], _k = re.subn(r"if \(const Render::Effects::EffectDescriptor\* desc = Render::Effects::Lookup\(o->Type\).*?\n    \}\n    else\n", "MARCA();\n", TEXTOS[_m], count=1, flags=re.S)
assert _n == _k == 1, "ha cambiado el registro de efectos"
# Un `for` sobre una lista que se elige al vuelo: el abanico del triple disparo.
_m = "Render/Effects/ZzzEffectMagicSkill.cpp"
TEXTOS[_m], _n = re.subn(r"for \(const float turn : [^{]*\{", "const int cuatro = HoldsFourArrowBow(c) || mastery; for (int i = 0; i < 3 + cuatro; i++) { float turn = cuatro ? (i == 0 ? 5.f : i == 1 ? 15.f : i == 2 ? -5.f : -15.f) : (i == 0 ? 0.f : i == 1 ? 15.f : -15.f);", TEXTOS[_m], count=1)
assert _n == 1, "ha cambiado el triple disparo"
# Las luces de los males que bajan el ataque o la defensa: un `optional` y un `for` sobre los dos.
_m = "Render/Effects/StatDownDebuffLights.cpp"
for _a, _b in (("const auto lights = LightsOf(debuff);", "const int sub = debuff == eDeBuff_AttackDown ? 1 : 2;"), ("!lights || ", ""), ("if (!lights)\n        return;", ""), ("lights->subType", "sub"),
               ("VectorCopy(lights->color, color);", "if (sub == 1) { Vector(1.4f, 0.2f, 0.2f, color); } else { Vector(0.25f, 1.0f, 0.7f, color); }"),
               ("for (const eBuffState debuff : {eDeBuff_AttackDown, eDeBuff_DefenseDown})", "for (int debuff = eDeBuff_AttackDown; debuff <= eDeBuff_DefenseDown; debuff++)")):
    assert _a in TEXTOS[_m], "han cambiado las luces de los males"
    TEXTOS[_m] = TEXTOS[_m].replace(_a, _b)
# Las invocaciones del libro toman su lugar del mensaje, y cada una late a su aire segun quien la lleva.
for _m, _a, _b in (("Network/Server/WSclient.cpp", "CastSummonSkill(MagicNumber, sc, so, Data->PositionX, Data->PositionY)", "CastSummonSkill(MagicNumber, sc, so, sc->SkillX, sc->SkillY)"),
                   ("GameLogic/Skills/SummonSystem.cpp", "    auto iter = m_EquipEffectRandom.find(pCharacter->Key);", "    byRandom = pCharacter->Turno;\n    #if 0"),
                   ("GameLogic/Skills/SummonSystem.cpp", "        byRandom = iter->second;\n    }", "#endif")):
    assert _a in TEXTOS[_m], "ha cambiado el libro de la invocadora"
    TEXTOS[_m] = TEXTOS[_m].replace(_a, _b)
TEXTOS[_m] = re.sub(r"#if 0.*?#endif", "", TEXTOS[_m], flags=re.S)
TEXTOS = {n: s.replace("[[nodiscard]] ", "") for n, s in TEXTOS.items()}
FUNCIONES = cpp.indice(TEXTOS)
ARBOLES = {}

# Ambitos de las variables: las del programa, las de quien lo ejecuta, las de su dueno, las del heroe y las globales.
LOCAL, YO, DUENO, HEROE, GLOBAL, QUIEN, BLANCO = range(7)
ENTEROS = {"int", "bool", "BYTE", "WORD", "DWORD", "BOOL", "short", "long", "char", "unsigned", "wchar_t", "uint32_t", "std::uint32_t", "int32_t", "std::int32_t", "std::uint8_t", "std::uint16_t", "eBuffState", "ActionSkillType", "CastStyle", "CastLayer"}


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
def leer_defines():
    for f in CODIGO.rglob("*.h"):
        _leer_defines(f.read_text(encoding="utf-8", errors="replace"))


def _leer_defines(texto):
    for m in re.finditer(r"^[ \t]*#define[ \t]+(\w+)[ \t]+([^\n\\/]+?)[ \t]*(?://.*|/\*.*)?$", texto, re.M):
        try:
            v = cte(cpp.Analizador(m[2]).expresion())
            if v is not None:
                CTES.setdefault(m[1], v)
        except NoSe:
            pass


# Unos dependen de otros: los grupos de objetos, de una constante, y los modelos, de los grupos.
for _ in range(2):
    leer_defines()
    leer_constantes()
CTES["SceneFlag"] = CTES.get("MAIN_SCENE", 5)


# --- Campos de las estructuras ----------------------------------------------------------------------------------------
def campos(cuerpo):
    r, n = {}, 0
    for m in re.finditer(r"^\s*(?:unsigned\s+|short\s+(?=int))?(\w+)\s+(\w+)((?:\[\w+\])*)\s*;", cuerpo, re.M):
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
_s = TEXTOS["Engine/Object/w_CharacterInfo.h"]
PERSONA = campos(_s[_s.index("\nclass CHARACTER\n"):])
# Los que no son numeros sueltos, y dos que solo sabe el juego: si quien lo lanza es el heroe y si se lo lanza a si mismo.
for _n, _d in (("MonsterIndex", []), ("Class", []), ("EsHeroe", []), ("ASiMismo", []), ("Herido", []), ("DosManos", []), ("Arco", []), ("Ballesta", []), ("HelperType", []), ("WingType", []), ("WeaponType", [2]), ("WeaponLinkBone", [2]), ("WeaponLevel", [2]), ("PrendaType", [7]), ("PrendaLevel", [7]), ("Completo", []), ("Mano", []), ("EquipmentLevelSet", []), ("ColorConjunto", [3]), ("Turno", [])):
    PERSONA[_n] = (max(v[0] + math.prod(v[2]) for v in PERSONA.values()), 1, _d)
CAPAS = {"PARTICLE": PARTICULA, "OBJECT": OBJETO, "JOINT": ESTELA, "CHARACTER": PERSONA}

SUELTAS = {}
GLOBALES = {}
INICIALES = []
FALTAN = collections.Counter()
MUDAS = {"PlayBuffer", "StopBuffer", "SetAction", "Alpha", "PlayAnimation", "PlayMonsterSound", "PlayMonsterMoment", "VectorNormalizeNada", "CheckSkull", "Note", "AddWaterWave", "ScopedSoundPlace", "OnObjectDrawn",
         "SetPlayerStop", "UnRegisterBuff", "PostMoveProcess_Active", "RenderBodyShadow", "BeginRender", "EndRender", "RenderMeshAlternative", "RenderMeshTranslate", "StopMusic", "PlayMp3", "StopMp3", "Play"}


def nueva_global(nombre, entero, dims, inicial=0):
    if nombre not in GLOBALES:
        GLOBALES[nombre] = (len(INICIALES), entero, dims)
        INICIALES.extend([float(inicial or 0)] * math.prod(dims))
    return GLOBALES[nombre]


for _n, _e, _d in (("WorldTime", 0, []), ("FPS_ANIMATION_FACTOR", 0, []), ("HeroTile", 1, []), ("weather", 1, []), ("Camara", 0, [3]), ("Time_Effect", 0, []), ("BodyLight", 0, [3]), ("StreamMesh", 1, []), ("s_layTails", 1, []), ("LightEnable", 1, []), ("Otra", 1, []), ("EarthQuake", 0, []), ("HeroAttackSpeed", 0, []), ("HeroMagicSpeed", 0, []), ("PlaySpeed", 0, [CTES["MAX_PLAYER_ACTION"]])):
    nueva_global(_n, _e, _d)
# Si en este fotograma toca uno de los de antes, que iban a 25 por segundo.
nueva_global("Tic", 1, [], 1)
# Lo que no cambia de un fotograma a otro sin mas: lo que se crea segun esto se crea en todos.
ESTABLES = {(a, campos[n][0]) for a, campos in ((1, OBJETO), (2, OBJETO), (1, ESTELA), (1, PARTICULA)) for n in ("Type", "SubType", "CurrentAction", "Kind", "Live", "Visible", "Level") if n in campos}


def estable(x):
    if not isinstance(x, list):
        return True
    if x[0] == "v":
        return (x[1], x[2]) in ESTABLES or x[1] == QUIEN and any(PERSONA[n][0] <= x[2] < PERSONA[n][0] + math.prod(PERSONA[n][2]) for n in ("Class", "SafeZone", "MonsterIndex", "WeaponType", "HelperType", "WingType", "Completo", "EquipmentLevelSet", "PK", "Level")) or x[1] == GLOBAL and x[2] in (GLOBALES["Mundo"][0] if "Mundo" in GLOBALES else -1, GLOBALES["weather"][0])
    return x[0] in ("==", "!=", "<", ">", "<=", ">=", "&&", "||", "no", "+", "-", "*", "&", "int", "f", "estado", "hay", "tipo", "neg") and all(estable(y) for y in x[1:])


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
    """De quien es: 1 de uno mismo, 2 de su dueno y 4 de a quien apunta."""

    def __init__(self, de=1):
        self.de = de


class Aspecto:
    """`DrawLook`: como se dibuja un objeto esta vez."""

    def __init__(self, campos):
        self.campos = campos


class Armas:
    def __init__(self, cual=None, tipo=None):
        self.cual, self.tipo = cual, tipo


class HuesosPrenda:
    """Los huesos de un arma o de unas alas, que aqui hacen de dueno de quien las lleva."""


class Prenda:
    def __init__(self, cual):
        self.cual = cual


class Ropa:
    """`BodyPart`: lo que lleva puesto un jugador, y una de las prendas."""
    def __init__(self, cual=None):
        self.cual = cual


class Acciones:
    """`Actions` de un modelo, y una de ellas."""
    def __init__(self, cual=None):
        self.cual = cual


class Atributos:
    """`CharacterAttribute`: lo que se sabe del heroe."""


class Atributo:
    """`ItemAttribute`: solo se pregunta si el arma ocupa las dos manos."""


class Gente:
    """`CharactersClient`: aqui solo se busca a quien recibe la habilidad."""


FAMILIAS = collections.defaultdict(set)
for _b in json.loads((DATOS / "Buffs/Buffs.json").read_text(encoding="utf-8-sig"))["buffs"]:
    FAMILIAS[_b.get("family")].add(_b["number"])
# De un personaje que no es jugador solo se sabe esto de antemano; lo demas que tenga no se usa aqui.
PERSONAJE = {"Dead": 0, "SafeZone": 0, "Class": 0, "ExtendState": 0, "GuildTeam": 0, "MonsterSkill": -1, "armas": (33, 42)}


class Imagen:
    def __init__(self, tex):
        self.tex = tex


# El tipo de un objeto mientras se busca de cuales se ocupa un mapa.
TIPO = ["tipo"]
VISIBLES = {"mancha", "part", "sprite", "luz", "junta", "efecto", "dib", "velo"}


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
        # Si lo ejecuta un efecto con modelo propio.
        self.efecto = False
        # Si lo ejecuta un personaje al lanzar una habilidad: su dueno es quien la recibe.
        self.golpe = False
        # Si puede mirar como estaban sus huesos en otro fotograma: las estelas de las armas.
        self.poses = False
        # Cuantas condiciones pasajeras rodean lo que se traduce; empieza en cero lo que se ejecuta en cada fotograma.
        self.dudas = 1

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
        if corto == "REFERENCE_FRAME_STEP":
            # Uno en cada fotograma de los de antes, y nada entre ellos.
            return ["fps", 1]
        if corto in GLOBALES:
            return Lugar(GLOBAL, *GLOBALES[corto])
        c = cte(["id", nombre])
        if c is not None:
            return c
        if corto == "b" or corto == "Models":
            return Modelo()
        if self.golpe and corto == "CharacterAttribute":
            return Atributos()
        if self.golpe and corto == "ItemAttribute":
            return Atributo()
        if (self.golpe or self.efecto or self.capa == "JOINT") and corto == "CharactersClient":
            return Gente()
        if self.golpe and corto in PERSONA:
            return Lugar(QUIEN, *PERSONA[corto])
        # Un vector constante del archivo.
        for archivo in reversed(self.archivo):
            if m := re.search(rf"\bvec3_t\s+{re.escape(corto)}\s*=\s*\{{([^{{}}]*)\}}\s*;", TEXTOS[archivo]) if re.match(r"k[A-Z]|[vg]_", corto) else None:
                v = [cte(cpp.Analizador(x).expresion()) for x in m[1].split(",") if x.strip()]
                if corto not in GLOBALES:
                    g = nueva_global(corto, 0, [3])
                    INICIALES[g[0]:g[0] + 3] = [float(x) for x in v]
                return Lugar(GLOBAL, *GLOBALES[corto])
        # Una lista de numeros del archivo.
        # O de la cabecera de un espacio de nombres: `StatDownDebuffLights::DefenseDownColor`.
        espacio = next((f for f in TEXTOS if f.endswith(f"/{nombre.split('::')[-2]}.h")), None) if "::" in nombre else None
        for archivo in [*([espacio] if espacio else []), *reversed(self.archivo)]:
            if (archivo, corto, 1) not in SUELTAS:
                SUELTAS[archivo, corto, 1] = re.search(r"^[ \t]*(?:inline\s+)?(?:static\s+)?(?:constexpr\s+|const\s+)?(float|int|char|BYTE|wchar_t|unsigned char|short)\s+" + re.escape(corto) + r"\s*\[[^\]]*\]\s*=\s*\{([^{}]*)\}\s*;", TEXTOS[archivo], re.M)
            if m := SUELTAS[archivo, corto, 1]:
                v = [cte(cpp.Analizador(x).expresion()) for x in m[2].split(",") if x.strip()]
                if corto not in GLOBALES:
                    g = nueva_global(corto, int(m[1] != "float"), [len(v)])
                    INICIALES[g[0]:g[0] + len(v)] = [float(x) for x in v]
                return Lugar(GLOBAL, *GLOBALES[corto])
        # Lo que guarda la clase de un mapa.
        if corto.startswith("m_") and (m := next((m for f, s in TEXTOS.items() if f.endswith(".h") and ("GameMaps" in f or "MonkSystem" in f) and (m := re.search(rf"^\s*(int|float|bool|DWORD)\s+{corto}\s*(?:=\s*\w+\s*)?;", s, re.M))), None)):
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
                return self.sabidas.get("Hero", Obj(HEROE, "CHARACTER"))
            return self.busca(e[1])
        if k == "un" and e[1] in "&*":
            return self.cosa(e[2])
        # `quien != NULL ? quien->Owner : NULL`
        if k == "?:" and e[3] in (["id", "NULL"], ["id", "nullptr"], ["n", 0]):
            return self.cosa(e[2])
        if k == "molde":
            return self.cosa(e[2])
        if k == "[]":
            a = self.cosa(e[1])
            if isinstance(a, Modelo):
                return a
            if isinstance(a, Atributo):
                return a
            if isinstance(a, Acciones):
                return Acciones(self.val(e[2]))
            if isinstance(a, Ropa):
                return Ropa(self.val(e[2]))
            if isinstance(a, Gente):
                # A quien apunta un efecto no es su dueno.
                return Obj(BLANCO if (self.efecto or self.capa == "JOINT") and "m_sTargetIndex" in str(e[2]) else DUENO, "CHARACTER")
            if isinstance(a, Armas):
                n = self.val(e[2])
                return Armas(int(n) if isinstance(n, (int, float)) else n)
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
                    if a.ambito == BLANCO and e[2] == "Dead":
                        return 0
                    if self.golpe and a.ambito == YO:
                        if e[2] == "BodyPart":
                            return Ropa()
                        if e[2] == "Skill" and "Skill" in self.personaje:
                            return self.personaje["Skill"]
                        if e[2] == "Weapon":
                            return Armas()
                        if e[2] in ("Helper", "Wing"):
                            return Prenda(e[2])
                        if e[2] in PERSONA:
                            return Lugar(QUIEN, *PERSONA[e[2]])
                    if a.ambito == YO and e[2] in self.personaje:
                        return self.personaje[e[2]]
                    if a.ambito == YO and e[2] == "Weapon":
                        return Armas()
                    if self.golpe and a.ambito == DUENO and e[2] == "Hit":
                        return Lugar(QUIEN, *PERSONA["Herido"])
                    raise NoSe(f"heroe.{e[2]}")
                if e[2] in ("Target", "Owner"):
                    if a.ambito == YO:
                        return Obj(DUENO, "OBJECT")
                    # Quien drena vida se apunta a su victima como duena.
                    if a.ambito == DUENO and self.efecto:
                        return Obj(BLANCO, "OBJECT")
                    raise NoSe("dueno del dueno")
                if a.ambito == YO and e[2] == "Type" and self.tipo is not None:
                    return self.tipo
                if a.ambito == YO and e[2] in ("SubType", "Kind") and e[2] in self.personaje:
                    return self.personaje[e[2]]
                c = CAPAS[a.capa].get(e[2])
                if e[2] == "BoneTransform":
                    return 1
                if c is None:
                    raise NoSe(f"campo {e[2]}")
                return Lugar(a.ambito, *c)
            if isinstance(a, Ropa) and e[2] in ("Type", "Level"):
                return Lugar(QUIEN, *PERSONA["Prenda" + e[2]]).indice(a.cual)
            if isinstance(a, Prenda) and e[2] == "Type":
                return Lugar(QUIEN, *PERSONA[a.cual + "Type"])
            if isinstance(a, Armas) and a.tipo is not None and e[2] == "Type":
                return a.tipo
            if self.golpe and isinstance(a, Armas) and a.cual is not None and "Weapon" + e[2] in PERSONA:
                return Lugar(QUIEN, *PERSONA["Weapon" + e[2]]).indice(a.cual)
            if isinstance(a, Modelo) and e[2] == "Bones":
                return a
            if isinstance(a, Modelo) and e[2] == "Dummy":
                return 0
            # Lo rapido que va un gesto concreto de su dueno, que es un jugador.
            if isinstance(a, Modelo) and self.efecto and e[2] == "PlaySpeed" and (de := self.gesto_ajeno(e[1])) and isinstance(de[1], int):
                return Lugar(GLOBAL, *GLOBALES["PlaySpeed"]).indice(de[1])
            if isinstance(a, Modelo) and self.poses and e[2] in ("PlaySpeed", "CurrentAction"):
                return ["ritmo"] if e[2] == "PlaySpeed" else Lugar(YO, *OBJETO["CurrentAction"])
            if isinstance(a, Armas) and "armas_de" in self.personaje and e[2] in ("Type", "Level") and isinstance(a.cual, int):
                return (self.personaje["armas_de"] + [(-1, 0)] * 2)[a.cual][e[2] == "Level"]
            if isinstance(a, Armas) and "armas_de" in self.personaje and e[2] in ("Type", "Level") and a.cual is not None:
                x, y = ((self.personaje["armas_de"] + [(-1, 0)] * 2)[i][e[2] == "Level"] for i in (0, 1))
                return x if x == y else ["?", ["==", a.cual, 0], x, y]
            if isinstance(a, Modelo) and e[2] == "BoneHead" and self.tipo == CTES["MODEL_PLAYER"]:
                return 20
            if isinstance(a, Armas) and e[2] == "LinkBone" and a.cual is not None:
                x, y = self.personaje["armas"]
                return (x, y)[a.cual] if isinstance(a.cual, int) else x if x == y else ["?", ["==", a.cual, 0], x, y]
            if isinstance(a, Modelo) and e[2] == "NumBones":
                return ["nhuesos", a.de]
            if isinstance(a, Modelo) and e[2] == "Actions":
                return Acciones() if self.golpe else a
            if isinstance(a, Acciones) and e[2] == "PlaySpeed" and a.cual is not None:
                return Lugar(GLOBAL, *GLOBALES["PlaySpeed"]).indice(a.cual)
            if isinstance(a, Atributo) and e[2] == "TwoHand":
                return Lugar(QUIEN, *PERSONA["DosManos"])
            if isinstance(a, Atributos) and e[2] in ("AttackSpeed", "MagicSpeed"):
                return Lugar(GLOBAL, *GLOBALES["Hero" + e[2]])
            if isinstance(a, Modelo) and e[2] == "NumAnimationKeys":
                return ["claves", *(self.gesto_ajeno(e[1]) or [])]
            if isinstance(a, Modelo) and e[2] in ("BodyLight", "StreamMesh", "LightEnable"):
                return Lugar(GLOBAL, *GLOBALES[e[2]])
            if isinstance(a, Aspecto) and e[2] in a.campos:
                return a.campos[e[2]]
            if isinstance(a, Imagen):
                return ["ancho" if e[2] == "Width" else "alto", a.tex]
            raise NoSe(f"miembro {e[2]}")
        if k == "llama":
            n = self.nombre(e[1])
            if n == "SkillTargetOf" and self.efecto:
                return Obj(BLANCO, "CHARACTER")
            if n in ("GetTexture", "FindTexture"):
                return Imagen(self.val(e[2][0]))
            v = self.val(e)
            if isinstance(v, (int, float)):
                return v
        raise NoSe(f"cosa {k}")

    def gesto_ajeno(self, x):
        """De quien es y cual, si es un gesto de otro: `Models[o->Owner->Type].Actions[PLAYER_...]`"""
        if x[0] == "[]" and x[1][0] == "." and x[1][2] == "Actions" and x[1][1][0] == "[]" and x[1][1][2][0] == "." and x[1][1][2][2] == "Type":
            de = self.de_quien(self.cosa(x[1][1][2][1]))
            return [de, self.val(x[2])] if de != 1 else None
        return None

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
                return ["hay"] if c.ambito == DUENO else Lugar(BLANCO, *OBJETO["Live"]).leer() if c.ambito == BLANCO else 1
            if isinstance(c, (Modelo, Imagen)):
                return 1
            # El numero de alguien en la lista no se usa: se sabe quien es.
            return 0 if isinstance(c, (Gente, Ropa, Armas, HuesosPrenda)) else c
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
        if self.efecto and op in ("==", "!="):
            # Quien lo lanza y a quien apunta no son el mismo.
            try:
                lados = [self.cosa(x) if x[0] == "id" else None for x in e[2:4]]
            except NoSe:
                lados = [None]
            if all(isinstance(c, Obj) for c in lados):
                return int((lados[0].ambito == lados[1].ambito) == (op == "=="))
        if self.golpe and op in ("==", "!="):
            # Comparar personas: quien lanza, quien recibe y el heroe.
            lados = []
            for x in e[2:4]:
                try:
                    c = self.cosa(x) if x[0] in ("id", "un", "[]", ".") else None
                except NoSe:
                    c = None
                lados.append(c.ambito if isinstance(c, Obj) else None)
            if None not in lados:
                r = 1 if lados[0] == lados[1] else Lugar(QUIEN, *PERSONA["EsHeroe" if HEROE in lados else "ASiMismo"]).leer()
                return r if op == "==" else int(not r) if isinstance(r, int) else ["no", r]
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
        # La accion que se le pone a un modelo antes de mirar su pose no es la de nadie.
        if e[2][0] == "." and e[2][2] == "CurrentAction" and self.poses:
            try:
                if isinstance(self.cosa(e[2][1]), Modelo):
                    return 0
            except NoSe:
                pass
        op, destino, valor = e[1], e[2], e[3]
        if destino[0] == "id" and op == "=":
            # Un puntero que pasa a senalar a otro: desde aqui se llama asi a otra cosa.
            for a in reversed(self.ambitos):
                if destino[1] in a and isinstance(a[destino[1]], Obj):
                    a[destino[1]] = self.cosa(valor)
                    return 0
                if "#funcion" in a:
                    break
            if isinstance(self.sabidas.get(destino[1]), Obj):
                self.ambitos[-1][destino[1]] = self.cosa(valor)
                return 0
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
        # Hay funciones de un mapa que se llaman como otras de todos, con otros parametros.
        f = getattr(self, "f_" + n, None) if (n != "RenderObject" or len(a) == 1) and (n != "CreateObject" or len(a) > 1) else None
        if f:
            return f(a)
        if n in MATES and (e[1][0] == "id"):
            v = [self.val(x) for x in a]
            if all(isinstance(x, (int, float)) for x in v) and n in PURAS:
                return PURAS[n](*v)
            return [MATES[n], *v]
        if n in DE_EFECTO and self.efecto:
            return DE_EFECTO[n](self, a)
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
            if isinstance(self.mundo, int) and self.mundo in MAPAS_DE.get(clase, ()):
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
        if len(c) > 1 and a:
            try:
                o = self.cosa(a[0])
            except NoSe:
                o = None
            c = [x for x in c if partes(x[2])] or c
            if isinstance(o, Obj):
                c = [x for x in c if o.capa in partes(x[2])[0]] or c
            elif isinstance(o, Lugar):
                c = [x for x in c if not any(n in partes(x[2])[0] for n in CAPAS)] or c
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
            # Uno que la funcion no usa no tiene nombre.
            if re.fullmatch(r"\s*(?:const\s+)?[\w:]+\s*[*&]?\s*", p):
                continue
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
        if len(r) == 1 and r[0][0] == "ret" and not previos:
            return r[0][1]
        # `bool hecho = false; ...; return hecho;` cuando en medio no queda nada.
        if len(r) == 2 and r[0][0] == "=" and r[1] == ["ret", r[0][1]] and r[0][1][1] == LOCAL and not previos:
            return r[0][2]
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
        return {YO: 1, DUENO: 2, BLANCO: 4}.get(c.ambito, 0) if isinstance(c, Obj) else 0

    def al_ritmo(self, a, siempre, x):
        """Lo que se crea en cada fotograma, sin mas, sigue el ritmo de los de antes: mas fotogramas no son mas cosas."""
        return ["y", Lugar(GLOBAL, *GLOBALES["Tic"]).leer(), x] if siempre and self.dudas == 0 and not self.rafaga else x

    def f_CreateParticle(self, a, siempre=1):
        return self.al_ritmo(a, siempre, ["part", self.val(a[0]), self.ref(a[1]), self.ref(a[2]), self.ref(a[3]), self.val(a[4]) if len(a) > 4 else 0, self.val(a[5]) if len(a) > 5 else 1.0, self.dueno(a[6] if len(a) > 6 else None), siempre])

    def f_CreateParticleFpsChecked(self, a):
        return self.f_CreateParticle(a, int(self.rafaga))

    def f_CreateSprite(self, a):
        return ["sprite", self.val(a[0]), self.ref(a[1]), self.val(a[2]), self.ref(a[3]), self.val(a[5]) if len(a) > 5 else 0.0, self.val(a[6]) if len(a) > 6 else 0]

    def f_AddTerrainLight(self, a):
        if a[4] != ["id", "PrimaryTerrainLight"]:
            return 0
        return ["luz", self.val(a[0]), self.val(a[1]), self.ref(a[2]), self.val(a[3])]

    def f_CreateJoint(self, a, siempre=1):
        return self.al_ritmo(a, siempre, ["junta", self.val(a[0]), self.ref(a[1]), self.ref(a[2]), self.ref(a[3]), self.val(a[4]) if len(a) > 4 else 0, self.dueno(a[5] if len(a) > 5 else None), self.val(a[6]) if len(a) > 6 else 10.0, self.val(a[7]) if len(a) > 7 else -1] + ([self.ref(a[11])] if len(a) > 11 and cte(a[11]) != 0 else []))

    def f_CreateJointFpsChecked(self, a):
        return ["y", ["fps", 1], self.f_CreateJoint(a, 0)]

    def f_CreateEffect(self, a, siempre=1):
        def otro(i, d):
            return self.val(a[i]) if len(a) > i else d
        return self.al_ritmo(a, siempre, ["efecto", self.val(a[0]), self.ref(a[1]), self.ref(a[2]), self.ref(a[3]), otro(4, 0), self.dueno(a[5] if len(a) > 5 else None), otro(6, -1), otro(7, 0), otro(8, 0), otro(10, 0.0), otro(11, -1)])

    def f_CreateObject(self, a):
        return ["objeto", self.val(a[0]), self.ref(a[1]), self.ref(a[2])]

    def f_DeleteEffect(self, a):
        if len(a) == 1:
            return ["borra", self.val(a[0]), 3, -1]
        return ["borra", self.val(a[0]), self.dueno(a[1]), self.val(a[2]) if len(a) > 2 else -1]

    def f_SearchEffect(self, a):
        return ["busca", self.val(a[0]), self.dueno(a[1]), self.val(a[2]) if len(a) > 2 else -1]

    f_FindSameEffectOfSameOwner = f_SearchEffect

    def f_DeleteJoint(self, a):
        # Sin blanco se borran las de todos.
        return ["borrae", self.val(a[0]), 3 if cte(a[1]) == 0 else self.dueno(a[1]), self.val(a[2]) if len(a) > 2 else -1]

    def f_SearchJoint(self, a):
        return ["buscae", self.val(a[0]), self.dueno(a[1]), self.val(a[2]) if len(a) > 2 else -1]

    def f_DeleteParticle(self, a):
        return ["borrap", self.val(a[0]), 3, -1]

    def f_CheckFullSet(self, a):
        return Lugar(QUIEN, *PERSONA["Completo"]).leer() if self.golpe else 0

    def f_PartObjectColor(self, a):
        if not self.golpe:
            raise NoSe("PartObjectColor")
        return ["esc", Lugar(QUIEN, *PERSONA["ColorConjunto"]).ref(), ["*", self.val(a[1]), self.val(a[2])], self.ref(a[3])]

    def f_CheckCharacterRange(self, a):
        return ["cerca", self.val(a[1])]

    def f_RequestTerrainLight(self, a):
        return ["alumbra", self.val(a[0]), self.val(a[1]), self.ref(a[2])]

    f_RequestModelTerrainLight = f_RequestTerrainLight

    def f_DrawDecal(self, a):
        n, v = self.nombre(a[0][1]), a[0][2]
        r = ["calca", self.val(v[0]), *[self.val(x) for x in v[1:5]], self.ref(v[5]), *[self.val(x) for x in v[6:8]]]
        return r + [0.0, 1.0][len(v) - 6:] + [int(n == "WaterDecal")]

    def f_DrawCircle(self, a):
        v = a[0][2]
        return ["aro", self.val(v[0]), self.ref(v[1]), *[self.val(x) for x in v[2:]]] + [0.0, 1.0, 0.0][len(v) - 5:]

    def f_RenderObject(self, a):
        # Lo que hace `Calc_RenderObject` antes de dibujar: la luz del cuerpo.
        if not self.efecto or self.hondo:
            raise NoSe("objeto dentro de otro")
        o = Obj(YO, "OBJECT")
        r = []
        self.ambitos.append({"o": o, "b": Modelo()})
        try:
            for x in cpp.analizar("if (o->Alpha < 0.01f) return 0; BodyLight(o, b); Draw_RenderObject(o, 1, 0, 0, 0);"):
                self.sentencia(x, r)
        finally:
            self.ambitos.pop()
        return ["llama", r]

    def f_CreateEffectFpsChecked(self, a):
        return ["y", ["fps", 1], self.f_CreateEffect(a, 0)]

    def f_timeGetTime(self, a):
        return ["int", Lugar(GLOBAL, *GLOBALES["WorldTime"]).leer()]

    f_GetTickCount = f_timeGetTime

    def f_IsSummonerBookModel(self, a):
        n = self.val(a[0])
        return ["&&", [">=", n, CTES["MODEL_BOOK_OF_SAHAMUTT"]], ["<=", n, CTES["MODEL_BOOK_OF_LAGLE"]]]

    def f_CastSkillOf(self, a):
        # Lo ultimo que lanzo, que lo dice el juego.
        return Lugar(QUIEN, *PERSONA["CastEffectSkill"]).leer()

    def f_CreateAngle(self, a):
        return ["hacia", *[self.val(x) for x in a[:4]]]

    def f_CreateAngle2D(self, a):
        p, q = self.cosa(a[0]), self.cosa(a[1])
        return ["hacia", *[x.indice(i).leer() for x in (p, q) for i in (0, 1)]]

    def f_IsBowModel(self, a):
        return Lugar(QUIEN, *PERSONA["Arco"]).leer() if self.golpe else 0

    def f_IsCrossbowModel(self, a):
        return Lugar(QUIEN, *PERSONA["Ballesta"]).leer() if self.golpe else 0

    def f_SetAction(self, a):
        q = self.dueno(a[0]) if self.golpe else 0
        return ["accion", self.val(a[1]), q] if q else 0

    def f_memcpy(self, a):
        return ["cp", self.ref(a[1]), self.ref(a[0])]

    def f_FindHotKey(self, a):
        return 0

    f_getTargetCharacterKey = f_FindHotKey

    def f_DrawRand(self, a):
        return ["azar"]

    def f_rand_fps_check(self, a):
        return ["fps", self.val(a[0])]

    def f_RequestTerrainHeight(self, a):
        return ["suelo", self.val(a[0]), self.val(a[1])]

    def f_TERRAIN_ATTRIBUTE(self, a):
        return ["atributo", self.val(a[0]), self.val(a[1])]

    def hueso(self, e):
        if e[0] == "[]":
            x = e[1]
            if self.de_prenda(x) or (x[0] == "llama" and self.nombre(x[1]) in ("bones", "World")) or (x[0] == "." and x[2] == "BoneTransform") or x == ["id", "BoneTransform"]:
                return self.val(e[2])
        raise NoSe("hueso")

    def f_Animation(self, a):
        if not self.poses or a[0] != ["id", "BoneTransform"]:
            return 0
        cuadro = self.val(a[1])
        # Un efecto tambien mira los de su dueno.
        try:
            q = self.cosa(a[4][1]) if a[4][0] == "." else None
        except NoSe:
            q = None
        if isinstance(q, Obj) and q.ambito == DUENO:
            return ["pose", cuadro, 2]
        # El de ahora ya lo tienen sus huesos.
        return ["pose", -1.0 if cuadro == Lugar(YO, *OBJETO["AnimationFrame"]).leer() else cuadro]

    def mancha(self, a, objeto, nivel, vida):
        quien = self.dueno(a[0]) or 2
        return ["mancha", objeto, quien, self.ref(a[1]), self.ref(a[2]), self.ref(a[3]), self.val(a[4]), self.val(a[5]) if len(a) > 5 else 0, self.val(a[6]) if len(a) > 6 else 0, vida, nivel]

    def f_CreateBlur(self, a):
        # Los que tienen nivel dejan una sombra en vez de una luz.
        nivel = self.personaje.get("Level", 0) if not self.golpe else 0
        return self.mancha(a, 0, int(nivel), -1)

    def f_CreateObjectBlur(self, a):
        return self.mancha(a, 1, 0, self.val(a[7]) if len(a) > 7 else -1)

    def f_RemoveObjectBlurs(self, a):
        return ["borram", self.dueno(a[0]) or 2, self.val(a[1]) if len(a) > 1 else 0]

    def f_TransformPosition(self, a):
        if self.poses and a[0][0] == "[]" and a[0][1] == ["id", "BoneTransform"]:
            return ["huesop", self.val(a[0][2]), self.ref(a[1]), self.ref(a[2])]
        r = ["hueso", self.hueso(a[0]), self.ref(a[1]), self.ref(a[2]), self.quien(a[0])]
        # Sin trasladar, respecto al cuerpo: quien lo pide le suma despues donde esta.
        if len(a) > 3 and cte(a[3]) == 0 and a[0][0] == "[]" and a[0][1][0] == "." and isinstance(q := self.cosa(a[0][1][1]), Obj) and q.capa == "OBJECT":
            campos = {"OBJECT": OBJETO}[q.capa]
            return ["sec", r, ["sum", self.ref(a[2]), Lugar(q.ambito, *campos["Position"]).ref(), -1, self.ref(a[2])]]
        return r

    def de_prenda(self, x):
        if x[0] != "id" or not self.golpe:
            return False
        for a in [self.sabidas, *self.ambitos]:
            if isinstance(a.get(x[1]), HuesosPrenda):
                return True
        return False

    def f_TransformByBoneMatrix(self, a):
        return ["hueso", self.hueso(a[1]), 0, self.ref(a[0]), self.quien(a[1])]

    def quien(self, e):
        x = e[1]
        if self.de_prenda(x):
            return 2
        x = x[2][0] if x[0] == "llama" and x[2] else x[1] if x[0] == "." else None
        return self.de_quien(self.cosa(x)) if x else 1

    @staticmethod
    def de_quien(q):
        return {DUENO: 2, BLANCO: 4}.get(q.ambito, 1) if isinstance(q, Obj) else 1

    def f_TransformByObjectBone(self, a):
        q = self.cosa(a[1])
        return ["hueso", self.val(a[2]), self.ref(a[3]) if len(a) > 3 else 0, self.ref(a[0]), self.de_quien(q)]

    def f_FindBoneOrRoot(self, a):
        return self.llamado(a[0])

    def f_GetBonePosition(self, a):
        # El modelo de quien lo pide, el nombre del hueso, a veces un desplazamiento, y donde dejarlo.
        q = self.cosa(a[0])
        return ["hueso", self.llamado(a[1]), self.ref(a[2]) if len(a) > 3 else 0, self.ref(a[-1]), self.de_quien(q)]

    def llamado(self, e):
        """Un hueso por el nombre que le da `Models.json` o por el suyo."""
        if e[0] != "txt" or '"' not in e[1]:
            raise NoSe("nombre de hueso")
        n = json.loads(e[1].lstrip("L"))
        n = CON_NOMBRE.get(n, n)
        return ["hnom", n] if isinstance(n, str) else n

    def f_g_isCharacterBuff(self, a):
        n, q = self.val(a[1]), self.dueno(a[0])
        return ["estado", n, q] if q and isinstance(n, int) else 0

    def familia(self, cual, a):
        n = self.val(a[0])
        if not isinstance(n, int):
            raise NoSe("familia de mejoras")
        return int(n in FAMILIAS.get(cual, ()))

    def f_IsIncreaseHealth(self, a):
        return self.familia("increaseHealth", a)

    def f_IsIncreaseBlock(self, a):
        return self.familia("increaseBlock", a)

    def f_GetRenderLevel(self, a):
        # Todo lo que sabe dibujar.
        return 4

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
            self.dudas += (duda := not estable(c))
            antes, self.rafaga = self.rafaga, self.rafaga or s[1] == ["bin", "!=", [".", ["id", "o"], "HiddenMesh"], ["un", "-", ["n", 2]]]
            fa = self.sentencia(s[2], a)
            self.rafaga = antes
            fb = self.sentencia(s[3], b)
            self.dudas -= duda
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
            if ini is None and t in ("CHARACTER", "OBJECT"):
                self.ambitos[-1][nombre] = Obj(DUENO, t)
                return
            if ini is None:
                raise NoSe("puntero suelto")
            if t == "BMD":
                q = ini[2][2][1] if ini[0] == "un" and ini[2][0] == "[]" and ini[2][1] == ["id", "Models"] and ini[2][2][0] == "." and ini[2][2][2] == "Type" else None
                self.ambitos[-1][nombre] = Modelo(self.de_quien(self.cosa(q)) if q else 1)
            else:
                self.ambitos[-1][nombre] = self.cosa(ini)
            return
        if t == "auto" and ini is not None and ini[0] != "n":
            try:
                self.ambitos[-1][nombre] = Modelo() if nombre == "b" else self.cosa(ini)
                # Un numero se copia: cambiarlo no cambia el original.
                v = self.ambitos[-1][nombre]
                if not isinstance(v, (int, float)) and not (isinstance(v, Lugar) and not v.dims):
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
        # Una constante de la funcion manda sobre otra global que se llame igual.
        def largo(d):
            v = self.val(d)
            return int(v) if isinstance(v, (int, float)) else cte(d)
        dims = [len(ini[1]) if d is None else largo(d) for d in dims] + ([3] if t == "vec3_t" else [3, 4] if t == "vec34_t" else [])
        ent = int(t in ENTEROS)
        if "static" in tipo:
            v = cte(ini) if ini else 0
            self.ambitos[-1][nombre] = Lugar(GLOBAL, *nueva_global(f"{self.archivo[-1:]}{nombre}", ent, dims, v if isinstance(v, (int, float)) else 0))
            return
        if t == "auto":
            v = self.val(ini)
            ent = int(isinstance(v, int) or (isinstance(v, list) and (v[0] in ("int", "azar") or v[0] == "v" and bool(v[3]))))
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
        self.dudas += (duda := not estable(c))
        for x in cuerpo:
            if x[0] == "case":
                casos.append([None if x[1] is None else self.val(x[1]), len(a)])
                if c == TIPO and x[1]:
                    self.vistos.add(casos[-1][0])
            else:
                self.sentencia(x, a)
        self.ambitos.pop()
        self.dudas -= duda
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
INSTANCIAS = {"g_SummonSystem": "CSummonSystem", "gCharacterManager": "CCharacterManager", "g_CMonkSystem": "CMonkSystem", "gMapManager": "CMapManager", "g_Raklion": "CGM_Raklion", "g_SantaTown": "CGMSantaTown", "g_PKField": "CGM_PK_Field", "g_DoppelGanger1": "CGMDoppelGanger1", "g_DoppelGanger2": "CGMDoppelGanger2",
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

# El Disparo del Fenix reparte con listas y plantillas lo que aqui se escribe seguido. Los golpes caen en los huesos del
# cuerpo, que son los primeros.
DE_OTRO_MODO = {
    "LayArmTrails": """
        vec3_t light, inner, outer, zero; Vector(0.f, 0.f, 0.f, zero); Vector(1.f, 1.f, 1.f, light);
        BMD* b = &Models[rig->Type];
        for (int sample = 1; sample <= 10; ++sample) {
            b->Animation(BoneTransform, rig->AnimationFrame - 2.f + 0.2f * sample, 0.f, 0, rig->Angle, rig->HeadAngle);
            b->TransformPosition(BoneTransform[1], zero, inner, true); b->TransformPosition(BoneTransform[2], zero, outer, true);
            CreateObjectBlur(rig, inner, outer, light, 14, false, 270, 30);
            b->TransformPosition(BoneTransform[5], zero, inner, true); b->TransformPosition(BoneTransform[6], zero, outer, true);
            CreateObjectBlur(rig, inner, outer, light, 14, false, 271, 30);
        }""",
    "LetGoBlades": """
        vec3_t position, light, angle; VectorCopy(rig->Position, position); position[2] += 100.f; Vector(1.f, 1.f, 1.f, light);
        for (int blade = 0; blade < 3; ++blade) {
            Vector(0.f, 0.f, 45.f * blade, angle);
            CreateEffect(MODEL_WINDSPIN03, position, angle, light, blade, rig->Owner, -1, 0, 0, 0, 0.8f, rig->m_sTargetIndex);
        }""",
    "LayFlashes": """
        vec3_t light, angle; Vector(1.f, 0.7f, 0.3f, light);
        Vector(0.f, 0.f, blade->LifeTime * 40.f + 90.f, angle); CreateEffectFpsChecked(BITMAP_TWLIGHT, blade->Position, angle, light, 5, blade);
        Vector(0.f, 0.f, blade->LifeTime * 20.f + 90.f, angle); CreateEffectFpsChecked(BITMAP_TWLIGHT, blade->Position, angle, light, 5, blade);""",
    "LandBlow": """
        if (rand_fps_check(1)) {
            OBJECT* target = &CharactersClient[blade->m_sTargetIndex].Object;
            vec3_t at, light, angle; VectorCopy(target->Position, at); at[2] += 100.f;
            BMD* b = &Models[target->Type];
            b->TransformByObjectBone(at, target, Random::Rand() % 18 + 1);
            at[0] += (float)(Random::Rand() % 40 - 20); at[1] += (float)(Random::Rand() % 40 - 20);
            if (at[2] < target->Position[2] + 30.f) at[2] = target->Position[2] + 30.f;
            Vector(1.f, 1.f, 1.f, light); Vector(0.f, 0.f, 0.f, angle);
            CreateParticle(BITMAP_SBUMB, at, angle, light, 1, 2.7f + (float)(Random::Rand() % 35) * 0.02f, target);
        }""",
}
for _n, _c in DE_OTRO_MODO.items():
    FUNCIONES[_n] = [(a, b, c, "{" + _c + "}") if b.endswith("PhoenixShotMoves.cpp") else (a, b, c, d) for a, b, c, d in FUNCIONES[_n]]


def una_vez(cond, cuerpo):
    """Si lo de dentro hace falsa la condicion, asi que solo pasa una vez: `if (o->LifeTime > 80) { ...; o->LifeTime = 80; }`"""
    pone = {json.dumps(x[1]): x[2] for x in cuerpo if x and x[0] == "=" and x[1][0] == "v" and x[1][1] != LOCAL and isinstance(x[2], (int, float))}

    def falsa(c):
        if c[0] == "&&":
            return falsa(c[1]) or falsa(c[2])
        if c[0] == "no":
            return bool(pone.get(json.dumps(c[1]), 0))
        if c[0] == "v":
            return pone.get(json.dumps(c), 1) == 0
        if c[0] not in ("<", ">", "<=", ">=", "==", "!=") or len(c) != 3:
            return False
        a, b = (pone.get(json.dumps(x), x) if isinstance(x, list) else x for x in c[1:])
        if not (isinstance(a, (int, float)) and isinstance(b, (int, float))):
            return False
        return not {"<": a < b, ">": a > b, "<=": a <= b, ">=": a >= b, "==": a == b, "!=": a != b}[c[0]]
    # Tambien si se muere ahi mismo.
    vive = json.dumps(["=", ["v", YO, OBJETO["Live"][0], 1], 0])
    muere = any(x and (json.dumps(x) == vive or x[0] == "llama" and any(json.dumps(y) == vive for y in x[1])) for x in cuerpo)
    return muere or bool(pone) and isinstance(cond, list) and falsa(cond)


def seguras(x):
    """Lo que pasa una vez no se sortea en cada fotograma: con muchos por segundo se perderia."""
    if not isinstance(x, list):
        return x
    if x and x[0] == "si" and len(x) == 4 and una_vez(x[1], x[2]):
        cuerpo = [y[2] if y and y[0] == "y" and y[1] == ["fps", 1] else [*y[:-1], 1] if y and y[0] == "part" else y for y in x[2]]
        if cuerpo != x[2]:
            UNA_VEZ[0] += 1
        x = [x[0], x[1], cuerpo, x[3]]
    return [seguras(y) for y in x]


UNA_VEZ = [0]


def guardar(r, tope):
    r = seguras(r)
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
            T.dudas = int(que != 1)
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
            T.dudas = int(que != 1)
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


# --- Efectos con modelo propio ----------------------------------------------------------------------------------------
def _mueve(t, a):
    o = t.cosa(a[0])
    pos, ang, vel = (Lugar(o.ambito, *OBJETO[c]).ref() for c in ("Position", "Angle", "Direction"))
    try:
        ang = t.ref(a[1])
    except NoSe:
        if t.val(a[1]) == 0:
            return ["sum", pos, vel, Lugar(GLOBAL, *GLOBALES["FPS_ANIMATION_FACTOR"]).leer(), pos]
    return ["mueve", pos, ang, vel]


DE_EFECTO = {
    "MoveParticle": _mueve,
    "PlayAnimation": lambda t, a: ["anima", t.val(a[3])],
    # Algunos dan de vez en cuando dos pasos en el mismo fotograma.
    "MoveEffect": lambda t, a: ["=", Lugar(GLOBAL, *GLOBALES["Otra"]).leer(), 1],
}
CREA = {"lifeTime": "LifeTime", "scale": "Scale", "velocity": "Velocity", "gravity": "Gravity", "hiddenMesh": "HiddenMesh", "blendMesh": "BlendMesh", "blendMeshLight": "BlendMeshLight", "alpha": "Alpha", "light": "Light", "lightEnable": "LightEnable",
        "alphaEnable": "AlphaEnable", "kind": "Kind", "skill": "Skill", "renderType": "RenderType", "animation": "m_iAnimation", "pkKey": "PKKey", "timer": "Timer", "distance": "Distance", "collisionRange": "CollisionRange",
        "alphaTarget": "AlphaTarget", "position": "Position", "angle": "Angle", "direction": "Direction", "startPosition": "StartPosition", "headTargetAngle": "HeadTargetAngle", "eyeRight": "EyeRight", "deadPosition": "m_vDeadPosition"}


def del_catalogo(T, c):
    """`ApplyCreateParams`: primero los valores, luego lo que se suma y al final las copias."""
    def plano(d, de=""):
        r = {}
        for k, v in d.items():
            if k in ("variants", "subType", "subTypes"):
                continue
            if isinstance(v, dict):
                r |= plano(v, f"{de}{k}.")
            elif isinstance(v, list):
                r |= {f"{de}{k}.{'xyz'[i]}": x for i, x in enumerate(v)}
            else:
                r[de + k] = v
        return r

    def campo(n):
        base, *eje = n.split(".")
        l = Lugar(YO, *OBJETO[CREA[base]])
        return l.indice("xyz".index(eje[0])) if eje else l

    def codigo(v):
        r, tarde = [], []
        for k, x in v.items():
            if k.startswith("copy."):
                a = CREA[k[5:]]
                de = {"light": "o->Light", "position": "o->Position", "callLight": "Light", "callPosition": "Position", "callAngle": "Angle", "callScale": "Scale"}[x]
                tarde += cpp.analizar(f"o->{a} = {de};" if x == "callScale" else f"VectorCopy({de}, o->{a});")
            elif k.startswith("offset."):
                l = campo(k[7:])
                (tarde if k.startswith("offset.startPosition") else r).append(["=", l.leer(), ["+", l.leer(), x]])
            else:
                x = {"dark": CTES["RENDER_DARK"], "alphaBlendMinus": CTES["RENDER_TYPE_ALPHA_BLEND_MINUS"]}.get(x, ["mnom", x]) if isinstance(x, str) else int(x) if isinstance(x, bool) else x
                r.insert(0, ["=", campo(k).leer(), x])
        for x in tarde:
            if x[0] == "=":
                r.append(x)
            else:
                T.sentencia(x, r)
        return r
    base = plano(c)
    r = codigo(base)
    sub = Lugar(YO, *OBJETO["SubType"]).leer()
    for v in c.get("variants", []):
        suyo, todo = plano(v), dict(base)
        for k in suyo:
            # Un campo tiene un valor o una copia, no los dos.
            if k.startswith("copy."):
                todo = {n: x for n, x in todo.items() if n.split(".")[0] != k[5:] and n != k}
            else:
                todo.pop(f"copy.{k.split('.')[0]}", None)
        for s in [v["subType"]] if "subType" in v else v["subTypes"]:
            r = [["si", ["==", sub, s if isinstance(s, int) else cte(cpp.Analizador(s).expresion())], codigo(todo | suyo), r]]
    return r


# Lo que hace `UpdateEffectModelEffects` con cada uno de los que se vieron.
DE_VISTO = "if (o->Type >= MAX_MODELS) { UpdateDrawnEffectShadowState(o); UpdateDrawnEffectSprites(o); return; } UpdateDrawnObjectHold(o); UpdateRenderObjectEffects(o); UpdateDrawnEffectSprites(o);"


def efectos():
    """{tipo: [crear, mover, lo que suelta si se ve, pintar]}, y el modelo de cada uno."""
    crear, archivo = next((cpp.analizar(x[3]), x[1]) for x in FUNCIONES["CreateEffect"] if x[0] == "CreateEffect")
    dentro = buscar(crear, lambda a: a[0] == "si" and a[1] == ["un", "!", [".", ["id", "o"], "Live"]])[2][1]
    marca = ["expr", ["llama", ["id", "MARCA"], []]]
    mover = cpp.analizar([x for x in FUNCIONES["MoveEffect"] if x[0] == "MoveEffect"][0][3])
    (c, m) = dentro.index(marca), mover.index(marca)
    pintar = buscar(arbol("RenderEffects")[0], lambda a: a[0] == "switch")
    calcas = arbol("DescribeEffectShadow")[0]
    visto = cpp.analizar(DE_VISTO)
    tabla = {cte(cpp.Analizador(t["code"]).expresion()): t.get("create") for t in json.loads((DATOS / "Effects/EffectTypes.json").read_text(encoding="utf-8-sig"))["types"]}
    manos = {}
    for m_ in re.finditer(r"\{\s*(\w+(?:\s*\+\s*\d+)?)\s*,\s*&(Move_\w+)\s*\}", TEXTOS["Render/Effects/Behaviors/MoveHandlers.cpp"]):
        manos[cte(cpp.Analizador(m_[1]).expresion())] = m_[2]
    al_nacer = {}
    for m_ in re.finditer(r"add\(\{([^}]*)\},\s*\{\.(move|onCreate) = &Behaviors::(\w+)\}", TEXTOS["Render/Effects/EffectRegistry.cpp"]):
        for t in m_[1].split(","):
            (manos if m_[2] == "move" else al_nacer)[cte(cpp.Analizador(t).expresion())] = m_[3]
    r = {}
    for t in sorted(x for x in {*tabla, *manos, *al_nacer} if x is not None):
        ps = []
        for que in range(4):
            T = Traductor(tipo=t, mundo=Lugar(GLOBAL, *GLOBALES["Mundo"]).leer())
            T.efecto = True
            T.dudas = int(que not in (1, 2))
            T.poses = que == 1
            T.archivo.append(archivo)
            T.sabidas |= {"o": Obj(YO, "OBJECT"), "effect": Obj(YO, "OBJECT"), "Owner": Obj(DUENO, "OBJECT"), "Type": t, "out": 0, "isSkill": 0, "bRenderBlendMesh": 0}
            a = []
            T.fija = True
            if que == 0:
                for n, e, d in (("Position", 0, [3]), ("Angle", 0, [3]), ("Light", 0, [3]), ("SubType", 1, []), ("PKKey", 0, []), ("SkillIndex", 1, []), ("Skill", 1, []), ("SkillSerialNum", 1, []), ("Scale", 0, []), ("sTargetIndex", 1, [])):
                    T.local(n, e, d)
                T.bloque(dentro[:c], a)
                if tabla.get(t) or t in al_nacer:
                    T.bloque([["decl", x[1]] for x in dentro[:c] if x[0] == "decl"], [])
                    a += del_catalogo(T, tabla.get(t) or {})
                    if t in al_nacer:
                        T.sentencia(cpp.analizar(f"{al_nacer[t]}(o);")[0], a)
                else:
                    T.bloque([x for x in dentro[:c] if x[0] == "decl"] + dentro[c + 1:], a)
            elif que == 1:
                T.local("iIndex", 1, [])
                medio = cpp.analizar(f"if (!{manos[t]}(o, iIndex, Luminosity)) return;") if t in manos else [mover[m + 1]]
                T.bloque(mover[:m] + medio + mover[m + 2:], a)
            elif que == 2:
                T.bloque(visto, a)
            else:
                # Casi ninguno depende del mapa: se prueban los que si tienen algo suyo.
                def en(w):
                    U = Traductor(tipo=t, mundo=w)
                    U.efecto, U.archivo, U.sabidas = True, list(T.archivo), T.sabidas
                    b = []
                    U.bloque(calcas, b)
                    U.bloque([pintar], b)
                    T.tope = max(T.tope, U.tope)
                    return b
                a = en(255)
                for w in (3, 24, 39, 58):
                    if (b := en(w)) != a:
                        a = [["si", ["==", Lugar(GLOBAL, *GLOBALES["Mundo"]).leer(), w], b, a]]
                if not any(f'["{x}"' in json.dumps(a) for x in ("malla", "calca", "aro")):
                    a = []
            ps.append(guardar(a, T.tope))
        r[t] = ps
    return r


def modelos():
    """{tipo: archivo} de los modelos que abre el juego al empezar (`AccessModel`)."""
    r = {}

    def mira(a, v):
        if not isinstance(a, list) or not a:
            return
        if a[0] == "for" and a[1] and a[1][0] == "decl" and a[2] and a[2][0] == "bin":
            n, ini, fin = a[1][1][0][0], a[1][1][0][3], cte(a[2][3])
            if ini and cte(ini) is not None and fin is not None and fin - cte(ini) < 64:
                for i in range(cte(ini), fin + (a[2][1] == "<=")):
                    mira(a[4], v | {n: i})
                return
        if a[0] == "llama" and Traductor.nombre(a[1]) == "AccessModel" and len(a[2]) >= 3:
            def num(x):
                return cte(json.loads(re.sub(r'\["id", "(\w+)"\]', lambda m: f'["n", {v[m[1]]}]' if m[1] in v else m[0], json.dumps(x))))
            t, n = num(a[2][0]), num(a[2][3]) if len(a[2]) > 3 else -1
            if t is not None and n is not None and a[2][1][0] == a[2][2][0] == "txt":
                dir_, nombre = (json.loads(x[1].lstrip("L")).replace("\\", "/") for x in a[2][1:3])
                archivo = f"{dir_.removeprefix('Data/')}{nombre}{'' if n == -1 else f'{n:02}'}.glb"
                if hallado := HAY.get(archivo.lower()):
                    r.setdefault(t, hallado)
            return
        for x in a:
            mira(x, v)
    for lista in FUNCIONES.values():
        for q, archivo, _, cuerpo in lista:
            if "AccessModel(" in cuerpo:
                try:
                    mira(cpp.analizar(cuerpo), {})
                except NoSe as e:
                    FALTAN[f"modelos: {e}"] += 1
    # Algunos efectos llevan el modelo de un objeto, como la lanza de la Punalada de la Muerte.
    for archivo in sorted((DATOS / "Items/Models").glob("Group*.json")):
        for m in json.loads(archivo.read_text(encoding="utf-8-sig"))["models"]:
            if h := HAY.get(m.get("file", "").removeprefix("Data/").lower()):
                r.setdefault(CTES["MODEL_ITEM"] + int(archivo.name[5:7]) * CTES["MAX_ITEM_INDEX"] + m["number"], h)
    # Los trozos en que se rompen algunos monstruos.
    nombres = {t["name"]: cte(cpp.Analizador(t["code"]).expresion()) for t in json.loads((DATOS / "Effects/EffectTypes.json").read_text(encoding="utf-8-sig"))["types"]}
    for m in json.loads((DATOS / "Monsters/Models.json").read_text(encoding="utf-8-sig"))["models"]:
        for p in m.get("parts", []):
            if (t := nombres.get(p.get("effect"))) is not None and (h := HAY.get(p["file"].removeprefix("Data/").lower())):
                r.setdefault(t, h)
    return r


def compartir(indices):
    """Lo que se repite en estos programas se guarda una vez: queda una referencia, `["trozo", numero]`."""
    veces, tamano = collections.Counter(), {}

    def huella(x):
        if not isinstance(x, list):
            return json.dumps(x)
        h = f"[{','.join(huella(y) for y in x)}]"
        if x and x[0] in ("llama", "si", "para", "segun", "una") and len(h) > 250:
            veces[h] += 1
        return h
    for i in indices:
        huella(PROGRAMAS[i][1])
    trozos, numero = [], {}

    def cambiar(x):
        if not isinstance(x, list):
            return x, json.dumps(x)
        pares = [cambiar(y) for y in x]
        y, h = [p[0] for p in pares], f"[{','.join(p[1] for p in pares)}]"
        if veces[h] < 2:
            return y, h
        if h not in numero:
            numero[h] = len(trozos)
            trozos.append(y)
        return ["trozo", numero[h]], h
    for i in indices:
        PROGRAMAS[i][1] = cambiar(PROGRAMAS[i][1])[0]
    return trozos


def velocidades():
    """Lo que dura cada gesto del jugador, antes de contar lo rapido que ataca."""
    cuerpo, archivo = next((cpp.analizar(x[3]), x[1]) for l in FUNCIONES.values() for x in l if "Actions[PLAYER_STOP_SWORD].PlaySpeed" in x[3])
    T = Traductor(mundo=255)
    T.golpe = True
    T.archivo.append(archivo)
    a = []
    T.bloque(cuerpo, a)
    return guardar(a, T.tope)


def clases():
    """{clase del servidor: la del cliente}"""
    texto = next(x[3] for x in FUNCIONES["ChangeServerClassTypeToClientClassType"])
    return {CTES[a]: CTES[b] for a, b in re.findall(r"case (\w+):\s*return (\w+);", texto)}


def habilidades():
    """{habilidad: [al llegar su paquete con un blanco, sin el, mientras dura, el golpe]}"""
    def rama(funcion, cual):
        cuerpo = cpp.analizar([x for x in FUNCIONES[funcion] if x[0] == funcion][0][3])
        return buscar(cuerpo, cual)
    def conmuta(a):
        return a[0] == "switch" and a[1] == ["id", "MagicNumber"]
    dirigida, suelta = rama("ReceiveMagic", conmuta), rama("ReceiveMagicContinue", conmuta)
    def reloj(op):
        return lambda a: a[0] == "si" and a[1][0] == "bin" and a[1][1] == op and a[1][2] == ["molde", ["int"], [".", ["id", "c"], "AttackTime"]]
    dura = cpp.analizar("AttackStage(c, o); AttackEffect(c);")
    golpe = rama("MoveCharacter", reloj(">="))[2]
    comun = cpp.analizar("SetPlayerAttack(c); c->AttackTime = 1;")
    antes = cpp.analizar("vec3_t p, Position; vec3_t Light; float Luminosity = (float)(Random::Rand() % 6 + 2) * 0.1f; Vector(0.f, 0.f, 0.f, p); Vector(1.f, 1.f, 1.f, Light);")
    limpia = cpp.analizar("g_CMonkSystem.InitEffectOnce();")
    r = {}
    for n in sorted({v for k, v in CTES.items() if k.startswith("AT_SKILL_") and (k.upper() == k or k == "AT_SKILL_BerserkerProficiency") and isinstance(v, int) and 0 <= v < 1000}):
        ps = []
        # Lo que se hace una vez por golpe del luchador se guarda en uno solo para todos.
        nuevo = limpia if n in LUCHADOR else []
        for cuerpo, archivo in ((nuevo + [dirigida], "Network/Server/WSclient.cpp"), (nuevo + [suelta], "Network/Server/WSclient.cpp"), (dura, "Engine/Object/ZzzCharacter.cpp"), (antes + [golpe], "Engine/Object/ZzzCharacter.cpp")):
            T = Traductor(mundo=Lugar(GLOBAL, *GLOBALES["Mundo"]).leer())
            T.golpe, T.personaje = True, {"Skill": n}
            T.archivo.append(archivo)
            yo, otro = Obj(YO, "CHARACTER"), Obj(DUENO, "CHARACTER")
            T.sabidas |= {"c": yo, "sc": yo, "o": Obj(YO, "OBJECT"), "so": Obj(YO, "OBJECT"), "tc": otro, "to": Obj(DUENO, "OBJECT"), "b": Modelo(), "MagicNumber": n, "SceneFlag": CTES["SceneFlag"]}
            a = []
            # El golpe normal no pasa por el paquete de las habilidades.
            T.bloque(comun if n == 0 and len(ps) < 2 else cuerpo, a)
            ps.append(guardar(a, T.tope))
        if any(p is not None and util(PROGRAMAS[p][1]) for p in ps):
            r[n] = ps
    return r


# Las del luchador, que pasan por `CMonkSystem`.
LUCHADOR = {v for k, v in CTES.items() if re.match(r"AT_SKILL_(KILLING_BLOW|BEAST_UPPERCUT|CHAIN_DRIVE|DARKSIDE|DRAGON_ROAR|DRAGON_KICK|PHOENIX_SHOT|OCCUPY|(ATT|HP|DEF)_UP_OURFORCES)(_STR|_MASTERY)?$", k)}


def luchador():
    """{habilidad: [su gesto, lo que crea al lanzarla, lo que hace uno mismo cuando el servidor contesta]}"""
    eco = buscar(cpp.analizar(next(x for x in FUNCIONES["ReceiveMagic"] if x[0] == "ReceiveMagic")[3]), lambda a: a[0] == "switch" and a[1] == ["id", "MagicNumber"])
    gesto = cpp.analizar("g_CMonkSystem.SetRageSkillAni(MagicNumber, so); sc->AttackTime = 1;")
    # `UseSkillRagefighter` elige uno de los dos al azar.
    mejora = cpp.analizar("if (Random::Rand() % 2 == 0) { SetAction(so, PLAYER_SKILL_ATT_UP_OURFORCES); } else { SetAction(so, PLAYER_SKILL_HP_UP_OURFORCES); }")
    crea = cpp.analizar("g_CMonkSystem.InitEffectOnce(); g_CMonkSystem.RageCreateEffect(so, MagicNumber);")
    mejoras = {v for k, v in CTES.items() if k.startswith("AT_SKILL_") and "_UP_OURFORCES" in k}
    r = {}
    for n in sorted(LUCHADOR):
        ps = []
        for cuerpo, archivo in ((mejora if n in mejoras else gesto, "GameLogic/Social/MonkSystem.cpp"), (crea, "GameLogic/Social/MonkSystem.cpp"), ([eco], "Network/Server/WSclient.cpp")):
            T = Traductor(mundo=Lugar(GLOBAL, *GLOBALES["Mundo"]).leer())
            T.golpe, T.personaje = True, {"Skill": n}
            T.archivo.append(archivo)
            yo = Obj(YO, "CHARACTER")
            T.sabidas |= {"c": yo, "sc": yo, "Hero": yo, "o": Obj(YO, "OBJECT"), "so": Obj(YO, "OBJECT"), "tc": Obj(DUENO, "CHARACTER"), "to": Obj(DUENO, "OBJECT"), "b": Modelo(), "MagicNumber": n, "SceneFlag": CTES["SceneFlag"]}
            a = []
            T.bloque(cuerpo, a)
            ps.append(guardar(a, T.tope))
        r[n] = ps
    # La cadena de rayos mueve igual a quien la lanza y a quien la ve llegar (`ReceiveChainMagic`).
    T, a = de_jugador(), []
    T.bloque(cpp.analizar("""switch (c->Helper.Type) {
        case MODEL_HORN_OF_UNIRIA: SetAction(o, PLAYER_SKILL_CHAIN_LIGHTNING_UNI); break;
        case MODEL_HORN_OF_DINORANT: SetAction(o, PLAYER_SKILL_CHAIN_LIGHTNING_DINO); break;
        case MODEL_HORN_OF_FENRIR: SetAction(o, PLAYER_SKILL_CHAIN_LIGHTNING_FENRIR); break;
        default: SetAction(o, PLAYER_SKILL_CHAIN_LIGHTNING); break; }"""), a)
    for n in ("AT_SKILL_ALICE_CHAINLIGHTNING", "AT_SKILL_ALICE_CHAINLIGHTNING_STR"):
        r[CTES[n]] = [guardar(a, T.tope), None, None]
    return r


def de_jugador():
    """Un traductor para lo que hace un jugador consigo mismo."""
    T = Traductor(tipo=CTES["MODEL_PLAYER"], mundo=Lugar(GLOBAL, *GLOBALES["Mundo"]).leer())
    T.golpe, T.poses, T.personaje = True, True, {"Kind": CTES["KIND_PLAYER"]}
    T.archivo.append("Engine/Object/ZzzCharacter.cpp")
    yo = Obj(YO, "CHARACTER")
    T.sabidas |= {"c": yo, "o": Obj(YO, "OBJECT"), "b": Modelo(), "SceneFlag": CTES["SceneFlag"]}
    return T


def jugador():
    """Lo que hace en cada fotograma un jugador que se ve."""
    T, a = de_jugador(), []
    T.dudas = 0
    T.bloque(cpp.analizar("MoveCharacterVisual(c, o); UpdateCharacterBodyEffects(c, o); UpdateHeldWeaponEffects(c, o, b); SpawnNextGradeWeaponEffects(c); SpawnImpLight(c, o); UpdatePlayerEffects(c, o, b); CreateWeaponBlur(c, o, b); if (gCharacterManager.GetBaseClass(c->Class) == CLASS_SUMMONER) { g_SummonSystem.MoveEquipEffect(c, c->Weapon[1].Type, c->Weapon[1].Level, 0); }"), a)
    return guardar(a, T.tope)


def de_los_datos():
    """{modelo: programa en C++} con las particulas, las estelas y los efectos que `Effects.json` pone en los huesos de un
    objeto. Sus resplandores los dibuja el juego por su cuenta."""
    codigo = {}
    for f in ("EffectTypes", "JointTypes"):
        codigo |= {t["name"]: t["code"] for t in json.loads((DATOS / f"Effects/{f}.json").read_text(encoding="utf-8-sig"))["types"]}
    aspectos = {e["name"]: e for e in json.loads((DATOS / "Effects/Effects.json").read_text(encoding="utf-8-sig"))["looks"]}

    def numero(v, sin="1.f"):
        if v is None:
            return sin
        if isinstance(v, (int, float)):
            return f"{float(v)}f"
        if v["shape"] != "wave":
            raise ValueError(v["shape"])
        medio, mitad = (v["from"] + v["to"]) / 2, (v["to"] - v["from"]) / 2
        return f"(sinf(WorldTime * {2 * math.pi / v['seconds'] / 1000:.8f}f) * {mitad:.6f}f + {medio:.6f}f)"

    def toca(x):
        c = x.get("chance")
        return "true" if not c else f"Random::Rand() % {c['oneIn']} == 0" if c.get("draw") == "plain" else f"rand_fps_check({c['oneIn']})"

    def cosas(l):
        r = ""
        for t in l:
            clase = next(k for k in ("particle", "joint", "effect") if k in t)
            tipo, sub, escala = codigo.get(t[clase]) or "BITMAP_" + re.sub("([A-Z])", r"_\1", t[clase]).upper(), t.get("subType", 0), numero(t.get("scale"))
            color = t.get("color")
            r += f"if ({toca(t)}) {{ Vector({', '.join(numero(x) for x in color or [1, 1, 1])}, Light); "
            de, a = ("Target", "Position") if t.get("reversed") else ("Position", "Target")
            r += {"particle": f"CreateParticle({tipo}, Position, o->Angle, Light, {sub}, {escala});",
                  "joint": f"CreateJoint({tipo}, {de}, {a}, o->Angle, {sub}, Object, {escala}{', -1, 0, 0, -1, Light' if color else ''});",
                  "effect": f"CreateEffect({tipo}, Position, o->Angle, Light, {sub}, Object);"}[clase] + "}"
        return r

    r = {}
    for archivo in sorted((DATOS / "Items/Models").glob("Group*.json")):
        grupo = int(archivo.name[5:7])
        for m in json.loads(archivo.read_text(encoding="utf-8-sig"))["models"]:
            sitios = [s for s in aspectos.get(m.get("effect"), {}).get("onBones", []) if "sprite" not in s]
            if not sitios:
                continue
            b = (DATOS / m["file"].removeprefix("Data/")).read_bytes()
            j = json.loads(b[20:20 + int.from_bytes(b[12:16], "little")])
            nombres = [j["nodes"][n].get("name") for n in j["skins"][0]["joints"]]
            hueso = lambda h: h if isinstance(h, int) else nombres.index(h)
            t = ""
            for s in sitios:
                juntos = s.get("together", s)
                lista = cosas(s["things"] if "things" in s else [{k: v for k, v in s.items() if k != "chance"}])
                una = juntos.get("chance", {}).get("per") == "once"
                dentro = "".join(f"b->TransformPosition(bones[{hueso(d)}], p, Position, true); b->TransformPosition(bones[{hueso(a)}], p, Target, true); {'{' if una else f'if ({toca(juntos)}) {{'} {lista} }}"
                                 for d, a in [*((h, h) for h in juntos.get("bones", [])), *juntos.get("between", [])])
                t += f"if ({toca(juntos)}) {{ {dentro} }}" if una else dentro
            r[CTES["MODEL_ITEM"] + grupo * CTES["MAX_ITEM_INDEX"] + m["number"]] = "vec3_t Target; " + t
    return r


def prendas():
    """{modelo: [lo que suelta puesto, lo que brilla en la mano]}. Lo ejecuta quien lo lleva; la prenda es su dueno."""
    def conmuta(nombre, sobre):
        cuerpo = cpp.analizar([x for x in FUNCIONES[nombre] if x[0].endswith(nombre)][0][3])
        return buscar(cuerpo, lambda a: a[0] == "switch" and a[1] == sobre)
    casos = [{v for x in s[2][1] if x[0] == "case" and x[1] and (v := cte(x[1])) is not None} for s in (conmuta("SpawnLinkedPartEffects", ["id", "Type"]), conmuta("SpawnHeldWeaponGlow", [".", ["id", "w"], "Type"]))]
    puesta = [*cpp.analizar("vec3_t p; vec3_t Position; vec3_t Light; Vector(0.f, 0.f, 0.f, p); VectorCopy(o->Position, Position); float Luminosity = (float)(Random::Rand() % 30 + 70) * 0.005f;"), conmuta("SpawnLinkedPartEffects", ["id", "Type"])]
    brilla = cpp.analizar("SpawnHeldWeaponGlow(c, w, weaponBones, (float)(Random::Rand() % 30 + 70) * 0.01f);")
    r, datos = {}, de_los_datos()
    for t in sorted(casos[0] | casos[1] | set(datos)):
        ps = []
        for cuerpo, hay in (([*puesta, *cpp.analizar(datos.get(t, ""))], t in casos[0] or t in datos), (brilla, t in casos[1])):
            T, a = de_jugador(), []
            T.dudas = 0
            huesos = HuesosPrenda()
            T.sabidas |= {"Type": t, "Object": Obj(DUENO, "OBJECT"), "bones": huesos, "weaponBones": huesos, "w": Armas(Lugar(QUIEN, *PERSONA["Mano"]).leer(), t)}
            if hay:
                T.bloque(cuerpo, a)
            ps.append(guardar(a, T.tope) if util(a) else None)
        if ps != [None, None]:
            r[t] = ps
    return r


def monturas():
    """{archivo: [modelo, programa]}. Lo ejecuta la montura y su dueno es el jinete; los gestos ya los lleva el juego."""
    cual = buscar(cpp.analizar([x for x in FUNCIONES["MoveMount"] if x[0] == "MoveMount"][0][3]), lambda a: a[0] == "switch" and a[1] == [".", ["id", "o"], "Type"])
    antes = cpp.analizar("int j; float FlyRange = 0.0f; vec3_t Light, Position, TargetPosition; VectorCopy(o->Owner->Position, TargetPosition);")
    despues = cpp.analizar("UpdateRenderObjectEffects(o);")
    r = {}
    for n, archivo in (("UNICON", "Rider01"), ("PEGASUS", "Rider02"), ("DARK_HORSE", "DarkHorse"), ("FENRIR_BLACK", "fenril_black"), ("FENRIR_BLUE", "fenril_blue"), ("FENRIR_RED", "fenril_red"), ("FENRIR_GOLD", "fenril_gold")):
        t = CTES[f"MODEL_{n}"]
        T = Traductor(tipo=t, mundo=Lugar(GLOBAL, *GLOBALES["Mundo"]).leer())
        T.dudas = 0
        T.archivo += ["Engine/Object/ZzzObject.cpp", "Engine/AI/GOBoid.cpp"]
        T.sabidas |= {"o": Obj(YO, "OBJECT"), "b": Modelo(), "SceneFlag": CTES["SceneFlag"], "bForceRender": 0}
        a = []
        T.bloque([*antes, cual, *despues], a)
        r[f"Skill/{archivo}.glb"] = [t, guardar(a, T.tope)]
    return r | mascotas(cual, antes)


def mascotas(montar, antes):
    """Lo mismo de las que van sueltas: el angel, que es una montura mas, y las que llevan una clase por comportamiento."""
    def traductor(tipo, archivo):
        T = Traductor(tipo=CTES[tipo], mundo=Lugar(GLOBAL, *GLOBALES["Mundo"]).leer())
        T.dudas = 0
        T.archivo += ["Engine/Object/ZzzObject.cpp", archivo]
        T.sabidas |= {"o": Obj(YO, "OBJECT"), "obj": Obj(YO, "OBJECT"), "Owner": Obj(DUENO, "CHARACTER"), "b": Modelo(), "SceneFlag": CTES["SceneFlag"], "bForceRender": 0,
                      "tick": Lugar(GLOBAL, *GLOBALES["WorldTime"]).leer(), "m_state": Lugar(YO, *OBJETO["SubType"]).leer(), "m_bIsMoving": Lugar(YO, *OBJETO["m_iAnimation"])}
        return T
    T, a = traductor("MODEL_HELPER", "Engine/AI/GOBoid.cpp"), []
    brilla = "{ vec3_t Light; const float Luminosity = (float)(Random::Rand() % 30 + 70) * 0.01f; Vector(Luminosity * 0.5f, Luminosity * 0.8f, Luminosity * 0.6f, Light); CreateSprite(BITMAP_LIGHT, o->Position, 1.f, Light, o); }"
    T.bloque([*antes, montar, *cpp.analizar(brilla)], a)
    r = {"Player/Helper01.glb": [CTES["MODEL_HELPER"], guardar(a, T.tope)]}
    for clase, tipo, modelo in (("PetActionDemon", "MODEL_DEMON", "partcharge4/demon"), ("PetActionStand", "MODEL_SPIRIT_OF_GUARDIAN", "partcharge4/maria"), ("PetActionCollecter", "MODEL_PET_RUDOLF", "xmas/xmas_deer"),
                                ("PetActionCollecterAdd", "MODEL_PET_PANDA", "PandaPet"), ("PetActionUnicorn", "MODEL_PET_UNICORN", "partcharge7/pet_unicorn"), ("PetActionCollecterSkeleton", "MODEL_PET_SKELETON", "skeletonpet")):
        _, archivo, _, cuerpo = next(f for f in FUNCIONES["Effect"] if f[0].endswith(f"{clase}::Effect"))
        T, a = traductor(tipo, archivo), []
        T.bloque(cpp.analizar(cuerpo), a)
        r[f"Item/{modelo}.glb"] = [CTES[tipo], guardar(a, T.tope)]
    return r


def adornos():
    """{archivo: modelo} de lo que lleva encima la ropa de nivel 15, y el ala de los guantes del fenix."""
    return {f"Item/class15_{k.removeprefix('MODEL_15GRADE_ARMOR_OBJ_').lower()}.glb": v for k, v in CTES.items() if k.startswith("MODEL_15GRADE_ARMOR_OBJ_")} | {"Item/sword36wing.glb": CTES["MODEL_SWORD_35_WING"]}


def mejoras():
    """{estado: [al ponerse, al quitarse]}"""
    r = {}
    for n in range(1, 256):
        ps = []
        for f in ("InsertBuffPhysicalEffect", "ClearBuffPhysicalEffect"):
            T, a = de_jugador(), []
            # Tambien los llevan los monstruos.
            T.tipo = None
            T.archivo.append("Network/Server/WSclient.cpp")
            T.bloque(cpp.analizar(f"{f}({n}, o);"), a)
            ps.append(guardar(a, T.tope) if a else None)
        if ps != [None, None]:
            r[n] = ps
    return r


HAY = {str(f.relative_to(DATOS)).lower(): str(f.relative_to(DATOS)) for f in DATOS.rglob("*.glb")}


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
    # Los objetos que no estan en el archivo del mapa.
    pone = '["objeto"' in json.dumps(a)
    return r + [guardar(a, T.tope) if pone else None, {x[1] for x in todos(a) if x[0] == "objeto"}]


def todos(a):
    if isinstance(a, list):
        if a and isinstance(a[0], str):
            yield a
        for x in a:
            yield from todos(x)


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


def objetos(mundo, tipos, aparte=()):
    r, vistos = {}, set()
    # Primero, de que tipos se ocupa este mapa.
    for n in ("MoveObject", "UpdateObjectVisual"):
        T = Traductor(tipo=TIPO, mundo=mundo)
        T.archivo.append("Engine/Object/ZzzObject.cpp")
        T.sabidas["o"] = Obj(YO, "OBJECT")
        T.bloque(LIBRE_MOVER if n == "MoveObject" else arbol(n)[0], [])
        vistos |= T.vistos
    # Y de cuales solo al crearlos.
    T = Traductor(tipo=TIPO, mundo=mundo)
    T.archivo.append("Engine/Object/ZzzObject.cpp")
    T.sabidas |= {"o": Obj(YO, "OBJECT"), "Type": TIPO}
    for n, d in (("Position", [3]), ("Angle", [3]), ("Scale", [])):
        T.local(n, 0, d)
    T.bloque(CREAR, [])
    vistos |= T.vistos
    for t in sorted({x for x in vistos if isinstance(x, int) and 0 <= x < tipos} | set(aparte)):
        par = []
        for n in ("MoveObject", "UpdateObjectVisual"):
            cuerpo, archivo = arbol(n, None) if n != "MoveObject" else (LIBRE_MOVER, "Engine/Object/ZzzObject.cpp")
            T = Traductor(tipo=t, mundo=mundo)
            T.archivo.append(archivo)
            T.sabidas["o"] = Obj(YO, "OBJECT")
            T.dudas = 0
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
DE_MONSTRUO = """MoveCharacterVisual(c, o); UpdateMonsterBodyEffects(c, o, b); UpdateCharacterBodyEffects(c, o); UpdateEventCharacterEffects(o); UpdateRenderObjectEffects(o); UpdateTypeAndMapMonsterEffects(c, o, b); CreateWeaponBlur(c, o, b);"""


def manos(modelo):
    """De que huesos cuelgan las armas de un modelo (`ApplyLinkBones`)."""
    b = (DATOS / modelo["file"].removeprefix("Data/")).read_bytes()
    j = json.loads(b[20:20 + int.from_bytes(b[12:16], "little")])
    juntas, nombres = j["skins"][0]["joints"], [n.get("name") for n in j["nodes"]]
    if "linkBones" in modelo:
        r = [juntas.index(nombres.index(h)) if h in nombres else 0 for h in modelo["linkBones"]]
        return (r + [0, 0])[:2]
    def papel(n, otro):
        i = nombres.index(f"attach.{n}") if f"attach.{n}" in nombres else None
        return next((juntas.index(p) for p, q in enumerate(j["nodes"]) if i in q.get("children", []) and p in juntas), otro)
    return papel("weapon.right", 33), papel("weapon.left", 42)


def tipo_de(modelo):
    """El tipo del modelo de un monstruo: `MONSTER_MODEL_X` cuenta desde el primero de ellos; `MODEL_X+2`, desde cero, y
    `mapObject 39` es un objeto del mapa."""
    if modelo in (None, "none", "player"):
        return None
    if modelo.startswith("mapObject "):
        return int(modelo.split()[1])
    nombre, _, mas = modelo.partition("+")
    t = CTES.get(nombre)
    return None if t is None else t + int(mas or 0) + (CTES["MODEL_MONSTER01"] if nombre.startswith("MONSTER_MODEL_") else 0)


def monstruos():
    """{numero: {mapa: programa}}; el mapa 255 vale para los demas."""
    cuerpo = cpp.analizar(DE_MONSTRUO)
    r = {}
    armas = {m["slot"]: manos(m) for m in json.loads((DATOS / "Monsters/Models.json").read_text(encoding="utf-8-sig"))["models"] if (DATOS / m["file"].removeprefix("Data/")).exists()}
    for m in json.loads((DATOS / "Monsters/Monsters.json").read_text(encoding="utf-8-sig"))["monsters"]:
        modelo = tipo_de(m.get("model"))
        if modelo is None:
            continue
        sub = m.get("subType", 0)
        for n in m["numbers"]:
            for w in [*n.get("maps", []), 255]:
                T = Traductor(tipo=modelo, mundo=w)
                T.archivo.append("Engine/Object/ZzzCharacter.cpp")
                T.sabidas |= {"o": Obj(YO, "OBJECT"), "c": Obj(YO, "CHARACTER"), "b": Modelo()}
                T.poses, T.dudas = True, 0
                armas_de = [(CTES["MODEL_ITEM"] + a["group"] * CTES["MAX_ITEM_INDEX"] + a["number"], a.get("level", 0)) if "group" in (a or {}) else (-1, 0) for a in m.get("equipment", {}).get("weapons", [])]
                T.personaje = PERSONAJE | {"armas_de": armas_de, "armas": armas.get(m["model"], (33, 42)), "MonsterIndex": n["number"], "Level": m.get("lookLevel", 0), "SubType": sub if isinstance(sub, int) else CTES.get(sub, 0), "Kind": CTES["KIND_NPC" if m["kind"] == "npc" else "KIND_MONSTER"]}
                a = []
                T.bloque(cuerpo, a)
                if util(a):
                    r.setdefault(n["number"], {})[w] = guardar(a, T.tope)
    return r


def al_aparecer():
    """{numero: programa} de lo que cuelga de un monstruo desde que aparece (`spawnEffects` y los efectos de `appear`)."""
    def uno(e, suyo=True):
        suyo = "o" if suyo and "bone" not in e else "NULL"
        if "eyes" in e:
            return f"MoveEye(o, b, {', '.join(f'FindBoneOrRoot({json.dumps(h)})' for h in e['eyes'])});"
        clase = next((k for k in ("joint", "effect", "particle") if k in e), None)
        if clase is None:
            return ""
        t, sub, n, clave = e[clase], e.get("subType", 0), e.get("count", 1), e.get("key")
        escala = f"{e.get('scale', 0)}.0f" + (f" + Random::Rand() % {e['scaleRandom']}" if "scaleRandom" in e else "")
        r = "VectorCopy(o->Position, Position);"
        if "bone" in e:
            r = f"b->TransformByObjectBone(Position, o, FindBoneOrRoot({json.dumps(e['bone'])}));"
        mas = lambda v, d: "".join(f"{v}[{i}] += {x};" for i, x in enumerate(d))
        r += mas("Position", e.get("offset", [])) + "VectorCopy(Position, Target);" + mas("Target", e.get("targetOffset", []))
        color = ", ".join(f"{c}f" for c in map(float, e.get("color", [1, 1, 1])))
        r += f"Vector({color}, Light);"
        llama = {"joint": f"CreateJoint({t}, Position, Target, o->Angle, {sub}, {suyo}, {escala}, {-1 if clave is None else clave}{', 0, 0, -1, Light' if 'color' in e else ''});",
                 "effect": f"CreateEffect({t}, Position, o->Angle, Light, {sub}, {suyo}, {-1 if clave is None else clave});",
                 "particle": f"CreateParticle({t}, Position, o->Angle, Light, {sub}, {escala if 'scale' in e else '1.0f'});"}[clase]
        return "{" + r + f"for (int i = 0; i < {n}; i++) {{ {llama} }}" + "}"
    def compilar(texto):
        T = Traductor(mundo=Lugar(GLOBAL, *GLOBALES["Mundo"]).leer())
        T.archivo.append("Engine/Object/ZzzCharacter.cpp")
        T.sabidas |= {"o": Obj(YO, "OBJECT"), "b": Modelo()}
        a = []
        T.bloque(cpp.analizar("vec3_t Position, Target, Light;" + texto), a)
        return guardar(a, T.tope) if util(a) else None
    r = {}
    for m in json.loads((DATOS / "Monsters/Monsters.json").read_text(encoding="utf-8-sig"))["monsters"]:
        # Lo que lleva siempre, y lo que se ve si nace delante de uno.
        par = []
        for texto in ("".join(uno(e) for e in m.get("spawnEffects", [])), "".join(uno(e, False) for e in m.get("appear", {}).get("effects", []))):
            par.append(compilar(texto))
        if par != [None, None]:
            r |= {n["number"]: par for n in m["numbers"]}
    return r


def especies():
    """{numero: tipo} de los monstruos: algunos efectos preguntan de quien son."""
    r = {}
    for m in json.loads((DATOS / "Monsters/Monsters.json").read_text(encoding="utf-8-sig"))["monsters"]:
        if (t := tipo_de(m.get("model"))) is not None:
            r |= {n["number"]: t for n in m["numbers"]}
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
    mapas, climas, velos, propias, mallas, puestos = {}, {}, {}, {}, {}, {}
    figuras_de_mapa = set()
    tabla = json.loads((DATOS / "Maps/Maps.json").read_text(encoding="utf-8"))["maps"]
    # Las escenas de la entrada y de elegir personaje no estan en la lista.
    for m in [*tabla, {"maps": [73, 74]}]:
        for w in m["maps"]:
            if w == 32:
                continue
            v, suyas, pone, aparte = velo(w)
            if pone is not None:
                puestos[w] = pone
                figuras_de_mapa |= aparte
            o = objetos(w, int(m.get("objectTypes", 160)), aparte)
            if o:
                mapas[w] = o
            d, _ = dibujos(w, int(m.get("objectTypes", 160)))
            if d:
                mallas[w] = d
            c = clima(w)
            if c:
                climas[w] = c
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
    aparecen = al_aparecer()
    print("aparecen", len(aparecen), file=sys.stderr)
    primero = len(PROGRAMAS)
    con_modelo = efectos()
    print("efectos", len(con_modelo), "programas", len(PROGRAMAS), file=sys.stderr)
    hechizos, de_luchador = habilidades(), luchador()
    lentas = velocidades()
    suyo, puestas, lleva = jugador(), mejoras(), prendas()
    print("mejoras", len(puestas), "prendas", len(lleva), file=sys.stderr)
    print("habilidades", len(hechizos), "programas", len(PROGRAMAS), "una vez", UNA_VEZ[0], file=sys.stderr)
    # Los de antes no: el juego mira en ellos si sueltan algo.
    trozos = compartir(range(primero, len(PROGRAMAS)))
    figuras = {t: a for t, a in modelos().items() if t in con_modelo or t in figuras_de_mapa or t == CTES["MODEL_WEBZEN_MARK"]}
    print("modelos", len(figuras), file=sys.stderr)
    usadas = {t: a for t, a in texturas().items()}
    tipos = {n: CTES[t] + mas for n, t, mas in (("rayo", "BITMAP_JOINT_THUNDER", 0), ("rayo_alto", "BITMAP_JOINT_THUNDER", 1), ("fuerza", "BITMAP_JOINT_FORCE", 0), ("llamarada", "BITMAP_FLARE_FORCE", 0), ("gota", "BITMAP_RAIN", 0), ("chispa", "BITMAP_FIRE_SNUFF", 0), ("cinta", "MODEL_SPEARSKILL", 0), ("energia", "BITMAP_JOINT_ENERGY", 0), ("resplandor", "BITMAP_LIGHT", 0), ("cifras", "BITMAP_FONT", 1), ("jugador", "MODEL_PLAYER", 0), ("objeto", "MODEL_ITEM", 0), ("circulo", "MODEL_MAGIC_CIRCLE1", 0), ("invocacion", "BITMAP_LIGHTNING", 1), ("insignia", "MODEL_WEBZEN_MARK", 0), ("empunado", "MODEL_EFFECT_FLAME_STRIKE", 0), ("rastro", "BITMAP_BLUR", 0), ("rastro_ancho", "BITMAP_BLUR2", 0), ("lava", "BITMAP_LAVA", 0), ("onda", "MODEL_SHOCKWAVE01", 0), ("impacto", "BITMAP_DAMAGE2", 0), ("cadena", "MODEL_CHAIN_LIGHTNING", 0), ("llegada", "BITMAP_MAGIC", 2), ("espiritu", "BITMAP_JOINT_SPIRIT", 0), ("centella", "BITMAP_SPARK", 1), ("viento", "MODEL_AIR_FORCE", 0), ("golpe_oscuro", "MODEL_DARKLORD_SKILL", 0), ("destello", "BITMAP_SHINY", 0), ("elegido", "BITMAP_EFFECT", 0), ("aurora", "BITMAP_GM_AURORA", 0))}
    salida = {"tipos": tipos, "campos": {"particula": {k: v[0] for k, v in PARTICULA.items()}, "objeto": {k: v[0] for k, v in OBJETO.items()}, "estela": {k: v[0] for k, v in ESTELA.items()}, "persona": {k: v[0] for k, v in PERSONA.items()}}, "tamano": {"particula": max(v[0] + math.prod(v[2]) for v in PARTICULA.values()), "objeto": max(v[0] + math.prod(v[2]) for v in OBJETO.values()), "estela": max(v[0] + math.prod(v[2]) for v in ESTELA.values()), "persona": max(v[0] + math.prod(v[2]) for v in PERSONA.values())},
              "globales": {k: v[0] for k, v in GLOBALES.items() if "'" not in k}, "iniciales": INICIALES, "texturas": usadas, "particulas": p, "mapas": mapas, "clima": climas, "velos": velos, "propias": propias, "dibujos": mallas, "monstruos": bichos, "especies": especies(), "aparecen": aparecen, "estelas": colas, "puestos": puestos, "efectos": con_modelo, "habilidades": hechizos, "luchador": de_luchador, "jugador": suyo, "mejoras": puestas, "prendas": lleva, "monturas": monturas(), "adornos": adornos(), "velocidades": lentas, "clases": clases(), "trozos": trozos, "modelos": figuras, "programas": PROGRAMAS}
    SALIDA.write_text(json.dumps(salida, separators=(",", ":")), encoding="utf-8")
    print(SALIDA, SALIDA.stat().st_size, file=sys.stderr)
    for k, n in FALTAN.most_common(70):
        print(n, k, file=sys.stderr)
