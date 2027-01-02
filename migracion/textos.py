"""Saca del cliente original las frases que usa el juego, tal cual, en los dos idiomas: crates/datos/reglas/textos.json.

El original las llama por un nombre que sale del texto en ingles: "Increase strength +%d" es IncreaseStrengthD.
"""
import json
import pathlib
import re
import xml.etree.ElementTree as E

AQUI = pathlib.Path(__file__).resolve().parent
TEXTOS = AQUI.parent.parent / "MuMain/src/Localization"
SALIDA = AQUI.parent / "crates/datos/reglas/textos.json"
# Los nombres que busca crates/datos. Los que pide el juego con txt() y con() se sacan solos de src/.
NOMBRES = """Excellent Set ItemOptionInfo Socket NoItemApplication SocketDS BonusSocketOption ElementS LevelD
Fire Water Ice Wind Lightning Earth Unique
AttackSucessRateIncreaseD AdditionalDamageD DefenseSuccessRateIncreaseD DefensiveSkillD MaxHPIncreaseD MaxSDIncreaseD
SDAutoRecovery SDRecoveryRateIncreaseD
IncreaseStrengthD IncreaseAgilityD IncreaseEnergyD IncreaseStaminaD IncreaseCommandD IncreaseMinDamageD IncreaseMaxDamageD
IncreaseWizardryDmgD IncreaseDamageD957 IncreaseDamageSuccessRateD IncreaseDefensiveSkillD IncreaseMaxLifeD IncreaseMaxManaD
IncreaseMaxAGD IncreaseAGIncreaseRateD IncreaseCriticalDamageRateD IncreaseCriticalDamageD IncreaseExcellentDamageRateD
IncreaseExcellentDamageD IncreaseSkillAttackingRateD DoubleDamageRateD IgnoreEnemiesDefensiveSkillD
IncreaseDefensiveSkillWhenUsingShieldWeaponsD IncreaseDamageWhenUsingTwoHandedWeaponsD
IceAttributeSkillIncreaseDamageD PoisonAttributeSkillIncreaseDamageD LightningAttributeSkillIncreaseDamageD
FireAttributeSkillIncreaseDamageD EarthAttributeSkillIncreaseDamageD WindAttributeSkillIncreaseDamageD
WaterAttributeSkillIncreaseDamageD IncreaseAttributeDamage
DefendSkillManaD FallingSlashSkillManaD LungeSkillManaD UppercutSkillManaD CycloneCuttingSkillManaD SlashingSkillManaD
TripleShotSkillManaD _4ShotSkillManaD PowerSlashSkillManaD RaidSkillManaD LongSpearSkillManaD ForceWaveSkillManaD
EarthShakeSkillManaD PlasmaStormSkillManaD ExplosionSkillManaD RequiemManaD PollutionSkillManaD KillingBlowManaD
BeastUppercutManaD PhoenixShotManaD KnightSpecificSkill DarkLordExclusiveSkill
AbsorbDAdditionalDamage MaxAGDIncreased IncreaseAttackingWizardrySpeedD IncreaseDamageD
IncreaseFinalDamageD AbsorbFinalDamageD IncreaseSpeed AddedDOfLife AddedDOfMana AddedDAttack AddedDWizardry GoldenFenrir
ExclusiveEditionOnlyGivenToMUHeroes CanSummonTheFenrirWhenEquipped SkillsWillImproveThroughUpgrading
DarkWizard SoulMaster GrandMaster DarkKnight BladeKnight BladeMaster Elf MuseElf HighElf MagicGladiator DualMaster DarkLord
LordEmperor Summoner BloodySummoner DimensionMaster RageFighter FistMaster
ResetPointD ResetsTheStatus ItCanBeUsedWithItemRemoved CanBeEquippedByS RememberTheLocationOfOneSDeath
ItSASignInfusedWithTracesOfDimensions CollectFiveAndTheSignsWillAutomatically TransformIntoAMirrorOfDimensions DD
YouNeedDMoreToCreateAMirrorOfDimensions ChaosCastle Level MinLevel Cost MasterLevel RightClickToEnter Kalima
MagicStoneWillAppearWhenYouThrowItInTheScreen OnlyAboveLevelDCanUse CanCreateLostMap DIsLackingToCreateLostMap
Day Hour Minute Second LessThan1Minutes SellingPriceS PurchasingPriceSS YouAreShortOfZen RightClickForPriceSetting
ReinforcementOptionError SendScreenshotsWithTheReport
DarkHorse DarkRaven ExpUU LifeD MinimumLevelRequirementD LackingD CharismaRequirementD IncreaseDPossibleAttackDistance
DmgRateDDD AttackSpeedD RepairingCostS DurabilityDD Skill Option Luck SystemEsc HelpF1 GuildG MoveM MapTab GensInfoB""".split()


def apodo(n):
    """El nombre en el codigo de una frase: cada palabra con mayuscula inicial y sin signos."""
    if re.fullmatch(r"[A-Za-z_]\w*", n) and n != n.lower():
        return n
    p = "".join(x[:1].upper() + x[1:] for x in re.findall(r"[A-Za-z0-9]+", n))
    return "_" + p if p[:1].isdigit() else p


def del_juego():
    """Cada nombre entre comillas dentro de un txt(...) o un con(...)."""
    for f in (AQUI.parent / "src").rglob("*.rs"):
        yield from re.findall(r'\b(?:txt|con)\(\s*"(\w+)"', f.read_text())


def sueltos(conocidos):
    """Los nombres de frases que se eligen de una lista o de una condicion antes de llegar a txt()."""
    for f in [*(AQUI.parent / "src").rglob("*.rs"), *(AQUI.parent / "crates/datos/src").rglob("*.rs")]:
        yield from (n for n in re.findall(r'"([A-Z_]\w{2,})"', f.read_text()) if n in conocidos)


def leer(idioma):
    a = E.parse(TEXTOS / f"Game.{idioma}.resx")
    return {apodo(x.get("name")): x.findtext("value") for x in a.iter("data")}


if __name__ == "__main__":
    en, es = leer("en"), leer("es")
    NOMBRES = sorted({*NOMBRES, *del_juego(), *sueltos(en)})
    faltan = [n for n in NOMBRES if n not in en]
    if faltan:
        raise SystemExit(f"no estan: {faltan}")
    todo = {n: {"es": es.get(n) or en[n], "en": en[n]} for n in sorted(NOMBRES)}
    SALIDA.write_bytes((json.dumps(todo, ensure_ascii=False, indent=1) + "\n").encode())
    print(len(todo), "frases")
