//! Les pouces sous les réponses : ce que la personne en a pensé, avec ce qui a été affiché et lu.
//! Tout reste dans le coffre chiffré ; seul `export` écrit en clair, à la demande.

use crate::vault::{id, now, Vault};
use crate::Result;
use rusqlite::params;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const REASONS: [&str; 5] = ["faux", "hors-sujet", "incomplet", "pas trouvé alors que c’est là", "mauvaise source"];
const MAX_TEXT: usize = 4000;

/// Sans changement de version du coffre : une version plus ancienne de Coffre doit pouvoir le rouvrir.
/// Un retour garde des extraits : il disparaît avec le premier de ses documents qu'on supprime.
pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS feedback(id TEXT PRIMARY KEY, at INTEGER NOT NULL, space TEXT, record TEXT NOT NULL);
CREATE TRIGGER IF NOT EXISTS feedback_forget AFTER DELETE ON items BEGIN
    DELETE FROM feedback WHERE EXISTS(SELECT 1 FROM json_each(feedback.record,'$.hits') h WHERE json_extract(h.value,'$.id')=old.id);
END;";

/// Un retour par réponse : le renvoyer le remplace, une note vide le retire.
pub fn save(v: &Vault, a: &Value, writer: &str, scope: Option<&str>) -> Result<Value> {
    let key = a["id"].as_str().filter(|k| !k.is_empty() && k.len() <= 64).ok_or("Retour sans identifiant.")?;
    let rating = match a["rating"].as_str() {
        None => {
            v.db.execute("DELETE FROM feedback WHERE id=?1", [key])?;
            return Ok(Value::Null);
        }
        Some(r @ ("up" | "down")) => r,
        Some(_) => return Err("Note inconnue.".into()),
    };
    let reasons: Vec<&str> = a["reasons"].as_array().map(|list| list.iter().filter_map(Value::as_str)
        .filter(|r| REASONS.contains(r)).collect()).unwrap_or_default();
    let expected: String = a["expected"].as_str().unwrap_or("").trim().chars().take(MAX_TEXT).collect();
    let question: String = a["question"].as_str().unwrap_or("").chars().take(MAX_TEXT).collect();
    let answer = &a["answer"];
    if question.is_empty() || !answer.is_object() { return Err("Retour incomplet.".into()); }
    let hits: Vec<Value> = answer["hits"].as_array().map(|list| list.iter().map(|h| json!({
        "id":h["id"],"title":h["title"],"kind":h["kind"],"page":h["page"],"start":h["start"],"text":h["text"],"score":h["score"]
    })).collect()).unwrap_or_default();
    let record = json!({
        "question":question, "understood":answer["understood"], "previous":a["previous"],
        "rating":rating, "reasons":reasons, "expected":expected, "shown":shown(answer),
        "mode":answer["mode"], "lines":answer["lines"], "written":answer["written"], "summary":answer["summary"],
        "calc":answer["calc"], "fallback":answer["fallback"], "diagnostic":answer["diagnostic"],
        // `read` : les passages donnés au rédacteur, par leur rang dans `hits`.
        "read":answer["read"], "hits":hits,
        "writer":writer, "version":env!("CARGO_PKG_VERSION"),
    });
    v.db.execute("INSERT OR REPLACE INTO feedback VALUES(?1,?2,?3,?4)", params![key, now(), scope, record.to_string()])?;
    Ok(Value::Null)
}

/// Ce que la personne avait sous les yeux.
fn shown(answer: &Value) -> &str {
    match (answer["mode"].as_str(), answer["written"]["kind"].as_str()) {
        (Some("answer"), _) => "prouvée",
        (Some("calcul"), _) => "calcul",
        (_, Some("check")) => "à vérifier",
        (_, Some("near")) => "à côté",
        (_, Some("missing")) => "pas trouvé",
        _ => "phrase fixe",
    }
}

fn rows(v: &Vault, only_open: bool) -> Result<Vec<(i64, Value)>> {
    // Un Espace isolé ne sort pas dans un fichier en clair : ni la question posée dedans, ni ses extraits.
    let open = "WHERE (f.space IS NULL OR f.space NOT IN (SELECT id FROM sealed_spaces))
        AND NOT EXISTS(SELECT 1 FROM json_each(f.record,'$.hits') h JOIN items i ON i.id=json_extract(h.value,'$.id')
        WHERE i.space_id IN (SELECT id FROM sealed_spaces))";
    let mut q = v.db.prepare(&format!("SELECT f.at,f.record FROM feedback f {} ORDER BY f.at,f.id", if only_open { open } else { "" }))?;
    let found = q.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    found.into_iter().map(|(at, text)| Ok((at, serde_json::from_str(&text)?))).collect()
}

/// Le bilan ne contient que des comptes.
pub fn summary(v: &Vault) -> Result<Value> {
    let all = rows(v, false)?;
    let (mut reasons, mut missed) = (BTreeMap::<String, u32>::new(), BTreeMap::<String, u32>::new());
    let mut up = 0;
    for (_, r) in &all {
        if r["rating"] == "up" { up += 1; continue; }
        *missed.entry(r["shown"].as_str().unwrap_or("").to_owned()).or_default() += 1;
        for reason in r["reasons"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            *reasons.entry(reason.to_owned()).or_default() += 1;
        }
    }
    Ok(json!({"total":all.len(),"up":up,"down":all.len()-up,"reasons":reasons,"shownWhenDown":missed}))
}

/// Une ligne JSON par retour, en clair, hors du coffre.
pub fn export(v: &Vault, folder: &Path) -> Result<Value> {
    let target: PathBuf = folder.join(format!("Ka-retours-{}.jsonl", id()));
    if folder.canonicalize()?.starts_with(v.dir.canonicalize()?) {
        return Err("Choisis un dossier hors du coffre.".into());
    }
    let open = rows(v, true)?;
    let text: String = open.iter().map(|(at, r)| {
        let mut line = r.clone();
        line["at"] = json!(at);
        format!("{line}\n")
    }).collect();
    std::fs::write(&target, text)?;
    let total: i64 = v.db.query_row("SELECT count(*) FROM feedback", [], |r| r.get(0))?;
    Ok(json!({"path":target,"count":open.len(),"excluded":total - open.len() as i64}))
}

pub fn clear(v: &Vault) -> Result<()> {
    v.db.execute("DELETE FROM feedback", [])?;
    Ok(())
}
