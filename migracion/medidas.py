"""Resume `medidas.csv` de un recorrido: python migracion/medidas.py capturas/mapas2/medidas.csv"""
import csv
import sys

r = list(csv.DictReader(open(sys.argv[1], encoding="utf-8"), delimiter=";"))
for v in sorted({a["vuelta"] for a in r}):
    x = [a for a in r if a["vuelta"] == v]
    ok = [a for a in x if not a["error"]]

    def f(k):
        return [float(a[k]) for a in ok]

    print(f"vuelta {v}: {len(ok)} de {len(x)} lugares | carga media {sum(f('carga_ms')) / len(ok):.0f} ms, peor {max(f('carga_ms')):.0f} | "
          f"fotograma medio {sum(f('fotograma_ms')) / len(ok):.2f} ms, peor {max(f('fotograma_ms')):.2f}, p99 peor {max(f('p99_ms')):.2f} | "
          f"memoria: primera {x[0]['memoria_mb']}, ultima {x[-1]['memoria_mb']}, maxima {max(f('memoria_mb')):.0f} MB | vivos en el ultimo: {x[-1].get('recursos')}")
u = [a for a in r if not a["error"] and a["vuelta"] == max(b["vuelta"] for b in r)]
print("mas lentos en cargar:", sorted(((float(a["carga_ms"]), a["mapa"]) for a in u), reverse=True)[:4])
print("mas pesados:", sorted(((float(a["p99_ms"]), a["mapa"], a["piezas"]) for a in u), reverse=True)[:4])
