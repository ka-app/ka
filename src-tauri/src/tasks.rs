//! À faire et rappels. Une proposition de l’IA ou d’un texte n’entre dans la liste qu’après un oui ;
//! un non est retenu pour ne pas la reproposer. Chaque tâche appartient à l’espace où elle a été notée.

use crate::vault::{id, normalize, now, visible, Vault};
use crate::Result;
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::collections::HashSet;

/// Sans changement de version du coffre. Une tâche acceptée reste à la personne si son document est supprimé,
/// mais perd l’extrait qu’elle en gardait ; un refus, qui n’est que du texte tiré du document, disparaît.
pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS tasks(id TEXT PRIMARY KEY, space TEXT, text TEXT NOT NULL, due TEXT NOT NULL DEFAULT '',
    state TEXT NOT NULL, origin TEXT NOT NULL, source TEXT, quote TEXT NOT NULL DEFAULT '', created INTEGER NOT NULL);
-- À part : une version plus ancienne, qui compte les colonnes de `tasks`, continue d’y écrire.
CREATE TABLE IF NOT EXISTS task_priority(task TEXT PRIMARY KEY, level TEXT NOT NULL);
CREATE TRIGGER IF NOT EXISTS task_priority_forget AFTER DELETE ON tasks BEGIN
    DELETE FROM task_priority WHERE task=old.id;
END;
CREATE TRIGGER IF NOT EXISTS tasks_forget AFTER DELETE ON items BEGIN
    DELETE FROM tasks WHERE source=old.id AND state='refused';
    UPDATE tasks SET source=NULL,quote='' WHERE source=old.id;
END;";

/// Les mêmes règles de visibilité que les dépôts : « Tout le coffre » ne montre pas les espaces isolés.
const SEEN: &str = "((?1 IS NULL AND (t.space IS NULL OR t.space NOT IN (SELECT id FROM sealed_spaces))) OR t.space IN (SELECT child FROM space_tree WHERE ancestor=?1))";

/// Deux formulations qui ne diffèrent que par la casse, les accents ou la ponctuation sont la même tâche.
fn key(text: &str) -> String {
    normalize(text).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Vide, un jour (AAAA-MM-JJ) ou un jour et une heure (AAAA-MM-JJTHH:MM).
fn valid_due(due: &str) -> bool {
    let shape = |pattern: &str| due.len() == pattern.len() && due.chars().zip(pattern.chars())
        .all(|(c, p)| if p == '0' { c.is_ascii_digit() } else { c == p });
    due.is_empty() || shape("0000-00-00") || shape("0000-00-00T00:00")
}

pub fn list(v: &mut Vault, scope: Option<&str>) -> Result<Value> {
    let mut q = v.db.prepare(&format!("SELECT t.id,t.text,t.due,t.state,t.origin,t.source,t.quote,t.space,
        COALESCE((SELECT level FROM task_priority WHERE task=t.id),'') FROM tasks t WHERE {SEEN}
        ORDER BY t.state<>'open', t.due='', t.due, t.created DESC, t.id DESC"))?;
    let all = q.query_map([scope], |r| Ok(json!({"id":r.get::<_,String>(0)?,"text":r.get::<_,String>(1)?,"due":r.get::<_,String>(2)?,
        "state":r.get::<_,String>(3)?,"origin":r.get::<_,String>(4)?,"source":r.get::<_,Option<String>>(5)?,"quote":r.get::<_,String>(6)?,"space":r.get::<_,Option<String>>(7)?,"priority":r.get::<_,String>(8)?})))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(q);
    let known: HashSet<String> = all.iter().map(|t| key(t["text"].as_str().unwrap_or(""))).collect();
    // Les engagements que les règles de lecture ont repérés sont proposés sans attendre l’IA.
    let mut seen = known.clone();
    let mut suggested = Vec::new();
    for fact in crate::evidence::list(v, scope)?.as_array().into_iter().flatten() {
        let state = fact["fields"]["state"].as_str().unwrap_or("");
        if fact["kind"] != "engagement" || fact["review"] == "rejeté" || ["fait", "annulé"].contains(&state) { continue; }
        let text = [fact["fields"]["actor"].as_str(), fact["fields"]["value"].as_str()].into_iter().flatten()
            .filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" : ");
        if !text.is_empty() && seen.insert(key(&text)) {
            suggested.push(json!({"text":text,"source":fact["item"],"quote":fact["quote"],"checked":true}));
        }
        if suggested.len() == 12 { break; }
    }
    let tasks: Vec<&Value> = all.iter().filter(|t| t["state"] != "refused").collect();
    Ok(json!({"tasks":tasks,"suggested":suggested,"known":known}))
}

fn source_seen(v: &Vault, scope: Option<&str>, source: &str) -> Result<bool> {
    Ok(v.db.query_row(&format!("SELECT EXISTS(SELECT 1 FROM items i WHERE i.id=?2 AND {})", visible(1)),
        params![scope, source], |r| r.get(0))?)
}

/// Sans `priority` dans la demande, l’importance déjà choisie ne change pas ; vide, elle est retirée.
fn rank(v: &Vault, task: &str, level: Option<&str>) -> Result<()> {
    match level {
        None => {}
        Some("") => { v.db.execute("DELETE FROM task_priority WHERE task=?1", [task])?; }
        Some(level) => {
            v.db.execute("INSERT INTO task_priority VALUES(?1,?2) ON CONFLICT(task) DO UPDATE SET level=excluded.level", [task, level])?;
        }
    }
    Ok(())
}

/// Ajoute (sans identifiant) ou modifie une tâche. `state` vaut open, done ou refused.
pub fn save(v: &Vault, scope: Option<&str>, a: &Value) -> Result<Value> {
    let text: String = a["text"].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
    let due = a["due"].as_str().unwrap_or("");
    let state = a["state"].as_str().unwrap_or("open");
    let level = a["priority"].as_str();
    if text.is_empty() || text.chars().count() > 500 || !valid_due(due) || !["open", "done", "refused"].contains(&state)
        || level.is_some_and(|l| !["", "urgent", "high", "low"].contains(&l)) {
        return Err("Tâche invalide : un texte de 500 caractères au plus et une date lisible.".into());
    }
    if let Some(task) = a["id"].as_str() {
        let changed = v.db.execute(&format!("UPDATE tasks AS t SET text=?3,due=?4,state=?5 WHERE t.id=?2 AND {SEEN}"),
            params![scope, task, text, due, state])?;
        if changed != 1 { return Err("Cette tâche n’est plus là.".into()); }
        rank(v, task, level)?;
        return Ok(json!(task));
    }
    let source = match a["source"].as_str() {
        Some(s) if source_seen(v, scope, s)? => Some(s),
        Some(_) => return Err("La source de cette proposition n’est plus visible ici.".into()),
        None => None,
    };
    let quote: String = a["quote"].as_str().filter(|_| source.is_some()).unwrap_or("").chars().take(600).collect();
    let origin = if a["origin"] == "ia" { "ia" } else { "user" };
    // Une tâche notée depuis un espace y reste ; depuis « Tout le coffre », elle suit le dépôt d’où elle vient.
    let space: Option<String> = match (scope, source) {
        (Some(s), _) => Some(s.to_owned()),
        (None, Some(item)) => v.db.query_row("SELECT space_id FROM items WHERE id=?1", [item], |r| r.get(0)).optional()?.flatten(),
        (None, None) => None,
    };
    let task = id();
    v.db.execute("INSERT INTO tasks VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![task, space, text, due, state, origin, source, quote, now()])?;
    rank(v, &task, level)?;
    Ok(json!(task))
}

pub fn delete(v: &Vault, scope: Option<&str>, task: &str) -> Result<()> {
    v.db.execute(&format!("DELETE FROM tasks AS t WHERE t.id=?2 AND {SEEN}"), params![scope, task])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priority_is_kept_removed_and_forgotten_with_the_task() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut v, _) = Vault::create(dir.path(), "0042")?;
        let task = save(&v, None, &json!({"text":"Abonnement","priority":"urgent"}))?;
        let level = |v: &mut Vault| -> Result<String> { Ok(list(v, None)?["tasks"][0]["priority"].as_str().unwrap().to_owned()) };
        assert_eq!(level(&mut v)?, "urgent");
        // Cocher ou corriger le texte ne dit rien de l’importance : elle reste.
        save(&v, None, &json!({"id":task,"text":"Abonnement","state":"done"}))?;
        assert_eq!(level(&mut v)?, "urgent");
        save(&v, None, &json!({"id":task,"text":"Abonnement","priority":"low"}))?;
        assert_eq!(level(&mut v)?, "low");
        save(&v, None, &json!({"id":task,"text":"Abonnement","priority":""}))?;
        assert_eq!(level(&mut v)?, "");
        assert!(save(&v, None, &json!({"id":task,"text":"Abonnement","priority":"énorme"})).is_err());
        save(&v, None, &json!({"id":task,"text":"Abonnement","priority":"high"}))?;
        delete(&v, None, task.as_str().unwrap())?;
        assert_eq!(v.db.query_row("SELECT count(*) FROM task_priority", [], |r| r.get::<_, i64>(0))?, 0);
        Ok(())
    }

    #[test]
    fn tasks_stay_in_their_space_and_refusals_are_remembered() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut v, _) = Vault::create(dir.path(), "0042")?;
        let note = v.note("Karim promet d’envoyer le devis avant vendredi.")?;
        let space = |v: &Vault, name: &str, sealed: bool| -> Result<String> {
            let out = crate::spaces::create(v, name, None, sealed)?;
            Ok(out.as_str().or(out["id"].as_str()).unwrap().to_owned())
        };
        let (work, private) = (space(&v, "Travail", false)?, space(&v, "Privé", true)?);
        let count = |v: &mut Vault, scope: Option<&str>| -> Result<usize> { Ok(list(v, scope)?["tasks"].as_array().unwrap().len()) };
        let first = save(&v, None, &json!({"text":"  Rappeler   Lise ","due":"2026-12-01T09:30"}))?;
        save(&v, Some(&work), &json!({"text":"Préparer la salle","due":"2026-12-02"}))?;
        save(&v, Some(&private), &json!({"text":"Secret"}))?;
        assert_eq!((count(&mut v, None)?, count(&mut v, Some(&work))?, count(&mut v, Some(&private))?), (2, 1, 1));
        assert_eq!(list(&mut v, None)?["tasks"][0]["text"], "Rappeler Lise");
        for bad in [json!({"text":""}), json!({"text":"x","due":"demain"}), json!({"text":"x","state":"ailleurs"}), json!({"text":"x","source":"inconnu"})] {
            assert!(save(&v, None, &bad).is_err(), "{bad}");
        }
        // Depuis un espace isolé, on ne touche pas une tâche d’ailleurs.
        assert!(save(&v, Some(&private), &json!({"id":first,"text":"Volée"})).is_err());
        save(&v, None, &json!({"id":first,"text":"Rappeler Lise","state":"done"}))?;
        assert_eq!(list(&mut v, None)?["tasks"][1]["state"], "done");
        let refused = save(&v, None, &json!({"text":"Envoyer le devis.","state":"refused","origin":"ia","source":note,"quote":"envoyer le devis"}))?;
        assert_eq!(count(&mut v, None)?, 2);
        assert!(list(&mut v, None)?["known"].as_array().unwrap().contains(&json!("envoyer le devis")));
        let kept = save(&v, None, &json!({"text":"Relire le devis","origin":"ia","source":note,"quote":"le devis"}))?;
        v.remove(&note)?;
        let left = list(&mut v, None)?;
        let task = left["tasks"].as_array().unwrap().iter().find(|t| t["id"] == kept).unwrap();
        assert!(task["source"].is_null() && task["quote"] == "");
        assert_eq!(v.db.query_row("SELECT count(*) FROM tasks WHERE id=?1", [refused.as_str()], |r| r.get::<_, i64>(0))?, 0);
        delete(&v, Some(&private), kept.as_str().unwrap())?;
        assert_eq!(count(&mut v, None)?, 3);
        delete(&v, None, kept.as_str().unwrap())?;
        assert_eq!(count(&mut v, None)?, 2);
        // Supprimer un dossier en gardant son contenu remonte ses tâches ; sinon elles partent avec lui.
        crate::spaces::delete(&mut v, &work, true)?;
        assert_eq!(count(&mut v, None)?, 2);
        crate::spaces::delete(&mut v, &private, false)?;
        assert_eq!(v.db.query_row("SELECT count(*) FROM tasks WHERE text='Secret'", [], |r| r.get::<_, i64>(0))?, 0);
        Ok(())
    }
}
