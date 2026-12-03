use crate::{
    arg,
    vault::{Result, Vault, visible},
};
use regex::Regex;
use rusqlite::params;
use serde_json::{Value, json};
use std::sync::LazyLock;

static PRICE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)\b(?:tarif|prix|budget)\s+(?:applicable à|de|du projet)\s+(.+?)\s+(?:est(?: fixé)? à|est de|passe à|s’élève à)\s+([\d][\d ,.\x{202f}]*\s*(?:€|euros?))"
).unwrap()
});
static DECISION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\bdécision\s+(.+?)\s+(?:le\s+[^:]+)?\s*:\s*(accepté[e]?|refusé[e]?)\b")
        .unwrap()
});
static PROMISE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:je promets|nous promettons|s’engage|s'engage|a promis)\b").unwrap()
});
static RECIPIENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bà (.+?) (?:de|d’)").unwrap());
static DATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)\b(\d{1,2})(?:er)? (janvier|février|mars|avril|mai|juin|juillet|août|septembre|octobre|novembre|décembre) (\d{4})\b"
).unwrap()
});
fn date(text: &str) -> Option<String> {
    let cap = DATE.captures(text)?;
    let month =
        "janvier février mars avril mai juin juillet août septembre octobre novembre décembre"
            .split_whitespace()
            .position(|m| m == cap[2].to_lowercase())?
            + 1;
    let day = cap[1].parse::<u8>().ok()?;
    let year = cap[3].parse::<u32>().ok()?;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let limit = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    (day > 0 && day <= limit).then(|| format!("{year:04}-{month:02}-{day:02}"))
}
fn proposal(text: &str) -> Option<(&'static str, Value)> {
    if let Some(c) = PRICE.captures(text) {
        return Some((
            "tarif",
            json!({"subject":c[1].trim(),"value":c[2].trim(),"date":date(text)}),
        ));
    }
    if let Some(c) = DECISION.captures(text) {
        return Some((
            "décision",
            json!({"subject":c[1].trim(),"value":&c[2],"date":date(text)}),
        ));
    }
    let verb = PROMISE.find(text)?;
    let prefix = text[..verb.start()].trim().trim_end_matches(',');
    let actor = if prefix.starts_with("Pour ") || prefix.starts_with("pour ") {
        ""
    } else {
        prefix
    };
    let recipient = RECIPIENT
        .captures(&text[verb.end()..])
        .map(|c| c[1].to_owned());
    Some((
        "engagement",
        json!({"subject":prefix.trim_start_matches("Pour ").trim_start_matches("pour "),
        "value":text[verb.end()..].trim(),"actor":actor,"recipient":recipient,
        "due":date(&text[verb.end()..]),"state":"à faire"}),
    ))
}
pub fn list(v: &mut Vault, scope: Option<&str>) -> Result<Value> {
    let tx = v.db.transaction()?;
    {
        let mut q = tx.prepare(&format!(
            "SELECT c.id,c.item,c.page,c.start,c.text FROM chunks c JOIN items i ON i.id=c.item
            WHERE NOT EXISTS(SELECT 1 FROM facts_index WHERE chunk=c.id) AND {}",
            visible(1)
        ))?;
        let mut rows = q.query([scope])?;
        while let Some(row) = rows.next()? {
            let body: String = row.get(4)?;
            for paragraph in body.lines() {
                for phrase in paragraph
                    .split_inclusive(['!', '?'])
                    .flat_map(|s| s.split(". "))
                {
                    let quote = phrase.trim();
                    if let Some((kind, fields)) = proposal(quote) {
                        tx.execute("INSERT OR IGNORE INTO sourced_facts(item,page,start,quote,kind,fields) VALUES(?1,?2,?3,?4,?5,?6)",
                            params![row.get::<_,String>(1)?,row.get::<_,i64>(2)?,row.get::<_,f64>(3)?,quote,kind,fields.to_string()])?;
                    }
                }
            }
            tx.execute(
                "INSERT INTO facts_index VALUES(?1)",
                [row.get::<_, i64>(0)?],
            )?;
        }
    }
    tx.commit()?;
    let mut q=v.db.prepare(&format!("SELECT f.id,f.item,i.title,f.kind,f.fields,f.review,f.quote,
        (SELECT CASE WHEN count(*)=1 THEN min(c.id) END FROM chunks c WHERE c.item=f.item AND c.page=f.page AND c.start=f.start AND instr(c.text,f.quote)>0),
        (SELECT min(at) FROM oplog WHERE item=f.item AND action='add'),f.page,f.start
        FROM sourced_facts f JOIN items i ON i.id=f.item
        WHERE {} ORDER BY f.id", visible(1)))?;
    let mut rows = q.query([scope])?;
    let mut result = Vec::new();
    while let Some(r) = rows.next()? {
        result.push(json!({"id":r.get::<_,i64>(0)?,"item":r.get::<_,String>(1)?,"title":r.get::<_,String>(2)?,
            "kind":r.get::<_,String>(3)?,"fields":serde_json::from_str::<Value>(&r.get::<_,String>(4)?)?,
            "review":r.get::<_,String>(5)?,"quote":r.get::<_,String>(6)?,"cid":r.get::<_,Option<i64>>(7)?,
            "imported":r.get::<_,Option<i64>>(8)?,"page":r.get::<_,i64>(9)?,"start":r.get::<_,f64>(10)?}));
    }
    Ok(json!(result))
}
pub fn review(v: &Vault, a: &Value) -> Result<Value> {
    let state = arg(a, "review")?;
    if !["confirmé", "rejeté", "proposé"].contains(&state) {
        return Err("Choix de relecture invalide".into());
    }
    let fields = a["fields"].as_object().ok_or("Fiche invalide")?;
    if fields.is_empty()
        || fields.iter().any(|(key, val)| {
            ![
                "subject",
                "value",
                "date",
                "documentDate",
                "actor",
                "recipient",
                "due",
                "state",
            ]
            .contains(&key.as_str())
                || !(val.is_null() || val.as_str().is_some_and(|s| s.chars().count() <= 4000))
        })
    {
        return Err("Champs du fait invalides".into());
    }
    if let Some(status) = fields.get("state").and_then(Value::as_str) {
        if !["à faire", "fait", "annulé", "sans information"].contains(&status) {
            return Err("État d’engagement invalide".into());
        }
    }
    let changed=v.db.execute("UPDATE sourced_facts SET review=?1,fields=?2 WHERE id=?3 AND
        (?1<>'confirmé' OR EXISTS(SELECT 1 FROM chunks c WHERE c.item=sourced_facts.item AND c.page=sourced_facts.page
        AND c.start=sourced_facts.start AND instr(c.text,sourced_facts.quote)>0))",
        params![state,a["fields"].to_string(),a["id"].as_i64().ok_or("Identifiant invalide")?])?;
    if changed != 1 {
        return Err("La source a changé. Vérifie le passage avant de confirmer.".into());
    }
    Ok(Value::Null)
}
