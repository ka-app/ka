use crate::vault::{Passage, Result, Vault, normalize, plain_passages};
use regex::Regex;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

// A Whisper segment boundary can fall between a first and a last name.
// Give the entity model continuous context while retaining outer audio timestamps.
pub fn continuous_passages(passages: &[Passage]) -> Vec<Passage> {
    fn capitalized(word: &str) -> bool {
        word.chars().next().is_some_and(char::is_uppercase)
            && word
                .chars()
                .all(|c| c.is_alphabetic() || matches!(c, '-' | '’' | '\''))
    }
    let mut out: Vec<Passage> = Vec::new();
    for p in passages {
        if let Some(last) = out.last_mut() {
            if last.end > 0.0
                && (p.start - last.end).abs() <= 1.25
                && last.text.len() + p.text.len() < 2400
                && last.text.split_whitespace().last().is_some_and(capitalized)
                && p.text
                    .split_whitespace()
                    .next()
                    .map(|w| w.trim_end_matches(['.', ',', '!', '?', ':', ';']))
                    .is_some_and(capitalized)
            {
                last.text.push(' ');
                last.text.push_str(p.text.trim());
                last.end = p.end;
                last.uncertain |= p.uncertain;
                continue;
            }
        }
        out.push(p.clone());
    }
    out
}

pub fn upgrade_entity_index(db: &Connection) -> Result<()> {
    if db.query_row(
        "SELECT EXISTS(SELECT 1 FROM meta WHERE key='entities_full_names_v1')",
        [],
        |r| r.get::<_, bool>(0),
    )? {
        return Ok(());
    }
    let tx = db.unchecked_transaction()?;
    let ids=tx.prepare("SELECT id FROM items WHERE kind='audio' AND NOT EXISTS(SELECT 1 FROM voice_edits WHERE item=items.id)")?.query_map([],|r|r.get::<_,String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
    for id in ids {
        let rows = tx
            .prepare("SELECT text,start,end,uncertain FROM chunks WHERE item=?1 ORDER BY ord")?
            .query_map([&id], |r| {
                Ok(Passage {
                    text: r.get(0)?,
                    start: r.get(1)?,
                    end: r.get(2)?,
                    page: 0,
                    rects: Value::Null,
                    uncertain: r.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let joined = continuous_passages(&rows);
        if joined.len() != rows.len() {
            tx.execute("DELETE FROM chunks WHERE item=?1", [&id])?;
            Vault::insert_chunks(&tx, &id, &joined)?;
            apply_annotations(&tx, &id)?;
        }
    }
    tx.execute_batch("UPDATE chunks SET entity_indexed=0; INSERT INTO meta VALUES('entities_full_names_v1','1');")?;
    tx.commit()?;
    Ok(())
}

pub fn transcript(db: &Connection, id: &str) -> Result<String> {
    if let Some(body) = db
        .query_row("SELECT body FROM voice_edits WHERE item=?1", [id], |r| {
            r.get(0)
        })
        .optional()?
    {
        return Ok(body);
    }
    let mut q = db.prepare("SELECT text FROM chunks WHERE item=?1 ORDER BY ord")?;
    Ok(q.query_map([id], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .join(" "))
}

fn require_audio(db: &Connection, id: &str) -> Result<()> {
    if !db.query_row(
        "SELECT EXISTS(SELECT 1 FROM items WHERE id=?1 AND kind='audio')",
        [id],
        |r| r.get::<_, bool>(0),
    )? {
        return Err("Vocal introuvable.".into());
    }
    Ok(())
}

pub fn rename(v: &Vault, id: &str, title: &str) -> Result<Value> {
    require_audio(&v.db, id)?;
    let clean = title.trim();
    if clean.is_empty() || clean.chars().count() > 160 || clean.chars().any(char::is_control) {
        return Err("Choisis un titre de 1 à 160 caractères.".into());
    }
    v.db.execute("UPDATE items SET title=?1 WHERE id=?2", params![clean, id])?;
    v.document(id)
}

// Keep user classifications attached to matching words even when indexing assigns new chunk IDs.
pub fn apply_annotations(db: &Connection, id: &str) -> Result<()> {
    let mut q =
        db.prepare("SELECT name,label,norm FROM annotations WHERE item=?1 ORDER BY length(norm)")?;
    let tags = q
        .query_map([id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if tags.is_empty() {
        return Ok(());
    }
    let mut c = db.prepare("SELECT id,text FROM chunks WHERE item=?1")?;
    let chunks = c
        .query_map([id], |r| {
            Ok((r.get::<_, i64>(0)?, normalize(&r.get::<_, String>(1)?)))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (name, label, norm) in tags {
        let regex = Regex::new(&format!(
            r"(?:^|[^\p{{L}}\p{{N}}_]){}(?:$|[^\p{{L}}\p{{N}}_])",
            regex::escape(&norm)
        ))?;
        let mut found = false;
        for (cid, text) in &chunks {
            if regex.is_match(text) {
                found = true;
                db.execute(
                    "DELETE FROM mentions WHERE chunk=?1 AND norm=?2",
                    params![cid, norm],
                )?;
                if label != "NONE" {
                    // A manual full name takes precedence over fragments that occur only inside it.
                    let remaining = regex.replace_all(text, " ");
                    let fragments = db
                        .prepare("SELECT DISTINCT norm FROM mentions WHERE chunk=?1")?
                        .query_map([cid], |r| r.get::<_, String>(0))?
                        .collect::<rusqlite::Result<Vec<_>>>()?;
                    for fragment in fragments {
                        let word = Regex::new(&format!(r"\b{}\b", regex::escape(&fragment)))?;
                        if word.is_match(&norm) && !word.is_match(&remaining) {
                            db.execute(
                                "DELETE FROM mentions WHERE chunk=?1 AND norm=?2",
                                params![cid, fragment],
                            )?;
                        }
                    }
                    db.execute(
                        "INSERT INTO mentions VALUES(?1,?2,?3,?4)",
                        params![cid, label, name, norm],
                    )?;
                }
            }
        }
        if !found {
            db.execute(
                "DELETE FROM annotations WHERE item=?1 AND norm=?2",
                params![id, norm],
            )?;
        }
    }
    Ok(())
}

pub fn edit(
    v: &mut Vault,
    id: &str,
    base: &str,
    text: &str,
    tag: Option<(&str, &str)>,
) -> Result<Value> {
    require_audio(&v.db, id)?;
    if text.len() > 4_000_000 {
        return Err("Transcription trop longue.".into());
    }
    let tx = v.db.transaction()?;
    let previous = transcript(&tx, id)?;
    if previous != base {
        return Err(
            "La transcription a changé. Rouvre le vocal avant de modifier ce passage.".into(),
        );
    }
    if text != base {
        tx.execute("DELETE FROM chunks WHERE item=?1", [id])?;
        Vault::insert_chunks(&tx, id, &plain_passages(text))?;
        tx.execute(
            "INSERT OR REPLACE INTO voice_edits VALUES(?1,?2)",
            params![id, text],
        )?;
        tx.execute("UPDATE items SET status='ready',error='' WHERE id=?1", [id])?;
    }
    classify(&tx, id, tag)?;
    tx.commit()?;
    v.document(id)
}

pub fn annotate(v: &mut Vault, id: &str, name: &str, label: &str) -> Result<Value> {
    let tx = v.db.transaction()?;
    classify(&tx, id, Some((name, label)))?;
    tx.commit()?;
    v.document(id)
}
pub(crate) fn classify(tx: &Connection, id: &str, tag: Option<(&str, &str)>) -> Result<()> {
    if let Some((name, label)) = tag {
        let name = name.trim();
        if name.is_empty()
            || name.chars().count() > 160
            || !name.chars().any(char::is_alphanumeric)
            || name.contains(['\n', '\r'])
            || !["PER", "ORG", "LOC", "PROJECT", "TERM", "NAME", "ROLE", "DATE", "MONEY", "CONTACT", "EVENT", "METHOD", "NONE"].contains(&label)
        {
            return Err("Sélectionne un nom dans le texte et choisis son type.".into());
        }
        tx.execute(
            "INSERT OR REPLACE INTO annotations VALUES(?1,?2,?3,?4)",
            params![id, normalize(name), name, label],
        )?;
    }
    apply_annotations(tx, id)?;
    if let Some((name, _)) = tag {
        if !tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM annotations WHERE item=?1 AND norm=?2)",
            params![id, normalize(name.trim())],
            |r| r.get::<_, bool>(0),
        )? {
            return Err("Sélectionne le nom entier dans le document.".into());
        }
    }
    Ok(())
}

pub fn details(v: &Vault, doc: &mut Value, id: &str) -> Result<()> {
    doc["transcript"] = json!(transcript(&v.db, id)?);
    doc["edited"] = json!(v.db.query_row(
        "SELECT EXISTS(SELECT 1 FROM voice_edits WHERE item=?1)",
        [id],
        |r| r.get::<_, bool>(0)
    )?);
    let mut q =
        v.db.prepare("SELECT name,label,norm FROM annotations WHERE item=?1 ORDER BY name")?;
    doc["annotations"]=json!(q.query_map([id],|r|Ok(json!({"name":r.get::<_,String>(0)?,"label":r.get::<_,String>(1)?,"norm":r.get::<_,String>(2)?})))?.collect::<rusqlite::Result<Vec<_>>>()?);
    Ok(())
}
