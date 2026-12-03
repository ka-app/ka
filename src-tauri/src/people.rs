//! Une personne, une seule case : repérer les doublons, renommer ou fusionner partout, et pouvoir annuler.
//! Tout reste dans un périmètre : le coffre hors espaces isolés, ou un espace isolé.

use crate::names::{capitalized, close, rewrite_item, tokens, COMMON};
use crate::vault::{normalize, Vault};
use crate::Result;
use rusqlite::params;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

pub const KINDS: [&str; 9] = ["PER", "NAME", "ORG", "PROJECT", "LOC", "TERM", "ROLE", "EVENT", "METHOD"];

/// Les noms réunis : l’écriture normalisée de l’ancien nom donne le nom gardé et son type.
pub fn aliases(v: &Vault, domain: &str) -> Result<HashMap<String, (String, String)>> {
    let mut q = v.db.prepare("SELECT alias,canonical,label FROM person_aliases WHERE domain=?1")?;
    let rows = q.query_map([domain], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?.collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// Les occurrences d’un nom à remplacer par un autre. Un mot seul pris dans un autre nom composé reste tel quel,
/// et ce qui porte déjà le nouveau nom n’est pas doublé.
fn spans(text: &str, old: &str, new: &str) -> Vec<(usize, usize)> {
    let all = tokens(text);
    let parts = |name: &str| tokens(name).iter().map(|(_, w)| normalize(w)).collect::<Vec<_>>();
    let (wanted, target) = (parts(old), parts(new));
    if wanted.is_empty() { return Vec::new(); }
    let joined = |a: usize, b: usize| text[all[a].0 + all[a].1.len()..all[b].0].chars().all(|c| c.is_whitespace() || "’'".contains(c));
    let at = |i: usize, list: &[String]| i + list.len() <= all.len()
        && list.iter().enumerate().all(|(k, part)| normalize(all[i + k].1) == *part && (k == 0 || joined(i + k - 1, i + k)));
    let end = |i: usize| all[i].0 + all[i].1.len();
    // Les endroits déjà écrits comme le nouveau nom (à l’accent près, ils seront réécrits).
    let done: Vec<(usize, usize)> = (0..all.len()).filter(|&i| wanted != target && at(i, &target))
        .map(|i| (all[i].0, end(i + target.len() - 1))).collect();
    let first_capital = old.chars().next().is_some_and(char::is_uppercase);
    let mut out = Vec::new();
    let mut i = 0;
    while i < all.len() {
        let last = i + wanted.len() - 1;
        if at(i, &wanted) && (!first_capital || capitalized(all[i].1)) {
            let (from, to) = (all[i].0, end(last));
            let inside = done.iter().any(|&(a, b)| from >= a && to <= b);
            let composite = wanted.len() == 1 && first_capital
                && (all.get(i + 1).is_some_and(|(_, w)| capitalized(w) && joined(i, i + 1) && !common(w))
                    || (i > 0 && capitalized(all[i - 1].1) && joined(i - 1, i) && !common(all[i - 1].1)));
            if !inside && !composite && &text[from..to] != new { out.push((from, to)); }
            i = last + 1;
        } else {
            i += 1;
        }
    }
    out
}

fn common(word: &str) -> bool {
    COMMON.contains(&format!(" {} ", normalize(word)))
}

fn replace(text: &str, old: &str, new: &str) -> String {
    let mut out = text.to_owned();
    for (from, to) in spans(text, old, new).into_iter().rev() {
        out.replace_range(from..to, new);
    }
    out
}

fn checked<'a>(old: &'a str, new: &'a str, kind: &str) -> Result<(&'a str, &'a str)> {
    let (old, new) = (old.trim(), new.trim());
    if old.is_empty() || new.is_empty() || new.chars().count() > 160 || !new.chars().any(char::is_alphabetic)
        || new.chars().any(char::is_control) || old == new || !KINDS.contains(&kind) {
        return Err("Choisis un nouveau nom différent.".into());
    }
    Ok((old, new))
}

fn domain_items(v: &Vault, domain: &str) -> Result<Vec<(String, String, String)>> {
    let mut q = v.db.prepare("SELECT i.id,i.kind,i.title FROM items i LEFT JOIN space_domain d ON d.id=i.space_id WHERE ifnull(d.domain,'')=?1 ORDER BY i.created DESC,i.id DESC")?;
    let rows = q.query_map([domain], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// Les vocaux et notes où le texte changerait.
fn touched(v: &Vault, domain: &str, old: &str, new: &str) -> Result<Vec<(String, String, usize)>> {
    let mut out = Vec::new();
    for (id, kind, _) in domain_items(v, domain)? {
        if kind != "audio" && kind != "note" { continue; }
        let mut q = v.db.prepare_cached("SELECT text FROM chunks WHERE item=?1 ORDER BY ord")?;
        let text = q.query_map([&id], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?.join("\n");
        let places = spans(&text, old, new).len();
        if places > 0 { out.push((id, kind, places)); }
    }
    Ok(out)
}

/// Ce que le renommage toucherait, avant de le faire.
pub fn preview(v: &Vault, scope: Option<&str>, old: &str, new: &str, kind: &str) -> Result<Value> {
    let (old, new) = checked(old, new, kind)?;
    let found = touched(v, &crate::spaces::domain(v, scope)?, old, new)?;
    let count = |k: &str| found.iter().filter(|f| f.1 == k).count();
    Ok(json!({"vocals":count("audio"),"notes":count("note"),"places":found.iter().map(|f| f.2).sum::<usize>()}))
}

/// Renommer ou fusionner : le graphe réunit les deux noms partout ; si demandé, les vocaux et les notes sont réécrits.
/// Les fichiers importés gardent leur texte.
pub fn rename(v: &mut Vault, scope: Option<&str>, old: &str, new: &str, kind: &str, text: bool) -> Result<Value> {
    let (old, new) = checked(old, new, kind)?;
    let domain = crate::spaces::domain(v, scope)?;
    let found = if text { touched(v, &domain, old, new)? } else { Vec::new() };
    let ids: Vec<String> = found.iter().map(|f| f.0.clone()).collect();
    crate::history::record(v, &domain.clone(), "rename", old, new, &ids, |v| {
        apply_rename(v, &domain, &found, old, new, kind)
    })?;
    Ok(json!({"changed":found.len()}))
}

fn apply_rename(v: &mut Vault, domain: &str, found: &[(String, String, usize)], old: &str, new: &str, kind: &str) -> Result<()> {
    let tx = v.db.unchecked_transaction()?;
    for (id, item_kind, _) in found {
        rewrite_item(v, &tx, id, item_kind, &|t| replace(t, old, new))?;
        tx.execute("DELETE FROM annotations WHERE item=?1 AND norm=?2", params![id, normalize(old)])?;
        crate::voice::classify(&tx, id, Some((new, kind)))?;
    }
    // Sans réécriture, le classement fait à la main sous l’ancien nom ne doit pas le faire renaître.
    let (alias, wanted) = (normalize(old), normalize(new));
    if alias != wanted {
        tx.execute("DELETE FROM person_aliases WHERE domain=?1 AND alias=?2", params![domain, wanted])?;
    }
    let mut chained = tx.prepare("SELECT alias,canonical FROM person_aliases WHERE domain=?1")?
        .query_map([domain], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    chained.retain(|(_, canonical)| normalize(canonical) == alias || normalize(canonical) == wanted);
    for (other, _) in chained {
        tx.execute("UPDATE person_aliases SET canonical=?3,label=?4 WHERE domain=?1 AND alias=?2", params![domain, other, new, kind])?;
    }
    tx.execute("INSERT OR REPLACE INTO person_aliases VALUES(?1,?2,?3,?4,?5)", params![domain, alias, old, new, kind])?;
    // Un oui donné au nom mal écrit vaut désormais pour le bon.
    tx.execute("UPDATE OR REPLACE name_choices SET canonical=?3 WHERE domain=?1 AND canonical=?2", params![domain, old, new])?;
    tx.execute("DELETE FROM name_choices WHERE domain=?1 AND heard=?2 AND canonical=?3", params![domain, new.to_lowercase(), new])?;
    tx.commit()?;
    Ok(())
}

/// Séparer deux noms réunis. Les textes déjà réécrits ne changent pas.
pub fn separate(v: &mut Vault, scope: Option<&str>, alias: &str) -> Result<()> {
    let domain = crate::spaces::domain(v, scope)?;
    let (spelled, canonical): (String, String) = v.db.query_row("SELECT spelled,canonical FROM person_aliases WHERE domain=?1 AND alias=?2",
        params![domain, alias], |r| Ok((r.get(0)?, r.get(1)?)))?;
    crate::history::record(v, &domain.clone(), "separate", &spelled, &canonical, &[], |v| {
        v.db.execute("DELETE FROM person_aliases WHERE domain=?1 AND alias=?2", params![domain, alias])?;
        Ok(())
    })
}

pub fn undo(v: &mut Vault, scope: Option<&str>, id: i64) -> Result<()> {
    let domain = crate::spaces::domain(v, scope)?;
    crate::history::undo(v, &domain, id)
}

fn pair_key(a: &str, b: &str) -> (String, String) {
    let (a, b) = (normalize(a), normalize(b));
    if a <= b { (format!("≠{a}"), b) } else { (format!("≠{b}"), a) }
}

/// « Non, ce sont deux choses différentes » : la paire n’est plus proposée.
pub fn distinct(v: &mut Vault, scope: Option<&str>, a: &str, b: &str) -> Result<()> {
    let (heard, canonical) = pair_key(a, b);
    let domain = crate::spaces::domain(v, scope)?;
    crate::history::record(v, &domain.clone(), "different", a, b, &[], |v| {
        v.db.execute("INSERT OR REPLACE INTO name_choices VALUES(?1,?2,?3,0)", params![domain, heard, canonical])?;
        Ok(())
    })
}

/// Pourquoi deux noms pourraient désigner la même chose, ou None.
fn alike(a: &str, a_kind: &str, b: &str, b_kind: &str) -> Option<&'static str> {
    let compact = |s: &str| normalize(s).chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let (x, y) = (compact(a), compact(b));
    if x == y { return Some("le même nom écrit autrement"); }
    // « Bâtiment 1 » et « Bâtiment 2 » sont deux choses : un numéro différent ne se confond pas.
    let digits = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
    if digits(&x) != digits(&y) { return None; }
    let person = |k: &str| k == "PER" || k == "NAME";
    // « Nom cité » n'est pas un vrai type : il peut rejoindre une personne, une organisation, un lieu ou un projet.
    let named = |k: &str| ["PER", "NAME", "ORG", "LOC", "PROJECT"].contains(&k);
    if a_kind != b_kind && !(person(a_kind) && person(b_kind)) && !((a_kind == "NAME" || b_kind == "NAME") && named(a_kind) && named(b_kind)) {
        return None;
    }
    let words = |s: &str| normalize(s).split_whitespace().map(|w| w.trim_matches('.').to_owned()).filter(|w| !w.is_empty()).collect::<Vec<_>>();
    let (left, right) = (words(a), words(b));
    let (short, long) = if left.len() <= right.len() { (&left, &right) } else { (&right, &left) };
    let org = |k: &str| ["ORG", "NAME", "PROJECT", "LOC"].contains(&k);
    if org(a_kind) && org(b_kind) {
        // « Rivage SAS » et « Rivage » : la forme juridique en plus.
        let bare = |list: &[String]| list.iter().filter(|w| !LEGAL.contains(&w.as_str())).cloned().collect::<Vec<_>>();
        let (ba, bb) = (bare(&left), bare(&right));
        if !ba.is_empty() && ba == bb && left != right { return Some("une forme juridique en plus"); }
        // « OMS » et « Organisation mondiale de la santé ».
        let (short_raw, long_raw) = if left.len() <= right.len() { (a, b) } else { (b, a) };
        if short.len() == 1 && long.len() >= 2 && is_acronym(short_raw) && acronym(long_raw) == normalize(short_raw) {
            return Some("un sigle");
        }
    }
    if person(a_kind) && person(b_kind) && short.len() >= 2 && short.len() == long.len() && short.last() == long.last() {
        // « J. Dupont » et « Jean Dupont ».
        let initial = short.iter().zip(long.iter()).take(short.len() - 1)
            .all(|(s, l)| s == l || (s.chars().count() == 1 && l.starts_with(s.as_str())) || (l.chars().count() == 1 && s.starts_with(l.as_str())));
        if initial && short != long { return Some("une initiale"); }
    }
    if person(a_kind) && short.len() == 1 && long.len() > 1 {
        if long[0] == short[0] { return Some("un prénom seul"); }
        if long.last() == short.first() { return Some("un nom de famille seul"); }
        return None;
    }
    (x.chars().count() >= 4 && close(&x, &y)).then_some("des écritures très proches")
}

/// Formes juridiques et mots de raison sociale qui ne changent pas l'organisation désignée.
const LEGAL: [&str; 16] = ["sa", "sas", "sasu", "sarl", "eurl", "sci", "scop", "inc", "ltd", "llc", "gmbh", "ag", "corp", "co", "plc", "bv"];

/// Un sigle s'écrit en capitales, de deux à six lettres.
fn is_acronym(name: &str) -> bool {
    let letters: Vec<char> = name.chars().filter(|c| c.is_alphabetic()).collect();
    (2..=6).contains(&letters.len()) && letters.iter().all(|c| c.is_uppercase()) && !name.contains(' ')
}

/// Les initiales des mots qui comptent : « Organisation mondiale de la santé » donne « oms ».
fn acronym(name: &str) -> String {
    const SMALL: [&str; 14] = ["de", "du", "des", "la", "le", "les", "l", "d", "et", "en", "pour", "of", "the", "and"];
    normalize(name)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && !SMALL.contains(w))
        .filter_map(|w| w.chars().next())
        .collect()
}

/// Le nom proposé en premier : le plus complet quand l’autre n’en est qu’un morceau ; entre deux orthographes,
/// le plus présent, puis le moins découpé (« Potdevin » plutôt que « Pot de vin »).
fn keeps(a: &(&str, &str, usize), b: &(&str, &str, usize), reason: &str) -> bool {
    let words = |n: &(&str, &str, usize)| n.0.split_whitespace().count();
    let letters = |n: &(&str, &str, usize)| n.0.chars().filter(|c| c.is_alphabetic()).count();
    if reason.ends_with("seul") || reason == "un sigle" { return words(a) > words(b); }
    // Le prénom écrit en entier plutôt que son initiale ; le nom sans forme juridique.
    if reason == "une initiale" { return letters(a) > letters(b); }
    if reason == "une forme juridique en plus" { return (a.2, words(b)) > (b.2, words(a)) || (a.2 == b.2 && words(a) < words(b)); }
    (a.2, words(b)) >= (b.2, words(a))
}

/// La phrase d'un passage qui contient le nom, coupée à 240 caractères.
fn excerpt(text: &str, name: &str) -> String {
    let wanted = normalize(name);
    let parts: Vec<std::ops::Range<usize>> = crate::basics::sentences(text);
    // Une initiale (« J. Dupont ») coupe la phrase en deux : on essaie aussi deux morceaux à la suite.
    let sentence = parts.iter().map(|r| text[r.clone()].trim())
        .chain(parts.windows(2).map(|w| text[w[0].start..w[1].end].trim()))
        .find(|s| normalize(s).contains(&wanted)).unwrap_or(text.trim());
    if sentence.chars().count() > 240 { format!("{}…", sentence.chars().take(240).collect::<String>()) } else { sentence.to_owned() }
}

/// Pour l’écran « À trancher » et l’ontologie : doublons probables, noms à corriger dans les textes, noms réunis.
pub fn overview(v: &Vault, scope: Option<&str>) -> Result<Value> {
    // Comme le graphe : tant que rien n'a été écrit, la même réponse resservie (la relecture des textes coûte cher).
    static LAST: std::sync::Mutex<Option<((String, String, Option<String>, u64), Value)>> = std::sync::Mutex::new(None);
    let key = (v.dir.to_string_lossy().into_owned(), v.session.clone(), scope.map(str::to_owned), v.db.total_changes());
    if let Some((_, value)) = LAST.lock().ok().as_ref().and_then(|l| l.as_ref()).filter(|(k, _)| *k == key) {
        return Ok(value.clone());
    }
    let value = read_overview(v, scope)?;
    if let Ok(mut last) = LAST.lock() { *last = Some((key, value.clone())); }
    Ok(value)
}

fn read_overview(v: &Vault, scope: Option<&str>) -> Result<Value> {
    let domain = crate::spaces::domain(v, scope)?;
    let graph = crate::graph::scoped(v, scope)?;
    let mut docs: HashMap<&str, HashSet<&str>> = HashMap::new();
    for edge in graph["edges"].as_array().into_iter().flatten().filter(|e| e["kind"] == "mentions") {
        docs.entry(edge["target"].as_str().unwrap_or("")).or_default().insert(edge["source"].as_str().unwrap_or(""));
    }
    // Pour trancher sans ouvrir les dépôts : une phrase où chaque nom apparaît.
    let mut quotes: HashMap<&str, Value> = HashMap::new();
    let labels: HashMap<&str, &str> = graph["nodes"].as_array().into_iter().flatten()
        .map(|n| (n["id"].as_str().unwrap_or(""), n["label"].as_str().unwrap_or(""))).collect();
    for edge in graph["edges"].as_array().into_iter().flatten().filter(|e| e["kind"] == "mentions") {
        let id = edge["target"].as_str().unwrap_or("");
        if quotes.contains_key(id) { continue; }
        let label = labels.get(id).copied().unwrap_or("");
        if let Some(proof) = edge["proofs"].as_array().and_then(|p| p.first()) {
            let text = proof["text"].as_str().unwrap_or("");
            quotes.insert(id, json!({"text": excerpt(text, label), "item": proof["item"], "cid": proof["cid"]}));
        }
    }
    let ids: HashMap<(&str, &str), &str> = graph["nodes"].as_array().into_iter().flatten()
        .map(|n| ((n["label"].as_str().unwrap_or(""), n["kind"].as_str().unwrap_or("")), n["id"].as_str().unwrap_or(""))).collect();
    let mut nodes: Vec<(&str, &str, usize)> = graph["nodes"].as_array().into_iter().flatten()
        .filter(|n| ["PER", "NAME", "ORG", "PROJECT", "LOC", "TERM"].contains(&n["kind"].as_str().unwrap_or("")))
        .map(|n| (n["label"].as_str().unwrap_or(""), n["kind"].as_str().unwrap_or(""), docs.get(n["id"].as_str().unwrap_or("")).map_or(0, HashSet::len)))
        .collect();
    nodes.sort();
    let id_of = |n: &(&str, &str, usize)| ids.get(&(n.0, n.1)).copied().unwrap_or("");
    let mut pairs = Vec::new();
    // Filtre rapide avant la comparaison complète : un doublon partage sa première lettre, un mot, ou c'est un sigle.
    let signs: Vec<(Option<char>, HashSet<String>, bool)> = nodes.iter().map(|n| {
        let flat = normalize(n.0);
        (flat.chars().find(|c| c.is_alphanumeric()),
         flat.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 1).map(str::to_owned).collect(),
         is_acronym(n.0))
    }).collect();
    for (i, a) in nodes.iter().enumerate() {
        for (j, b) in nodes.iter().enumerate().skip(i + 1) {
            let (x, y) = (&signs[i], &signs[j]);
            if x.0 != y.0 && !x.2 && !y.2 && x.1.is_disjoint(&y.1) { continue; }
            // Deux fois la même écriture : rien à renommer. Ce sont deux cases classées différemment à la main.
            if a.0.to_lowercase() == b.0.to_lowercase() { continue; }
            let Some(reason) = alike(a.0, a.1, b.0, b.1) else { continue };
            let (heard, canonical) = pair_key(a.0, b.0);
            let refused: bool = v.db.query_row("SELECT EXISTS(SELECT 1 FROM name_choices WHERE domain=?1 AND heard=?2 AND canonical=?3 AND accepted=0)",
                params![domain, heard, canonical], |r| r.get(0))?;
            if refused { continue; }
            let (keep, other) = if keeps(a, b, reason) { (a, b) } else { (b, a) };
            let side = |n: &(&str, &str, usize)| json!({"name":n.0,"kind":n.1,"documents":n.2,"id":id_of(n),"quote":quotes.get(id_of(n))});
            let empty = HashSet::new();
            let shared = docs.get(id_of(a)).unwrap_or(&empty).intersection(docs.get(id_of(b)).unwrap_or(&empty)).count();
            pairs.push(json!({"reason":reason,"keep":side(keep),"other":side(other),"shared":shared}));
        }
    }
    let rank = |p: &Value| match p["reason"].as_str() {
        Some("le même nom écrit autrement") | Some("une forme juridique en plus") => 0,
        Some("des écritures très proches") | Some("une initiale") | Some("un sigle") => 1,
        _ => 2,
    };
    pairs.sort_by_key(rank);
    let total = pairs.len();
    pairs.truncate(40);
    let mut q = v.db.prepare("SELECT alias,spelled,canonical FROM person_aliases WHERE domain=?1 ORDER BY canonical,spelled")?;
    let merged = q.query_map([&domain], |r| Ok(json!({"alias":r.get::<_,String>(0)?,"spelled":r.get::<_,String>(1)?,"canonical":r.get::<_,String>(2)?})))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let history = crate::history::list(v, &domain)?;
    Ok(json!({"pairs":pairs,"morePairs":total.saturating_sub(40),"suggestions":crate::names::everywhere(v, scope)?,"merged":merged,"history":history}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rename_leaves_other_names_alone() {
        let swap = |t: &str, a: &str, b: &str| replace(t, a, b);
        assert_eq!(swap("Marina vient. Marina Lopez aussi, et Marina Potdevin.", "Marina", "Marina Potdevin"),
            "Marina Potdevin vient. Marina Lopez aussi, et Marina Potdevin.");
        assert_eq!(swap("J’ai vu Marina Pot de vin, puis Marina. Pot de vin rouge.", "Marina Pot de vin", "Marina Potdevin"),
            "J’ai vu Marina Potdevin, puis Marina. Pot de vin rouge.");
        assert_eq!(swap("Potdevin et Marina Potdevin.", "Potdevin", "Marina Potdevin"), "Marina Potdevin et Marina Potdevin.");
        assert_eq!(swap("Helene et Hélène.", "Helene", "Hélène"), "Hélène et Hélène.");
        assert_eq!(swap("Un pot de vin.", "Pot", "Paul"), "Un pot de vin.");
        assert_eq!(alike("Marina", "PER", "Marina Potdevin", "PER"), Some("un prénom seul"));
        assert_eq!(alike("Marina Pot de vin", "PER", "Marina Potdevin", "PER"), Some("le même nom écrit autrement"));
        assert_eq!(alike("Marina Potdevin", "PER", "Marina Poidevin", "NAME"), Some("des écritures très proches"));
        assert_eq!(alike("Marina Lopez", "PER", "Marina Potdevin", "PER"), None);
        assert_eq!(alike("Marina", "PER", "Marine", "LOC"), None);
        assert_eq!(alike("Rivage1", "ORG", "Rivage2", "ORG"), None);
        assert!(keeps(&("Marina Potdevin", "PER", 1), &("Marina Pot de vin", "PER", 1), "le même nom écrit autrement"));
        assert!(keeps(&("Marina Pot de vin", "PER", 4), &("Marina Potdevin", "PER", 1), "le même nom écrit autrement"));
        assert!(keeps(&("Marina Potdevin", "PER", 1), &("Marina", "PER", 9), "un prénom seul"));
        assert_eq!(alike("J. Dupont", "PER", "Jean Dupont", "PER"), Some("une initiale"));
        assert_eq!(alike("J Dupont", "PER", "Paul Dupont", "PER"), None);
        assert!(keeps(&("Jean Dupont", "PER", 1), &("J. Dupont", "PER", 5), "une initiale"));
        assert_eq!(alike("OMS", "ORG", "Organisation mondiale de la santé", "ORG"), Some("un sigle"));
        assert_eq!(alike("OMS", "ORG", "Organisation des Nations unies", "ORG"), None);
        assert_eq!(alike("Rivage SAS", "ORG", "Rivage", "ORG"), Some("une forme juridique en plus"));
        assert!(keeps(&("Rivage", "ORG", 2), &("Rivage SAS", "ORG", 2), "une forme juridique en plus"));
        assert_eq!(alike("Rivage", "NAME", "Rivage SAS", "ORG"), Some("une forme juridique en plus"));
        assert_eq!(alike("Rivage", "LOC", "Rivage SAS", "ORG"), None);
    }

    #[test]
    fn a_pair_shows_where_each_name_is_said() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut v, _) = Vault::create(dir.path(), "0042")?;
        let id = v.note("Jean Dupont ouvre la séance. Plus tard, J. Dupont signe le registre.")?;
        crate::voice::annotate(&mut v, &id, "Jean Dupont", "PER")?;
        crate::voice::annotate(&mut v, &id, "J. Dupont", "PER")?;
        let pair = overview(&v, None)?["pairs"][0].clone();
        assert_eq!(pair["reason"], "une initiale");
        assert_eq!(pair["keep"]["name"], "Jean Dupont");
        assert_eq!(pair["shared"], 1);
        assert_eq!(pair["other"]["quote"]["text"], "Plus tard, J. Dupont signe le registre.");
        assert_eq!(pair["keep"]["quote"]["item"], id.as_str());
        Ok(())
    }

    #[test]
    fn a_change_saved_before_the_detailed_history_can_still_be_undone() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut v, _) = Vault::create(dir.path(), "0042")?;
        let id = v.note("Karim Ostel vient.")?;
        crate::voice::annotate(&mut v, &id, "Karim Ostel", "PER")?;
        rename(&mut v, None, "Karim Ostel", "Karim Hostel", "PER", true)?;
        // La forme enregistrée par la version précédente : ni « v » ni action, des listes entières d’avant.
        v.db.execute("UPDATE name_journal SET record=json_object('old','Karim Ostel','new','Karim Hostel','items',json_extract(record,'$.items'),'aliases',json('[]'),'choices',json('[]'))", [])?;
        let entry = overview(&v, None)?["history"][0].clone();
        assert_eq!((entry["action"].as_str(), entry["locked"].as_bool()), (Some("rename"), Some(false)));
        undo(&mut v, None, entry["id"].as_i64().unwrap())?;
        assert_eq!(String::from_utf8(v.source(&id)?.2)?, "Karim Ostel vient.");
        assert!(overview(&v, None)?["merged"].as_array().unwrap().is_empty());
        Ok(())
    }

    #[test]
    fn each_change_is_undone_on_its_own() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut v, _) = Vault::create(dir.path(), "0042")?;
        let atlas = v.note("Karim Ostel vient.")?;
        let boreal = v.note("Lise Dorval vient.")?;
        for (id, name) in [(&atlas, "Karim Ostel"), (&boreal, "Lise Dorval")] {
            crate::voice::annotate(&mut v, id, name, "PER")?;
        }
        let said = |v: &Vault, id: &str| -> Result<String> { Ok(String::from_utf8(v.source(id)?.2)?) };
        let history = |v: &Vault| -> Result<Vec<Value>> { Ok(overview(v, None)?["history"].as_array().unwrap().clone()) };
        rename(&mut v, None, "Karim Ostel", "Karim Hostel", "PER", true)?;
        rename(&mut v, None, "Lise Dorval", "Lise Dorvale", "PER", true)?;
        distinct(&mut v, None, "Karim Hostel", "Lise Dorvale")?;
        assert_eq!(history(&v)?.len(), 3);
        // La plus ancienne s'annule sans toucher aux deux suivantes.
        let oldest = history(&v)?[2]["id"].as_i64().unwrap();
        undo(&mut v, None, oldest)?;
        assert_eq!(said(&v, &atlas)?, "Karim Ostel vient.");
        assert_eq!(said(&v, &boreal)?, "Lise Dorvale vient.");
        assert_eq!(history(&v)?.len(), 2);
        assert!(undo(&mut v, None, oldest).is_err());
        // Deux changements en chaîne : le premier attend que le second soit annulé.
        rename(&mut v, None, "Lise Dorvale", "Lise Dorvalle", "PER", true)?;
        let chain: Vec<i64> = history(&v)?.iter().filter(|h| h["action"] == "rename").map(|h| h["id"].as_i64().unwrap()).collect();
        assert!(undo(&mut v, None, chain[1]).is_err());
        assert_eq!(said(&v, &boreal)?, "Lise Dorvalle vient.");
        undo(&mut v, None, chain[0])?;
        undo(&mut v, None, chain[1])?;
        assert_eq!(said(&v, &boreal)?, "Lise Dorval vient.");
        Ok(())
    }

    #[test]
    fn a_person_is_renamed_and_merged_everywhere_then_undone() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut v, _) = Vault::create(dir.path(), "0042")?;
        let first = v.note("Marina Potdevin prépare la salle.")?;
        let second = v.note("Marina Potdevine apporte les clés.")?;
        for (id, name) in [(&first, "Marina Potdevin"), (&second, "Marina Potdevine")] {
            crate::voice::annotate(&mut v, id, name, "PER")?;
        }
        let people = |v: &Vault| -> Result<Vec<String>> {
            Ok(crate::graph::scoped(v, None)?["nodes"].as_array().unwrap().iter().filter(|n| n["kind"] == "PER")
                .map(|n| n["label"].as_str().unwrap().to_owned()).collect())
        };
        assert_eq!(people(&v)?.len(), 2);
        assert_eq!(overview(&v, None)?["pairs"][0]["reason"], "des écritures très proches");
        assert_eq!(preview(&v, None, "Marina Potdevine", "Marina Potdevin", "PER")?["places"], 1);
        rename(&mut v, None, "Marina Potdevine", "Marina Potdevin", "PER", true)?;
        assert_eq!(people(&v)?, ["Marina Potdevin"]);
        assert_eq!(String::from_utf8(v.source(&second)?.2)?, "Marina Potdevin apporte les clés.");
        assert!(overview(&v, None)?["pairs"].as_array().unwrap().is_empty());
        let newest = |v: &Vault| -> Result<i64> { Ok(overview(v, None)?["history"][0]["id"].as_i64().unwrap()) };
        let id = newest(&v)?;
        undo(&mut v, None, id)?;
        assert_eq!(people(&v)?.len(), 2);
        assert_eq!(v.document(&second)?["title"], "Marina Potdevine apporte les clés.");
        // Sans toucher au texte, le graphe réunit quand même ; on peut ensuite séparer.
        rename(&mut v, None, "Marina Potdevine", "Marina Potdevin", "PER", false)?;
        assert_eq!(people(&v)?, ["Marina Potdevin"]);
        assert!(String::from_utf8(v.source(&second)?.2)?.contains("Potdevine"));
        separate(&mut v, None, "marina potdevine")?;
        assert_eq!(people(&v)?.len(), 2);
        distinct(&mut v, None, "Marina Potdevine", "Marina Potdevin")?;
        assert!(overview(&v, None)?["pairs"].as_array().unwrap().is_empty());
        // Un nom mal écrit puis corrigé : le dernier nom l’emporte sur la chaîne.
        rename(&mut v, None, "Marina Potdevin", "Marina Potvin", "PER", true)?;
        rename(&mut v, None, "Marina Potvin", "Marina Potdevin", "PER", true)?;
        assert!(String::from_utf8(v.source(&first)?.2)?.contains("Marina Potdevin"));
        assert!(rename(&mut v, None, "Marina", "Marina", "PER", true).is_err());
        v.remove(&first)?;
        v.remove(&second)?;
        // Aucun texte d’un document supprimé ne reste dans le journal.
        assert_eq!(v.db.query_row("SELECT count(*) FROM name_journal WHERE json_array_length(record,'$.items')>0", [], |r| r.get::<_, i64>(0))?, 0);
        Ok(())
    }
}
