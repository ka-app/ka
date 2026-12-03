//! Calculs simples : le modèle choisit l'opération et les nombres, le programme calcule.
//! Un nombre n'est accepté que s'il est écrit dans le passage cité ou dans la question.
use crate::vault::{normalize, stem};
use serde_json::{Value, json};
use std::{collections::HashSet, sync::LazyLock};

static NUMBER: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"\d{1,3}(?:[ \u{a0}\u{202f}]\d{3})+(?:[.,]\d+)?|\d+(?:[.,]\d+)?").unwrap()
});
static ASKS: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"\b(au total|en tout|le total|additionn\w*|somme de|ecart|difference|de plus que|de moins que|combien .{0,60}\b(manqu\w*|reste\w*|falloir|faut|faudrai\w*|de plus|de moins|ensemble|economis\w*)|(manqu\w*|reste|faut|falloir|faudrai\w*) .{0,30}\bcombien|combien .{0,40}\b\d+ )").unwrap()
});
const WORDS: [(&str, f64); 11] = [("deux", 2.), ("trois", 3.), ("quatre", 4.), ("cinq", 5.), ("six", 6.), ("sept", 7.), ("huit", 8.), ("neuf", 9.), ("dix", 10.), ("onze", 11.), ("douze", 12.)];

pub fn asks_calculation(question: &str) -> bool {
    ASKS.is_match(&normalize(question))
}
fn numbers(text: &str) -> Vec<f64> {
    NUMBER
        .find_iter(text)
        .filter_map(|m| m.as_str().replace([' ', '\u{a0}', '\u{202f}'], "").replace(',', ".").parse().ok())
        .collect()
}
/// Mots porteurs de sens, sans ceux que toute question de calcul contient.
fn subject(text: &str) -> HashSet<String> {
    let generic: HashSet<String> = stem("combien coûte coûtent faut falloir faudrait manque manquer reste rester total tout différence écart plus moins atteindre avoir j'ai ai euros crédits jours fois entre avec pour dans les des est sont que qui une mon ma mes il y a va me là ensemble somme prix")
        .split(' ').map(str::to_owned).collect();
    stem(text).split(' ').filter(|w| w.len() > 2 && !generic.contains(*w)).map(str::to_owned).collect()
}
fn sentence_with(text: &str, value: f64, wanted: &HashSet<String>) -> Option<String> {
    let sentences: Vec<&str> = text.split_inclusive(['\n', '.', '!', '?']).map(str::trim).filter(|s| !s.is_empty()).collect();
    let holding: Vec<&&str> = sentences.iter().filter(|s| numbers(s).contains(&value)).collect();
    holding.iter().find(|s| !subject(s).is_disjoint(wanted)).or(holding.first()).map(|s| s.to_string())
}

/// `plan` est la réponse du modèle. Tout écart avec les textes fait abandonner le calcul.
pub fn check(question: &str, hits: &[Value], plan: &str) -> Option<Value> {
    let plan: Value = serde_json::from_str(plan.get(plan.find('{')?..=plan.rfind('}')?)?).ok()?;
    let op = plan["op"].as_str()?;
    let raw = plan["termes"].as_array()?;
    if !(2..=6).contains(&raw.len()) || (matches!(op, "-" | "/") && raw.len() != 2) {
        return None;
    }
    let wanted = subject(question);
    let mut asked = numbers(question);
    let lower = normalize(question);
    asked.extend(WORDS.iter().filter(|(w, _)| lower.split(|c: char| !c.is_alphanumeric()).any(|x| x == *w)).map(|(_, n)| *n));
    let mut terms = Vec::new();
    let mut sourced = 0;
    for term in raw {
        let value = term["nombre"].as_f64()?;
        let source = term["source"].as_str()?;
        if source.eq_ignore_ascii_case("question") {
            if !asked.contains(&value) {
                return None;
            }
            terms.push(json!({"value":value,"index":null,"quote":null}));
            continue;
        }
        let index = source.trim_start_matches(['P', 'p']).parse::<usize>().ok()?.checked_sub(1)?;
        let hit = hits.get(index)?;
        if hit["uncertain"].as_bool().unwrap_or(true) {
            return None;
        }
        let quote = sentence_with(hit["text"].as_str()?, value, &wanted)?;
        // Sans cela, le prix d'un autre article remplace celui qui n'est écrit nulle part.
        if subject(&quote).is_disjoint(&wanted) {
            return None;
        }
        sourced += 1;
        terms.push(json!({"value":value,"index":index,"quote":quote}));
    }
    if sourced == 0 {
        return None;
    }
    let values: Vec<f64> = terms.iter().filter_map(|t| t["value"].as_f64()).collect();
    let result = match op {
        "+" => values.iter().sum(),
        "-" => values[0] - values[1],
        "*" => values.iter().product(),
        "/" if values[1] != 0. => values[0] / values[1],
        _ => return None,
    };
    Some(json!({"op":op,"terms":terms,"result":(result * 100.).round() / 100.}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculation_questions_are_recognised() {
        for q in ["Là, j'ai 500 euros. Il y a combien de différences avec le budget ?", "Il va me falloir combien pour atteindre le budget ?",
                  "Combien coûtent un Vandal et un Ghost au total ?", "Combien coûtent 3 inscriptions au tournoi ?", "Combien me manque-t-il ?"] {
            assert!(asks_calculation(q), "{q}");
        }
        for q in ["Combien coûte le Vandal ?", "Combien de lunes possède Mars ?", "Combien de cycles ont été annulés ?",
                  "Combien d’unités ont été retournées ?", "Quel est le budget ?"] {
            assert!(!asks_calculation(q), "{q}");
        }
    }

    #[test]
    fn only_traced_numbers_are_computed() {
        let hits = [json!({"title":"Orion","text":"Le budget secret de l'équipe Orion est de 900 euros.\nLa salle contient 1 600 places.","uncertain":false})];
        let q = "J'ai 500 euros, combien me manque-t-il pour le budget ?";
        let plan = |a: &str, b: &str| format!(r#"Voici : {{"op":"-","termes":[{a},{b}]}}"#);
        let budget = r#"{"nombre":900,"source":"P1"}"#;
        let mine = r#"{"nombre":500,"source":"question"}"#;
        let done = check(q, &hits, &plan(budget, mine)).unwrap();
        assert_eq!(done["result"], 400.0);
        assert_eq!(done["terms"][0]["quote"], "Le budget secret de l'équipe Orion est de 900 euros.");
        // Nombre inventé dans le document, dans la question, ou résultat soufflé comme opérande.
        assert!(check(q, &hits, &plan(r#"{"nombre":950,"source":"P1"}"#, mine)).is_none());
        assert!(check(q, &hits, &plan(budget, r#"{"nombre":400,"source":"question"}"#)).is_none());
        assert!(check(q, &hits, &plan(budget, r#"{"nombre":500,"source":"P2"}"#)).is_none());
        // Un passage qui ne parle pas du sujet demandé ne sert pas.
        assert!(check("J'ai 500 euros, combien me manque-t-il pour le loyer ?", &hits, &plan(budget, mine)).is_none());
        assert!(check(q, &hits, r#"{"op":null}"#).is_none());
        // L'armure demandée n'est écrite nulle part : le prix du Sheriff ne la remplace pas.
        let shop = [json!({"title":"Armes","text":"Le Vandal coûte 2900 crédits.
Le Sheriff coûte 800 crédits.","uncertain":false})];
        let both = r#"{"op":"+","termes":[{"nombre":2900,"source":"P1"},{"nombre":800,"source":"P1"}]}"#;
        assert!(check("Combien coûtent un Vandal et une armure lourde au total ?", &shop, both).is_none());
        assert_eq!(check("Combien coûtent un Vandal et un Sheriff au total ?", &shop, both).unwrap()["result"], 3700.0);
        assert!(check(q, &hits, r#"{"op":"/","termes":[{"nombre":900,"source":"P1"},{"nombre":0,"source":"question"}]}"#).is_none());
        assert_eq!(numbers("1 600 places, 2,5 jours"), [1600.0, 2.5]);
    }
}
