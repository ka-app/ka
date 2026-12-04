use crate::{
    arg,
    vault::{self, Result, Vault, plain_passages},
};
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};

pub fn writer(v: &Vault) -> Result<String> {
    Ok(v.db
        .query_row(
            "SELECT value FROM meta WHERE key='writer_profile'",
            [],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or_else(crate::hardware::default_writer))
}

pub fn list(v: &Vault) -> Result<Value> {
    let mut q=v.db.prepare("WITH RECURSIVE tree(id,name,parent,path,depth) AS (SELECT id,name,parent,name,0 FROM spaces WHERE parent IS NULL UNION ALL SELECT s.id,s.name,s.parent,t.path||' / '||s.name,t.depth+1 FROM spaces s JOIN tree t ON s.parent=t.id) SELECT t.id,t.name,t.parent,t.path,t.depth,s.isolated,EXISTS(SELECT 1 FROM sealed_spaces z WHERE z.id=t.id),s.rowid,(SELECT value FROM meta WHERE key='space_color:'||t.id),(SELECT value FROM meta WHERE key='space_icon:'||t.id) FROM tree t JOIN spaces s ON s.id=t.id ORDER BY t.path COLLATE NOCASE")?;
    Ok(json!(q.query_map([],|r|Ok(json!({"id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?,"parent":r.get::<_,Option<String>>(2)?,"path":r.get::<_,String>(3)?,"depth":r.get::<_,u32>(4)?,"isolated":r.get::<_,bool>(5)?,"sealed":r.get::<_,bool>(6)?,"order":r.get::<_,i64>(7)?,"color":r.get::<_,Option<String>>(8)?,"icon":r.get::<_,Option<String>>(9)?})))?.collect::<rusqlite::Result<Vec<_>>>()?))
}
/// Pour le rail : dépôts visibles et propositions à confirmer ou rejeter (faits et liens) de chaque Espace.
pub fn rail(v: &mut Vault) -> Result<Value> {
    let ids = v.db.prepare("SELECT id FROM spaces")?.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let proposed = |rows: &Value, key: &str| rows.as_array().map_or(0, |a| a.iter().filter(|x| x[key] == "proposé").count());
    let mut result = serde_json::Map::new();
    // La clé vide est « Tout le coffre » : les espaces isolés en sont exclus.
    for id in ids.into_iter().map(Some).chain([None]) {
        let items: u32 = v.db.query_row(&format!("SELECT count(*) FROM items i WHERE {}", vault::visible(1)), [&id], |r| r.get(0))?;
        // shortcut: le graphe de chaque Espace est recalculé à chaque fois ; à mettre en cache si un gros coffre ralentit.
        let facts = proposed(&crate::evidence::list(v, id.as_deref())?, "review");
        let links = proposed(&crate::graph::scoped(v, id.as_deref())?["edges"], "status");
        result.insert(id.unwrap_or_default(), json!({"items":items,"pending":facts + links}));
    }
    Ok(Value::Object(result))
}
fn space_name(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 100 {
        return Err("Choisis un nom de 1 à 100 caractères.".into());
    }
    Ok(name)
}
pub fn rename(v: &Vault, id: &str, name: &str) -> Result<Value> {
    let name = space_name(name)?;
    let taken: bool = v.db.query_row("SELECT EXISTS(SELECT 1 FROM spaces a JOIN spaces b ON ifnull(a.parent,'')=ifnull(b.parent,'') AND a.id<>b.id WHERE a.id=?1 AND b.name=?2 COLLATE NOCASE)", [id, name], |r| r.get(0))?;
    if taken {
        return Err("Un Espace porte déjà ce nom au même endroit.".into());
    }
    if v.db.execute("UPDATE spaces SET name=?2 WHERE id=?1", [id, name])? != 1 {
        return Err("Espace introuvable.".into());
    }
    Ok(Value::Null)
}
/// À la place de la lettre : « icon:nom » ou « emoji:… ». Vide : retour à la lettre.
pub fn set_icon(v: &Vault, id: &str, icon: &str) -> Result<Value> {
    let named = icon.strip_prefix("icon:")
        .is_some_and(|n| (1..=40).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'));
    let emoji = icon.strip_prefix("emoji:")
        .is_some_and(|e| (1..=12).contains(&e.chars().count()) && e.chars().all(|c| !c.is_ascii() && !c.is_control()));
    if !icon.is_empty() && !named && !emoji {
        return Err("Icône d’espace inconnue.".into());
    }
    let found: bool = v.db.query_row("SELECT EXISTS(SELECT 1 FROM spaces WHERE id=?1)", [id], |r| r.get(0))?;
    if !found {
        return Err("Cet Espace n’existe plus.".into());
    }
    let key = format!("space_icon:{id}");
    if icon.is_empty() {
        v.db.execute("DELETE FROM meta WHERE key=?1", [key])?;
    } else {
        v.db.execute("INSERT OR REPLACE INTO meta VALUES (?1,?2)", [key.as_str(), icon])?;
    }
    Ok(Value::Null)
}

/// `color` vide : retour à la couleur automatique.
pub fn set_color(v: &Vault, id: &str, color: &str) -> Result<Value> {
    let hex = color.len() == 7 && color.starts_with('#') && color[1..].bytes().all(|b| b.is_ascii_hexdigit());
    if !color.is_empty() && !hex {
        return Err("Couleur invalide.".into());
    }
    let known: bool = v.db.query_row("SELECT EXISTS(SELECT 1 FROM spaces WHERE id=?1)", [id], |r| r.get(0))?;
    if !known {
        return Err("Espace introuvable.".into());
    }
    let key = format!("space_color:{id}");
    if color.is_empty() {
        v.db.execute("DELETE FROM meta WHERE key=?1", [key])?;
    } else {
        v.db.execute("INSERT OR REPLACE INTO meta VALUES (?1,?2)", [key.as_str(), color])?;
    }
    Ok(Value::Null)
}
const SUBTREE: &str = "WITH RECURSIVE sub(id) AS (SELECT ?1 UNION ALL SELECT s.id FROM spaces s JOIN sub ON s.parent=sub.id)";
/// Ce que la suppression toucherait, pour l'annoncer avant d'agir.
pub fn contents(v: &Vault, id: &str) -> Result<Value> {
    let (items, folders): (u32, u32) = v.db.query_row(&format!("{SUBTREE} SELECT (SELECT count(*) FROM items WHERE space_id IN sub),(SELECT count(*)-1 FROM sub)"), [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let sealed: bool = v.db.query_row("SELECT EXISTS(SELECT 1 FROM sealed_spaces WHERE id=?1)", [id], |r| r.get(0))?;
    let notes: bool = v.db.query_row(&format!("{SUBTREE} SELECT EXISTS(SELECT 1 FROM space_pages WHERE scope IN sub AND notes<>'')"), [id], |r| r.get(0))?;
    Ok(json!({"items":items,"folders":folders,"sealed":sealed,"notes":notes}))
}
/// `keep` : les dépôts et sous-dossiers remontent d'un niveau. Sinon tout le contenu est effacé.
pub fn delete(v: &mut Vault, id: &str, keep: bool) -> Result<Value> {
    let parent: Option<String> = v.db.query_row("SELECT parent FROM spaces WHERE id=?1", [id], |r| r.get(0)).optional()?.ok_or("Espace introuvable.")?;
    if keep {
        let clash: bool = v.db.query_row("SELECT EXISTS(SELECT 1 FROM spaces c JOIN spaces o ON ifnull(o.parent,'')=ifnull(?2,'') AND o.id<>?1 AND o.name=c.name COLLATE NOCASE WHERE c.parent=?1)", params![id, parent], |r| r.get(0))?;
        if clash {
            return Err("Un sous-dossier porte le même nom qu’un Espace du niveau supérieur. Renomme-le avant.".into());
        }
        let from = domain(v, Some(id))?;
        let to = domain(v, parent.as_deref())?;
        let tx = v.db.transaction()?;
        tx.execute("UPDATE items SET space_id=?2 WHERE space_id=?1", params![id, parent])?;
        tx.execute("UPDATE tasks SET space=?2 WHERE space=?1", params![id, parent])?;
        // Le nom du dossier supprimé reste pris jusqu'à sa suppression : on le libère avant de remonter les enfants.
        tx.execute("UPDATE spaces SET name=id WHERE id=?1", [id])?;
        tx.execute("UPDATE spaces SET parent=?2 WHERE parent=?1", params![id, parent])?;
        if from == id {
            tx.execute("UPDATE OR IGNORE graph_links SET domain=?2 WHERE domain=?1", [id, to.as_str()])?;
        }
        tx.execute("DELETE FROM graph_links WHERE domain=?1", [id])?;
        tx.execute("DELETE FROM space_pages WHERE scope=?1", [id])?;
        tx.execute("DELETE FROM meta WHERE key IN ('space_color:'||?1,'space_icon:'||?1)", [id])?;
        tx.execute("DELETE FROM spaces WHERE id=?1", [id])?;
        tx.execute("UPDATE space_pages SET summary=NULL,summary_at=NULL,signature=NULL", [])?;
        tx.commit()?;
    } else {
        let items = v.db.prepare(&format!("{SUBTREE} SELECT id FROM items WHERE space_id IN sub"))?
            .query_map([id], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let tx = v.db.transaction()?;
        for item in &items {
            Vault::delete_item(&tx, item)?;
        }
        tx.execute(&format!("{SUBTREE} DELETE FROM space_pages WHERE scope IN sub"), [id])?;
        tx.execute(&format!("{SUBTREE} DELETE FROM tasks WHERE space IN sub"), [id])?;
        tx.execute(&format!("{SUBTREE} DELETE FROM graph_links WHERE domain IN sub"), [id])?;
        tx.execute(&format!("{SUBTREE} DELETE FROM meta WHERE key IN (SELECT 'space_color:'||id FROM sub UNION ALL SELECT 'space_icon:'||id FROM sub)"), [id])?;
        tx.execute("DELETE FROM spaces WHERE id=?1", [id])?;
        tx.execute("UPDATE space_pages SET summary=NULL,summary_at=NULL,signature=NULL", [])?;
        tx.commit()?;
        v.clean()?;
    }
    Ok(Value::Null)
}
pub fn create(v: &Vault, name: &str, parent: Option<&str>, isolated: bool) -> Result<Value> {
    let name = space_name(name)?;
    if let Some(parent) = parent {
        let found: bool = v.db.query_row("SELECT EXISTS(SELECT 1 FROM spaces WHERE id=?1)", [parent], |r| r.get(0))?;
        if !found {
            return Err("L’Espace parent n’existe plus.".into());
        }
    }
    // Sans ce contrôle, l'index unique renvoie un message SQLite illisible.
    let taken: bool = v.db.query_row(
        "SELECT EXISTS(SELECT 1 FROM spaces WHERE ifnull(parent,'')=ifnull(?1,'') AND name=?2 COLLATE NOCASE)",
        params![parent, name], |r| r.get(0))?;
    if taken {
        return Err("Un Espace porte déjà ce nom au même endroit.".into());
    }
    let id = vault::id();
    v.db.execute(
        "INSERT INTO spaces(id,name,parent,isolated) VALUES(?1,?2,?3,?4)",
        params![id, name, parent, isolated],
    )?;
    Ok(json!(id))
}
/// Côté de l'isolement : "" pour le coffre commun, sinon l'identifiant de l'Espace isolé le plus proche.
pub fn domain(v: &Vault, space: Option<&str>) -> Result<String> {
    Ok(match space {
        None => String::new(),
        Some(id) => v
            .db
            .query_row("SELECT domain FROM space_domain WHERE id=?1", [id], |r| r.get(0))
            .optional()?
            .ok_or("Espace introuvable.")?,
    })
}
type Boundaries = std::collections::BTreeMap<(String, i64), (String, String, String)>;
fn boundaries(db: &rusqlite::Connection) -> Result<Boundaries> {
    let mut q=db.prepare("SELECT b.id,r.n,b.title,coalesce(bd.domain,''),coalesce(sd.domain,'')
        FROM notebook_refs r JOIN items b ON b.id=r.item JOIN items s ON s.id=r.source
        LEFT JOIN space_domain bd ON bd.id=b.space_id LEFT JOIN space_domain sd ON sd.id=s.space_id")?;
    let rows=q.query_map([],|r| Ok(((r.get(0)?,r.get(1)?),(r.get(2)?,r.get(3)?,r.get(4)?))))?;
    Ok(rows.collect::<rusqlite::Result<Boundaries>>()?)
}

fn confirmation(db:&rusqlite::Connection,before:Boundaries,action:&str)->Result<Value>{
    let after=boundaries(db)?;
    let mut names=std::collections::BTreeSet::new();
    for (key,(name,book,source)) in after {
        if let Some((_,old_book,old_source))=before.get(&key) {
            if (book!=source || old_book!=old_source) && (&book!=old_book || &source!=old_source) {
                names.insert(name);
            }
        }
    }
    let detail=if names.is_empty() {"Aucun carnet lié ne change de côté.".into()}else{
        format!("Carnets concernés : {}.",names.into_iter().collect::<Vec<_>>().join(", "))
    };
    Ok(json!({"confirm":format!("{action} {detail} Le texte déjà copié reste dans chaque carnet. Les copies faites à la main ne sont pas traçables.")}))
}
pub fn move_item(v:&mut Vault,id:&str,target:Option<&str>,confirmed:bool)->Result<Value>{
    let current:Option<String>=v.db.query_row("SELECT space_id FROM items WHERE id=?1",[id],|r|r.get(0))?;
    let crossing=domain(v,current.as_deref())? != domain(v,target)?;
    let tx=v.db.transaction()?;
    let before=if crossing && !confirmed {Some(boundaries(&tx)?)}else{None};
    tx.execute("UPDATE items SET space_id=?2 WHERE id=?1",params![id,target])?;
    if let Some(before)=before {return confirmation(&tx,before,"Ce déplacement traverse une cloison.");}
    if crossing {tx.execute("UPDATE space_pages SET summary=NULL,summary_at=NULL,signature=NULL",[])?;}
    tx.commit()?;
    Ok(Value::Null)
}
pub fn isolate(v:&mut Vault,id:&str,isolated:bool,confirmed:bool)->Result<Value>{
    let tx=v.db.transaction()?;
    let before=if confirmed {None}else{Some(boundaries(&tx)?)};
    if tx.execute("UPDATE spaces SET isolated=?2 WHERE id=?1",params![id,isolated])?!=1{return Err("Espace introuvable.".into());}
    if let Some(before)=before{
        return confirmation(&tx,before,if isolated {"Isoler cet espace retire ses documents de la vue générale."}else{"Retirer la cloison rend les documents visibles depuis l’espace parent."});
    }
    tx.execute("UPDATE space_pages SET summary=NULL,summary_at=NULL,signature=NULL",[])?;
    tx.commit()?;
    Ok(Value::Null)
}
/// Change quand un dépôt visible est ajouté, retiré, modifié ou réindexé.
fn signature(v: &Vault, scope: Option<&str>) -> Result<String> {
    Ok(v.db.query_row(&format!("SELECT count(DISTINCT i.id)||':'||ifnull(max(c.id),0)||':'||count(c.id) FROM items i LEFT JOIN chunks c ON c.item=i.id WHERE {}", vault::visible(1)), [scope], |r| r.get(0))?)
}
pub fn page(v: &Vault, scope: Option<&str>) -> Result<Value> {
    let key = scope.unwrap_or("");
    let row: Option<(String, Option<String>, Option<i64>, Option<String>)> = v.db.query_row(
        "SELECT notes,summary,summary_at,signature FROM space_pages WHERE scope=?1", [key],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).optional()?;
    let (notes, summary, at, saved) = row.unwrap_or_default();
    let mut lines: Vec<Value> = summary.as_deref().map(serde_json::from_str).transpose()?.unwrap_or_default();
    // Une phrase dont la source a disparu ou a changé de côté n'est plus montrée.
    let mut alive = v.db.prepare(&format!("SELECT EXISTS(SELECT 1 FROM chunks c JOIN items i ON i.id=c.item WHERE c.id=?2 AND i.id=?3 AND {})", vault::visible(1)))?;
    let before = lines.len();
    lines.retain(|l| alive.query_row(params![scope, l["cid"].as_i64(), l["source"].as_str()], |r| r.get::<_, bool>(0)).unwrap_or(false));
    let stale = before > 0 && (saved != Some(signature(v, scope)?) || lines.len() != before);
    Ok(json!({"notes":notes,"summary":lines,"summaryAt":at,"stale":stale}))
}
pub fn save_notes(v: &Vault, scope: Option<&str>, notes: &str, base: &str) -> Result<Value> {
    if notes.len() > 400_000 {
        return Err("Notes trop longues.".into());
    }
    let current: String = v.db.query_row("SELECT notes FROM space_pages WHERE scope=?1", [scope.unwrap_or("")], |r| r.get(0)).optional()?.unwrap_or_default();
    if current != base {
        return Err("Ces notes ont changé ailleurs. Rouvre l’Aperçu avant de les modifier.".into());
    }
    v.db.execute("INSERT INTO space_pages(scope,notes) VALUES(?1,?2) ON CONFLICT(scope) DO UPDATE SET notes=?2", params![scope.unwrap_or(""), notes])?;
    Ok(Value::Null)
}
/// « En bref » : Gemma reçoit au plus 8 extraits récents et seules les phrases vérifiées sont gardées.
pub fn summarize(v: &Vault, e: &crate::engine::Engine, scope: Option<&str>) -> Result<Value> {
    let model = writer(v)?;
    if !e.installed(&model) || !e.installed("verify") {
        return Err("Installe le modèle de rédaction et le vérificateur dans Modèles locaux.".into());
    }
    let mut q = v.db.prepare(&format!("SELECT i.id,i.title,c.id,c.text,c.uncertain FROM items i JOIN chunks c ON c.id=(SELECT id FROM chunks WHERE item=i.id ORDER BY ord LIMIT 1) WHERE i.status='ready' AND {} ORDER BY i.created DESC,i.id DESC LIMIT 8", vault::visible(1)))?;
    let hits = q.query_map([scope], |r| {
        let text: String = r.get(3)?;
        Ok(json!({"id":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,"cid":r.get::<_,i64>(2)?,"text":text.chars().take(700).collect::<String>(),"uncertain":r.get::<_,bool>(4)?}))
    })?.collect::<rusqlite::Result<Vec<_>>>()?;
    if hits.is_empty() {
        return Err("Rien à résumer dans cet Espace pour le moment.".into());
    }
    let text = e.generate("Quels sont les faits importants de ces documents : projets, personnes, montants, décisions, engagements et dates ? Une phrase courte par document utile.", &hits, &model)?;
    let mut unused = json!({"timing":{}});
    let lines: Vec<Value> = crate::retrieval::cited_lines(e, None, &text, &hits, &mut unused, &model)?
        .into_iter()
        .filter(|l| l["verified"] == true)
        .filter_map(|l| {
            let hit = &hits[l["index"].as_u64()? as usize];
            Some(json!({"text":l["text"],"source":hit["id"],"cid":hit["cid"],"title":hit["title"]}))
        })
        .collect();
    if lines.is_empty() {
        return Err("Aucune phrase du résumé n’a pu être vérifiée. Rien n’a été enregistré.".into());
    }
    v.db.execute("INSERT INTO space_pages(scope,summary,summary_at,signature) VALUES(?1,?2,?3,?4) ON CONFLICT(scope) DO UPDATE SET summary=?2,summary_at=?3,signature=?4",
        params![scope.unwrap_or(""), serde_json::to_string(&lines)?, vault::now(), signature(v, scope)?])?;
    page(v, scope)
}

pub fn edit(v: &mut Vault, a: &Value) -> Result<Value> {
    let id = arg(a, "id")?;
    let title = arg(a, "title")?.trim();
    let body = arg(a, "body")?;
    if title.is_empty()
        || title.chars().count() > 160
        || body.trim().is_empty()
        || body.len() > 4_000_000
    {
        return Err("Titre ou texte de note invalide.".into());
    }
    let old = String::from_utf8(v.source(id)?.2)?;
    let tx = v.db.transaction()?;
    let changed = tx.execute(
        "UPDATE items SET title=?2 WHERE id=?1 AND kind='note' AND title=?3",
        params![id, title, arg(a, "baseTitle")?],
    )?;
    if changed != 1 || old != arg(a, "base")? {
        return Err("Cette note a changé. Rouvre-la avant de modifier le texte.".into());
    }
    if old != body {
        tx.execute(
            "INSERT OR REPLACE INTO notes VALUES (?1,?2)",
            params![id, body],
        )?;
        tx.execute("DELETE FROM chunks WHERE item=?1", [id])?;
        Vault::insert_chunks(&tx, id, &plain_passages(body))?;
        // Les mots classés à la main restent classés ; ceux qui ont disparu du texte sont oubliés.
        crate::voice::apply_annotations(&tx, id)?;
    }
    tx.commit()?;
    v.document(id)
}

pub fn references(v: &Vault, id: &str) -> Result<Value> {
    let mut q=v.db.prepare("SELECT r.n,s.id,s.title,(SELECT CASE WHEN count(*)=1 THEN min(c.id) END
        FROM chunks c WHERE c.item=s.id AND c.text=r.quote AND c.page=r.page AND c.start=r.start)
        FROM notebook_refs r JOIN items b ON b.id=r.item LEFT JOIN space_domain bd ON bd.id=b.space_id
        LEFT JOIN items s ON s.id=r.source AND coalesce((SELECT domain FROM space_domain WHERE id=s.space_id),'')=coalesce(bd.domain,'')
        WHERE r.item=?1 ORDER BY r.n")?;
    let rows=q.query_map([id],|r|{
        let cid=r.get::<_,Option<i64>>(3)?;
        Ok(json!({"n":r.get::<_,i64>(0)?,"source":r.get::<_,Option<String>>(1)?,"title":r.get::<_,Option<String>>(2)?,"cid":cid,"needsReview":cid.is_none()}))
    })?;
    Ok(json!(rows.collect::<rusqlite::Result<Vec<_>>>()?))
}
pub fn notebook(v: &mut Vault, a: &Value, space: Option<&str>) -> Result<Value> {
    let title = arg(a, "question")?.trim();
    let entries = a["entries"].as_array().ok_or("Réponse absente")?;
    if title.is_empty() || entries.is_empty() || entries.len() > 100 {
        return Err("Aucune citation à enregistrer.".into());
    }
    let target = domain(v, space)?;
    for entry in entries {
        let source = arg(entry, "source")?;
        let from: Option<String> = v.db.query_row("SELECT space_id FROM items WHERE id=?1", [source], |r| r.get(0))?;
        if domain(v, from.as_deref())? != target {
            return Err("Un carnet ne peut pas copier d’extraits à travers un Espace isolé.".into());
        }
    }
    let tx = v.db.transaction()?;
    let mut body = format!("# {title}\n\n");
    let mut refs = Vec::new();
    let mut sources = String::new();
    for (idx, entry) in entries.iter().enumerate() {
        let cid = entry["cid"].as_i64().ok_or("Citation absente")?;
        let (id,name,quote,page,start,kind):(String,String,String,u32,f64,String)=tx.query_row("SELECT c.item,i.title,c.text,c.page,c.start,i.kind FROM chunks c JOIN items i ON i.id=c.item WHERE c.id=?1 AND c.item=?2 AND c.text=?3",params![cid,arg(entry,"source")?,arg(entry,"quote")?],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?)))?;
        let n = (idx + 1) as i64;
        let location = if page > 0 {
            format!(", p. {page}")
        } else if kind == "audio" {
            format!(", {start:.1} s")
        } else {
            String::new()
        };
        body.push_str(&format!("{} [{n}]\n\n", arg(entry, "text")?));
        sources.push_str(&format!(
            "[{n}] {name}{location} — {}\n\n",
            quote.replace('\n', " ")
        ));
        refs.push((n, id, quote, page, start));
    }
    body.push_str("## Sources\n\n");
    body.push_str(&sources);
    let uid = Vault::insert_note(&tx, &body, space)?;
    tx.execute(
        "UPDATE items SET title=?2,original='carnet.md' WHERE id=?1",
        params![uid, title.chars().take(160).collect::<String>()],
    )?;
    for (n, id, quote, page, start) in refs {
        tx.execute(
            "INSERT INTO notebook_refs VALUES (?1,?2,?3,?4,?5,?6)",
            params![uid, n, id, quote, page, start],
        )?;
    }
    tx.commit()?;
    Ok(json!(uid))
}

#[cfg(test)]
mod icon_tests {
    use super::*;

    #[test]
    fn a_space_keeps_its_icon_or_emoji_and_forgets_it_with_the_space() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut v, _) = Vault::create(dir.path(), "0042")?;
        let made = create(&v, "Atelier", None, false)?;
        let id = made.as_str().or(made["id"].as_str()).unwrap().to_owned();
        let shown = |v: &Vault| -> Result<Value> { Ok(list(v)?[0]["icon"].clone()) };
        for good in ["icon:truck", "emoji:🚚", "emoji:👨\u{200d}🍳"] {
            set_icon(&v, &id, good)?;
            assert_eq!(shown(&v)?, good);
        }
        for bad in ["truck", "icon:", "icon:Tr uck", "emoji:", "emoji:abc", "emoji:🚚🚚🚚🚚🚚🚚🚚🚚🚚🚚🚚🚚🚚"] {
            assert!(set_icon(&v, &id, bad).is_err(), "{bad}");
        }
        set_icon(&v, &id, "")?;
        assert!(shown(&v)?.is_null());
        assert!(set_icon(&v, "inconnu", "icon:truck").is_err());
        set_icon(&v, &id, "icon:truck")?;
        delete(&mut v, &id, false)?;
        assert_eq!(v.db.query_row("SELECT count(*) FROM meta WHERE key LIKE 'space_icon:%'", [], |r| r.get::<_, i64>(0))?, 0);
        Ok(())
    }
}
