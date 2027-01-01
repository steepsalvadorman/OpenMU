"""La imagen de cada destello del original (`Effects/SpriteTypes.json`): `crates/datos/reglas/sprites.json`."""
import json, re, sys
from pathlib import Path

raiz = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).resolve().parents[2] / 'MuMain/src')
codigo = ''.join(p.read_text(encoding='utf-8', errors='ignore') for c in ('Engine/Object', 'World') for p in sorted((raiz / 'source' / c).rglob('*.cpp')))
archivos = {}
for a, c in re.findall(r'LoadBitmap\(L"([^"]+)",\s*([A-Z0-9_]+(?:\s*\+\s*\d+)?)\s*,', codigo):
    archivos.setdefault(c.replace(' ', ''), a.replace('\\\\', '/'))
tipos = json.loads((raiz / 'bin/Data/Effects/SpriteTypes.json').read_text(encoding='utf-8-sig'))['types']
salida = {t['name']: archivos[t['code'].replace(' ', '')] for t in tipos if t['code'].replace(' ', '') in archivos}
(Path(__file__).resolve().parents[1] / 'crates/datos/reglas/sprites.json').write_text(json.dumps(salida, indent=1, sort_keys=True) + '\n', encoding='utf-8', newline='\n')
print(len(salida), 'de', len(tipos))
