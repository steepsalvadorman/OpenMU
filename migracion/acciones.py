"""Genera `src/acciones.rs`, los numeros de las acciones del jugador, desde el enum del cliente original."""
import pathlib
import re

RAIZ = pathlib.Path(__file__).resolve().parent.parent
t = (RAIZ.parent / "MuMain/src/source/Core/Globals/_enum.h").read_text(encoding="utf-8", errors="replace")
i = t.index("PLAYER_SET,")
b = t[t.rindex("{", 0, i) + 1:t.index("};", i)]
# Ese bloque no se compila: nadie define su macro.
b = re.sub(r"#ifdef YDG_ADD_SKILL_RIDING_ANIMATIONS.*?#endif[^\n]*", "", b, flags=re.S)
b = re.sub(r"//[^\n]*", "", b)
assert "#" not in b, "el enum tiene otra condicion"
n, d = -1, {}
for x in filter(None, (x.strip() for x in b.split(","))):
    k, _, v = (y.strip() for y in x.partition("="))
    n = (d[v] if v in d else int(v, 0)) if v else n + 1
    d[k] = n
# El original fija este numero con un `static_assert`.
assert d["PLAYER_POINT_DANCE"] == 227
lineas = [f"pub const {k.removeprefix('PLAYER_')}: usize = {v};" for k, v in d.items() if k.startswith("PLAYER_")]
(RAIZ / "src/acciones.rs").write_text(
    "//! Las acciones del jugador por su numero en `Player.glb`, generadas por `migracion/acciones.py`. No editar.\n"
    "#![allow(dead_code)]\n\n" + "\n".join(lineas) + "\n", encoding="utf-8", newline="\n")
print(len(lineas), "acciones; la ultima,", d["MAX_PLAYER_ACTION"] - 1)
