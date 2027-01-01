"""Saca del cliente original los nombres y avisos de cada mezcla, en los dos idiomas: `crates/datos/reglas/mezclas.json`.

Las recetas en si las comprueba el servidor; aqui solo estan los textos que las acompanan."""
import json, re, sys
from pathlib import Path
from xml.etree import ElementTree

raiz = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).resolve().parents[2] / 'MuMain/src')
textos = {d.get('name'): d.findtext('value', '') for d in ElementTree.parse(raiz / 'Localization/Game.es.resx').iter('data')}
ingles = {d.get('name'): d.findtext('value', '') for d in ElementTree.parse(raiz / 'Localization/Game.en.resx').iter('data')}
codigo = (raiz / 'source/Data/GameData/MixData/MixRecipeTexts.cpp').read_text(encoding='utf-8')
clave = lambda n: re.sub(r'[\W_]', '', n).lower()
por_clave = {clave(k): v for k, v in {**ingles, **textos}.items()}
en_clave = {clave(k): v for k, v in ingles.items()}
claves = re.findall(r'\{(\d+), &I18N::Game::(\w+)\}', codigo)
numero = {int(n): por_clave.get(clave(k), '') for n, k in claves}
en_ingles = {int(n): en_clave.get(clave(k), '') for n, k in claves}
# La traduccion oficial es automatica y confunde: los nombres se escriben aqui. Lo que falte sale con el texto oficial.
NOMBRES = {
    2: 'Invitación a la Plaza del Diablo', 3: 'Objeto +10', 4: 'Objeto +11', 5: 'Dinorant', 6: 'Fruta', 7: 'Alas de segundo nivel', 8: 'Capa de invisibilidad',
    11: 'Alas de primer nivel', 15: 'Poción de bendición', 16: 'Poción de alma', 17: 'Piedra de vida', 22: 'Objeto +12', 23: 'Objeto +13', 24: 'Capa del Señor',
    38: 'Pluma de cóndor', 39: 'Alas de tercer nivel', 49: 'Objeto +14', 50: 'Objeto +15', 1: 'Arma del caos', 13: 'Revivir al Caballo Oscuro', 14: 'Revivir al Cuervo Oscuro',
}
salida = {}
for r in json.loads((raiz / 'bin/Data/Mix/MixRecipes.json').read_text(encoding='utf-8-sig'))['recipes']:
    l = salida.setdefault(r['mixType'], {})
    l.setdefault(str(r['id']), {
        'es': NOMBRES.get(r['id']) or ' '.join(numero[n] for n in r['name']),
        'en': ' '.join(en_ingles[n] for n in r['name']),
        'peligrosa': bool(r.get('description')),
    })
faltan = [n for n, t in numero.items() if not t]
assert not faltan, faltan
destino = Path(__file__).resolve().parents[1] / 'crates/datos/reglas/mezclas.json'
destino.write_text(json.dumps(salida, ensure_ascii=False, indent=1) + '\n', encoding='utf-8', newline='\n')
print(sum(map(len, salida.values())), 'mezclas')
