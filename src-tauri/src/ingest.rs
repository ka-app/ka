//! Ingestion : import des fichiers, file d'attente persistante avec reprise, dédoublonnage,
//! pièces jointes des courriels, boîtes .mbox et dossier surveillé.
//!
//! Tout reste local : les octets passent du disque au coffre chiffré puis au lecteur Python
//! (`ka-worker`, lancé hors ligne). La file vit dans la base : un dépôt `pending` reprend
//! après un redémarrage, une panne passagère est réessayée avec un délai croissant, un fichier
//! illisible passe en `error` avec un message clair et peut être relancé à la main.

use crate::engine::{Engine, Unreadable, encoded};
use crate::vault::{Passage, Result, Vault, kind, now};
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS ingest_jobs(item TEXT PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE,
    attempts INTEGER NOT NULL DEFAULT 0, next_at INTEGER NOT NULL DEFAULT 0, last_error TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS ingest_parts(child TEXT PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE,
    parent TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE, name TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS ingest_parts_parent ON ingest_parts(parent);
CREATE TABLE IF NOT EXISTS mail_ids(domain TEXT NOT NULL, message_id TEXT NOT NULL,
    item TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE, PRIMARY KEY(domain,message_id));
CREATE TABLE IF NOT EXISTS text_hashes(item TEXT PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE,
    domain TEXT NOT NULL, hash TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS text_hashes_hash ON text_hashes(domain,hash);
CREATE TABLE IF NOT EXISTS watch_files(path TEXT PRIMARY KEY, signature TEXT NOT NULL,
    item TEXT REFERENCES items(id) ON DELETE SET NULL);
";

/// Essais automatiques avant de laisser la main à l'utilisateur (« Reprendre »).
pub const MAX_ATTEMPTS: i64 = 3;
/// Nombre de fichiers lus par passage dans le dossier surveillé : le reste attend le passage suivant.
pub const WATCH_BATCH: usize = 100;
/// Un fichier modifié il y a moins longtemps est peut-être encore en cours d'écriture.
pub const WATCH_SETTLE: Duration = Duration::from_secs(5);
pub const MAX_FILE: u64 = 256 * 1024 * 1024;
/// En dessous, deux textes identiques sont trop courts pour signaler un doublon utile.
const DUPLICATE_TEXT_MIN: usize = 200;

/// Une seule lecture à la fois : le lecteur Python est unique et la file reste ordonnée.
static RUNNING: Mutex<()> = Mutex::new(());

// --- Formats ---------------------------------------------------------------------------------

fn extension(name: &str) -> String {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase()
}

/// Accepté à l'import : un format lu par Ka ou une boîte .mbox, découpée en courriels.
pub fn supported(name: &str) -> bool {
    kind(name).is_some() || extension(name) == "mbox"
}

/// Fichiers de travail à ne jamais importer depuis un dossier (verrous Office, téléchargements…).
pub fn transient(name: &str) -> bool {
    let lower = name.to_lowercase();
    name.starts_with('.')
        || name.starts_with("~$")
        || name.starts_with(".~lock.")
        || [".part", ".crdownload", ".download", ".tmp", ".partial", "~"]
            .iter()
            .any(|s| lower.ends_with(s))
}

/// Texte d'un fichier .txt/.md : UTF-8 (avec ou sans BOM), UTF-16 avec BOM, sinon Windows-1252.
pub fn decode_text(data: &[u8]) -> Result<String> {
    if let Some(rest) = data.strip_prefix(b"\xEF\xBB\xBF") {
        return Ok(String::from_utf8_lossy(rest).into_owned());
    }
    if let Ok(text) = std::str::from_utf8(data) {
        if text.contains('\0') {
            return Err("Fichier binaire : ce n’est pas un texte lisible.".into());
        }
        return Ok(text.to_owned());
    }
    let utf16 = |be: bool| -> String {
        let units: Vec<u16> = data[2..]
            .chunks_exact(2)
            .map(|c| if be { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) })
            .collect();
        String::from_utf16_lossy(&units)
    };
    if data.starts_with(&[0xFF, 0xFE]) {
        return Ok(utf16(false));
    }
    if data.starts_with(&[0xFE, 0xFF]) {
        return Ok(utf16(true));
    }
    if data.iter().filter(|b| **b == 0).count() * 100 > data.len() {
        return Err("Fichier binaire : ce n’est pas un texte lisible.".into());
    }
    // Windows-1252 : les accents des anciens fichiers Windows français.
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
        '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    Ok(data
        .iter()
        .map(|&b| match b {
            0x80..=0x9F => HIGH[(b - 0x80) as usize],
            _ => b as char,
        })
        .collect())
}

// --- Courriels -------------------------------------------------------------------------------

/// En-têtes d'un courriel brut, lignes repliées réunies.
fn headers(raw: &[u8]) -> Vec<(String, String)> {
    let end = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .or_else(|| raw.windows(2).position(|w| w == b"\n\n"))
        .unwrap_or(raw.len().min(64 * 1024));
    let text = String::from_utf8_lossy(&raw[..end]);
    let mut out: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        if line.starts_with([' ', '\t']) {
            if let Some(last) = out.last_mut() {
                last.1.push(' ');
                last.1.push_str(line.trim());
            }
        } else if let Some((key, value)) = line.split_once(':') {
            out.push((key.trim().to_lowercase(), value.trim().to_owned()));
        }
    }
    out
}

pub fn message_id(raw: &[u8]) -> Option<String> {
    headers(raw)
        .into_iter()
        .find(|(k, _)| k == "message-id")
        .map(|(_, v)| v.split_whitespace().collect::<String>())
        .filter(|v| v.len() > 2)
}

/// Découpe une boîte .mbox (mboxo, mboxrd, export Gmail ou Thunderbird) en courriels.
/// Une ligne « From  » ne sépare deux courriels que si la suivante est un en-tête.
pub fn split_mbox(data: &[u8]) -> Vec<Vec<u8>> {
    let mut starts = Vec::new();
    let mut pos = 0;
    while pos < data.len() {
        let end = data[pos..].iter().position(|b| *b == b'\n').map_or(data.len(), |n| pos + n + 1);
        if data[pos..end].starts_with(b"From ") {
            let next_end = data[end..].iter().position(|b| *b == b'\n').map_or(data.len(), |n| end + n);
            let next = &data[end..next_end];
            let header = next.iter().position(|b| *b == b':').is_some_and(|colon| {
                colon > 0 && next[..colon].iter().all(|b| b.is_ascii_alphanumeric() || *b == b'-')
            });
            if header {
                starts.push((pos, end));
            }
        }
        pos = end;
    }
    let mut messages = Vec::new();
    for (i, (_, body)) in starts.iter().enumerate() {
        let stop = starts.get(i + 1).map_or(data.len(), |next| next.0);
        let mut message = Vec::with_capacity(stop - body);
        // mboxrd : « >From » redevient « From » d'un cran.
        for line in data[*body..stop].split_inclusive(|b| *b == b'\n') {
            let quoted = line.iter().take_while(|b| **b == b'>').count();
            if quoted > 0 && line[quoted..].starts_with(b"From ") {
                message.extend_from_slice(&line[1..]);
            } else {
                message.extend_from_slice(line);
            }
        }
        while message.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
            message.pop();
        }
        if !message.is_empty() {
            message.push(b'\n');
            messages.push(message);
        }
    }
    messages
}

// --- Import ----------------------------------------------------------------------------------

#[derive(Default, Debug)]
pub struct Imported {
    pub added: Vec<String>,
    pub duplicates: Vec<String>,
}

fn domain_of_item(v: &Vault, uid: &str) -> Result<String> {
    Ok(v.db
        .query_row(
            "SELECT ifnull(d.domain,'') FROM items i LEFT JOIN space_domain d ON d.id=i.space_id WHERE i.id=?1",
            [uid],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or_default())
}

/// Importe un fichier : un format lu par Ka, ou une boîte .mbox découpée en courriels.
/// Les courriels déjà présents (même Message-ID, même côté de l'isolement) comptent comme doublons.
pub fn import_file(v: &mut Vault, name: &str, data: &[u8], created: i64, space: Option<&str>) -> Result<Imported> {
    let mut out = Imported::default();
    if extension(name) == "mbox" {
        let messages = split_mbox(data);
        if messages.is_empty() {
            return Err("Boîte .mbox vide ou illisible.".into());
        }
        let stem = Path::new(name).file_stem().and_then(|s| s.to_str()).unwrap_or("Courriels");
        for (i, message) in messages.iter().enumerate() {
            let part = import_one(v, &format!("{stem} {}.eml", i + 1), message, created, space)?;
            out.added.extend(part.added);
            out.duplicates.extend(part.duplicates);
        }
        return Ok(out);
    }
    import_one(v, name, data, created, space)
}

fn import_one(v: &mut Vault, name: &str, data: &[u8], created: i64, space: Option<&str>) -> Result<Imported> {
    let mut out = Imported::default();
    let mail = kind(name) == Some("courriel");
    let id = if mail { message_id(data) } else { None };
    if let Some(id) = &id {
        let domain = crate::spaces::domain(v, space)?;
        if let Some(existing) = v
            .db
            .query_row("SELECT item FROM mail_ids WHERE domain=?1 AND message_id=?2", [&domain, id], |r| {
                r.get::<_, String>(0)
            })
            .optional()?
        {
            out.duplicates.push(existing);
            return Ok(out);
        }
    }
    let (uid, inserted) = v.import_in(name, data, created, space)?;
    if inserted {
        if let Some(id) = id {
            let domain = crate::spaces::domain(v, space)?;
            v.db.execute("INSERT OR IGNORE INTO mail_ids VALUES (?1,?2,?3)", params![domain, id, uid])?;
        }
        out.added.push(uid);
    } else {
        out.duplicates.push(uid);
    }
    Ok(out)
}

fn signature(info: &fs::Metadata) -> String {
    let changed = info
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .unwrap_or_default();
    format!("{}:{}", info.len(), changed.as_nanos())
}

fn path_key(path: &Path) -> String {
    hex::encode(Sha256::digest(path.to_string_lossy().as_bytes()))
}

/// Un ancien dépôt peut être remplacé par la nouvelle version du même fichier s'il ne porte
/// aucun travail de l'utilisateur : citation dans un carnet, correction, annotation, fait tranché.
fn replaceable(v: &Vault, uid: &str) -> Result<bool> {
    Ok(v.db.query_row(
        "SELECT NOT EXISTS(SELECT 1 FROM notebook_refs WHERE source=?1)
            AND NOT EXISTS(SELECT 1 FROM voice_edits WHERE item=?1)
            AND NOT EXISTS(SELECT 1 FROM annotations WHERE item=?1)
            AND NOT EXISTS(SELECT 1 FROM sourced_facts WHERE item=?1 AND review<>'proposé')",
        [uid],
        |r| r.get(0),
    )?)
}

/// Importe des fichiers et dossiers. Avec `watch`, applique les règles du dossier surveillé :
/// fichiers inchangés ignorés, fichiers en cours d'écriture remis à plus tard, nombre limité par
/// passage, nouvelle version d'un fichier rangée à la place de l'ancienne.
pub fn import_paths(v: &mut Vault, paths: &[Value], watch: bool, space: Option<&str>) -> Result<Value> {
    let mut skipped = Vec::new();
    let mut files = Vec::new();
    for path in paths.iter().filter_map(Value::as_str).map(PathBuf::from) {
        if path.is_dir() {
            for entry in walkdir::WalkDir::new(&path)
                .follow_links(false)
                .sort_by_file_name()
                .into_iter()
                .filter_entry(|x| {
                    x.depth() == 0
                        || (!x.file_name().to_string_lossy().starts_with('.') && !x.path().join("coffre.json").exists())
                })
            {
                match entry {
                    Ok(e) if e.file_type().is_file() => files.push(e.into_path()),
                    Err(e) => skipped.push(e.to_string()),
                    _ => {}
                }
            }
        } else {
            files.push(path);
        }
    }
    let (mut added, mut duplicates, mut updated, mut remaining) = (0, 0, 0, 0);
    let mut read = 0;
    for path in files {
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("fichier").to_owned();
        if !supported(&name) || (watch && transient(&name)) {
            if !watch {
                skipped.push(format!("{name} · format ignoré"));
            }
            continue;
        }
        let key = path_key(&path);
        let res: Result<Option<(usize, usize, bool)>> = (|| {
            let info = fs::metadata(&path)?;
            if info.len() > MAX_FILE {
                return Err("limite de 256 Mio".into());
            }
            let sig = signature(&info);
            let mut previous: Option<Option<String>> = None;
            if watch {
                let known: Option<(String, Option<String>)> = v
                    .db
                    .query_row("SELECT signature,item FROM watch_files WHERE path=?1", [&key], |r| {
                        Ok((r.get(0)?, r.get(1)?))
                    })
                    .optional()?;
                // Ancien cache (avant la table watch_files) : même empreinte de chemin.
                let legacy: Option<String> = v
                    .db
                    .query_row("SELECT value FROM meta WHERE key=?1", [format!("watch:{key}")], |r| r.get(0))
                    .optional()?;
                match (&known, &legacy) {
                    (Some((s, _)), _) if *s == sig => return Ok(None),
                    (None, Some(s)) if *s == sig => {
                        v.db.execute("INSERT OR REPLACE INTO watch_files VALUES (?1,?2,NULL)", params![key, sig])?;
                        return Ok(None);
                    }
                    _ => {}
                }
                let fresh = info.modified().ok().and_then(|t| SystemTime::now().duration_since(t).ok());
                if fresh.is_some_and(|age| age < WATCH_SETTLE) {
                    return Ok(None);
                }
                if read >= WATCH_BATCH {
                    return Err("__later".into());
                }
                previous = known.map(|(_, item)| item);
            }
            read += 1;
            let changed = info
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .unwrap_or_default();
            // Une nouvelle version reste dans l'Espace où l'utilisateur a rangé l'ancienne.
            let old = previous.flatten().filter(|uid| {
                v.db.query_row("SELECT 1 FROM items WHERE id=?1", [uid], |_| Ok(())).optional().ok().flatten().is_some()
            });
            let target: Option<String> = match &old {
                Some(uid) => v.db.query_row("SELECT space_id FROM items WHERE id=?1", [uid], |r| r.get(0))?,
                None => space.map(str::to_owned),
            };
            let result = import_file(v, &name, &fs::read(&path)?, changed.as_secs() as i64, target.as_deref())?;
            let mut replaced = false;
            let single = extension(&name) != "mbox";
            if let (Some(old), true, true) = (&old, single, !result.added.is_empty()) {
                if replaceable(v, old)? {
                    v.remove(old)?;
                    replaced = true;
                } else {
                    v.db.execute(
                        "UPDATE items SET error='Une version plus récente de ce fichier a été importée.' WHERE id=?1",
                        [old],
                    )?;
                }
            }
            if watch {
                let item = result.added.first().or(result.duplicates.first()).cloned().or(old.clone());
                v.db.execute(
                    "INSERT OR REPLACE INTO watch_files VALUES (?1,?2,?3)",
                    params![key, sig, item],
                )?;
                v.db.execute("DELETE FROM meta WHERE key=?1", [format!("watch:{key}")])?;
            }
            Ok(Some((result.added.len(), result.duplicates.len(), replaced)))
        })();
        match res {
            Ok(Some((a, d, replaced))) => {
                added += a;
                duplicates += d;
                updated += replaced as usize;
            }
            Ok(None) => {}
            Err(e) if e.to_string() == "__later" => remaining += 1,
            Err(e) => skipped.push(format!("{name} · {e}")),
        }
    }
    Ok(json!({"added":added,"duplicates":duplicates,"updated":updated,"remaining":remaining,"skipped":skipped}))
}

// --- File d'attente --------------------------------------------------------------------------

pub struct Job {
    pub uid: String,
    pub kind: String,
    pub name: String,
    pub bytes: Vec<u8>,
    pub attempts: i64,
}

/// Prochain dépôt à lire : les premiers arrivés d'abord, les essais ratés après les nouveaux.
pub fn next(v: &Vault, voice: bool) -> Result<Option<Job>> {
    let found: Option<(String, String, i64)> = v
        .db
        .query_row(
            "SELECT i.id,i.kind,ifnull(j.attempts,0) FROM items i LEFT JOIN ingest_jobs j ON j.item=i.id
             WHERE (i.status='pending' OR (i.status='voice' AND ?1)) AND ifnull(j.next_at,0)<=?2
             ORDER BY ifnull(j.attempts,0), i.created, i.id LIMIT 1",
            params![voice, now()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let Some((uid, kind, attempts)) = found else { return Ok(None) };
    let (_, name, bytes) = match v.source(&uid) {
        Ok(source) => source,
        Err(e) => {
            // Le fichier chiffré manque ou est abîmé : aucun nouvel essai n'y changera rien.
            fail(v, &uid, &format!("Fichier introuvable dans le coffre : {e}"))?;
            return Ok(Some(Job { uid, kind, name: String::new(), bytes: Vec::new(), attempts: -1 }));
        }
    };
    Ok(Some(Job { uid, kind, name, bytes, attempts }))
}

fn fail(v: &Vault, uid: &str, message: &str) -> Result<()> {
    v.db.execute("UPDATE items SET status='error',error=?2 WHERE id=?1", params![uid, message])?;
    v.db.execute("DELETE FROM ingest_jobs WHERE item=?1", [uid])?;
    Ok(())
}

/// Délai avant un nouvel essai automatique : 30 s, 2 min, 8 min.
pub fn backoff(attempts: i64) -> i64 {
    30 * 4_i64.pow(attempts.clamp(1, 6) as u32 - 1)
}

/// Enregistre l'échec d'une lecture : définitif si le fichier est en cause ou après trois essais.
pub fn record_error(v: &Vault, uid: &str, err: &(dyn std::error::Error + 'static)) -> Result<()> {
    let attempts: i64 = v
        .db
        .query_row("SELECT attempts FROM ingest_jobs WHERE item=?1", [uid], |r| r.get(0))
        .optional()?
        .unwrap_or(0)
        + 1;
    let message = err.to_string();
    let message = message.strip_prefix("Traitement local : ").unwrap_or(&message);
    if err.downcast_ref::<Unreadable>().is_some() {
        return fail(v, uid, message);
    }
    if attempts >= MAX_ATTEMPTS {
        return fail(v, uid, &format!("Lecture impossible après {attempts} essais : {message}"));
    }
    v.db.execute(
        "INSERT INTO ingest_jobs(item,attempts,next_at,last_error) VALUES (?1,?2,?3,?4)
         ON CONFLICT(item) DO UPDATE SET attempts=excluded.attempts,next_at=excluded.next_at,last_error=excluded.last_error",
        params![uid, attempts, now() + backoff(attempts), message],
    )?;
    v.db.execute(
        "UPDATE items SET error=?2 WHERE id=?1",
        params![uid, format!("Essai {attempts} interrompu ({message}). Nouvel essai automatique.")],
    )?;
    Ok(())
}

/// Range le résultat du lecteur : passages, avertissement, pièces jointes, titre et date d'un courriel.
pub fn apply(v: &mut Vault, job: &Job, mut output: Value) -> Result<Value> {
    let mut warnings: Vec<String> = Vec::new();
    let mut attachments = Vec::new();
    let mut mail_date = None;
    let mut subject = None;
    if output.is_object() {
        if let Some(w) = output["warning"].as_str() {
            warnings.push(w.to_owned());
        }
        if let Some(list) = output["attachments"].as_array() {
            attachments = list.clone();
        }
        mail_date = output["created"].as_i64().filter(|t| *t > 0 && *t <= now() + 86_400);
        subject = output["subject"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
        output = output["passages"].take();
    }
    let passages: Vec<Passage> = serde_json::from_value(output)?;
    if passages.is_empty()
        && job.kind == "audio"
        && v.db.query_row("SELECT EXISTS(SELECT 1 FROM voice_edits WHERE item=?1)", [&job.uid], |r| {
            r.get::<_, bool>(0)
        })?
    {
        return Err(Box::new(Unreadable("Aucune parole reconnue. La transcription précédente est conservée.".into())));
    }
    v.finish(&job.uid, &passages)?;
    v.db.execute("DELETE FROM ingest_jobs WHERE item=?1", [&job.uid])?;
    if job.kind == "courriel" {
        let stem = Path::new(&job.name).file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if let Some(subject) = &subject {
            let title: String = subject.chars().take(120).collect();
            v.db.execute("UPDATE items SET title=?2 WHERE id=?1 AND title=?3", params![job.uid, title, stem])?;
        }
        if let Some(date) = mail_date {
            v.db.execute("UPDATE items SET created=?2 WHERE id=?1", params![job.uid, date])?;
        }
    }
    // Les pièces jointes deviennent des dépôts à part, dans le même Espace, rattachés au courriel.
    let space: Option<String> = v.db.query_row("SELECT space_id FROM items WHERE id=?1", [&job.uid], |r| r.get(0))?;
    let created: i64 = v.db.query_row("SELECT created FROM items WHERE id=?1", [&job.uid], |r| r.get(0))?;
    let mut children = Vec::new();
    let mut ignored = Vec::new();
    for attachment in &attachments {
        let name = attachment["name"].as_str().unwrap_or("pièce jointe");
        if !supported(name) {
            ignored.push(name.to_owned());
            continue;
        }
        let data = match attachment["data"].as_str().map(crate::engine::decoded) {
            Some(Ok(data)) if !data.is_empty() => data,
            _ => continue,
        };
        match import_file(v, name, &data, created, space.as_deref()) {
            Ok(result) => {
                for child in result.added.iter().chain(&result.duplicates) {
                    if *child != job.uid {
                        v.db.execute(
                            "INSERT OR IGNORE INTO ingest_parts VALUES (?1,?2,?3)",
                            params![child, job.uid, name],
                        )?;
                        children.push(child.clone());
                    }
                }
            }
            Err(e) => warnings.push(format!("{name} : {e}")),
        }
    }
    if !ignored.is_empty() {
        warnings.push(format!("Pièces jointes non lues (format) : {}.", ignored.join(", ")));
    }
    if let Some(other) = same_text(v, &job.uid)? {
        warnings.push(format!("Même texte que « {other} »."));
    }
    if !warnings.is_empty() {
        v.warn(&job.uid, &warnings.join(" "))?;
    }
    Ok(json!({"id":job.uid,"children":children}))
}

/// Mémorise l'empreinte du texte lu et renvoie le titre d'un autre dépôt au texte identique
/// (même côté de l'isolement), par exemple un PDF réenregistré avec d'autres métadonnées.
fn same_text(v: &Vault, uid: &str) -> Result<Option<String>> {
    let mut q = v.db.prepare("SELECT text FROM chunks WHERE item=?1 ORDER BY ord")?;
    let mut hasher = Sha256::new();
    let mut size = 0;
    for text in q.query_map([uid], |r| r.get::<_, String>(0))? {
        let text = text?;
        for word in text.split_whitespace() {
            let word = crate::vault::normalize(word);
            size += word.len() + 1;
            hasher.update(word.as_bytes());
            hasher.update(b" ");
        }
    }
    drop(q);
    v.db.execute("DELETE FROM text_hashes WHERE item=?1", [uid])?;
    if size < DUPLICATE_TEXT_MIN {
        return Ok(None);
    }
    let hash = hex::encode(hasher.finalize());
    let domain = domain_of_item(v, uid)?;
    let other = v
        .db
        .query_row(
            "SELECT i.title FROM text_hashes t JOIN items i ON i.id=t.item WHERE t.domain=?1 AND t.hash=?2 AND t.item<>?3 LIMIT 1",
            params![domain, hash, uid],
            |r| r.get::<_, String>(0),
        )
        .optional()?;
    v.db.execute("INSERT INTO text_hashes VALUES (?1,?2,?3)", params![uid, domain, hash])?;
    Ok(other)
}

/// Lit un dépôt de la file. Le coffre est relâché pendant la lecture (OCR, transcription) pour que
/// l'interface reste utilisable ; au retour, le résultat n'est rangé que si le même coffre est
/// toujours ouvert et le dépôt toujours en attente.
pub fn work(
    lock: &Mutex<Option<Vault>>,
    mut guard: MutexGuard<'_, Option<Vault>>,
    e: &Engine,
    on_voice: impl Fn(&str, &str),
) -> Result<Value> {
    let Ok(_running) = RUNNING.try_lock() else { return Ok(json!(false)) };
    let v = guard.as_mut().ok_or("Le coffre est verrouillé.")?;
    let voice = e.installed("parakeet");
    let Some(job) = next(v, voice)? else {
        return Ok(json!(crate::retrieval::enrich(v, e, "search")? || crate::retrieval::enrich(v, e, "entities")?));
    };
    if job.attempts < 0 {
        return Ok(json!(true));
    }
    if job.kind == "audio" && !voice {
        v.db.execute(
            "UPDATE items SET status='voice',error=?2 WHERE id=?1",
            params![job.uid, "Installe Parakeet Ultra dans Modèles locaux."],
        )?;
        return Ok(json!(true));
    }
    if job.kind == "audio" {
        on_voice(&job.uid, &v.session);
    }
    let session = v.session.clone();
    let request = json!({"op":"extract","kind":job.kind,"name":job.name,"data":encoded(&job.bytes),"speech":crate::speech()});
    drop(guard);
    let output = e.worker(request);
    let mut guard = lock.lock().map_err(|_| "Coffre indisponible")?;
    let Some(v) = guard.as_mut().filter(|v| v.session == session) else { return Ok(json!(false)) };
    let still: Option<String> =
        v.db.query_row("SELECT status FROM items WHERE id=?1", [&job.uid], |r| r.get(0)).optional()?;
    if !matches!(still.as_deref(), Some("pending" | "voice")) {
        return Ok(json!(true));
    }
    let applied = output.and_then(|out| apply(v, &job, out));
    if let Err(err) = applied {
        record_error(v, &job.uid, err.as_ref())?;
    }
    Ok(json!(true))
}

/// État de la file pour l'interface.
pub fn status(v: &Vault) -> Result<Value> {
    let count = |sql: &str| -> Result<i64> { Ok(v.db.query_row(sql, [], |r| r.get(0))?) };
    Ok(json!({
        "pending": count("SELECT count(*) FROM items WHERE status='pending'")?,
        "voice": count("SELECT count(*) FROM items WHERE status='voice'")?,
        "retrying": count("SELECT count(*) FROM ingest_jobs j JOIN items i ON i.id=j.item WHERE i.status='pending'")?,
        "failed": count("SELECT count(*) FROM items WHERE status='error'")?,
    }))
}

/// Remet en file un dépôt, ou tous les dépôts en échec, avec un compteur d'essais neuf.
pub fn retry(v: &Vault, uid: Option<&str>) -> Result<usize> {
    let changed = match uid {
        Some(uid) => {
            v.db.execute("DELETE FROM ingest_jobs WHERE item=?1", [uid])?;
            v.db.execute("UPDATE items SET status='pending',error='' WHERE id=?1", [uid])?
        }
        None => {
            v.db.execute("DELETE FROM ingest_jobs WHERE item IN (SELECT id FROM items WHERE status='error')", [])?;
            v.db.execute("UPDATE items SET status='pending',error='' WHERE status='error'", [])?
        }
    };
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::decoded;

    fn vault() -> Result<(tempfile::TempDir, Vault)> {
        let root = tempfile::tempdir()?;
        let (v, _) = Vault::create(&root.path().join("coffre"), "test correct")?;
        Ok((root, v))
    }

    fn mail(id: &str, subject: &str, body: &str) -> Vec<u8> {
        format!("From: Claire <claire@example.org>\r\nTo: moi@example.org\r\nSubject: {subject}\r\nMessage-ID: {id}\r\nDate: Tue, 01 Dec 2026 10:30:00 +0100\r\n\r\n{body}\r\n").into_bytes()
    }

    fn status(v: &Vault, uid: &str) -> (String, String) {
        v.db.query_row("SELECT status,error FROM items WHERE id=?1", [uid], |r| Ok((r.get(0)?, r.get(1)?))).unwrap()
    }

    #[test]
    fn text_files_in_old_encodings_are_read() -> Result<()> {
        assert_eq!(decode_text("Été à Noël".as_bytes())?, "Été à Noël");
        assert_eq!(decode_text(b"\xEF\xBB\xBFbonjour")?, "bonjour");
        assert_eq!(decode_text(b"\xC9t\xE9 \x80 \x92")?, "Été € ’");
        let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain("Clé".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(decode_text(&utf16)?, "Clé");
        assert!(decode_text(b"\x00\x01\x02\x03\x89PNG\x00\x00").is_err());
        let (_root, mut v) = vault()?;
        let (uid, _) = v.import("ancien.txt", b"Le d\xE9lai est de trente jours.", now())?;
        assert!(v.document(&uid)?["passages"][0]["text"].as_str().unwrap().contains("délai"));
        Ok(())
    }

    #[test]
    fn mbox_is_split_and_unescaped() {
        let data = b"From claire@example.org Tue Dec  1 10:30:00 2026\nFrom: claire@example.org\nSubject: Un\n\nPremier.\n>From la mairie, rien.\nFrom ici sans en-tete apres\nsuite\n\nFrom - Wed Dec  2 08:00:00 2026\nSubject: Deux\n\nSecond.\n";
        let messages = split_mbox(data);
        assert_eq!(messages.len(), 2);
        let first = String::from_utf8_lossy(&messages[0]);
        assert!(first.starts_with("From: claire@example.org\nSubject: Un"));
        assert!(first.contains("\nFrom la mairie, rien.\nFrom ici sans en-tete apres\nsuite"));
        assert!(String::from_utf8_lossy(&messages[1]).starts_with("Subject: Deux"));
        assert!(split_mbox(b"pas une boite").is_empty());
    }

    #[test]
    fn mails_are_deduplicated_by_message_id_within_their_side() -> Result<()> {
        let (_root, mut v) = vault()?;
        let first = import_file(&mut v, "a.eml", &mail("<un@x>", "Budget", "Douze mille euros."), now(), None)?;
        assert_eq!(first.added.len(), 1);
        // Même courriel réexporté avec d'autres fins de ligne : même Message-ID.
        let again = mail("<un@x>", "Budget", "Douze mille euros.").iter().copied().filter(|b| *b != b'\r').collect::<Vec<_>>();
        let second = import_file(&mut v, "b.eml", &again, now(), None)?;
        assert_eq!(second.duplicates, first.added);
        let mut boxed = b"From x Tue Dec  1 10:30:00 2026\n".to_vec();
        boxed.extend(mail("<un@x>", "Budget", "Douze mille euros."));
        boxed.extend(b"\nFrom y Tue Dec  1 11:30:00 2026\n");
        boxed.extend(mail("<deux@x>", "Planning", "Livraison en mars."));
        let from_box = import_file(&mut v, "Boite.mbox", &boxed, now(), None)?;
        assert_eq!((from_box.added.len(), from_box.duplicates.len()), (1, 1));
        let title: String = v.db.query_row("SELECT original FROM items WHERE id=?1", [&from_box.added[0]], |r| r.get(0))?;
        assert_eq!(title, "Boite 2.eml");
        // Dans un Espace isolé, le même courriel est un dépôt distinct : rien ne fuit.
        let sealed = crate::spaces::create(&v, "Confidentiel", None, true)?.as_str().unwrap().to_owned();
        let inside = import_file(&mut v, "a.eml", &again, now(), Some(&sealed))?;
        assert_eq!(inside.added.len(), 1);
        Ok(())
    }

    #[test]
    fn queue_retries_with_backoff_then_gives_up() -> Result<()> {
        let (_root, mut v) = vault()?;
        let (slow, _) = v.import("scan.pdf", b"%PDF-1.4 a", now() - 10)?;
        let (bad, _) = v.import("abime.pdf", b"%PDF-1.4 b", now())?;
        assert_eq!(next(&v, false)?.unwrap().uid, slow);
        let crash: Box<dyn std::error::Error + Send + Sync> = "Traitement local : processus arrêté".into();
        record_error(&v, &slow, crash.as_ref())?;
        let (state, message) = status(&v, &slow);
        assert_eq!(state, "pending");
        assert!(message.contains("Essai 1") && message.contains("processus arrêté"), "{message}");
        // L'essai raté attend son délai : le dépôt suivant passe devant.
        assert_eq!(next(&v, false)?.unwrap().uid, bad);
        let unreadable = Unreadable("PDF protégé par mot de passe.".into());
        record_error(&v, &bad, &unreadable)?;
        assert_eq!(status(&v, &bad), ("error".into(), "PDF protégé par mot de passe.".into()));
        assert!(next(&v, false)?.is_none());
        v.db.execute("UPDATE ingest_jobs SET next_at=0", [])?;
        assert_eq!(next(&v, false)?.unwrap().attempts, 1);
        record_error(&v, &slow, crash.as_ref())?;
        v.db.execute("UPDATE ingest_jobs SET next_at=0", [])?;
        record_error(&v, &slow, crash.as_ref())?;
        let (state, message) = status(&v, &slow);
        assert_eq!(state, "error");
        assert!(message.starts_with("Lecture impossible après 3 essais"), "{message}");
        assert_eq!(super::status(&v)?["failed"], 2);
        assert_eq!(retry(&v, None)?, 2);
        assert_eq!(next(&v, false)?.unwrap().attempts, 0);
        assert_eq!((backoff(1), backoff(2), backoff(3)), (30, 120, 480));
        Ok(())
    }

    fn b64(data: &[u8]) -> String {
        encoded(data)
    }

    #[test]
    fn mail_attachments_become_linked_deposits() -> Result<()> {
        let (_root, mut v) = vault()?;
        let space = crate::spaces::create(&v, "Atlas", None, false)?.as_str().unwrap().to_owned();
        let added = import_file(&mut v, "message.eml", &mail("<pj@x>", "Contrat", "Voir pièce jointe."), 0, Some(&space))?;
        let uid = added.added[0].clone();
        let job = next(&v, false)?.unwrap();
        assert_eq!(job.uid, uid);
        let output = json!({
            "passages":[{"text":"Objet : Contrat Atlas"},{"text":"Voir pièce jointe."}],
            "attachments":[
                {"name":"annexe.md","data":b64("L'annexe fixe le plafond à 800 euros.".as_bytes())},
                {"name":"logo.exe","data":b64(b"MZ")},
            ],
            "created": 1796117400,
            "subject": "Contrat Atlas",
        });
        let result = apply(&mut v, &job, output)?;
        let children = result["children"].as_array().unwrap();
        assert_eq!(children.len(), 1);
        let child = children[0].as_str().unwrap();
        let doc = v.document(child)?;
        assert_eq!(doc["status"], "ready");
        assert!(doc["passages"][0]["text"].as_str().unwrap().contains("800 euros"));
        let (space_of_child, created): (Option<String>, i64) =
            v.db.query_row("SELECT space_id,created FROM items WHERE id=?1", [child], |r| Ok((r.get(0)?, r.get(1)?)))?;
        assert_eq!(space_of_child.as_deref(), Some(space.as_str()));
        assert_eq!(created, 1796117400);
        let parent: String = v.db.query_row("SELECT parent FROM ingest_parts WHERE child=?1", [child], |r| r.get(0))?;
        assert_eq!(parent, uid);
        let mail_doc = v.document(&uid)?;
        assert_eq!(mail_doc["title"], "Contrat Atlas");
        assert_eq!(mail_doc["status"], "ready");
        assert!(mail_doc["error"].as_str().unwrap().contains("logo.exe"));
        assert!(decoded(&b64(b"x")).is_ok());
        Ok(())
    }

    #[test]
    fn identical_text_in_another_file_is_flagged() -> Result<()> {
        let (_root, mut v) = vault()?;
        let text = "Le contrat Atlas prévoit un délai de paiement de trente jours, un plafond de huit cents euros et une résiliation avec deux mois de préavis. ".repeat(3);
        let (a, _) = v.import("v1.pdf", b"%PDF a", now())?;
        let (b, _) = v.import("v2.pdf", b"%PDF b", now())?;
        for uid in [&a, &b] {
            let job = next(&v, false)?.unwrap();
            assert_eq!(&job.uid, uid);
            apply(&mut v, &job, json!([{"text": text, "page": 1}]))?;
        }
        assert_eq!(v.document(&a)?["error"], "");
        assert_eq!(v.document(&b)?["error"], "Même texte que « v1 ».");
        Ok(())
    }

    fn age(path: &Path, seconds: u64) -> Result<()> {
        let file = fs::OpenOptions::new().write(true).open(path)?;
        file.set_modified(SystemTime::now() - Duration::from_secs(seconds))?;
        Ok(())
    }

    #[test]
    fn watched_folder_is_incremental() -> Result<()> {
        let (root, mut v) = vault()?;
        let folder = root.path().join("Boîte de dépôt");
        fs::create_dir_all(folder.join("sous-dossier"))?;
        let note = folder.join("note.md");
        fs::write(&note, "Première version du compte rendu.")?;
        fs::write(folder.join("sous-dossier/annexe.txt"), "Annexe annuelle.")?;
        fs::write(folder.join("~$brouillon.docx"), "verrou Office")?;
        fs::write(folder.join("film.mkv"), "ignoré")?;
        fs::write(folder.join("en-cours.md"), "téléchargement en cours")?;
        for file in ["note.md", "sous-dossier/annexe.txt", "~$brouillon.docx", "film.mkv"] {
            age(&folder.join(file), 60)?;
        }
        let scan = |v: &mut Vault| import_paths(v, &[json!(folder)], true, None);
        let first = scan(&mut v)?;
        assert_eq!(first["added"], 2, "{first}");
        assert_eq!(first["skipped"], json!([]));
        // Le fichier tout juste écrit arrive au passage suivant, une fois stable.
        age(&folder.join("en-cours.md"), 60)?;
        assert_eq!(scan(&mut v)?["added"], 1);
        assert_eq!(scan(&mut v)?["added"], 0);

        // Nouvelle version : elle remplace l'ancienne, dans l'Espace où elle avait été rangée.
        let space = crate::spaces::create(&v, "Réunions", None, false)?.as_str().unwrap().to_owned();
        let old: String = v.db.query_row("SELECT id FROM items WHERE original='note.md'", [], |r| r.get(0))?;
        v.db.execute("UPDATE items SET space_id=?2 WHERE id=?1", params![old, space])?;
        fs::write(&note, "Deuxième version du compte rendu.")?;
        age(&note, 30)?;
        let second = scan(&mut v)?;
        assert_eq!((second["added"].as_i64(), second["updated"].as_i64()), (Some(1), Some(1)), "{second}");
        assert!(v.document(&old).is_err());
        let (new, new_space): (String, Option<String>) =
            v.db.query_row("SELECT id,space_id FROM items WHERE original='note.md'", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
        assert_eq!(new_space.as_deref(), Some(space.as_str()));

        // Une version annotée par l'utilisateur est gardée et signalée.
        v.db.execute("INSERT INTO annotations VALUES (?1,'atlas','Atlas','PROJECT')", [&new])?;
        fs::write(&note, "Troisième version du compte rendu.")?;
        age(&note, 20)?;
        let third = scan(&mut v)?;
        assert_eq!((third["added"].as_i64(), third["updated"].as_i64()), (Some(1), Some(0)));
        assert!(v.document(&new)?["error"].as_str().unwrap().contains("plus récente"));

        // Un dépôt supprimé par l'utilisateur ne revient pas tant que le fichier ne change pas.
        let annexe: String = v.db.query_row("SELECT id FROM items WHERE original='annexe.txt'", [], |r| r.get(0))?;
        v.remove(&annexe)?;
        assert_eq!(scan(&mut v)?["added"], 0);
        Ok(())
    }

    #[test]
    fn watched_folder_reads_a_bounded_batch_per_pass() -> Result<()> {
        let (root, mut v) = vault()?;
        let folder = root.path().join("lot");
        fs::create_dir(&folder)?;
        for i in 0..WATCH_BATCH + 5 {
            let path = folder.join(format!("note-{i:03}.md"));
            fs::write(&path, format!("Note numéro {i}."))?;
            age(&path, 60)?;
        }
        let first = import_paths(&mut v, &[json!(folder)], true, None)?;
        assert_eq!((first["added"].as_u64(), first["remaining"].as_u64()), (Some(WATCH_BATCH as u64), Some(5)));
        let second = import_paths(&mut v, &[json!(folder)], true, None)?;
        assert_eq!((second["added"].as_u64(), second["remaining"].as_u64()), (Some(5), Some(0)));
        Ok(())
    }

    #[test]
    fn legacy_watch_cache_is_honoured() -> Result<()> {
        let (root, mut v) = vault()?;
        let folder = root.path().join("ancien");
        fs::create_dir(&folder)?;
        let file = folder.join("deja.md");
        fs::write(&file, "Déjà importé par une version précédente.")?;
        age(&file, 60)?;
        let sig = signature(&fs::metadata(&file)?);
        v.db.execute("INSERT INTO meta VALUES (?1,?2)", params![format!("watch:{}", path_key(&file)), sig])?;
        assert_eq!(import_paths(&mut v, &[json!(folder)], true, None)?["added"], 0);
        assert_eq!(v.db.query_row("SELECT count(*) FROM watch_files", [], |r| r.get::<_, i64>(0))?, 1);
        Ok(())
    }

    /// Bout en bout avec le vrai lecteur Python (sans modèle d'IA) : un courriel HTML avec un .docx
    /// joint, un PDF texte et un PDF abîmé passent par la file jusqu'à la recherche.
    /// Les tests qui passent par `work` partagent le verrou de lecture unique.
    static SERIAL: Mutex<()> = Mutex::new(());

    /// Faux lecteur : répond après une seconde, comme un long OCR.
    #[cfg(unix)]
    fn slow_engine(root: &Path) -> Result<Engine> {
        use std::os::unix::fs::PermissionsExt;
        let bin = root.join("resources/ka-worker");
        fs::create_dir_all(&bin)?;
        let shim = bin.join("ka-worker");
        fs::write(&shim, "#!/bin/sh\nwhile read line; do sleep 1; echo '{\"value\":[{\"text\":\"Texte lu lentement.\",\"page\":1}]}'; done\n")?;
        fs::set_permissions(&shim, fs::Permissions::from_mode(0o755))?;
        Ok(Engine::new(root.join("resources"), root.join("modeles")))
    }

    #[cfg(unix)]
    #[test]
    fn vault_stays_usable_while_a_file_is_read() -> Result<()> {
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let root = tempfile::tempdir()?;
        let e = slow_engine(root.path())?;
        let (mut v, _) = Vault::create(&root.path().join("coffre"), "test correct")?;
        let (scan, _) = v.import("scan.pdf", b"%PDF lent", now())?;
        let (gone, _) = v.import("efface.pdf", b"%PDF efface", now() + 1)?;
        let lock = Mutex::new(Some(v));
        std::thread::scope(|s| -> Result<()> {
            let reading = s.spawn(|| work(&lock, lock.lock().unwrap(), &e, |_, _| {}).map_err(|e| e.to_string()));
            std::thread::sleep(Duration::from_millis(400));
            // Pendant la lecture, le coffre répond : on peut déposer une note.
            let mut guard = lock.try_lock().map_err(|_| "coffre bloqué pendant la lecture")?;
            guard.as_mut().unwrap().note("Note prise pendant l'analyse.")?;
            // Une seconde lecture n'est pas lancée en parallèle.
            assert_eq!(work(&lock, guard, &e, |_, _| {})?, json!(false));
            assert_eq!(reading.join().unwrap()?, json!(true));
            Ok(())
        })?;
        assert_eq!(lock.lock().unwrap().as_ref().unwrap().document(&scan)?["status"], "ready");
        // Un dépôt supprimé pendant sa lecture n'est pas recréé et ne passe pas en échec.
        std::thread::scope(|s| -> Result<()> {
            let reading = s.spawn(|| work(&lock, lock.lock().unwrap(), &e, |_, _| {}).map_err(|e| e.to_string()));
            std::thread::sleep(Duration::from_millis(400));
            lock.lock().unwrap().as_mut().unwrap().remove(&gone)?;
            assert_eq!(reading.join().unwrap()?, json!(true));
            Ok(())
        })?;
        assert!(lock.lock().unwrap().as_ref().unwrap().document(&gone).is_err());
        // Coffre verrouillé pendant la lecture : le résultat est abandonné sans erreur.
        let mut guard = lock.lock().unwrap();
        let (again, _) = guard.as_mut().unwrap().import("autre.pdf", b"%PDF autre", now())?;
        drop(guard);
        std::thread::scope(|s| -> Result<()> {
            let reading = s.spawn(|| work(&lock, lock.lock().unwrap(), &e, |_, _| {}).map_err(|e| e.to_string()));
            std::thread::sleep(Duration::from_millis(400));
            let closed = lock.lock().unwrap().take().unwrap();
            assert_eq!(reading.join().unwrap()?, json!(false));
            assert_eq!(closed.document(&again)?["status"], "pending");
            Ok(())
        })?;
        Ok(())
    }

    #[test]
    fn worker_reads_mail_attachment_and_pdf_end_to_end() -> Result<()> {
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let python = std::env::var("COFFRE_TEST_PYTHON").unwrap_or_else(|_| "python3".into());
        let ready = std::process::Command::new(&python)
            .args(["-c", "import pypdfium2, PIL"])
            .status()
            .is_ok_and(|s| s.success());
        if !ready || cfg!(windows) {
            eprintln!("Lecteur Python indisponible : test sauté.");
            return Ok(());
        }
        let root = tempfile::tempdir()?;
        let resources = root.path().join("resources");
        let bin = resources.join("ka-worker");
        fs::create_dir_all(&bin)?;
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tools/worker.py").canonicalize()?;
        let shim = bin.join("ka-worker");
        fs::write(&shim, format!("#!/bin/sh\nexec {python} -s {} \"$@\"\n", script.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&shim, fs::Permissions::from_mode(0o755))?;
        }
        let e = Engine::new(resources, root.path().join("modeles"));
        let (mut v, _) = Vault::create(&root.path().join("coffre"), "test correct")?;

        let docx = make_docx("Le plafond de l'avenant Badiane est de 4 200 euros.");
        let boundary = "SEP";
        let mail = format!(
            "From: Claire <claire@example.org>\r\nSubject: =?utf-8?q?Avenant_Badiane?=\r\nMessage-ID: <e2e@x>\r\nDate: Tue, 01 Dec 2026 10:30:00 +0100\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary={boundary}\r\n\r\n--{boundary}\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<p>Bonjour,</p><p>Voici l'avenant <b>sign&eacute;</b>.</p>\r\n--{boundary}\r\nContent-Type: application/vnd.openxmlformats-officedocument.wordprocessingml.document\r\nContent-Disposition: attachment; filename=\"avenant.docx\"\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n--{boundary}--\r\n",
            encoded(&docx)
        );
        let pdf = text_pdf("Facture Badiane du mois de mars");
        let mail_id = import_file(&mut v, "courriel.eml", mail.as_bytes(), now(), None)?.added[0].clone();
        let (pdf_id, _) = v.import("facture.pdf", &pdf, now())?;
        let (broken, _) = v.import("abime.pdf", b"%PDF-1.4\nrien", now())?;
        let session = v.session.clone();
        let lock = Mutex::new(Some(v));
        for _ in 0..20 {
            let guard = lock.lock().unwrap();
            let pending = guard.as_ref().unwrap().db.query_row(
                "SELECT count(*) FROM items WHERE status='pending'", [], |r| r.get::<_, i64>(0))?;
            if pending == 0 {
                break;
            }
            work(&lock, guard, &e, |_, _| {})?;
        }
        let guard = lock.lock().unwrap();
        let v = guard.as_ref().unwrap();
        assert_eq!(v.session, session);
        let doc = v.document(&mail_id)?;
        assert_eq!(doc["status"], "ready", "{}", doc["error"]);
        assert_eq!(doc["title"], "Avenant Badiane");
        let body: Vec<&str> = doc["passages"].as_array().unwrap().iter().filter_map(|p| p["text"].as_str()).collect();
        assert!(body.iter().any(|t| t.contains("Voici l'avenant signé.")), "{body:?}");
        let child: String = v.db.query_row("SELECT child FROM ingest_parts WHERE parent=?1", [&mail_id], |r| r.get(0))?;
        let attachment = v.document(&child)?;
        assert_eq!((attachment["kind"].as_str(), attachment["status"].as_str()), (Some("document"), Some("ready")), "{}", attachment["error"]);
        assert!(attachment["passages"][0]["text"].as_str().unwrap().contains("4 200 euros"));
        let invoice = v.document(&pdf_id)?;
        assert_eq!(invoice["passages"][0]["page"], 1);
        assert!(invoice["passages"][0]["text"].as_str().unwrap().contains("Facture Badiane"));
        let (state, message) = status(v, &broken);
        assert_eq!(state, "error");
        assert!(message.contains("PDF"), "{message}");
        let hits = crate::retrieval::ask(v, &e, "plafond avenant Badiane", None)?;
        assert_eq!(hits["hits"][0]["id"], child);
        Ok(())
    }

    fn make_docx(text: &str) -> Vec<u8> {
        // Archive ZIP « stockée » (sans compression) : suffisante pour le lecteur et sans dépendance.
        let document = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:body></w:document>"
        );
        let files = [("[Content_Types].xml", "<Types/>".to_owned()), ("word/document.xml", document)];
        let mut out = Vec::new();
        let mut central = Vec::new();
        for (name, content) in &files {
            let crc = crc32(content.as_bytes());
            let offset = out.len() as u32;
            let header = |sig: u32, central: bool| {
                let mut h = Vec::new();
                h.extend(sig.to_le_bytes());
                if central {
                    h.extend(20u16.to_le_bytes());
                }
                h.extend(20u16.to_le_bytes());
                h.extend([0u8; 2]);
                h.extend([0u8; 2]);
                h.extend([0u8; 4]);
                h.extend(crc.to_le_bytes());
                h.extend((content.len() as u32).to_le_bytes());
                h.extend((content.len() as u32).to_le_bytes());
                h.extend((name.len() as u16).to_le_bytes());
                h.extend(0u16.to_le_bytes());
                if central {
                    h.extend([0u8; 10]); // commentaire, disque, attributs
                    h.extend(offset.to_le_bytes());
                }
                h.extend(name.as_bytes());
                h
            };
            out.extend(header(0x04034b50, false));
            out.extend(content.as_bytes());
            central.extend(header(0x02014b50, true));
        }
        let start = out.len() as u32;
        out.extend(&central);
        out.extend(0x06054b50u32.to_le_bytes());
        out.extend([0u8; 4]);
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((central.len() as u32).to_le_bytes());
        out.extend(start.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out
    }

    fn crc32(data: &[u8]) -> u32 {
        let mut crc = !0u32;
        for byte in data {
            crc ^= *byte as u32;
            for _ in 0..8 {
                crc = if crc & 1 == 1 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
            }
        }
        !crc
    }

    fn text_pdf(text: &str) -> Vec<u8> {
        let stream = format!("BT /F1 14 Tf 72 720 Td ({text}) Tj ET");
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [4 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 5 0 R /Resources << /Font << /F1 3 0 R >> >> >>".to_owned(),
            format!("<< /Length {} >>\nstream\n{stream}\nendstream", stream.len()),
        ];
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for (i, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend(format!("{} 0 obj\n{body}\nendobj\n", i + 1).bytes());
        }
        let xref = out.len();
        out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
        for offset in offsets {
            out.extend(format!("{offset:010} 00000 n \n").bytes());
        }
        out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF", objects.len() + 1).bytes());
        out
    }
}
