//! Types de base du graphe : rôle, date, montant, contact (repérés par des règles), événement et méthode (à la main).
//! Ils ne servent qu'au graphe et aux étiquettes ; les réponses ne les lisent pas.
// shortcut: liste fermée de métiers et de tournures ; un rôle absent de la liste se classe à la main.
use crate::vault::normalize;
use regex::Regex;
use std::{ops::Range, sync::LazyLock};

pub struct Span {
    pub at: Range<usize>,
    pub kind: &'static str,
    pub label: String,
}

const HEADS: &str = "vice[- ]pr[ée]sidente?|pr[ée]sidente?|directeur|directrice|responsable|cheffe|chef|charg[ée]e?(?= )|secr[ée]taire|tr[ée]sori(?:er|ère)|g[ée]rante?|cofondat(?:eur|rice)|fondat(?:eur|rice)|d[ée]velopp(?:eur|euse)|ing[ée]nieure?|architecte|consultante?|alternante?|stagiaire|entra[îi]n(?:eur|euse)|coach|adjointe?|notaire|avocate?|m[ée]decin|cardiologue|dentiste|infirmi(?:er|ère)|pharmacien(?:ne)?|plombier|[ée]lectricien(?:ne)?|comptable|assistante?|manager|coordinat(?:eur|rice)|professeure?|enseignante?|ex[ée]cuteur testamentaire|agent immobilier";
const QUALIFIERS: &str = "monde|france|europe|groupe|group|g[ée]n[ée]rale?|commerciale?|technique|financi(?:er|ère)|marketing|qualit[ée]|produit|communication|data|ia|adjointe?|nationale?|r[ée]gionale?|immobili(?:er|ère)|testamentaire|informatique|juridique|digitale?|innovation|logistique|achats|ventes|web|mobile|logiciel|d['’]exploitation|d['’]applications|d['’][ée]quipe|d['’]agence|de projet|de chantier|de produit|de service|de communication|de client[èe]le|des ventes|des achats|des ressources humaines|de la communication";
/// Seuls, ces mots ne disent aucun métier (« il est responsable de l'erreur »).
const TOO_VAGUE: [&str; 8] = ["responsable", "chef", "cheffe", "adjoint", "adjointe", "manager", "assistant", "assistante"];

fn compile(pattern: String) -> Regex {
    Regex::new(&pattern).unwrap()
}
static ROLE: LazyLock<Regex> = LazyLock::new(|| {
    // « chargé(e) » n'a de sens qu'avec ce dont il est chargé.
    let heads = HEADS.replace("charg[ée]e?(?= )", "charg[ée]e? de (?:projet|mission|communication|client[èe]le)");
    compile(format!(r"\b(?:(?i:{heads})|CEO|CTO|CFO|COO|CIO|CMO|CPO|PDG|DRH|DSI|DAF)\b(?:[ \t]+(?i:{QUALIFIERS})\b)*"))
});
static ENGLISH_ROLE: LazyLock<Regex> = LazyLock::new(|| {
    compile(r"\b(?:(?:[A-Z][A-Za-z]+|IA|IT)[ \t]+){1,3}(?:Manager|Officer|Lead|Owner|Director|Engineer|Developer|Designer|Architect|Consultant|Analyst)\b".into())
});
static DATE: LazyLock<Regex> = LazyLock::new(|| {
    compile(r"(?i)\b(?:(?:1er|premier|\d{1,2}|deux|trois|quatre|cinq|six|sept|huit|neuf|dix|onze|douze|treize|quatorze|quinze|seize|vingt|trente)[ \t]+(?:janvier|f[ée]vrier|mars|avril|mai|juin|juillet|ao[ûu]t|septembre|octobre|novembre|d[ée]cembre)(?:[ \t]+(?:19|20)\d{2})?\b|\d{1,2}/\d{1,2}/\d{2,4}\b|(?:19|20)\d{2}-\d{2}-\d{2}\b)".into())
});
static MONEY: LazyLock<Regex> = LazyLock::new(|| {
    compile(r"(?i)\b\d+(?:[ \u{a0}\u{202f}]\d{3})*(?:[.,]\d+)?[ \u{a0}\u{202f}]?(?:k€|m€|€|(?:(?:milliers?|millions?|milliards?)[ \t]+d['’])?euros?\b|dollars?\b|cr[ée]dits?\b)".into())
});
static CONTACT: LazyLock<Regex> = LazyLock::new(|| {
    compile(r"\b[\w.+-]+@[\w-]+(?:\.[\w-]+)+\b|(?:\+33[ .]?|\b0)[1-9](?:[ .-]?\d{2}){4}\b".into())
});

pub fn spans(text: &str) -> Vec<Span> {
    let mut found: Vec<Span> = Vec::new();
    let mut add = |m: regex::Match, kind: &'static str| {
        if !found.iter().any(|s| m.start() < s.at.end && s.at.start < m.end()) {
            found.push(Span { at: m.range(), kind, label: m.as_str().to_owned() });
        }
    };
    for m in CONTACT.find_iter(text) {
        add(m, "CONTACT");
    }
    for m in DATE.find_iter(text) {
        add(m, "DATE");
    }
    for m in MONEY.find_iter(text) {
        add(m, "MONEY");
    }
    // Les titres anglais d'abord : « Service Line Manager » ne doit pas se réduire à « Manager ».
    for m in ENGLISH_ROLE.find_iter(text) {
        let first = m.as_str().split_whitespace().next().unwrap_or("");
        if !["Le", "La", "Les", "Un", "Une", "Mon", "Ma", "Notre", "Son", "Sa", "Et", "Mais", "Notre"].contains(&first) {
            add(m, "ROLE");
        }
    }
    for m in ROLE.find_iter(text) {
        if !TOO_VAGUE.contains(&m.as_str().to_lowercase().as_str()) {
            add(m, "ROLE");
        }
    }
    found.sort_by_key(|s| s.at.start);
    found
}

/// Types qu'un mot classé à la main partage avec les repères détectés ; événement et méthode ne le sont qu'à la main.
const MARKS: [&str; 6] = ["ROLE", "DATE", "MONEY", "CONTACT", "EVENT", "METHOD"];

pub fn add_manual(text: &str, spans: &mut Vec<Span>, names: &std::collections::BTreeMap<String, String>, manual: &std::collections::HashMap<String, String>) {
    for name in names.keys() {
        let Some(kind) = manual.get(&normalize(name)).and_then(|k| MARKS.iter().find(|m| *m == k)) else { continue };
        let Ok(pattern) = Regex::new(&format!(r"(?i)\b{}\b", regex::escape(name))) else { continue };
        for m in pattern.find_iter(text) {
            spans.retain(|s| !(m.start() < s.at.end && s.at.start < m.end()));
            spans.push(Span { at: m.range(), kind, label: m.as_str().to_owned() });
        }
    }
    spans.sort_by_key(|s| s.at.start);
}

/// Identifiant stable : « cinq décembre » et « 5 décembre » désignent le même nœud.
pub fn key(kind: &str, label: &str) -> String {
    let mut text = normalize(label).split_whitespace().collect::<Vec<_>>().join(" ");
    if kind == "DATE" {
        const WORDS: [&str; 17] = ["premier", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze", "douze", "treize", "quatorze", "quinze", "seize", "1er"];
        if let Some((day, rest)) = text.split_once(' ') {
            let number = match day {
                "vingt" => Some(20),
                "trente" => Some(30),
                "1er" => Some(1),
                _ => WORDS.iter().position(|w| *w == day).map(|i| i + 1),
            };
            if let Some(number) = number {
                text = format!("{number} {rest}");
            }
        }
    }
    text
}

/// Découpe en phrases sans couper « 1.500 € », « 05.12 » ou une adresse e-mail.
pub fn sentences(text: &str) -> Vec<Range<usize>> {
    static END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[.!?;](?:\s+|$)|\n+").unwrap());
    let mut out = Vec::new();
    let mut start = 0;
    for m in END.find_iter(text) {
        out.push(start..m.end());
        start = m.end();
    }
    if start < text.len() {
        out.push(start..text.len());
    }
    out
}

// Entre une personne et son rôle : « , qui est le », « c'est la », « , le », « a été nommé », « travaille comme ».
static THEN_ROLE: LazyLock<Regex> = LazyLock::new(|| {
    compile(r"(?i)^(?:\s*,)?(?:\s*(?:elle|il|lui)\s*,)?\s*(?:qui\s+)?(?:(?:c['’]\s*)?est\s+devenue?|devient|a\s+été\s+nommée?|est\s+nommée?|travaille\s+comme|(?:,\s*)?(?:intervient\s+)?en\s+tant\s+que|(?:c['’]\s*)?est|,)\s*,?\s*(?:(?:elle|il)\s+est\s+)?(?:(?:le|la|un|une|notre|mon|ma)\s+|l['’]\s*)?$".into())
});
// Entre un rôle et la personne qui le tient : « c'est », « est », « qui s'appelle ».
static THEN_PERSON: LazyLock<Regex> = LazyLock::new(|| {
    compile(r"(?i)^(?:\s*,)?\s*(?:qui\s+)?(?:c['’]\s*est|est|s['’]\s*appelle)\s*,?\s*$".into())
});

static OWNED: LazyLock<Regex> = LazyLock::new(|| compile(r"(?i)\b(?:mon|ma|notre)\s+$".into()));

/// Rôles qu'une phrase attribue à une personne nommée : (personne, indice du rôle dans `spans`).
pub fn holders(text: &str, spans: &[Span], people: &[String]) -> Vec<(String, usize)> {
    let mut places: Vec<(Range<usize>, &String)> = Vec::new();
    for name in people {
        if let Ok(pattern) = Regex::new(&format!(r"(?i)\b{}\b", regex::escape(name))) {
            places.extend(pattern.find_iter(text).map(|m| (m.range(), name)));
        }
    }
    // « Franck Lemoine » l'emporte sur « Franck » au même endroit.
    places.sort_by_key(|(at, _)| (at.start, usize::MAX - at.end));
    let mut found = Vec::new();
    for sentence in sentences(text) {
        if text[sentence.clone()].trim_end().ends_with('?') {
            continue;
        }
        for (i, role) in spans.iter().enumerate().filter(|(_, s)| s.kind == "ROLE" && sentence.contains(&s.at.start)) {
            let before = places.iter().find(|(at, _)| {
                at.start >= sentence.start && at.end <= role.at.start && THEN_ROLE.is_match(&text[at.end..role.at.start])
            });
            let after = || {
                places.iter().find(|(at, _)| {
                    at.start >= role.at.end && at.end <= sentence.end && THEN_PERSON.is_match(&text[role.at.end..at.start])
                })
            };
            // « Notre DRH, Claire Dumont, » : l'apposition n'est lue qu'après un possessif et refermée par une virgule.
            let apposed = || {
                let owned = OWNED.is_match(&text[sentence.start..role.at.start]);
                places.iter().find(|(at, _)| {
                    owned && at.start >= role.at.end && at.end <= sentence.end
                        && text[role.at.end..at.start].trim() == ","
                        && text[at.end..].trim_start().starts_with(',')
                })
            };
            if let Some((_, name)) = before.or_else(after).or_else(apposed) {
                found.push(((*name).clone(), i));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<(&'static str, String)> {
        spans(text).into_iter().map(|s| (s.kind, s.label)).collect()
    }
    fn who(text: &str, people: &[&str]) -> Vec<(String, String)> {
        let all = spans(text);
        let names: Vec<String> = people.iter().map(|s| s.to_string()).collect();
        holders(text, &all, &names).into_iter().map(|(p, i)| (p, all[i].label.clone())).collect()
    }
    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn basic_types_are_read_and_vague_words_are_not() {
        assert_eq!(found("Réunion le cinq décembre 2026, budget 1 500 euros, écrire à lea.martin@exemple.fr ou au 06 39 98 56 78."), [
            ("DATE", "cinq décembre 2026".to_string()), ("MONEY", "1 500 euros".into()),
            ("CONTACT", "lea.martin@exemple.fr".into()), ("CONTACT", "06 39 98 56 78".into())]);
        assert_eq!(found("Elle est SLM, on appelle ça, Service Line Manager."), [("ROLE", "Service Line Manager".to_string())]);
        assert_eq!(found("Le responsable data IA France et la directrice commerciale."), [
            ("ROLE", "responsable data IA France".to_string()), ("ROLE", "directrice commerciale".into())]);
        assert!(found("Il est responsable de l'erreur, 3 fois en mai, version 2.5 sur 10.").is_empty());
        assert_eq!(key("DATE", "cinq décembre"), key("DATE", "5 décembre"));
    }

    #[test]
    fn a_role_is_attributed_only_when_the_sentence_says_so() {
        let org = "Là ça fait Norvex, Philippe Garnier, qui est le CEO Monde, Franck Lemoine, le PDG France, et ensuite il y a Thierry Vasseur qui est CTO.";
        assert_eq!(who(org, &["Philippe Garnier", "Franck Lemoine", "Thierry Vasseur"]), pairs(&[
            ("Philippe Garnier", "CEO Monde"), ("Franck Lemoine", "PDG France"), ("Thierry Vasseur", "CTO")]));
        assert_eq!(who("Le plombier c'est Bruno Faure. Sophie Marchal, elle, c'est la trésorière. Il y a un CTO qui s'appelle Marc Tin.", &["Bruno Faure", "Sophie Marchal", "Marc Tin"]), pairs(&[
            ("Bruno Faure", "plombier"), ("Sophie Marchal", "trésorière"), ("Marc Tin", "CTO")]));
        assert_eq!(who("Notre DRH, Claire Dumont, revient. Paul Mercier a été nommé directeur technique. Julien travaille comme développeur web.",
            &["Claire Dumont", "Paul Mercier", "Julien"]), pairs(&[
            ("Claire Dumont", "DRH"), ("Paul Mercier", "directeur technique"), ("Julien", "développeur web")]));
        for text in ["J'ai vu le notaire, Paul est parti.", "Paul n'a pas été nommé directeur.", "Paul n'est pas le directeur commercial.", "Paul a appelé la notaire.", "Paul est-il le notaire ?",
                     "Paul attend. La notaire arrive.", "Paul est avec le plombier."] {
            assert!(who(text, &["Paul"]).is_empty(), "{text}");
        }
    }
}
