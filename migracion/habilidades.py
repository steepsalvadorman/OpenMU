"""Genera `crates/datos/reglas/habilidades.json`: como se usa cada habilidad, segun el servidor."""
import json
import pathlib
import re

RAIZ = pathlib.Path(__file__).resolve().parent.parent
S = RAIZ.parent / "OpenMU/src/Persistence/Initialization"
numeros = {k: int(v) for k, v in re.findall(r"^\s*(\w+) = (\d+),", (S / "Skills/SkillNumber.cs").read_text(encoding="utf-8-sig"), re.M)}
t = next(p for p in (S / "VersionSeasonSix").rglob("*.cs") if "class SkillsInitializer" in p.read_text(encoding="utf-8-sig")).read_text(encoding="utf-8-sig")
tabla = {}
for nombre, resto in re.findall(r"CreateSkill\(SkillNumber\.(\w+),(.*?)\);", t, re.S):
    tipo = re.search(r"skillType: SkillType\.(\w+)", resto)
    meta = re.search(r"skillTarget: SkillTarget\.(\w+)", resto)
    tabla[numeros[nombre]] = {"tipo": tipo.group(1) if tipo else "DirectHit", "a": meta.group(1) if meta else ""}
(RAIZ / "crates/datos/reglas/habilidades.json").write_text(json.dumps(dict(sorted(tabla.items())), indent=0) + "\n", encoding="utf-8", newline="\n")
import collections
print(len(tabla), collections.Counter((v["tipo"], v["a"]) for v in tabla.values()).most_common(14))
