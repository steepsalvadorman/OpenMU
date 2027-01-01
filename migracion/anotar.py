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
# Comprobados por la segunda prueba contra el servidor, y usados por el juego.
OBJETOS = "crates/red/tests/servidor.rs::la_mochila_el_suelo_el_chat_y_los_viajes"
HECHOS_OBJETOS = """S2C:CharacterInventory S2C:ItemMoved S2C:ItemsDropped S2C:ItemAddedToInventory S2C:ChatMessage S2C:MapChangedExtended
C2S:ItemMoveRequestExtended C2S:DropItemRequest C2S:PickupItemRequest C2S:PublicChatMessage C2S:WarpCommandRequest""".split()
JUGADOS = """C2S:HitRequest C2S:TargetedSkill C2S:TalkToNpcRequest C2S:CloseNpcRequest C2S:BuyItemFromNpcRequest
C2S:SellItemToNpcRequest C2S:ConsumeItemRequest C2S:IncreaseCharacterStatPoint C2S:CreateCharacter S2C:CharacterCreationSuccessful
S2C:ObjectHitExtended S2C:ObjectGotKilled S2C:ExperienceGainedExtended S2C:CharacterLevelUpdateExtended S2C:CurrentStatsExtended
S2C:MaximumStatsExtended S2C:CharacterStatIncreaseResponseExtended S2C:InventoryMoneyUpdate S2C:MoneyDroppedExtended
S2C:ItemDropRemoved S2C:ItemRemoved S2C:ItemDurabilityChanged S2C:NpcWindowResponse S2C:StoreItemList S2C:ItemBought
S2C:NpcItemSellResult S2C:ServerMessage S2C:SkillListUpdate S2C:WarpListExtended S2C:LogoutResponse S2C:ObjectAnimation""".split()
NOTAS = {
    "C2S:AreaSkill": "El juego la envia al lanzar una habilidad de area. Falta probarla contra el servidor.",
    "S2C:CharacterInformationExtended": "Entra en el mapa y da vida, experiencia y atributos. Falta una prueba de todos sus campos.",
    "S2C:AddNpcsToScope": "Aparecen, caminan, pelean y abren tiendas. Faltan los demas dialogos.",
    "S2C:ObjectMoved": "Recoloca a los actores. Falta una prueba propia.",
    "S2C:RespawnAfterDeathExtended": "Lleva al heroe a su sitio. Falta una prueba propia.",
}
ruta = AQUI / "estado.json"
estado = json.loads(ruta.read_text(encoding="utf-8"))
items = json.loads((AQUI / "inventario.json").read_text(encoding="utf-8"))["items"]
for clave in items:
    if not clave.startswith("paquete:"):
        continue
    corto = clave.removeprefix("paquete:")
    if corto in HECHOS:
        estado[clave] = {"estado": "hecho", "prueba": VIVA}
    elif corto in HECHOS_OBJETOS:
        estado[clave] = {"estado": "hecho", "prueba": OBJETOS}
    elif corto in JUGADOS:
        estado[clave] = {"estado": "parcial", "nota": "El juego lo usa y se probo jugando contra el servidor. Falta una prueba automatica."}
    else:
        nota = "Se lee o se escribe igual que en C# (crates/red/tests/paridad.rs). El juego aun no lo usa."
        estado[clave] = {"estado": "parcial", "nota": NOTAS.get(corto, nota)}
ruta.write_text(json.dumps(estado, ensure_ascii=False, indent=1) + "\n", encoding="utf-8", newline="\n")
