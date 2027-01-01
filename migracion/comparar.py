"""Compara dos volcados del detalle de los objetos: el del original (`tooltip-snapshot`) y el de `cargo run --example volcado`.

  python migracion/comparar.py original.txt nuestro.txt
"""
import collections
import difflib
import re
import sys


def leer(p):
    d, k = {}, None
    for l in open(p, encoding="utf-8"):
        l = l.rstrip("\n")
        if l.startswith("  "):
            d[k].append(l)
        else:
            k = l
            d[k] = []
    return d


a, b = leer(sys.argv[1]), leer(sys.argv[2])
mal, tipos, objetos = 0, collections.Counter(), collections.defaultdict(set)
for k in a.keys() | b.keys():
    x, y = a.get(k, ["FALTA"]), b.get(k, ["FALTA"])
    if x == y:
        continue
    mal += 1
    for l in difflib.ndiff(x, y):
        if l[0] in "+-":
            t = re.sub(r"\d+", "#", l)
            tipos[t] += 1
            objetos[t].add(k.split()[0])
print(f"{len(a)} del original, {len(b)} nuestros, {mal} distintos")
for t, n in tipos.most_common(int(sys.argv[3]) if len(sys.argv) > 3 else 40):
    print(f"{n:6} {len(objetos[t]):4} obj. {sorted(objetos[t])[0]:7} {t}")
