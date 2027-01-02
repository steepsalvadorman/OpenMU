//! Lo que avanza cada letra de la fuente del juego, en milesimas de su tamano: de U+0020 a U+017F (`DejaVuSans.ttf`).

const PRIMERA: usize = 0x20;
/// Lo que se cuenta para las demas.
const OTRA: u16 = 600;
const ANCHOS: [u16; 352] = [
    317, 400, 459, 837, 636, 950, 779, 274, 390, 390, 500, 837, 317, 360, 317, 336, 636, 636, 636, 636,
    636, 636, 636, 636, 636, 636, 336, 336, 837, 837, 837, 530, 1000, 684, 686, 698, 770, 631, 575, 774,
    751, 294, 294, 655, 557, 862, 748, 787, 603, 787, 694, 634, 610, 731, 684, 988, 685, 610, 685, 390,
    336, 390, 837, 500, 500, 612, 634, 549, 634, 615, 352, 634, 633, 277, 277, 579, 277, 974, 633, 611,
    634, 634, 411, 520, 392, 633, 591, 817, 591, 591, 524, 636, 336, 636, 837, 600, 600, 600, 600, 600,
    600, 600, 600, 600, 600, 600, 600, 600, 600, 600, 600, 600, 600, 600, 600, 600, 600, 600, 600, 600,
    600, 600, 600, 600, 600, 600, 600, 600, 317, 400, 636, 636, 636, 636, 336, 500, 500, 1000, 471, 611,
    837, 360, 1000, 500, 500, 837, 400, 400, 500, 636, 636, 317, 500, 400, 471, 611, 969, 969, 969, 530,
    684, 684, 684, 684, 684, 684, 974, 698, 631, 631, 631, 631, 294, 294, 294, 294, 774, 748, 787, 787,
    787, 787, 787, 837, 787, 731, 731, 731, 731, 610, 604, 629, 612, 612, 612, 612, 612, 612, 981, 549,
    615, 615, 615, 615, 277, 277, 277, 277, 611, 633, 611, 611, 611, 611, 611, 837, 611, 633, 633, 633,
    633, 591, 634, 591, 684, 612, 684, 612, 684, 612, 698, 549, 698, 549, 698, 549, 698, 549, 770, 634,
    774, 634, 631, 615, 631, 615, 631, 615, 631, 615, 631, 615, 774, 634, 774, 634, 774, 634, 774, 634,
    751, 633, 916, 694, 294, 277, 294, 277, 294, 277, 294, 277, 294, 277, 589, 555, 294, 277, 655, 579,
    579, 557, 277, 557, 277, 557, 375, 557, 341, 562, 284, 748, 633, 748, 633, 748, 633, 813, 748, 633,
    787, 611, 787, 611, 787, 611, 1069, 1022, 694, 411, 694, 411, 694, 411, 634, 520, 634, 520, 634, 520,
    634, 520, 610, 392, 610, 392, 610, 392, 731, 633, 731, 633, 731, 633, 731, 633, 731, 633, 731, 633,
    988, 817, 610, 591, 610, 685, 524, 685, 524, 685, 524, 352,
];

/// Lo que ocupa un texto con una letra de ese tamano.
pub fn ancho(t: &str, tamano: f32) -> f32 {
    t.chars().map(|c| f32::from((c as usize).checked_sub(PRIMERA).and_then(|i| ANCHOS.get(i)).copied().unwrap_or(OTRA))).sum::<f32>() * tamano / 1000.0
}

/// Parte un texto en renglones que caben en ese ancho, por sus espacios; una palabra que no cabe se corta donde toca.
pub fn partir(t: &str, caben: f32, tamano: f32) -> Vec<String> {
    let mut l: Vec<String> = vec![String::new()];
    for (i, p) in t.split(' ').enumerate() {
        let Some(u) = l.last_mut() else { break };
        let junto = if i == 0 { p.to_owned() } else { format!("{u} {p}") };
        if ancho(&junto, tamano) <= caben {
            *u = junto;
            continue;
        }
        let entera = ancho(p, tamano) <= caben;
        let mut u = if entera || u.is_empty() { String::new() } else { format!("{u} ") };
        if !entera && i > 0 {
            l.pop();
        }
        for c in p.chars() {
            if !u.is_empty() && ancho(&format!("{u}{c}"), tamano) > caben {
                l.push(std::mem::take(&mut u));
            }
            u.push(c);
        }
        l.push(u);
    }
    l.retain(|u| !u.is_empty());
    l
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn parte_por_los_espacios() {
        assert_eq!(partir("uno dos tres", ancho("uno dos", 8.0), 8.0), ["uno dos", "tres"]);
        assert_eq!(partir("corto", 200.0, 8.0), ["corto"]);
        let l = partir(&"a".repeat(100), 100.0, 8.0);
        assert!(l.len() > 3 && l.iter().all(|u| ancho(u, 8.0) <= 100.0));
        assert_eq!(l.concat().len(), 100);
        // Una palabra enorme empieza detras de lo que ya habia.
        assert!(partir(&format!("yo : {}", "a".repeat(100)), 100.0, 8.0).first().is_some_and(|u| u.starts_with("yo : a")));
    }
}
