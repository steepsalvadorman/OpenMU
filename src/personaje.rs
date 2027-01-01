//! La ventana del personaje: sus lineas, sus cuentas y el rotulo que se alterna con el servidor.

use crate::idioma::{codigo, con, txt};
use crate::{
    Datos,
    bolsa::Bolsa,
    charla::{MisHabilidades, Panel},
    combate::Ficha,
    detalle::Contador,
    mundo::{Fase, Red},
    pantallas::{Abierta, Pieza, Suceso},
    ventanas::{NATIVA, Tapa},
    vestuario::{Clase, clase, nombre_clase},
};
use bevy::prelude::*;
use mu_red::paquetes::envio;
use mu_rml::Valor;

const PANTALLA: &str = "character_info";
/// Los servidores de cada grupo de la lista.
const POR_GRUPO: u16 = 20;

/// Cuanto suben las ventanas pegadas al borde, en todas las del original.
pub const ARRIBA: f32 = -3.0;

/// El sitio de las ventanas pegadas al borde derecho.
pub fn al_borde() -> Node {
    Node { position_type: PositionType::Absolute, right: px(0), top: px(ARRIBA), width: px(190), height: px(429), ..default() }
}

/// La lista de servidores del cliente, para decir en cual se esta.
#[derive(Resource, Default)]
struct Rotulos(serde_json::Value);

#[derive(Component)]
struct Ventana;

pub struct PersonajePlugin;

impl Plugin for PersonajePlugin {
    fn build(&self, app: &mut App) {
        let r = app.world().get_resource::<Datos>().and_then(|d| std::fs::read_to_string(d.0.join("Local/ServerList.json")).ok());
        app.insert_resource(Rotulos(r.and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()).unwrap_or_default())).add_systems(
            Update,
            (
                atender,
                pintar.run_if(resource_exists::<Red>).run_if(resource_changed::<Panel>.or_else(resource_changed::<Ficha>).or_else(resource_changed::<Bolsa>).or_else(resource_changed::<MisHabilidades>)),
                alternar,
            )
                .chain()
                .run_if(in_state(Fase::Mundo)),
        );
    }
}

impl Rotulos {
    /// `[Valhalla-1 (no PvP Oro)]`, con las plantillas del original.
    fn titulo(&self, servidor: u16) -> String {
        let en = |v: &serde_json::Value| v.get(codigo()).or_else(|| v.get("en")).and_then(|t| t.as_str()).unwrap_or_default().to_owned();
        let (grupo, canal) = (servidor / POR_GRUPO, servidor % POR_GRUPO + 1);
        let (nada, canal_s) = (serde_json::Value::Null, canal.to_string());
        let dentro = |v: &serde_json::Value, k: &str| v.get(k).cloned().unwrap_or_default();
        let busca = |lista: &str, id: serde_json::Value| self.0.get(lista)?.as_array()?.iter().find(|x| x.get("id") == Some(&id));
        let g = busca("groups", grupo.into()).unwrap_or(&nada);
        let n = dentro(g, "name");
        let nombre = n.as_str().map_or_else(|| en(&n), str::to_owned);
        let c = dentro(&dentro(g, "channels"), &canal_s);
        let vip = busca("vipTypes", dentro(&c, "vip")).map_or(String::new(), |t| en(&dentro(t, "name")));
        let nombres = dentro(&self.0, "names");
        let pvp = en(&dentro(&nombres, if c.get("pvp").and_then(serde_json::Value::as_bool).unwrap_or(true) { "pvp" } else { "nonPvp" }));
        let plantilla = en(&dentro(&nombres, "characterInfo"));
        let t = plantilla.replace("{name}", &nombre).replace("{channel}", &canal.to_string()).replace("{pvp}", &pvp).replace("{vip}", &vip);
        // Lo que falta no deja ni su espacio.
        t.replace("( ", "(").replace(" )", ")").replace(" ()", "")
    }
}

/// Las probabilidades de las frutas segun las ya gastadas.
fn frutas(usadas: u16, tope: u16) -> u32 {
    match (u32::from(usadas) * 100).checked_div(u32::from(tope)).unwrap_or_default() {
        _ if usadas <= 10 => 100,
        0..=10 => 70,
        11..=30 => 60,
        31..=50 => 50,
        _ => 40,
    }
}

/// Una linea de las de debajo de cada atributo.
fn linea(texto: String, tono: &str) -> Valor {
    Valor::mapa([("text", Valor::from(texto)), ("source", tono.into()), ("hint", Valor::Numero(-1.0))])
}

fn datos(f: &Ficha, yo: &crate::mundo::Ficha, servidor: String, k: &mu_datos::detalle::Calculo) -> Valor {
    let c = clase(yo.aspecto.clase).0;
    let [dados, tope, quitados, tope_quitados] = if f.nivel > 9 { f.frutas } else { [0; 4] };
    let atributo = |i: usize| f.atributos.get(i).copied().map_or(0, i64::from) + k.extra.get(i).copied().unwrap_or_default();
    let tono = |si: bool| if si { "boosted" } else { "base" };
    let (fuerte, (menor, mayor)) = (tono(k.dos_armas), k.dano);

    let mut fuerza = vec![linea(if k.acierto > 0 { con("DmgRateDDD", &[&menor, &mayor, &k.acierto]) } else { con("DmgDD", &[&menor, &mayor]) }, fuerte)];
    if k.acierto_pk > 0 {
        fuerza.push(linea(if k.acierto_extra != 0 { con("AttackRateDD", &[&k.acierto_pk, &k.acierto_extra]) } else { con("AttackRateD", &[&k.acierto_pk]) }, fuerte));
    }
    let defensa = match (k.conjunto, k.bloqueo > 0) {
        (true, true) => con("DefenseRateDDD", &[&k.defensa, &k.bloqueo, &(k.bloqueo / 10)]),
        (true, false) => con("DefenseDD", &[&k.defensa, &k.defensa_conjunto]),
        (false, true) => con("DefenseRateDD", &[&k.defensa, &k.bloqueo]),
        (false, false) => con("DefenseD", &[&k.defensa]),
    };
    let velocidad = if matches!(c, Clase::Mago | Clase::Invocadora) { f.velocidad_magica } else { f.velocidad };
    let bloqueo = if k.bloqueo_extra != 0 { con("DefenseRateDD2110", &[&k.bloqueo_pk, &k.bloqueo_extra]) } else { con("DefenseRateD", &[&k.bloqueo_pk]) };
    let agilidad = vec![linea(defensa, "base"), linea(con("AttackSpeedD", &[&velocidad]), "base"), linea(bloqueo, "base")];
    let (agi, vit, ene) = (atributo(1), atributo(2), atributo(3));
    let mut vida = vec![linea(con("HPDD", &[&f.vida.0, &f.vida.1]), "base")];
    let mut energia = vec![linea(con("ManaDD", &[&f.mana.0, &f.mana.1]), "base")];
    if matches!(c, Clase::Mago | Clase::Gladiador | Clase::Invocadora) {
        let (a, b) = k.magia;
        energia.push(linea(k.baston.map_or_else(|| con("WizardryDmgDD216", &[&a, &b]), |m| con("WizardryDmgDDD", &[&a, &b, &m])), "base"));
    }
    match c {
        Clase::Mago | Clase::Elfa => {}
        Clase::Invocadora => {
            let (a, b) = k.maldicion;
            energia.push(linea(k.libro.map_or_else(|| con("CurseSpellDD1694", &[&a, &b]), |m| con("CurseSpellDDD", &[&a, &b, &m])), "base"));
        }
        Clase::Caballero => energia.push(linea(con("SkillDamageD", &[&(200 + ene / 10)]), "base")),
        Clase::Gladiador => energia.push(linea(con("SkillDamageD", &[&200]), "base")),
        Clase::Senor => energia.push(linea(con("SkillDamageD", &[&(200 + ene / 20)]), "base")),
        Clase::Luchador => {
            vida.push(linea(con("MeleeDamageD", &[&(50 + vit / 10)]), "base"));
            energia.push(linea(con("DivineDamageRoarSlasherD", &[&(50 + ene / 10)]), "base"));
            energia.push(linea(con("AOEDamageDarkSideD", &[&(100 + agi / 8 + ene / 10)]), "base"));
        }
    }
    let mut m: Vec<(String, Valor)> = [
        ("name_text", Valor::from(yo.nombre.as_str())),
        ("pk_level", f64::from(f.estado).into()),
        ("classname_text", format!("({})", nombre_clase(yo.aspecto.clase)).into()),
        ("servername_text", servidor.into()),
        ("classname_opacity", 1.0.into()),
        ("servername_opacity", 1.0.into()),
        ("text_px", NATIVA.into()),
        ("level_text", con("LevelUResetsU", &[&f.nivel, &f.resets]).into()),
        ("exp_text", con("EXPI64dI64d", &[&f.experiencia, &f.siguiente]).into()),
        ("point_probability_text", con("DD1907", &[&frutas(f.frutas[0], f.frutas[1]), &frutas(f.frutas[2], f.frutas[3])]).into()),
        ("point_text", format!("{} {dados}/{tope} | {} {}/{}", txt("StatPointsAdded"), txt("StatPointsRemoved"), -i32::from(quitados), -i32::from(tope_quitados)).into()),
        ("levelup_point_text", con("PointD", &[&f.puntos]).into()),
        ("can_level_up", (f.puntos > 0).into()),
        ("show_charisma", (c == Clase::Senor).into()),
        ("master_level_enabled", (clase(yo.aspecto.clase).1 == 2).into()),
        ("str_lines", fuerza.into()),
        ("agi_lines", agilidad.into()),
        ("vit_lines", vida.into()),
        ("ene_lines", energia.into()),
        ("critical_damage_rate_line", linea(con("CriticalDamageRateD", &[&k.critico]), tono(k.critico > 0))),
        ("exit_tooltip", con("CloseS", &[&"C"]).into()),
        ("quest_tooltip", format!("{}(T)", txt("Quest")).into()),
        ("pet_tooltip", txt("Pet").into()),
        ("masterlevel_tooltip", txt("MasterSkillTreeA").into()),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect();
    for (i, (a, n)) in [("str", txt("STR")), ("agi", txt("AGI")), ("vit", txt("STA")), ("ene", txt("ENG")), ("cmd", txt("Command"))].into_iter().enumerate() {
        m.push((format!("{a}_label"), n.into()));
        m.push((format!("{a}_value_text"), atributo(i).to_string().into()));
        m.push((format!("{a}_value_source"), tono(k.extra.get(i).is_some_and(|x| *x != 0)).into()));
    }
    Valor::mapa(m)
}

fn pintar(mut commands: Commands, p: Res<Panel>, red: Res<Red>, rotulos: Res<Rotulos>, mias: Res<MisHabilidades>, contador: Contador, mut vieja: Query<(Entity, &mut Abierta), With<Ventana>>) {
    let Some(yo) = red.elegido().filter(|_| *p == Panel::Personaje) else {
        for (e, _) in &vieja {
            commands.entity(e).try_despawn();
        }
        return;
    };
    let d = datos(contador.ficha(), yo, rotulos.titulo(red.servidor), &contador.calculo(mias.elegida.or_else(|| mias.lista.iter().min().map(|h| h.1))));
    if let Ok((_, mut a)) = vieja.single_mut() {
        if a.datos != d {
            a.datos = d;
        }
        return;
    }
    commands.spawn((Ventana, DespawnOnExit(Fase::Mundo), Abierta { nombre: PANTALLA, datos: d }, al_borde(), Tapa));
}

/// La clase y el servidor se alternan en el mismo sitio.
fn alternar(tiempo: Res<Time>, piezas: Query<(&Pieza, &Children)>, mut letras: Query<&mut TextColor>) {
    let s = tiempo.elapsed_secs().sin() + 1.0;
    for (p, hijos) in piezas.iter().filter(|(p, _)| p.pantalla == PANTALLA) {
        let alfa = match p.id.as_str() {
            "classname" => 127.0 * (2.0 - s) / 255.0,
            "servername" => 127.0 * s / 255.0,
            _ => continue,
        };
        for h in hijos {
            if let Ok(mut c) = letras.get_mut(*h) {
                c.0.set_alpha(alfa);
            }
        }
    }
}

/// Lo que se pulsa en la ventana.
fn atender(mut sucesos: MessageReader<Suceso>, mut p: ResMut<Panel>, red: Res<Red>) {
    for s in sucesos.read().filter(|s| s.pantalla == PANTALLA) {
        match s.nombre.as_str() {
            "chainfo_increase_stat" => red.enviar(envio::increase_character_stat_point(s.argumentos.first().map_or(0, |a| a.numero() as u8))),
            "chainfo_click_quest" => *p = Panel::Misiones,
            "window_close" => *p = Panel::Ninguno,
            _ => {}
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_frutas_bajan_su_probabilidad() {
        assert_eq!([0, 10, 12, 30, 60, 100].map(|n| frutas(n, 127)), [100, 100, 70, 60, 50, 40]);
    }

    #[test]
    fn el_servidor_se_nombra_como_en_el_original() {
        let r = Rotulos(serde_json::json!({
            "vipTypes": [{"id": "gold", "name": {"en": "Gold", "es": "Oro"}}],
            "names": {"pvp": {"en": "PvP"}, "nonPvp": {"en": "Non-PvP"}, "characterInfo": {"en": "[{name}-{channel} ({vip} {pvp})]"}},
            "groups": [{"id": 0, "name": "Valhalla", "channels": {"1": {"vip": "gold", "pvp": false}, "6": {"pvp": false}}}],
        }));
        crate::idioma::poner(crate::idioma::Idioma::Ingles);
        assert_eq!(r.titulo(0), "[Valhalla-1 (Gold Non-PvP)]");
        assert_eq!(r.titulo(5), "[Valhalla-6 (Non-PvP)]");
        crate::idioma::poner(crate::idioma::Idioma::Espanol);
    }
}
