"""Las palabras rotas de `QuestWords_spn.bmd`: `crates/datos/reglas/palabras_rotas.json`.

El archivo en espanol del juego perdio cada letra con acento y la que le sigue: las dos quedaron en un `?`. Aqui se busca
la palabra entera en el vocabulario de los demas textos en espanol; lo que no aparece esta escrito a mano. Solo se guarda
la lista de palabras, no los textos."""
import collections, glob, json, re, struct, sys
from pathlib import Path
from xml.etree import ElementTree

raiz = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).resolve().parents[2] / 'MuMain/src')
L = 'A-Za-zÁÉÍÓÚÑÜáéíóúñü'
CLAVE = bytes([0xFC, 0xCF, 0xAB])


def claro(b):
    return bytes(c ^ CLAVE[i % 3] for i, c in enumerate(b))


b, i, textos = (raiz / 'bin/Data/Local/Spn/QuestWords_spn.bmd').read_bytes(), 0, []
while i + 6 <= len(b):
    _, largo = struct.unpack('<ih', claro(b[i:i + 6]))
    textos.append(claro(b[i + 6:i + 6 + largo]).split(b'\0')[0].decode('cp1252', 'replace'))
    i += 6 + largo

voc = collections.Counter()
for f in (raiz / 'Localization').glob('*.es.resx'):
    for d in ElementTree.parse(f).iter('value'):
        voc.update(w.lower() for w in re.findall(f'[{L}]+', d.text or ''))
def valores(x):
    if isinstance(x, dict):
        if isinstance(x.get('es'), str):
            voc.update(w.lower() for w in re.findall(f'[{L}]+', x['es']))
        for v in x.values(): valores(v)
    elif isinstance(x, list):
        for v in x: valores(v)
for f in (raiz / 'bin/Data').rglob('*.json'):
    try: valores(json.loads(f.read_text(encoding='utf-8-sig')))
    except ValueError: pass
for t in textos:
    voc.update(w.lower() for w in re.findall(f'(?<![{L}?])[{L}]+(?![{L}?])', t))

MANO = dict(p.split('=') for p in '''Pru?ate=Pruébate|deber?s=deberás|b?quedas=búsquedas|Aceptar?el=Aceptaré el|cacer?=cacería|D?ame=Déjame|Re?ete=Reúnete|Adaptaci?=Adaptación
Vig?s=Vigías|Perm?eme=Permíteme|Aseg?ate=Asegúrate|aseg?ate=asegúrate|alg?=algún|obst?ulo=obstáculo|C?lopes=Cíclopes|qu?implica=qué implica|cu?do=cuándo|fortalecer?tus=fortalecerá tus
G?ems=Gólems|?eas=áreas|vac?s=vacías|compa?ros=compañeros|compa?ro=compañero|Continuaci?=Continuación|servir?much?imo=servirá muchísimo|Aceptar?tu=Aceptaré tu|cercan?s=cercanías
tomar?mucho=tomará mucho|f?ilmente=fácilmente|asign?dola=asignándola|s?perfectamente=sé perfectamente|deber?n=deberán|est?saliendo=está saliendo|Confrontaci?=Confrontación
Extra?=Extraña|extra?=extraño|contin?n=continúen|?timamente=Últimamente|b?icos=básicos|?icas=únicas|?icos=únicos|probar?para=probará para|aut?tico=auténtico|ser?dif?il=será difícil
Pavorterror?icos=Pavorterroríficos|Sombr?s=Sombrías|expedici?=expedición|mal?olas=malévolas|p?didas=pérdidas|inform?que=informó que|Qu?opinas=Qué opinas|Qu?excitante=Qué excitante
Pong?onos=Pongámonos|cu?tos=cuántos|Cu?tos=Cuántos|a?dir=añadir|?timo=último|?timos=últimos|equ?ala=equípala|Equ?alo=Equípalo|ense?r?la=enseñaré la|Qu?bot=Qué botón|pedir?en=pediré en
O?que=Oí que|sugiri?la=sugirió la|acept?=aceptó|flaque?=flaqueó|volvi?a=volvió a|enga?do=engañado|entregar?un=entregará un|sucumbi?a=sucumbió a|debi?haber=debió haber|ocult?m=ocultó m
elimin?a=eliminó a|form?la=formó la|evadi?ese=evadió ese|sacrific?por=sacrificó por|raz?=razón|revelar?un=revelará un|pos?sus=posó sus|corrompi?el=corrompió el|transform?en=transformó en
astron?icas=astronómicas|engendr?dose=engendrándose|erigi?el=erigió el|decidi?crear=decidió crear|r?idos=rápidos|distribuci?=distribución|Arque?ogo=Arqueólogo|descubri?que=descubrió que
rob?los=robó los|form?un=formó un|enfrent?con=enfrentó con|crec?=crecía|desapareci?y=desapareció y|dej?at?itos=dejó atónitos|est?custodiado=está custodiado|problem?icos=problemáticos
problem?icas=problemáticas|est?aumentando=está aumentando|Det?=Detén|mal?ica=maléfica|guada?s=guadañas|mort?era=mortífera|ni?s=niños|explicar?los=explicaré los|t?nicas=técnicas
intent?oslo=intentémoslo|ense?rte=enseñarte|ense?r?lo=enseñaré lo|Acabar?este=Acabará este|explicar?m=explicaré m|est?dividida=está dividida|determinar?sus=determinará sus
?ta=Ésta|registrar?autom?icamente=registrará automáticamente|?il=útil|Expl?ame=Explícame|pareci?dif?il=pareció difícil|n?bralo=nómbralo|descr?emelas=descríbemelas|espl?didas=espléndidas
conf?n=confían|Aprend?una=Aprendí una|fant?tico=fantástico|estar?orgullosa=estará orgullosa|importar?si=importará si|tomar?los=tomará los|May?culas=Mayúsculas|a?de=añade|termin?el=terminó el
entristeci?por=entristeció por|imbuy?anillos=imbuyó anillos|entreg?a=entregó a|pr?tica=práctica|desapareci?en=desapareció en|motiv?a=motivó a|romper?y=romperá y|volver??ems=volverá ítems
ense?r?a=enseñaré a|C?prale=Cómprale|tr?las=tráelas|caus?todo=causó todo|mat?pero=mató pero|result?ser=resultó ser|provocaci?=provocación|sellar?Kundun=sellará Kundun|pensar?mejor=pensaré mejor
T?abandonaste=Tú abandonaste|arist?rata=aristócrata|estar?aqu?para=estaré aquí para|mism?imo=mismísimo|di?ogo=diálogo|var?n=varían|gestaci?=gestación|servir?para=servirá para|entr?ate=entrénate
form?para=formó para|Oig?oslo=Oigámoslo|parecer?cada=parecerá cada|erradicaci?=erradicación|volvi?dose=volviéndose|solicit?ayudar=solicitó ayudar|pidi?que=pidió que|cr?ica=crítica
est?corrompiendo=está corrompiendo|volvi?dolos=volviéndolos|est?demostrando=está demostrando|Recib??denes=Recibí órdenes|movilizaci?=movilización|fortificaci?=fortificación|mec?icos=mecánicos
Vi?dose=Viéndose|tensi?=tensión|dispersi?=dispersión|Apres?ate=Apresúrate|telara?s=telarañas|m?eras=míseras|l?ida=lúcida|comunicaci?=comunicación|espor?ica=esporádica|t?ems=tótems
exploraci?=exploración|dif?iles=difíciles|f?icamente=físicamente|est?bloqueando=está bloqueando|acumul?dose=acumulándose|Cacer?=Cacería|L?eres=Líderes|a?=aún|s?como=sí, como|m?luego=mí luego
m?para=mí para|t?eres=tú eres|?em=ítem|?ems=ítems|?aro=Ícaro|n?ero=número|sab?=sabía|necesitar?=necesitarás|podr?=podrás|har?la=haré la|m?=más|S?iros=Sátiros|ocultar?=ocultará|cu?=cuál|Cu?=Cuál
all?=allá|all?de=allá de|all?del=allá del|all?afuera=allá afuera|aqu?=aquí|as?=así|qu?=qué|Qu?=Qué|est?=está|Est?=Está|estar?=estará|ver?=verás|ser?=será|Ser?=Será|dar?=daré|Dar?=Daré|ir?=iré|Ir?=Iré|deber?=deberás|habr?=habrá|tendr?=tendrás
da?=daño|hab?=había|exist?=existía|ten?=tenía|pod?=podía|enfrentar?=enfrentarás|ayudar?=ayudaré|gustar?=gustaría|pens?=pensé|recib?=recibí|acabar?=acabaré|cuidar?=cuidaré|¿Aceptar?=Aceptarás|¿ser?=serás|¿Ir?=Irás|¿podr?=podrás|Aceptar?=Aceptaré'''.replace('\n', '|').split('|'))

rotas = collections.Counter(m for t in textos for m in re.findall(f'(?:[{L}]*\\?)+[{L}]*', t) if re.search(f'[{L}]', m))
# Las que empiezan por `¿` valen solo en medio de una pregunta.
salida, sin = {k: v for k, v in MANO.items() if k.startswith('¿')}, []
for m in rotas:
    if m in MANO:
        salida[m] = MANO[m]
        continue
    antes, _, tras = m.partition('?')
    cerca = []
    for v in 'áéíóúñü':
        cerca += [(voc[(antes + v + x + tras).lower()], antes + v + x + tras) for x in 'abcdefghijlmnopqrstuvxyz']
        if antes + v and (not tras or tras.lower() in voc):
            cerca.append((voc[(antes + v).lower()] / 2, antes + v + (' ' + tras if tras else '')))
    mejor = max(cerca) if m.count('?') == 1 else (0, '')
    # Una palabra entera con `?` al final es casi siempre el final de una pregunta.
    if mejor[0] and not (not tras and voc[antes.lower()] > mejor[0]):
        salida[m] = mejor[1]
    elif tras or antes.lower() not in voc:
        sin.append(m)
(Path(__file__).resolve().parents[1] / 'crates/datos/reglas/palabras_rotas.json').write_text(json.dumps(salida, ensure_ascii=False, indent=0, sort_keys=True) + '\n', encoding='utf-8', newline='\n')
print(len(rotas), 'rotas,', len(salida), 'arregladas; quedan:', ' '.join(sin))
