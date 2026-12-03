//! L’historique des changements de noms. Chaque entrée garde seulement ce qu’elle a changé, pour s’annuler
//! à elle seule ; si un changement plus récent porte sur la même chose, on le dit au lieu d’écraser.

use crate::names::{restore, same_text, snapshot};
use crate::vault::{now, Vault};
use crate::Result;
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const KEPT: u32 = 200;

type Aliases = BTreeMap<String, [String; 3]>;
type Choices = BTreeMap<(String, String), i64>;

fn aliases(v: &Vault, domain: &str) -> Result<Aliases> {
    let mut q = v.db.prepare("SELECT alias,spelled,canonical,label FROM person_aliases WHERE domain=?1")?;
    let rows = q.query_map([domain], |r| Ok((r.get(0)?, [r.get(1)?, r.get(2)?, r.get(3)?])))?.collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

fn choices(v: &Vault, domain: &str) -> Result<Choices> {
    let mut q = v.db.prepare("SELECT heard,canonical,accepted FROM name_choices WHERE domain=?1")?;
    let rows = q.query_map([domain], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// Fait le changement et note la différence qu’il a produite.
pub fn record(v: &mut Vault, domain: &str, action: &str, old: &str, new: &str, items: &[String],
    work: impl FnOnce(&mut Vault) -> Result<()>) -> Result<()> {
    let (names_before, said_before) = (aliases(v, domain)?, choices(v, domain)?);
    let before = items.iter().map(|id| snapshot(v, id)).collect::<Result<Vec<_>>>()?;
    work(v)?;
    let (names_after, said_after) = (aliases(v, domain)?, choices(v, domain)?);
    let mut texts = Vec::new();
    for (id, before) in items.iter().zip(before) {
        let after = snapshot(v, id)?;
        if after != before { texts.push(json!({"id":id,"before":before,"after":after})); }
    }
    let keys: BTreeSet<&String> = names_before.keys().chain(names_after.keys()).collect();
    let names: Vec<Value> = keys.into_iter().filter(|k| names_before.get(*k) != names_after.get(*k))
        .map(|k| json!({"key":k,"before":names_before.get(k),"after":names_after.get(k)})).collect();
    let keys: BTreeSet<&(String, String)> = said_before.keys().chain(said_after.keys()).collect();
    let said: Vec<Value> = keys.into_iter().filter(|k| said_before.get(*k) != said_after.get(*k))
        .map(|k| json!({"heard":k.0,"canonical":k.1,"before":said_before.get(k),"after":said_after.get(k)})).collect();
    if texts.is_empty() && names.is_empty() && said.is_empty() { return Ok(()); }
    let entry = json!({"v":2,"action":action,"old":old,"new":new,"at":now(),"items":texts,"aliases":names,"choices":said});
    v.db.execute("INSERT INTO name_journal(domain,record) VALUES(?1,?2)", params![domain, entry.to_string()])?;
    v.db.execute("DELETE FROM name_journal WHERE domain=?1 AND id NOT IN (SELECT id FROM name_journal WHERE domain=?1 ORDER BY id DESC LIMIT ?2)",
        params![domain, KEPT])?;
    Ok(())
}

fn rows(v: &Vault, domain: &str) -> Result<Vec<(i64, Value)>> {
    let mut q = v.db.prepare("SELECT id,record FROM name_journal WHERE domain=?1 ORDER BY id DESC")?;
    let found = q.query_map([domain], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    found.into_iter().map(|(id, text)| Ok((id, serde_json::from_str(&text)?))).collect()
}

/// Le plus récent d’abord. Les entrées d’avant l’historique détaillé ne s’annulent que si elles sont en tête.
pub fn list(v: &Vault, domain: &str) -> Result<Vec<Value>> {
    Ok(rows(v, domain)?.iter().enumerate().map(|(i, (id, r))| json!({"id":id,
        "action":r["action"].as_str().unwrap_or("rename"),"old":r["old"],"new":r["new"],"at":r["at"],
        "documents":r["items"].as_array().map_or(0, Vec::len),"locked":r["v"].is_null() && i > 0})).collect())
}

const NEWER: &str = "Un changement plus récent porte sur la même chose : annule-le d’abord, il est plus haut dans l’historique.";

pub fn undo(v: &mut Vault, domain: &str, id: i64) -> Result<()> {
    let all = rows(v, domain)?;
    let position = all.iter().position(|(i, _)| *i == id).ok_or("Ce changement n’est plus dans l’historique.")?;
    let entry = &all[position].1;
    let detailed = !entry["v"].is_null();
    if !detailed && position > 0 { return Err(NEWER.into()); }
    let items = entry["items"].as_array().cloned().unwrap_or_default();
    let text = |item: &Value, key: &str| item[key].as_str().unwrap_or("null").to_owned();
    if entry["action"] == "auto" {
        let item = items.first().map(|i| text(i, "id")).ok_or("Historique illisible.")?;
        crate::names::undo(v, &item, entry["old"].as_str().unwrap_or(""))?;
        v.db.execute("DELETE FROM name_journal WHERE id=?1", [id])?;
        return Ok(());
    }
    for item in &items {
        if !same_text(&snapshot(v, &text(item, "id"))?, &text(item, "after"))? {
            return Err("Un des textes a changé depuis. Annule d’abord le changement plus récent qui le touche, ou corrige à la main.".into());
        }
    }
    let current = aliases(v, domain)?;
    if detailed {
        for change in entry["aliases"].as_array().into_iter().flatten() {
            let now = json!(current.get(change["key"].as_str().unwrap_or("")));
            if now != change["after"] { return Err(NEWER.into()); }
        }
    }
    let said = choices(v, domain)?;
    // Un même oui donné ailleurs plus tard reste valable.
    let repeated = entry["action"] == "yes" && all.iter().any(|(other, r)| *other != id && r["action"] == "yes"
        && r["old"] == entry["old"] && r["new"] == entry["new"]);
    let tx = v.db.unchecked_transaction()?;
    for item in &items {
        restore(&tx, &text(item, "id"), &text(item, "before"), &text(item, "after"))?;
    }
    if detailed {
        for change in entry["aliases"].as_array().into_iter().flatten() {
            let key = change["key"].as_str().unwrap_or("");
            tx.execute("DELETE FROM person_aliases WHERE domain=?1 AND alias=?2", params![domain, key])?;
            if let Some(old) = change["before"].as_array() {
                tx.execute("INSERT INTO person_aliases VALUES(?1,?2,?3,?4,?5)",
                    params![domain, key, old[0].as_str(), old[1].as_str(), old[2].as_str()])?;
            }
        }
        for change in entry["choices"].as_array().into_iter().flatten().filter(|_| !repeated) {
            let (heard, canonical) = (change["heard"].as_str().unwrap_or(""), change["canonical"].as_str().unwrap_or(""));
            if json!(said.get(&(heard.to_owned(), canonical.to_owned()))) != change["after"] { continue; }
            tx.execute("DELETE FROM name_choices WHERE domain=?1 AND heard=?2 AND canonical=?3", params![domain, heard, canonical])?;
            if let Some(old) = change["before"].as_i64() {
                tx.execute("INSERT INTO name_choices VALUES(?1,?2,?3,?4)", params![domain, heard, canonical, old])?;
            }
        }
    } else {
        tx.execute("DELETE FROM person_aliases WHERE domain=?1", [domain])?;
        for row in entry["aliases"].as_array().into_iter().flatten() {
            tx.execute("INSERT INTO person_aliases VALUES(?1,?2,?3,?4,?5)",
                params![domain, row[0].as_str(), row[1].as_str(), row[2].as_str(), row[3].as_str()])?;
        }
        tx.execute("DELETE FROM name_choices WHERE domain=?1", [domain])?;
        for row in entry["choices"].as_array().into_iter().flatten() {
            tx.execute("INSERT INTO name_choices VALUES(?1,?2,?3,?4)", params![domain, row[0].as_str(), row[1].as_str(), row[2].as_i64()])?;
        }
    }
    tx.execute("DELETE FROM name_journal WHERE id=?1", [id])?;
    tx.commit()?;
    Ok(())
}

/// Une correction automatique annulée depuis la fiche du vocal quitte aussi l’historique.
pub fn forget_automatic(v: &Vault, item: &str, heard: &str) -> Result<()> {
    let found: Option<i64> = v.db.query_row("SELECT id FROM name_journal WHERE json_extract(record,'$.action')='auto'
        AND json_extract(record,'$.old')=?2 AND json_extract(record,'$.items[0].id')=?1", [item, heard], |r| r.get(0)).optional()?;
    if let Some(id) = found { v.db.execute("DELETE FROM name_journal WHERE id=?1", [id])?; }
    Ok(())
}
