//! Noms mal transcrits ou donnés à moitié : proposer le nom déjà confirmé ailleurs dans le même périmètre.
//! Rien ne change sans un oui ; après un oui, la même faute d’orthographe est corrigée dans les vocaux suivants,
//! avec un bouton pour annuler. Un non est retenu.

use crate::vault::{normalize, plain_passages, Passage, Vault};
use crate::Result;
use regex::Regex;
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Sans changement de version du coffre : une version plus ancienne de Coffre doit pouvoir le rouvrir.
pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS name_choices(domain TEXT NOT NULL, heard TEXT NOT NULL, canonical TEXT NOT NULL, accepted INTEGER NOT NULL, PRIMARY KEY(domain,heard,canonical));
CREATE TABLE IF NOT EXISTS name_fixes(item TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE, heard TEXT NOT NULL, canonical TEXT NOT NULL, before TEXT NOT NULL, after TEXT NOT NULL, PRIMARY KEY(item,heard));
CREATE TABLE IF NOT EXISTS person_aliases(domain TEXT NOT NULL, alias TEXT NOT NULL, spelled TEXT NOT NULL, canonical TEXT NOT NULL, label TEXT NOT NULL, PRIMARY KEY(domain,alias));
CREATE TABLE IF NOT EXISTS name_journal(id INTEGER PRIMARY KEY AUTOINCREMENT, domain TEXT NOT NULL, record TEXT NOT NULL);
CREATE TRIGGER IF NOT EXISTS journal_forget AFTER DELETE ON items BEGIN
    DELETE FROM name_journal WHERE EXISTS(SELECT 1 FROM json_each(name_journal.record,'$.items') h WHERE json_extract(h.value,'$.id')=old.id);
END;";

/// Mots qui prennent une majuscule en tête de phrase sans être des noms.
pub(crate) const COMMON: &str = " les des une mes tes ses nos vos leur leurs cette ces mon ton son notre votre elle elles ils nous vous moi toi lui eux que qui quoi dont quand comment pourquoi combien est sont etait sera avec sans sous sur dans pour par mais donc car puis alors aussi apres avant comme encore deja ici bon bien oui non sinon voila voici merci bonjour bonsoir salut super parce lundi mardi mercredi jeudi vendredi samedi dimanche janvier fevrier mars avril mai juin juillet aout septembre octobre novembre decembre il on je tu ca ce se si ne pas plus tres trop peu tout tous toute toutes rien faut fait faire penser pense note rappel rappeler demander ensuite enfin hier demain aujourd pareil pareille pareils pareilles bref pourtant cependant justement exactement effectivement finalement franchement clairement normalement globalement forcement apparemment vraiment tellement toujours jamais souvent parfois depuis pendant contre entre parmi vers hors chez selon malgre grace sauf autre autres meme memes quelque quelques chaque plusieurs certains certaines beaucoup assez autour dessous dessus dedans dehors devant derriere ailleurs partout celui celle ceux celles truc trucs chose choses ";

#[derive(Debug, PartialEq, Clone)]
pub struct Suggestion {
    pub heard: String,
    pub canonical: String,
    pub label: String,
    /// « complet » : un prénom auquel il manque la suite ; « orthographe » : un nom écrit autrement.
    pub kind: &'static str,
}

pub(crate) fn tokens(text: &str) -> Vec<(usize, &str)> {
    static WORD: std::sync::LazyLock<Regex> = std::sync::LazyLock::new(|| Regex::new(r"\p{L}+(?:-\p{L}+)*").unwrap());
    WORD.find_iter(text).map(|m| (m.start(), m.as_str())).collect()
}

pub(crate) fn capitalized(word: &str) -> bool {
    word.chars().next().is_some_and(char::is_uppercase)
}

/// Une faute de transcription change peu de lettres ; la première reste.
pub(crate) fn close(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (normalize(a).chars().collect(), normalize(b).chars().collect());
    let shortest = a.len().min(b.len());
    if shortest < 3 || a[0] != b[0] || a.len().abs_diff(b.len()) > 2 { return false; }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let next = (corner + usize::from(x != y)).min(row[j] + 1).min(row[j + 1] + 1);
            corner = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()] <= if shortest >= 8 { 2 } else { 1 }
}

/// Les occurrences à remplacer : le mot entendu, et pour un prénom seulement là où la suite manque
/// et où il n’appartient pas à un autre nom composé.
fn places(text: &str, heard: &str, canonical: &str, completing: bool) -> Vec<(usize, usize)> {
    let all = tokens(text);
    let rest: Vec<String> = canonical.split_whitespace().skip(1).map(normalize).collect();
    let joined = |a: usize, b: usize| text[all[a].0 + all[a].1.len()..all[b].0].chars().all(char::is_whitespace);
    (0..all.len()).filter(|&i| {
        let (_, word) = all[i];
        if word.to_lowercase() != heard.to_lowercase() || !capitalized(word) { return false; }
        if !completing { return true; }
        let full = !rest.is_empty() && rest.iter().enumerate().all(|(k, part)|
            all.get(i + 1 + k).is_some_and(|(_, w)| normalize(w) == *part));
        let other_after = all.get(i + 1).is_some_and(|(_, w)| capitalized(w) && joined(i, i + 1));
        let other_before = i > 0 && capitalized(all[i - 1].1) && joined(i - 1, i)
            && !COMMON.contains(&format!(" {} ", normalize(all[i - 1].1)));
        !full && !other_after && !other_before
    }).map(|i| (all[i].0, all[i].0 + all[i].1.len())).collect()
}

fn rewrite(text: &str, heard: &str, canonical: &str, completing: bool) -> String {
    let mut out = text.to_owned();
    for (from, to) in places(text, heard, canonical, completing).into_iter().rev() {
        out.replace_range(from..to, canonical);
    }
    out
}

/// `confirmed` : noms classés ou acceptés à la main. `full` : noms de personnes en plusieurs mots, détectés ou confirmés.
fn find(text: &str, confirmed: &[(String, String)], full: &[(String, String)]) -> Vec<Suggestion> {
    // Les mots des noms connus : écrits ainsi, ils sont justes.
    let mut exact: HashSet<String> = HashSet::new();
    // Seul un nom confirmé à la main sert de modèle d’orthographe : une détection peut elle-même porter la faute.
    let mut models: BTreeMap<String, String> = BTreeMap::new();
    for (name, label) in confirmed {
        for (_, word) in tokens(name) {
            if capitalized(word) && word.chars().count() >= 3 { models.insert(word.to_owned(), label.clone()); }
        }
    }
    for (name, _) in confirmed.iter().chain(full) {
        exact.extend(tokens(name).iter().map(|(_, w)| w.to_lowercase()));
    }
    let lowercase: HashSet<String> = tokens(text).iter().filter(|(_, w)| !capitalized(w)).map(|(_, w)| w.to_lowercase()).collect();
    let mut out: Vec<Suggestion> = Vec::new();
    let mut seen = HashSet::new();
    for (_, word) in tokens(text) {
        if !capitalized(word) || word.chars().count() < 3 || !seen.insert(word.to_lowercase()) { continue; }
        let plain = normalize(word);
        if COMMON.contains(&format!(" {plain} ")) { continue; }
        let mut found: Vec<Suggestion> = full.iter()
            .filter(|(name, _)| name.split_whitespace().next().is_some_and(|first| normalize(first) == plain)
                && !places(text, word, name, true).is_empty())
            .map(|(name, label)| Suggestion { heard: word.into(), canonical: name.clone(), label: label.clone(), kind: "complet" })
            .collect();
        if found.is_empty() && !exact.contains(&word.to_lowercase()) && !lowercase.contains(&word.to_lowercase()) {
            found = models.iter().filter(|(model, _)| close(word, model))
                .map(|(model, label)| Suggestion { heard: word.into(), canonical: model.clone(), label: label.clone(), kind: "orthographe" })
                .collect();
        }
        found.truncate(3);
        out.extend(found);
    }
    out
}

fn domain_of(v: &Vault, item: &str) -> Result<(String, String)> {
    let (space, kind): (Option<String>, String) = v.db.query_row("SELECT space_id,kind FROM items WHERE id=?1", [item],
        |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok((crate::spaces::domain(v, space.as_deref())?, kind))
}

fn passages(db: &rusqlite::Connection, item: &str) -> Result<Vec<Passage>> {
    let mut q = db.prepare("SELECT text,page,start,end,rects,uncertain FROM chunks WHERE item=?1 ORDER BY ord")?;
    let rows = q.query_map([item], |r| Ok(Passage {
        text: r.get(0)?, page: r.get(1)?, start: r.get(2)?, end: r.get(3)?,
        rects: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or(Value::Null), uncertain: r.get(5)?,
    }))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

struct Known {
    name: String,
    label: String,
    item: String,
    confirmed: bool,
}

fn all_known(v: &Vault, domain: &str) -> Result<Vec<Known>> {
    let inside = "JOIN items i ON i.id=x.item LEFT JOIN space_domain d ON d.id=i.space_id WHERE ifnull(d.domain,'')=?1";
    let mut out = Vec::new();
    for (confirmed, sql) in [
        (true, format!("SELECT DISTINCT x.name,x.label,x.item FROM annotations x {inside} AND x.label IN ('PER','ORG','LOC','PROJECT','NAME','TERM')")),
        (false, format!("SELECT DISTINCT x.name,x.label,x.item FROM (SELECT c.item,m.name,m.label FROM mentions m JOIN chunks c ON c.id=m.chunk) x {inside} AND x.label='PER'")),
    ] {
        let mut q = v.db.prepare(&sql)?;
        let rows = q.query_map([domain], |r| Ok(Known { name: r.get(0)?, label: r.get(1)?, item: r.get(2)?, confirmed }))?;
        for row in rows { out.push(row?); }
    }
    Ok(out)
}

/// Les noms connus ailleurs que dans le document corrigé : confirmés à la main, et noms complets de personnes.
fn known(all: &[Known], item: &str) -> (Vec<(String, String)>, Vec<(String, String)>) {
    let mut confirmed: Vec<(String, String)> = all.iter().filter(|k| k.confirmed && k.item != item)
        .map(|k| (k.name.clone(), k.label.clone())).collect();
    confirmed.sort();
    confirmed.dedup();
    let mut full: HashMap<String, (String, String)> = HashMap::new();
    for k in all.iter().filter(|k| k.item != item) {
        let words: Vec<&str> = k.name.split_whitespace().collect();
        let person = k.label == "PER" || k.label == "NAME";
        if person && (2..=4).contains(&words.len()) && words.iter().all(|w| capitalized(w) && w.chars().all(|c| c.is_alphabetic() || "-’'".contains(c))) {
            full.insert(normalize(&k.name), (k.name.clone(), k.label.clone()));
        }
    }
    let mut full: Vec<_> = full.into_values().collect();
    full.sort();
    (confirmed, full)
}

fn decision(v: &Vault, domain: &str, s: &Suggestion) -> Result<Option<bool>> {
    Ok(v.db.query_row("SELECT accepted FROM name_choices WHERE domain=?1 AND heard=?2 AND canonical=?3",
        params![domain, s.heard.to_lowercase(), s.canonical], |r| r.get(0)).optional()?)
}

fn pending(v: &Vault, item: &str) -> Result<Vec<(Suggestion, bool)>> {
    let (domain, _) = domain_of(v, item)?;
    pending_with(v, item, &all_known(v, &domain)?)
}

fn pending_with(v: &Vault, item: &str, all: &[Known]) -> Result<Vec<(Suggestion, bool)>> {
    let (domain, kind) = domain_of(v, item)?;
    // Seuls un vocal et une note se corrigent : un fichier importé reste tel qu’il est.
    if kind != "audio" && kind != "note" { return Ok(Vec::new()); }
    let text = passages(&v.db, item)?.iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join("\n");
    let (confirmed, full) = known(all, item);
    let mut out = Vec::new();
    for s in find(&text, &confirmed, &full) {
        match decision(v, &domain, &s)? {
            Some(false) => {}
            said => out.push((s, said == Some(true))),
        }
    }
    out.truncate(8);
    Ok(out)
}

pub fn list(v: &Vault, item: &str) -> Result<Value> {
    let suggestions: Vec<Value> = pending(v, item)?.into_iter()
        .map(|(s, _)| json!({"heard":s.heard,"canonical":s.canonical,"kind":s.kind})).collect();
    let mut q = v.db.prepare("SELECT heard,canonical FROM name_fixes WHERE item=?1 ORDER BY heard")?;
    let fixes = q.query_map([item], |r| Ok(json!({"heard":r.get::<_,String>(0)?,"canonical":r.get::<_,String>(1)?})))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!({"suggestions":suggestions,"fixes":fixes}))
}

/// Réécrit un vocal ou une note en gardant chaque repère de temps.
pub(crate) fn rewrite_item(v: &Vault, tx: &rusqlite::Transaction, item: &str, kind: &str, change: &dyn Fn(&str) -> String) -> Result<()> {
    let new = if kind == "note" {
        let old = String::from_utf8(v.source(item)?.2)?;
        let body = change(&old);
        tx.execute("INSERT OR REPLACE INTO notes VALUES(?1,?2)", params![item, body])?;
        let first = |t: &str| t.lines().next().unwrap_or(t).chars().take(90).collect::<String>();
        tx.execute("UPDATE items SET title=?2 WHERE id=?1 AND title=?3", params![item, first(&body), first(&old)])?;
        plain_passages(&body)
    } else {
        passages(tx, item)?.into_iter().map(|mut p| { p.text = change(&p.text); p }).collect()
    };
    tx.execute("DELETE FROM chunks WHERE item=?1", [item])?;
    Vault::insert_chunks(tx, item, &new)?;
    if let Some(body) = tx.query_row("SELECT body FROM voice_edits WHERE item=?1", [item], |r| r.get::<_, String>(0)).optional()? {
        tx.execute("UPDATE voice_edits SET body=?2 WHERE item=?1", params![item, change(&body)])?;
    }
    Ok(())
}

/// Remplace dans le texte et classe le nom pour qu’il désigne la même personne.
fn apply(v: &mut Vault, item: &str, s: &Suggestion) -> Result<()> {
    let completing = s.kind == "complet";
    let (_, kind) = domain_of(v, item)?;
    let tx = v.db.unchecked_transaction()?;
    rewrite_item(v, &tx, item, &kind, &|text| rewrite(text, &s.heard, &s.canonical, completing))?;
    crate::voice::classify(&tx, item, Some((&s.canonical, &s.label)))?;
    tx.commit()?;
    Ok(())
}

/// Un même oui ou non sur un ou plusieurs dépôts : une seule entrée dans l’historique.
pub fn decide_many(v: &mut Vault, items: &[String], heard: &str, canonical: &str, accept: bool) -> Result<()> {
    // Seule une proposition affichée peut être appliquée : pas de remplacement arbitraire.
    let mut found = Vec::new();
    for item in items {
        if let Some((s, _)) = pending(v, item)?.into_iter().find(|(s, _)| s.heard == heard && s.canonical == canonical) {
            found.push((item.clone(), s));
        }
    }
    let Some((first, s)) = found.first().cloned() else { return Err("Cette proposition n’est plus d’actualité.".into()) };
    let (domain, _) = domain_of(v, &first)?;
    // Un non ne touche aucun texte et vaut pour tout le périmètre.
    if !accept { found.truncate(1); }
    for (item, _) in &found {
        if domain_of(v, item)?.0 != domain { return Err("Ces dépôts ne sont pas du même périmètre.".into()); }
    }
    let ids: Vec<String> = if accept { found.iter().map(|f| f.0.clone()).collect() } else { Vec::new() };
    crate::history::record(v, &domain.clone(), if accept { "yes" } else { "no" }, &s.heard, &s.canonical, &ids, |v| {
        if accept {
            for (item, s) in &found { apply(v, item, s)?; }
        }
        v.db.execute("INSERT OR REPLACE INTO name_choices VALUES(?1,?2,?3,?4)",
            params![domain, s.heard.to_lowercase(), s.canonical, accept])?;
        Ok(())
    })
}

pub fn decide(v: &mut Vault, item: &str, heard: &str, canonical: &str, accept: bool) -> Result<Value> {
    decide_many(v, &[item.to_owned()], heard, canonical, accept)?;
    list(v, item)
}

/// Tout ce qu’une réécriture change dans un document, pour pouvoir revenir en arrière.
pub(crate) fn snapshot(v: &Vault, item: &str) -> Result<String> {
    let texts: Vec<String> = passages(&v.db, item)?.into_iter().map(|p| p.text).collect();
    let one = |sql: &str| -> Result<Option<String>> { Ok(v.db.query_row(sql, [item], |r| r.get(0)).optional()?) };
    let mut q = v.db.prepare("SELECT norm,name,label FROM annotations WHERE item=?1 ORDER BY norm")?;
    let marks: Vec<[String; 3]> = q.query_map([item], |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?]))?.collect::<rusqlite::Result<_>>()?;
    Ok(json!({"texts":texts,"edit":one("SELECT body FROM voice_edits WHERE item=?1")?,"note":one("SELECT body FROM notes WHERE item=?1")?,
        "title":one("SELECT title FROM items WHERE id=?1")?,"marks":marks}).to_string())
}

/// Ce qui doit être inchangé pour qu’une annulation soit sûre : les textes, pas les classements ajoutés depuis.
pub(crate) fn same_text(a: &str, b: &str) -> Result<bool> {
    let (a, b): (Value, Value) = (serde_json::from_str(a)?, serde_json::from_str(b)?);
    Ok(a["texts"] == b["texts"] && a["note"] == b["note"] && a["edit"] == b["edit"])
}

pub(crate) fn restore(tx: &rusqlite::Transaction, item: &str, before: &str, after: &str) -> Result<()> {
    let old: Value = serde_json::from_str(before)?;
    let then: Value = serde_json::from_str(after)?;
    let new = match old["note"].as_str() {
        Some(body) => {
            tx.execute("INSERT OR REPLACE INTO notes VALUES(?1,?2)", params![item, body])?;
            plain_passages(body)
        }
        None => {
            let mut kept = passages(tx, item)?;
            let texts = old["texts"].as_array().ok_or("Ancien texte illisible.")?;
            if texts.len() != kept.len() { return Err("Ancien texte illisible.".into()); }
            for (p, text) in kept.iter_mut().zip(texts) { p.text = text.as_str().unwrap_or("").to_owned(); }
            kept
        }
    };
    tx.execute("DELETE FROM chunks WHERE item=?1", [item])?;
    Vault::insert_chunks(tx, item, &new)?;
    if let Some(body) = old["edit"].as_str() {
        tx.execute("UPDATE voice_edits SET body=?2 WHERE item=?1", params![item, body])?;
    }
    if let Some(title) = old["title"].as_str() {
        tx.execute("UPDATE items SET title=?2 WHERE id=?1", params![item, title])?;
    }
    // Seuls les classements que ce changement avait ajoutés ou retirés reviennent en arrière.
    let marks = |v: &Value| v["marks"].as_array().cloned().unwrap_or_default();
    let (was, became) = (marks(&old), marks(&then));
    for mark in became.iter().filter(|m| !was.contains(m)) {
        tx.execute("DELETE FROM annotations WHERE item=?1 AND norm=?2", params![item, mark[0].as_str()])?;
    }
    for mark in was.iter().filter(|m| !became.contains(m)) {
        tx.execute("INSERT OR REPLACE INTO annotations VALUES(?1,?2,?3,?4)", params![item, mark[0].as_str(), mark[1].as_str(), mark[2].as_str()])?;
    }
    crate::voice::apply_annotations(tx, item)?;
    Ok(())
}

/// Toutes les propositions du périmètre, réunies par paire, avec les dépôts concernés.
pub fn everywhere(v: &Vault, scope: Option<&str>) -> Result<Value> {
    let domain = crate::spaces::domain(v, scope)?;
    let all = all_known(v, &domain)?;
    let mut q = v.db.prepare("SELECT i.id,i.title FROM items i LEFT JOIN space_domain d ON d.id=i.space_id WHERE ifnull(d.domain,'')=?1 AND i.kind IN ('audio','note') ORDER BY i.created DESC,i.id DESC")?;
    let items = q.query_map([&domain], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let mut grouped: BTreeMap<(String, String), (&'static str, Vec<Value>)> = BTreeMap::new();
    for (id, title) in items {
        for (s, _) in pending_with(v, &id, &all)? {
            grouped.entry((s.heard, s.canonical)).or_insert((s.kind, Vec::new())).1.push(json!({"id":id,"title":title}));
        }
    }
    Ok(json!(grouped.into_iter().map(|((heard, canonical), (kind, items))| json!({"heard":heard,"canonical":canonical,"kind":kind,"items":items})).collect::<Vec<_>>()))
}

/// Après une transcription : les fautes d’orthographe déjà acceptées, quand un seul nom convient.
/// Un prénom à compléter reste une proposition : deux personnes peuvent le porter.
pub fn auto(v: &mut Vault, item: &str) -> Result<()> {
    v.db.execute("DELETE FROM name_fixes WHERE item=?1", [item])?;
    let all = pending(v, item)?;
    for (s, accepted) in &all {
        if !*accepted || s.kind != "orthographe" || all.iter().filter(|(o, _)| o.heard == s.heard).count() != 1 { continue; }
        let (domain, _) = domain_of(v, item)?;
        let ids = [item.to_owned()];
        crate::history::record(v, &domain, "auto", &s.heard, &s.canonical, &ids, |v| {
            let before = snapshot(v, item)?;
            apply(v, item, s)?;
            let after = snapshot(v, item)?;
            v.db.execute("INSERT OR REPLACE INTO name_fixes VALUES(?1,?2,?3,?4,?5)", params![item, s.heard, s.canonical, before, after])?;
            Ok(())
        })?;
    }
    Ok(())
}

/// Annuler une correction automatique vaut un non : elle n’est plus faite ni proposée.
pub fn undo(v: &mut Vault, item: &str, heard: &str) -> Result<Value> {
    let (canonical, before, after): (String, String, String) = v.db.query_row(
        "SELECT canonical,before,after FROM name_fixes WHERE item=?1 AND heard=?2", params![item, heard],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    if !same_text(&snapshot(v, item)?, &after)? {
        return Err("Le texte a changé depuis cette correction : corrige-le à la main.".into());
    }
    let (domain, _) = domain_of(v, item)?;
    let tx = v.db.transaction()?;
    restore(&tx, item, &before, &after)?;
    tx.execute("DELETE FROM name_fixes WHERE item=?1 AND heard=?2", params![item, heard])?;
    tx.execute("INSERT OR REPLACE INTO name_choices VALUES(?1,?2,?3,0)", params![domain, heard.to_lowercase(), canonical])?;
    tx.commit()?;
    crate::history::forget_automatic(v, item, heard)?;
    list(v, item)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn only_names_close_to_a_known_one_are_proposed() {
        let confirmed = owned(&[("Athos", "PROJECT"), ("Wafae", "PER")]);
        let full = owned(&[("Lise Mavrel", "PER"), ("Lise Dorin", "PER")]);
        let said = |text: &str| find(text, &confirmed, &full).into_iter().map(|s| format!("{}>{}", s.heard, s.canonical)).collect::<Vec<_>>();
        assert_eq!(said("Le projet Atos avance avec Wafa."), ["Atos>Athos", "Wafa>Wafae"]);
        assert_eq!(said("J'ai vu Lise hier."), ["Lise>Lise Mavrel", "Lise>Lise Dorin"]);
        // Déjà complet, autre nom composé, mot courant ou nom juste : rien.
        assert!(said("Lise Mavrel et Wafae parlent d’Athos.").is_empty());
        assert!(said("Lise Carvin arrive. Marie Lise aussi.").is_empty());
        assert!(said("Alors, après la réunion, Wafae part. Lundi aussi.").is_empty());
        assert!(!close("Atos", "Ator Nine") && !close("Bob", "Rob") && close("Atos", "Athos"));
        assert_eq!(rewrite("Lise vient. Lise Mavrel aussi, et Lise !", "Lise", "Lise Mavrel", true),
            "Lise Mavrel vient. Lise Mavrel aussi, et Lise Mavrel !");
    }

    #[test]
    fn a_yes_keeps_times_and_repeats_and_a_no_is_remembered() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut v, _) = Vault::create(dir.path(), "0042")?;
        let reference = v.note("Athos avance bien.")?;
        crate::voice::annotate(&mut v, &reference, "Athos", "PROJECT")?;
        let said = |text: &str, start: f64| Passage { text: text.into(), page: 0, start, end: start + 2.0, rects: Value::Null, uncertain: false };
        let vocal = |v: &mut Vault, title: &str| -> Result<String> {
            let (id, _) = v.import(title, title.as_bytes(), crate::vault::now())?;
            v.finish(&id, &[said("Bonjour.", 0.0), said("Le projet Atos démarre.", 30.0)])?;
            Ok(id)
        };
        let first = vocal(&mut v, "un.wav")?;
        assert_eq!(list(&v, &first)?["suggestions"][0]["canonical"], "Athos");
        assert!(list(&v, &first)?["fixes"].as_array().unwrap().is_empty(), "rien sans un premier oui");
        assert!(decide(&mut v, &first, "Atos", "Autre", true).is_err());
        decide(&mut v, &first, "Atos", "Athos", true)?;
        let doc = v.document(&first)?;
        assert_eq!((doc["passages"][1]["text"].as_str(), doc["passages"][1]["start"].as_f64()), (Some("Le projet Athos démarre."), Some(30.0)));
        assert_eq!(doc["annotations"][0]["name"], "Athos");
        // Le vocal suivant est corrigé tout seul, et l’annulation rend le texte et vaut un non.
        let second = vocal(&mut v, "deux.wav")?;
        assert_eq!(list(&v, &second)?["fixes"][0]["heard"], "Atos");
        assert_eq!(v.document(&second)?["passages"][1]["text"], "Le projet Athos démarre.");
        undo(&mut v, &second, "Atos")?;
        assert_eq!(v.document(&second)?["passages"][1]["text"], "Le projet Atos démarre.");
        let third = vocal(&mut v, "trois.wav")?;
        let after = list(&v, &third)?;
        assert!(after["suggestions"].as_array().unwrap().is_empty() && after["fixes"].as_array().unwrap().is_empty(), "{after}");
        // Un espace isolé ne reçoit pas les noms d’ailleurs.
        let sealed = crate::spaces::create(&v, "Privé", None, true)?;
        let sealed = sealed.as_str().or(sealed["id"].as_str()).unwrap().to_owned();
        let hidden = v.note("Le projet Athoss démarre.")?;
        v.db.execute("UPDATE items SET space_id=?1 WHERE id=?2", params![sealed, hidden])?;
        assert!(list(&v, &hidden)?["suggestions"].as_array().unwrap().is_empty());
        Ok(())
    }
}
