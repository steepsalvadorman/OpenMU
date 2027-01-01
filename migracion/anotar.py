"""Anota en estado.json los mensajes de red segun lo que usa el programa.

Un mensaje que el juego atiende y que la prueba contra el servidor real comprueba esta hecho. Los demas ya se leen y se
escriben igual que en C#, pero el juego todavia no hace nada con ellos: quedan a medias.
"""
import json
import pathlib

AQUI = pathlib.Path(__file__).resolve().parent
VIVA = "crates/red/tests/servidor.rs::dos_jugadores_se_ven_y_caminan"
HECHOS = """CS:Hello CS:ServerListRequest CS:ServerListResponse CS:ConnectionInfoRequest CS:ConnectionInfo C2S:LoginLongPassword
C2S:RequestCharacterList C2S:SelectCharacter C2S:ClientReadyAfterMapChange C2S:WalkRequest C2S:Ping S2C:GameServerEntered
S2C:LoginResponse S2C:CharacterListExtended S2C:AddCharacterToScopeExtended S2C:MapObjectOutOfScope
S2C:ObjectWalkedExtended S2C:CharacterCreationFailed""".split()
NOTAS = {
    "S2C:CharacterInformationExtended": "Entra en el mapa y la casilla. Falta mostrar vida, experiencia y atributos.",
    "S2C:AddNpcsToScope": "Aparecen y caminan. Falta pelear y hablar con ellos.",
    "S2C:ObjectMoved": "Recoloca a los actores. Falta una prueba propia.",
    "S2C:MapChangedExtended": "Cambia de mapa. Falta una prueba propia.",
    "S2C:RespawnAfterDeathExtended": "Lleva al heroe a su sitio. Falta una prueba propia.",
    "S2C:CharacterCreationSuccessful": "Probado a mano en el juego: el personaje aparece en la lista. Falta una prueba automatica.",
    "C2S:CreateCharacter": "Probado a mano que se crea, y con una prueba que un nombre repetido se rechaza.",
}
ruta = AQUI / "estado.json"
estado = json.loads(ruta.read_text(encoding="utf-8"))
items = json.loads((AQUI / "inventario.json").read_text(encoding="utf-8"))["items"]
for clave in items:
    if not clave.startswith("paquete:"):
        continue
    corto = clave.removeprefix("paquete:")
    if estado.get(clave, {}).get("estado") == "hecho" and corto not in HECHOS:
        continue
    if corto in HECHOS:
        estado[clave] = {"estado": "hecho", "prueba": VIVA}
    else:
        nota = "Se lee o se escribe igual que en C# (crates/red/tests/paridad.rs). El juego aun no lo usa."
        estado[clave] = {"estado": "parcial", "nota": NOTAS.get(corto, nota)}
ruta.write_text(json.dumps(estado, ensure_ascii=False, indent=1) + "\n", encoding="utf-8", newline="\n")
