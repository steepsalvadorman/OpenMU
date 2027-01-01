"""Un analizador del subconjunto de C++ con el que el cliente original escribe sus efectos.

`analizar(texto)` devuelve las sentencias de un cuerpo como listas; `indice(archivos)` encuentra las funciones por nombre.
No es un compilador: lo que no entiende lanza `NoSe`, y quien llama decide si salta esa sentencia.
"""
import re

TIPOS = {"int", "float", "double", "bool", "BYTE", "WORD", "DWORD", "BOOL", "short", "long", "char", "wchar_t", "unsigned", "signed", "auto", "vec3_t", "vec4_t", "vec34_t",
         "std::uint32_t", "std::int32_t", "std::uint8_t", "std::uint16_t", "uint32_t", "int32_t", "GLfloat", "OBJECT", "BMD", "PARTICLE", "JOINT", "CHARACTER", "BITMAP_t", "size_t", "std::size_t",
         "void", "MonsterVisual", "EffectDrawer", "Render::EffectDrawing::PlaneDraw"}
MODIFICADORES = {"const", "static", "constexpr", "unsigned", "signed", "volatile", "register", "inline"}
ASIGNA = {"=", "+=", "-=", "*=", "/=", "%=", "|=", "&=", "^=", "<<=", ">>="}
NIVEL = [["||"], ["&&"], ["|"], ["^"], ["&"], ["==", "!="], ["<", ">", "<=", ">="], ["<<", ">>"], ["+", "-"], ["*", "/", "%"]]
FICHA = re.compile(
    r"""\s*(?:(?P<num>0[xX][0-9a-fA-F]+[uUlL]*|(?:\d+\.\d*|\.\d+|\d+)(?:[eE][-+]?\d+)?[fFuUlL]*)
    |(?P<txt>(?:L|u8)?"(?:\\.|[^"\\])*"|L?'(?:\\.|[^'\\])*')
    |(?P<id>(?:::)?[A-Za-z_]\w*(?:::~?[A-Za-z_]\w*)*)
    |(?P<op><<=|>>=|->|\+\+|--|<=|>=|==|!=|&&|\|\||\+=|-=|\*=|/=|%=|\|=|&=|\^=|<<|>>|::|[-+*/%<>=!&|^~?:;,.(){}\[\]]))""", re.X)


class NoSe(Exception):
    pass


def limpiar(s, definidos=()):
    """Quita comentarios y resuelve los `#if` segun lo que este definido."""
    s = re.sub(r'//[^\n]*|/\*.*?\*/|("(?:\\.|[^"\\\n])*")', lambda m: m[1] or (" " if m[0].startswith("//") else "\n" * m[0].count("\n") or " "), s, flags=re.S)
    salida, pila = [], []
    for linea in s.split("\n"):
        m = re.match(r"\s*#\s*(\w+)\s*(.*)", linea)
        if not m:
            salida.append(linea if all(p[0] for p in pila) else "")
            continue
        d, resto = m[1], m[2].strip()
        if d in ("ifdef", "ifndef"):
            si = (resto.split()[0] in definidos) == (d == "ifdef")
            pila.append([si, si])
        elif d == "if":
            e = re.sub(r"defined\s*\(?\s*(\w+)\s*\)?", lambda k: str(k[1] in definidos), resto).replace("&&", " and ").replace("||", " or ").replace("!", " not ")
            try:
                si = bool(eval(e, {"__builtins__": {}}, {}))
            except Exception:
                si = False
            pila.append([si, si])
        elif d == "elif" and pila:
            pila[-1][0] = not pila[-1][1]
            pila[-1][1] = True
        elif d == "else" and pila:
            pila[-1][0] = not pila[-1][1]
        elif d == "endif" and pila:
            pila.pop()
        salida.append("")
    return "\n".join(salida)


def fichas(s):
    i, r = 0, []
    while True:
        m = FICHA.match(s, i)
        if not m:
            if s[i:].strip():
                raise NoSe(f"ficha: {s[i:i + 30]!r}")
            return r
        r.append((m.lastgroup, m[m.lastgroup]))
        i = m.end()


class Analizador:
    def __init__(self, s):
        self.f, self.i = fichas(s), 0

    def ve(self, n=0):
        return self.f[self.i + n][1] if self.i + n < len(self.f) else None

    def clase(self, n=0):
        return self.f[self.i + n][0] if self.i + n < len(self.f) else None

    def toma(self, x=None):
        v = self.ve()
        if v is None or (x is not None and v != x):
            raise NoSe(f"se esperaba {x!r} y hay {v!r}")
        self.i += 1
        return v

    def si(self, x):
        if self.ve() == x:
            self.i += 1
            return True
        return False

    def hasta_fin(self):
        """Salta una sentencia que no se entiende."""
        n = 0
        while self.i < len(self.f):
            v = self.toma()
            if v in "({[" and len(v) == 1:
                n += 1
            elif v in ")}]" and len(v) == 1:
                n -= 1
                if n < 0:
                    self.i -= 1
                    return
                if n == 0 and v == "}" and self.ve() not in (";", ")", ",", "."):
                    return
            elif v == ";" and n == 0:
                return

    # Sentencias
    def sentencias(self):
        r = []
        while self.ve() not in (None, "}"):
            r.append(self.sentencia())
        return r

    def bloque(self):
        self.toma("{")
        r = self.sentencias()
        self.toma("}")
        return r

    def sentencia(self):
        aqui = self.i
        try:
            return self._sentencia()
        except NoSe as e:
            self.i = aqui
            self.hasta_fin()
            if self.i == aqui:
                self.i += 1
            return ["nose", str(e)]

    def _sentencia(self):
        v = self.ve()
        if v == "{":
            return ["bloque", self.bloque()]
        if v == ";":
            self.toma()
            return ["bloque", []]
        if v == "if":
            self.toma()
            self.si("constexpr")
            self.toma("(")
            previa = None
            if self.es_declaracion():
                previa = self.declaracion()
                if self.si(";"):
                    c = self.expresion()
                else:
                    c = ["id", previa[1][0][0]]
            else:
                c = self.expresion()
            self.toma(")")
            a = self.sentencia()
            b = self.sentencia() if self.si("else") else ["bloque", []]
            r = ["si", c, a, b]
            return ["bloque", [previa, r]] if previa else r
        if v in ("for", "while", "switch"):
            self.toma()
            self.toma("(")
            if v != "for":
                c = self.expresion()
                self.toma(")")
                return [v, c, self.sentencia()]
            ini = ["bloque", []]
            if self.ve() != ";":
                ini = self.declaracion() if self.es_declaracion() else ["expr", self.expresion()]
            self.toma(";")
            c = None if self.ve() == ";" else self.expresion()
            self.toma(";")
            p = None if self.ve() == ")" else self.expresion()
            self.toma(")")
            return ["for", ini, c, p, self.sentencia()]
        if v in ("case", "default"):
            self.toma()
            e = None if v == "default" else self.ternario()
            self.toma(":")
            return ["case", e]
        if v in ("break", "continue"):
            self.toma()
            self.toma(";")
            return [v]
        if v == "return":
            self.toma()
            e = None if self.ve() == ";" else self.expresion()
            self.toma(";")
            return ["return", e]
        if v in ("using", "do", "goto", "try", "throw", "delete"):
            raise NoSe(v)
        r = self.declaracion() if self.es_declaracion() else ["expr", self.expresion()]
        self.toma(";")
        return r

    def es_declaracion(self):
        v = self.ve()
        if v in MODIFICADORES or (v in TIPOS and self.ve(1) != "("):
            return True
        # Un tipo cualquiera seguido de un nombre: `Tipo nombre`, `Tipo* nombre`, `Tipo& nombre`.
        if self.clase() == "id":
            j = 1
            while self.ve(j) in ("*", "&", "const"):
                j += 1
            return self.clase(j) == "id" and self.ve(j + 1) in ("=", ";", "[", "(", "{", ",") and (j == 1 or self.ve(j + 1) == "=")
        return False

    def declaracion(self):
        tipo = []
        while self.ve() in MODIFICADORES:
            tipo.append(self.toma())
        if not (tipo and tipo[-1] in ("unsigned", "signed") and self.ve() not in TIPOS):
            if self.clase() != "id":
                raise NoSe("declaracion")
            tipo.append(self.toma())
        while self.ve() in TIPOS or self.ve() in MODIFICADORES:
            tipo.append(self.toma())
        if self.ve() == "<":
            raise NoSe("plantilla")
        lista = []
        while True:
            puntero = ""
            while self.ve() in ("*", "&", "const"):
                puntero += self.toma()
            if self.clase() != "id":
                raise NoSe("nombre de variable")
            n, dims, ini = self.toma(), [], None
            while self.si("["):
                dims.append(None if self.ve() == "]" else self.expresion())
                self.toma("]")
            if self.si("="):
                ini = self.inicio()
            elif self.ve() == "{":
                ini = self.inicio()
            elif self.si("("):
                ini = ["llama", ["id", tipo[-1]], self.argumentos()]
            lista.append([puntero, n, dims, ini])
            if not self.si(","):
                return ["decl", [[n, p, d, i, tipo] for p, n, d, i in lista]]

    def inicio(self):
        if self.ve() != "{":
            return self.asignacion()
        self.toma("{")
        r = []
        while not self.si("}"):
            if self.ve() == ".":
                self.toma()
                n = self.toma()
                self.toma("=")
                r.append([n, self.inicio()])
            else:
                r.append(self.inicio())
            self.si(",")
        return ["lista", r]

    # Expresiones
    def expresion(self):
        e = self.asignacion()
        while self.si(","):
            e = ["coma", e, self.asignacion()]
        return e

    def asignacion(self):
        a = self.ternario()
        if self.ve() in ASIGNA:
            op = self.toma()
            return ["asigna", op, a, self.inicio()]
        return a

    def ternario(self):
        c = self.binaria(0)
        if self.si("?"):
            a = self.asignacion()
            self.toma(":")
            return ["?:", c, a, self.asignacion()]
        return c

    def binaria(self, n):
        if n == len(NIVEL):
            return self.unaria()
        a = self.binaria(n + 1)
        while self.ve() in NIVEL[n]:
            op = self.toma()
            a = ["bin", op, a, self.binaria(n + 1)]
        return a

    def es_molde(self):
        """`(float)`, `(const int)`, `(BYTE*)`..."""
        j = 1
        while self.ve(j) in MODIFICADORES or self.ve(j) in TIPOS or (self.ve(j) == "*" and j > 1):
            j += 1
        if j > 1 and self.ve(j) == ")":
            return True
        # Un puntero a cualquier clase.
        return self.clase(1) == "id" and self.ve(2) == "*" and self.ve(3) == ")" and self.clase(4) == "id"

    def unaria(self):
        v = self.ve()
        if v in ("-", "+", "!", "~", "*", "&"):
            self.toma()
            return ["un", v, self.unaria()]
        if v in ("++", "--"):
            self.toma()
            return ["mas", v, self.unaria(), False]
        if v == "(" and self.es_molde():
            self.toma()
            t = []
            while not self.si(")"):
                t.append(self.toma())
            return ["molde", t, self.unaria()]
        return self.postfija()

    def argumentos(self):
        r = []
        while not self.si(")"):
            r.append(self.inicio())
            self.si(",")
        return r

    def postfija(self):
        g, v = self.f[self.i] if self.i < len(self.f) else (None, None)
        if g == "num":
            self.toma()
            t = v.rstrip("uUlL") if v[:2].lower() == "0x" else v.rstrip("fFuUlL")
            e = ["n", int(t, 16)] if t[:2].lower() == "0x" else ["n", float(t) if re.search(r"[.eE]", t) or v[-1] in "fF" else int(t)]
        elif g == "txt":
            self.toma()
            e = ["txt", v]
        elif v == "(":
            self.toma()
            e = self.expresion()
            self.toma(")")
        elif v == "[":
            raise NoSe("lambda")
        elif g == "id":
            self.toma()
            if v in ("static_cast", "std::max", "std::min", "std::clamp", "reinterpret_cast", "const_cast") and self.ve() == "<":
                self.toma()
                t = []
                while not self.si(">"):
                    t.append(self.toma())
                if v.endswith("_cast"):
                    self.toma("(")
                    e = self.expresion()
                    self.toma(")")
                    return self.cola(["molde", t, e])
            if v in ("float", "int") and self.ve() == "(":
                self.toma()
                e = self.expresion()
                self.toma(")")
                return self.cola(["molde", [v], e])
            e = ["id", v]
        else:
            raise NoSe(f"expresion en {v!r}")
        return self.cola(e)

    def cola(self, e):
        while True:
            v = self.ve()
            if v == "[":
                self.toma()
                e = ["[]", e, self.expresion()]
                self.toma("]")
            elif v in (".", "->"):
                self.toma()
                e = [".", e, self.toma()]
            elif v == "(":
                self.toma()
                e = ["llama", e, self.argumentos()]
            elif v in ("++", "--"):
                self.toma()
                e = ["mas", v, e, True]
            else:
                return e


def analizar(s):
    a = Analizador(s)
    r = a.sentencias()
    return r


DEFINE = re.compile(r"(?:^|\n|\}|;)[ \t]*(?:static\s+|inline\s+|const\s+|constexpr\s+)*(?:[\w:]+[\s*&]+)+?((?:\w+::)*\w+)\s*\(([^(){};]*)\)\s*(?:const\s*)?(?:noexcept\s*)?\{")


def cierre(s, i):
    n = 0
    for j in range(i, len(s)):
        n += (s[j] == "{") - (s[j] == "}")
        if n == 0:
            return j
    raise NoSe("llave sin cerrar")


def indice(textos):
    """{nombre: [(calificado, archivo, parametros, cuerpo)]} de todas las funciones."""
    r = {}
    for archivo, s in textos.items():
        i = 0
        while m := DEFINE.search(s, i):
            i = m.end()
            n = m[1]
            if n.split("::")[-1] in ("if", "for", "while", "switch", "return", "else") or re.match(r"\s*(?:else|return)\b", m[0].lstrip("};\n")):
                continue
            try:
                fin = cierre(s, m.end() - 1)
            except NoSe:
                continue
            r.setdefault(n.split("::")[-1], []).append((n, archivo, m[2], s[m.end():fin]))
            i = fin
    return r
