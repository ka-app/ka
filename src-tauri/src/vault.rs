use argon2::Argon2;
use bip39::Mnemonic;
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit},
};
use rand::{RngCore, rngs::OsRng};
use rusqlite::{Connection, OptionalExtension, params};
use rust_stemmers::{Algorithm, Stemmer};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
use uuid::Uuid;
use zeroize::Zeroizing;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub fn id() -> String {
    Uuid::now_v7().to_string()
}
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
fn random<const N: usize>() -> [u8; N] {
    let mut a = [0; N];
    OsRng.fill_bytes(&mut a);
    a
}
pub fn seal(key: &[u8; 32], bytes: &[u8]) -> Result<Vec<u8>> {
    let nonce = random::<24>();
    let encrypted = XChaCha20Poly1305::new(key.into())
        .encrypt(XNonce::from_slice(&nonce), bytes)
        .map_err(|_| "Chiffrement impossible")?;
    Ok([nonce.as_slice(), &encrypted].concat())
}
fn unseal(key: &[u8; 32], data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < 40 {
        return Err("Fichier chiffré incomplet".into());
    }
    XChaCha20Poly1305::new(key.into())
        .decrypt(XNonce::from_slice(&data[..24]), &data[24..])
        .map_err(|_| "Mot de passe incorrect ou données endommagées".into())
}
fn wrapping(secret: &str, salt: &[u8]) -> Result<Zeroizing<[u8; 32]>> {
    let mut key = Zeroizing::new([0; 32]);
    Argon2::new(
        argon2::Algorithm::Argon2id,
        argon2::Version::V0x13,
        argon2::Params::new(65536, 3, 1, Some(32)).map_err(|e| e.to_string())?,
    )
    .hash_password_into(secret.as_bytes(), salt, key.as_mut())
    .map_err(|e| e.to_string())?;
    Ok(key)
}
#[derive(Serialize, Deserialize)]
struct Header {
    version: u32,
    salt: String,
    wrapped: String,
    recovery_salt: String,
    recovery: String,
}
pub struct Vault {
    pub dir: PathBuf,
    pub db: Connection,
    key: Zeroizing<[u8; 32]>,
    pub session: String,
    pub reset_code: Option<String>,
    _lock: fs::File,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Passage {
    pub text: String,
    #[serde(default)]
    pub page: u32,
    #[serde(default)]
    pub start: f64,
    #[serde(default)]
    pub end: f64,
    #[serde(default)]
    pub rects: Value,
    #[serde(default)]
    pub uncertain: bool,
}

const SCHEMA:&str = "
CREATE TABLE IF NOT EXISTS items(id TEXT PRIMARY KEY, title TEXT NOT NULL, kind TEXT NOT NULL, original TEXT NOT NULL, hash TEXT, created INTEGER NOT NULL, status TEXT NOT NULL, error TEXT NOT NULL DEFAULT '');
CREATE INDEX IF NOT EXISTS items_hash ON items(hash);
CREATE TABLE IF NOT EXISTS chunks(id INTEGER PRIMARY KEY, item TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE, ord INTEGER NOT NULL, text TEXT NOT NULL, page INTEGER NOT NULL, start REAL NOT NULL, end REAL NOT NULL, rects TEXT NOT NULL, uncertain INTEGER NOT NULL, vector BLOB);
CREATE INDEX IF NOT EXISTS chunks_item ON chunks(item);
CREATE VIRTUAL TABLE IF NOT EXISTS chunks_fts USING fts5(text, stem, tokenize='unicode61 remove_diacritics 2');
CREATE TRIGGER IF NOT EXISTS chunks_delete AFTER DELETE ON chunks BEGIN DELETE FROM chunks_fts WHERE rowid=old.id; END;
CREATE TABLE IF NOT EXISTS mentions(chunk INTEGER NOT NULL REFERENCES chunks(id) ON DELETE CASCADE, label TEXT NOT NULL, name TEXT NOT NULL, norm TEXT NOT NULL, PRIMARY KEY(chunk,label,norm));
CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY,value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS oplog(at INTEGER NOT NULL, action TEXT NOT NULL, item TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS garbage(hash TEXT PRIMARY KEY);
PRAGMA user_version=1;";
impl Vault {
    pub fn credential_id(dir: &Path) -> Result<String> {
        Ok(hex::encode(Sha256::digest(fs::read(
            dir.join("coffre.json"),
        )?)))
    }
    pub fn remember(&self) -> Result<()> {
        let entry = keyring::Entry::new(crate::APP_ID, &Self::credential_id(&self.dir)?)?;
        entry.set_secret(self.key.as_ref())?;
        Ok(())
    }
    pub fn forget(&self) -> Result<()> {
        for service in [crate::APP_ID, crate::LEGACY_ID] {
            let entry = keyring::Entry::new(service, &Self::credential_id(&self.dir)?)?;
            match entry.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    }
    pub fn from_keychain(dir: &Path) -> Result<Self> {
        let id = Self::credential_id(dir)?;
        let secret = match keyring::Entry::new(crate::APP_ID, &id)?.get_secret() {
            Err(keyring::Error::NoEntry) => keyring::Entry::new(crate::LEGACY_ID, &id)?.get_secret()?,
            other => other?,
        };
        let key = Zeroizing::new(secret);
        Self::connect(dir, Zeroizing::new(key.as_slice().try_into()?), false)
    }
    fn connect(dir: &Path, key: Zeroizing<[u8; 32]>, create: bool) -> Result<Self> {
        // Older backups have only their generated directory name. New ones also survive a rename.
        let legacy_backup = dir.file_name().and_then(|name| name.to_str())
            .and_then(|name| name.strip_prefix("Ka-backup-").or_else(|| name.strip_prefix("Coffre-sauvegarde-")))
            .is_some_and(|suffix| Uuid::parse_str(suffix).is_ok());
        if legacy_backup || dir.join(".coffre-backup").try_exists()? {
            return Err("Choisis « Restaurer une sauvegarde » pour en ouvrir une copie.".into());
        }
        let lock = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(dir.join(".lock"))?;
        fs2::FileExt::try_lock_exclusive(&lock)
            .map_err(|_| "Ce coffre est déjà ouvert dans une autre session.")?;
        static EXTENSIONS: std::sync::Once = std::sync::Once::new();
        EXTENSIONS.call_once(|| unsafe {
            // sqlite-vec exports SQLite's extension entry point with an untyped Rust declaration.
            rusqlite::ffi::sqlite3_auto_extension(Some(std::mem::transmute(
                sqlite_vec::sqlite3_vec_init as *const (),
            )));
        });
        let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE
            | if create {
                rusqlite::OpenFlags::SQLITE_OPEN_CREATE
            } else {
                rusqlite::OpenFlags::empty()
            };
        let db = Connection::open_with_flags(dir.join("vault.db"), flags)?;
        db.execute_batch(&format!("PRAGMA key=\"x'{}'\";", hex::encode(key.as_ref())))?;
        let cipher: String = db.query_row("PRAGMA cipher_version", [], |r| r.get(0))?;
        if cipher.is_empty() {
            return Err("SQLCipher est requis".into());
        }
        let version: u32 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version > 6 || (!create && version == 0) {
            return Err("Version du coffre incompatible".into());
        }
        db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA secure_delete=ON; PRAGMA temp_store=MEMORY; PRAGMA journal_mode=DELETE;")?;
        if create {
            db.execute_batch(SCHEMA)?;
        }
        if version < 2 {
            db.execute_batch("BEGIN IMMEDIATE;
                CREATE TABLE notes(item TEXT PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE, body TEXT NOT NULL);
                ALTER TABLE chunks ADD COLUMN entity_indexed INTEGER NOT NULL DEFAULT 0;
                CREATE VIRTUAL TABLE chunk_vec USING vec0(embedding int8[640] distance_metric=cosine, kind text);
                CREATE TRIGGER purge_vec AFTER DELETE ON chunks BEGIN DELETE FROM chunk_vec WHERE rowid=old.id; END;
                UPDATE chunks SET vector=NULL;
                PRAGMA user_version=2;
                COMMIT;")?;
        }
        if version < 3 {
            db.execute_batch("BEGIN IMMEDIATE;
                CREATE TABLE voice_edits(item TEXT PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE, body TEXT NOT NULL);
                CREATE TABLE annotations(item TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE, norm TEXT NOT NULL, name TEXT NOT NULL, label TEXT NOT NULL, PRIMARY KEY(item,norm));
                UPDATE items SET title=strftime('Vocal du %d-%m-%Y à %Hh%M',created,'unixepoch','localtime') WHERE kind='audio' AND title='Vocal '||created;
                UPDATE items SET status='pending' WHERE kind='audio' AND status='ready' AND EXISTS(SELECT 1 FROM chunks WHERE item=items.id) AND NOT EXISTS(SELECT 1 FROM chunks WHERE item=items.id AND lower(text) NOT LIKE '%sous-titres%amara.org%');
                PRAGMA user_version=3; COMMIT;")?;
        }
        db.execute(
            "INSERT OR REPLACE INTO meta VALUES ('sqlcipher',?1)",
            [cipher],
        )?;
        db.execute(
            "INSERT OR REPLACE INTO meta VALUES ('sqlite',sqlite_version())",
            [],
        )?;
        let v = Self {
            dir: dir.to_owned(),
            db,
            key,
            session: id(),
            reset_code: None,
            _lock: lock,
        };
        if version < 4 {
            v.db.execute_batch("BEGIN IMMEDIATE;
                CREATE TABLE spaces(id TEXT PRIMARY KEY, name TEXT NOT NULL, parent TEXT REFERENCES spaces(id) ON DELETE CASCADE);
                CREATE UNIQUE INDEX spaces_names ON spaces(ifnull(parent,''), name COLLATE NOCASE);
                ALTER TABLE items ADD COLUMN space_id TEXT REFERENCES spaces(id) ON DELETE SET NULL;
                CREATE INDEX items_space ON items(space_id);
                CREATE VIEW space_tree AS WITH RECURSIVE t(ancestor,child) AS (
                    SELECT id,id FROM spaces UNION ALL SELECT t.ancestor,s.id FROM t JOIN spaces s ON s.parent=t.child
                ) SELECT * FROM t;
                
                CREATE TABLE entity_aliases(label TEXT NOT NULL, alias TEXT NOT NULL, canonical TEXT NOT NULL, PRIMARY KEY(label,alias));
                CREATE TABLE notebook_refs(item TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE, n INTEGER NOT NULL,
                    source TEXT REFERENCES items(id) ON DELETE SET NULL, quote TEXT NOT NULL, page INTEGER NOT NULL, start REAL NOT NULL,
                    PRIMARY KEY(item,n));
                PRAGMA user_version=4; COMMIT;")?;
        }
        if version < 5 {
            v.db.execute_batch("BEGIN IMMEDIATE;
                CREATE TABLE IF NOT EXISTS sourced_facts(
                    id INTEGER PRIMARY KEY, item TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
                    page INTEGER NOT NULL, start REAL NOT NULL, quote TEXT NOT NULL,
                    kind TEXT NOT NULL, fields TEXT NOT NULL, review TEXT NOT NULL DEFAULT 'proposé',
                    UNIQUE(item,page,start,quote,kind));
                CREATE TABLE IF NOT EXISTS facts_index(chunk INTEGER PRIMARY KEY REFERENCES chunks(id) ON DELETE CASCADE);
                PRAGMA user_version=5; COMMIT;")?;
        }
        if version < 6 {
            // space_tree ne descend pas dans un Espace isolé : toutes les recherches qui l'utilisent en héritent.
            v.db.execute_batch("BEGIN IMMEDIATE;
                ALTER TABLE spaces ADD COLUMN isolated INTEGER NOT NULL DEFAULT 0;
                DROP VIEW space_tree;
                CREATE VIEW space_tree AS WITH RECURSIVE t(ancestor,child) AS (
                    SELECT id,id FROM spaces UNION ALL SELECT t.ancestor,s.id FROM t JOIN spaces s ON s.parent=t.child WHERE s.isolated=0
                ) SELECT * FROM t;
                CREATE VIEW sealed_spaces AS WITH RECURSIVE s(id) AS (
                    SELECT id FROM spaces WHERE isolated=1 UNION SELECT c.id FROM spaces c JOIN s ON c.parent=s.id
                ) SELECT id FROM s;
                CREATE VIEW space_domain AS WITH RECURSIVE d(id,domain) AS (
                    SELECT id,CASE WHEN isolated THEN id ELSE '' END FROM spaces WHERE parent IS NULL
                    UNION ALL SELECT s.id,CASE WHEN s.isolated THEN s.id ELSE d.domain END FROM spaces s JOIN d ON s.parent=d.id
                ) SELECT * FROM d;
                CREATE TABLE space_pages(scope TEXT PRIMARY KEY, notes TEXT NOT NULL DEFAULT '', summary TEXT, summary_at INTEGER, signature TEXT);
                CREATE TABLE graph_links(domain TEXT NOT NULL, source TEXT NOT NULL, target TEXT NOT NULL, kind TEXT NOT NULL, state TEXT NOT NULL, PRIMARY KEY(domain,source,target,kind));
                UPDATE items SET kind='tableau',status='pending',error='' WHERE kind='texte' AND (lower(original) LIKE '%.csv' OR lower(original) LIKE '%.tsv');
                PRAGMA user_version=6; COMMIT;")?;
        }
        crate::voice::upgrade_entity_index(&v.db)?;
        v.db.execute_batch(crate::feedback::SCHEMA)?;
        v.db.execute_batch(crate::names::SCHEMA)?;
        v.db.execute_batch(crate::tasks::SCHEMA)?;
        v.db.execute_batch(crate::ingest::SCHEMA)?;
        v.clean()?;
        Ok(v)
    }
    pub fn create(dir: &Path, password: &str) -> Result<(Self, String)> {
        if password.chars().count() < 4 {
            return Err("Choisis un mot de passe d’au moins 4 caractères.".into());
        }
        if dir.exists() && fs::read_dir(dir)?.next().is_some() {
            return Err("Choisis un dossier vide pour créer le coffre.".into());
        }
        fs::create_dir_all(dir)?;
        let key = Zeroizing::new(random::<32>());
        let salt = random::<16>();
        let recovery_salt = random::<16>();
        let phrase = Mnemonic::from_entropy(&random::<16>())?.to_string();
        let header = Header {
            version: 1,
            salt: hex::encode(salt),
            wrapped: hex::encode(seal(&*wrapping(password, &salt)?, key.as_ref())?),
            recovery_salt: hex::encode(recovery_salt),
            recovery: hex::encode(seal(&*wrapping(&phrase, &recovery_salt)?, key.as_ref())?),
        };
        // Build in a private staging directory so an interruption cannot publish a half-created vault.
        let stage = tempfile::tempdir_in(dir)?;
        fs::create_dir(stage.path().join("blobs"))?;
        drop(Self::connect(stage.path(), key.clone(), true)?);
        fs::write(
            stage.path().join("coffre.json"),
            serde_json::to_vec(&header)?,
        )?;
        for n in ["blobs", "vault.db", "coffre.json"] {
            fs::rename(stage.path().join(n), dir.join(n))?;
        }
        Ok((Self::connect(dir, key, false)?, phrase))
    }
    pub fn change_password(&self, current: &str, next: &str) -> Result<()> {
        use std::io::Write;
        if next.chars().count() < 4 {
            return Err("Choisis au moins 4 caractères.".into());
        }
        let path = self.dir.join("coffre.json");
        let mut h: Header = serde_json::from_slice(&fs::read(&path)?)?;
        let old_key = Zeroizing::new(unseal(
            &*wrapping(current, &hex::decode(&h.salt)?)?,
            &hex::decode(&h.wrapped)?,
        )?);
        if old_key.as_slice() != self.key.as_ref() {
            return Err("Mot de passe actuel incorrect.".into());
        }
        let salt = random::<16>();
        h.salt = hex::encode(salt);
        h.wrapped = hex::encode(seal(&*wrapping(next, &salt)?, self.key.as_ref())?);
        let mut tmp = tempfile::NamedTempFile::new_in(&self.dir)?;
        tmp.write_all(&serde_json::to_vec(&h)?)?;
        tmp.as_file().sync_all()?;
        tmp.persist(path)?;
        Ok(())
    }
    pub fn open(dir: &Path, secret: &str, recovery: bool) -> Result<Self> {
        let h: Header = serde_json::from_slice(&fs::read(dir.join("coffre.json"))?)?;
        if h.version != 1 {
            return Err("Format de coffre inconnu".into());
        }
        let (salt, blob) = if recovery {
            (h.recovery_salt, h.recovery)
        } else {
            (h.salt, h.wrapped)
        };
        let normalized = if recovery {
            secret
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
        } else {
            secret.to_string()
        };
        let bytes = Zeroizing::new(unseal(
            &*wrapping(&normalized, &hex::decode(salt)?)?,
            &hex::decode(blob)?,
        )?);
        let key: [u8; 32] = bytes.as_slice().try_into()?;
        Self::connect(dir, Zeroizing::new(key), false)
    }
    /// Tous les dépôts, Espaces isolés compris : réservé à l'export complet par le propriétaire.
    pub fn list(&self) -> Result<Value> {
        let mut q = self.db.prepare("SELECT id,title,kind FROM items ORDER BY id DESC")?;
        let rows = q.query_map([], |r| Ok(json!({"id":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,"kind":r.get::<_,String>(2)?})))?;
        Ok(Value::Array(rows.collect::<rusqlite::Result<_>>()?))
    }
    /// Les dépôts visibles depuis un Espace, ou depuis « Tout le coffre » sans les Espaces isolés.
    pub fn list_in(&self, scope: Option<&str>) -> Result<Value> {
        let mut q = self.db.prepare(&format!(
            "SELECT i.id,i.title,i.kind,i.created,i.status,i.error,i.space_id FROM items i WHERE {} ORDER BY i.id DESC",
            visible(1)
        ))?;
        let rows=q.query_map([scope],|r|Ok(json!({"id":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,"kind":r.get::<_,String>(2)?,"created":r.get::<_,i64>(3)?,"status":r.get::<_,String>(4)?,"error":r.get::<_,String>(5)?,"space":r.get::<_,Option<String>>(6)?})))?;
        Ok(Value::Array(rows.collect::<rusqlite::Result<_>>()?))
    }
    pub(crate) fn insert_chunks(
        tx: &rusqlite::Transaction<'_>,
        item: &str,
        passages: &[Passage],
    ) -> Result<()> {
        for (i, p) in passages.iter().enumerate() {
            if p.text.trim().is_empty() {
                continue;
            }
            tx.execute("INSERT INTO chunks(item,ord,text,page,start,end,rects,uncertain) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",params![item,i as i64,p.text,p.page,p.start,p.end,p.rects.to_string(),p.uncertain])?;
            tx.execute(
                "INSERT INTO chunks_fts(rowid,text,stem) VALUES (?1,?2,?3)",
                params![tx.last_insert_rowid(), p.text, stem(&p.text)],
            )?;
        }
        Ok(())
    }
    #[cfg(test)]
    pub fn note(&mut self, text: &str) -> Result<String> {
        self.note_in(text, None)
    }
    pub fn note_in(&mut self, text: &str, space: Option<&str>) -> Result<String> {
        let tx = self.db.transaction()?;
        let uid = Self::insert_note(&tx, text, space)?;
        tx.commit()?;
        Ok(uid)
    }
    pub(crate) fn insert_note(
        tx: &rusqlite::Transaction,
        text: &str,
        space: Option<&str>,
    ) -> Result<String> {
        let text = text.trim();
        if text.is_empty() {
            return Err("Le dépôt est vide.".into());
        }
        let title = text
            .lines()
            .next()
            .unwrap_or(text)
            .chars()
            .take(90)
            .collect::<String>();
        let uid = id();

        tx.execute(
            "INSERT INTO items(id,title,kind,original,hash,created,status,error) VALUES (?1,?2,'note','note.md',NULL,?3,'ready','')",
            params![uid, title, now()],
        )?;
        tx.execute(
            "UPDATE items SET space_id=?2 WHERE id=?1",
            params![uid, space],
        )?;
        tx.execute("INSERT INTO notes VALUES (?1,?2)", params![uid, text])?;
        Self::insert_chunks(tx, &uid, &plain_passages(text))?;
        tx.execute(
            "INSERT INTO oplog VALUES (?1,'add',?2)",
            params![now(), uid],
        )?;

        Ok(uid)
    }
    #[cfg(test)]
    pub fn import(&mut self, name: &str, data: &[u8], created: i64) -> Result<(String, bool)> {
        self.import_in(name, data, created, None)
    }
    pub fn import_in(
        &mut self,
        name: &str,
        data: &[u8],
        created: i64,
        space: Option<&str>,
    ) -> Result<(String, bool)> {
        let kind = kind(name).ok_or("Format non pris en charge")?;
        if data.is_empty() {
            return Err("Fichier vide".into());
        }
        if data.len() > 256 * 1024 * 1024 {
            return Err("Fichier supérieur à 256 Mio".into());
        }
        let hash = hex::encode(Sha256::digest(data));
        // Un doublon ne compte que du même côté de l'isolement : sinon l'import révélerait un fichier caché.
        let domain = crate::spaces::domain(self, space)?;
        if let Some(uid) = self
            .db
            .query_row("SELECT i.id FROM items i LEFT JOIN space_domain d ON d.id=i.space_id WHERE i.hash=?1 AND ifnull(d.domain,'')=?2", [&hash, &domain], |r| {
                r.get::<_, String>(0)
            })
            .optional()?
        {
            return Ok((uid, false));
        }
        let passages = if kind == "texte" {
            Some(plain_passages(
                crate::ingest::decode_text(data)?.trim_start_matches('\u{feff}'),
            ))
        } else {
            None
        };
        let uid = id();
        let dest = self.dir.join("blobs").join(&hash);
        let mut tmp = tempfile::NamedTempFile::new_in(self.dir.join("blobs"))?;
        use std::io::Write;
        tmp.write_all(&seal(&self.key, data)?)?;
        tmp.as_file().sync_all()?;
        tmp.persist(&dest)?;
        let tx = self.db.transaction()?;
        let title = Path::new(name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(name);
        tx.execute(
            "INSERT INTO items(id,title,kind,original,hash,created,status,error) VALUES (?1,?2,?3,?4,?5,?6,?7,'')",
            params![
                uid,
                title,
                kind,
                name,
                hash,
                created,
                if passages.is_some() {
                    "ready"
                } else {
                    "pending"
                }
            ],
        )?;
        if let Some(p) = passages {
            Self::insert_chunks(&tx, &uid, &p)?;
        }
        tx.execute(
            "INSERT INTO oplog VALUES (?1,'add',?2)",
            params![now(), uid],
        )?;
        tx.execute(
            "UPDATE items SET space_id=?2 WHERE id=?1",
            params![uid, space],
        )?;
        tx.commit()?;
        Ok((uid, true))
    }
    pub fn source(&self, uid: &str) -> Result<(String, String, Vec<u8>)> {
        let (kind, name, hash): (String, String, Option<String>) = self.db.query_row(
            "SELECT kind,original,hash FROM items WHERE id=?1",
            [uid],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let bytes = if let Some(hash) = hash {
            unseal(&self.key, &fs::read(self.dir.join("blobs").join(hash))?)?
        } else if let Some(body) = self
            .db
            .query_row("SELECT body FROM notes WHERE item=?1", [uid], |r| {
                r.get::<_, String>(0)
            })
            .optional()?
        {
            body.into_bytes()
        } else {
            let mut q = self
                .db
                .prepare("SELECT text FROM chunks WHERE item=?1 ORDER BY ord")?;
            q.query_map([uid], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?
                .join("\n\n")
                .into_bytes()
        };
        Ok((kind, name, bytes))
    }
    pub fn document(&self, uid: &str) -> Result<Value> {
        let mut doc=self.db.query_row("SELECT title,kind,original,status,error,created FROM items WHERE id=?1",[uid],|r|Ok(json!({"id":uid,"title":r.get::<_,String>(0)?,"kind":r.get::<_,String>(1)?,"original":r.get::<_,String>(2)?,"status":r.get::<_,String>(3)?,"error":r.get::<_,String>(4)?,"created":r.get::<_,i64>(5)?})))?;
        let mut q = self.db.prepare(
            "SELECT id,text,page,start,end,rects,uncertain FROM chunks WHERE item=?1 ORDER BY ord",
        )?;
        doc["passages"]=json!(q.query_map([uid],|r|Ok(json!({"cid":r.get::<_,i64>(0)?,"text":r.get::<_,String>(1)?,"page":r.get::<_,u32>(2)?,"start":r.get::<_,f64>(3)?,"end":r.get::<_,f64>(4)?,"rects":serde_json::from_str::<Value>(&r.get::<_,String>(5)?).unwrap_or(Value::Null),"uncertain":r.get::<_,bool>(6)?})))?.collect::<rusqlite::Result<Vec<_>>>()?);
        if doc["kind"] == "note" {
            doc["body"] = json!(String::from_utf8(self.source(uid)?.2)?);
            doc["refs"] = crate::spaces::references(self, uid)?;
        }
        if doc["kind"] == "audio" {
            crate::voice::details(self, &mut doc, uid)?;
            doc["entities"] = crate::graph::voice_entities(self, uid)?;
        } else {
            let mut e=self.db.prepare("SELECT DISTINCT name,label,norm FROM mentions JOIN chunks ON chunks.id=mentions.chunk WHERE item=?1 ORDER BY name")?;
            doc["entities"]=json!(e.query_map([uid],|r|Ok(json!({"name":r.get::<_,String>(0)?,"label":r.get::<_,String>(1)?,"norm":r.get::<_,String>(2)?})))?.collect::<rusqlite::Result<Vec<_>>>()?);
        }
        Ok(doc)
    }
    pub fn warn(&self, uid: &str, warning: &str) -> Result<()> {
        self.db.execute("UPDATE items SET error=?2 WHERE id=?1 AND status='ready'", [uid, warning])?;
        Ok(())
    }
    pub fn finish(&mut self, uid: &str, passages: &[Passage]) -> Result<()> {
        let tx = self.db.transaction()?;
        tx.execute("DELETE FROM chunks WHERE item=?1", [uid])?;
        if tx.query_row("SELECT kind='audio' FROM items WHERE id=?1", [uid], |r| {
            r.get::<_, bool>(0)
        })? {
            Self::insert_chunks(&tx, uid, &crate::voice::continuous_passages(passages))?;
        } else if tx.query_row("SELECT kind='courriel' FROM items WHERE id=?1", [uid], |r| r.get::<_, bool>(0))? {
            // Un courriel arrive en en-têtes puis paragraphes courts : regroupés comme une note, chaque passage
            // garde l'expéditeur, l'objet ou la formule qui donne son sens à « Montant total : 11 900 euros ».
            let body = passages.iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join("\n\n");
            Self::insert_chunks(&tx, uid, &plain_passages(&body))?;
        } else {
            Self::insert_chunks(&tx, uid, passages)?;
        }
        tx.execute("DELETE FROM voice_edits WHERE item=?1", [uid])?;
        crate::voice::apply_annotations(&tx, uid)?;
        tx.execute(
            "UPDATE items SET status='ready',error=?1 WHERE id=?2",
            params![
                if passages.is_empty() {
                    "Aucun texte lisible."
                } else {
                    ""
                },
                uid
            ],
        )?;
        if passages.is_empty() {
            tx.execute("UPDATE items SET error='Aucune parole détectée. Vérifie le microphone ou saisis la transcription.' WHERE id=?1 AND kind='audio'",[uid])?;
        }
        tx.commit()?;
        // Une correction de nom qui échoue ne doit pas faire perdre la transcription.
        let _ = crate::names::auto(self, uid);
        Ok(())
    }
    pub fn reset_contents(&mut self, confirmation: &str) -> Result<()> {
        if self.reset_code.as_deref() != Some(confirmation) {
            return Err("La phrase de confirmation ne correspond pas.".into());
        }
        let tx = self.db.transaction()?;
        tx.execute_batch("DELETE FROM items; DELETE FROM spaces; DELETE FROM space_pages; DELETE FROM graph_links; DELETE FROM entity_aliases; DELETE FROM feedback; DELETE FROM name_choices; DELETE FROM person_aliases; DELETE FROM name_journal; DELETE FROM tasks; DELETE FROM watch_files; DELETE FROM oplog; DELETE FROM garbage; DELETE FROM meta WHERE key NOT IN ('sqlcipher','sqlite');")?;
        tx.commit()?;
        self.clean()?;
        self.reset_code = None;
        self.session = id();
        Ok(())
    }
    pub fn remove(&mut self, uid: &str) -> Result<()> {
        let tx = self.db.transaction()?;
        Self::delete_item(&tx, uid)?;
        tx.commit()?;
        self.clean()
    }
    pub(crate) fn delete_item(tx: &rusqlite::Transaction, uid: &str) -> Result<()> {
        tx.execute(
            "INSERT OR IGNORE INTO garbage SELECT hash FROM items WHERE id=?1 AND hash IS NOT NULL",
            [uid],
        )?;
        tx.execute("DELETE FROM items WHERE id=?1", [uid])?;
        tx.execute(
            "INSERT INTO oplog VALUES (?1,'delete',?2)",
            params![now(), uid],
        )?;
        Ok(())
    }
    pub(crate) fn clean(&self) -> Result<()> {
        // Only ciphertext lives here. Reconcile even if a process died before its SQL commit.
        let mut q = self
            .db
            .prepare("SELECT hash FROM items WHERE hash IS NOT NULL")?;
        let live = q
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<HashSet<_>>>()?;
        for entry in fs::read_dir(self.dir.join("blobs"))? {
            let f = entry?;
            let n = f.file_name();
            let n = n.to_string_lossy();
            if f.file_type()?.is_file()
                && !live.contains(n.as_ref())
                && ((n.len() == 64 && n.bytes().all(|c| c.is_ascii_hexdigit()))
                    || n.starts_with(".tmp"))
            {
                fs::remove_file(f.path())?;
            }
        }
        self.db.execute("DELETE FROM garbage", [])?;
        Ok(())
    }
    pub fn backup(&self, parent: &Path) -> Result<PathBuf> {
        let target = parent.join(format!("Ka-backup-{}", id()));
        let stage = tempfile::tempdir_in(parent)?;
        let tx = self.db.unchecked_transaction()?;
        self.db
            .query_row("SELECT count(*) FROM items", [], |r| r.get::<_, i64>(0))?;
        for n in ["coffre.json", "vault.db"] {
            fs::copy(self.dir.join(n), stage.path().join(n))?;
        }
        let blobs = stage.path().join("blobs");
        fs::create_dir(&blobs)?;
        let mut q = self
            .db
            .prepare("SELECT DISTINCT hash FROM items WHERE hash IS NOT NULL")?;
        for hash in q.query_map([], |r| r.get::<_, String>(0))? {
            let h = hash?;
            fs::copy(self.dir.join("blobs").join(&h), blobs.join(h))?;
        }
        drop(q);
        tx.commit()?;
        let check = Self::connect(stage.path(), self.key.clone(), false)?;
        let status: String = check
            .db
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        if status != "ok" {
            return Err("Sauvegarde invalide".into());
        }
        let mut q = check
            .db
            .prepare("SELECT id FROM items WHERE hash IS NOT NULL")?;
        for row in q.query_map([], |r| r.get::<_, String>(0))? {
            check.source(&row?)?;
        }
        drop(q);
        drop(check);
        fs::write(stage.path().join(".coffre-backup"), b"1\n")?;
        fs::rename(stage.path(), &target)?;
        Ok(target)
    }
}
/// Condition SQL sur la table `items i` : visible depuis l'Espace passé en `?n` (NULL = tout le coffre).
pub fn visible(n: u8) -> String {
    format!("((?{n} IS NULL AND (i.space_id IS NULL OR i.space_id NOT IN (SELECT id FROM sealed_spaces))) OR i.space_id IN (SELECT child FROM space_tree WHERE ancestor=?{n}))")
}
pub fn kind(name: &str) -> Option<&'static str> {
    match Path::new(name)
        .extension()?
        .to_str()?
        .to_lowercase()
        .as_str()
    {
        "txt" | "md" | "markdown" => Some("texte"),
        "csv" | "tsv" | "xlsx" | "xlsm" => Some("tableau"),
        "eml" => Some("courriel"),
        "docx" | "odt" => Some("document"),
        "pdf" => Some("pdf"),
        "jpg" | "jpeg" | "png" | "webp" | "bmp" | "tif" | "tiff" => Some("image"),
        "wav" | "m4a" | "mp3" | "flac" | "ogg" | "webm" | "aac" | "mp4" | "opus" => Some("audio"),
        _ => None,
    }
}
/// Taille visée d'un passage de texte, en octets : environ 250 jetons, ce que le reclassement,
/// la vérification (512 jetons pour la question et le passage) et un petit rédacteur lisent sans perte.
const PASSAGE_TARGET: usize = 1000;
/// Un paragraphe plus court que ceci est un titre, une ligne de liste ou une courte note : il est
/// regroupé avec ses voisins pour garder son contexte (« Budget 2026 » puis « Montant : 48 000 € »).
const SHORT_PARAGRAPH: usize = 200;
fn heading_like(paragraph: &str) -> bool {
    !paragraph.contains('\n') && paragraph.chars().count() <= 80 && !paragraph.trim_end().ends_with(['.', '!', '?', ';', ','])
}
/// Le point à `dot` termine une civilité ou une initiale (« M. Ricard », « Dr. », « J. Martin ») et non une phrase.
pub(crate) fn abbreviation_before(text: &str, dot: usize) -> bool {
    let word = text[..dot].rsplit(|c: char| !c.is_alphabetic()).next().unwrap_or("");
    // Un mot entier, précédé d'un espace : « H-55021-B. » ou « 3B. » finissent bien une phrase.
    let before = text[..dot - word.len()].chars().next_back();
    if word.is_empty() || before.is_some_and(|c| !c.is_whitespace() && !matches!(c, '(' | '«' | '"')) {
        return false;
    }
    let single_capital = word.chars().count() == 1 && word.chars().all(char::is_uppercase);
    single_capital || ["M", "Mme", "Mmes", "Mlle", "MM", "Dr", "Pr", "Me", "Mgr", "St", "Ste", "cf", "env", "av", "bd", "réf", "tél"].contains(&word)
}
/// Découpe un long paragraphe en morceaux de phrases entières, sans dépasser la taille visée sauf
/// pour une phrase isolée trop longue, coupée alors sur un espace.
fn sentence_pieces(paragraph: &str) -> Vec<&str> {
    let mut bounds = Vec::new();
    for (pos, ch) in paragraph.char_indices() {
        let end = pos + ch.len_utf8();
        if ch == '\n' || matches!(ch, '.' | '?' | '!' | '…') && paragraph[end..].chars().next().is_none_or(char::is_whitespace)
            && !(ch == '.' && abbreviation_before(paragraph, pos)) {
            bounds.push(end);
        }
    }
    bounds.push(paragraph.len());
    let mut pieces = Vec::new();
    let (mut begin, mut last) = (0, 0);
    for &b in &bounds {
        if b - begin > PASSAGE_TARGET && last > begin {
            pieces.push(&paragraph[begin..last]);
            begin = last;
        }
        while b - begin > PASSAGE_TARGET * 3 / 2 {
            let window = &paragraph[begin..begin + paragraph[begin..].char_indices().map(|(i, _)| i).take_while(|&i| i <= PASSAGE_TARGET).last().unwrap_or(0)];
            let cut = window.rfind(char::is_whitespace).filter(|&c| c > 0).unwrap_or(window.len().max(1));
            let cut = begin + cut;
            pieces.push(&paragraph[begin..cut]);
            begin = cut;
        }
        last = b;
    }
    pieces.push(&paragraph[begin..]);
    pieces.into_iter().map(str::trim).filter(|p| !p.is_empty()).collect()
}
pub fn plain_passages(text: &str) -> Vec<Passage> {
    let passage = |text: String| Passage { text: text.trim().to_owned(), page: 0, start: 0., end: 0., rects: Value::Null, uncertain: false };
    let mut paragraphs = Vec::new();
    let mut current = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            if !current.is_empty() { paragraphs.push(current.join("\n")); current.clear(); }
        } else {
            current.push(line.trim_end());
        }
    }
    if !current.is_empty() { paragraphs.push(current.join("\n")); }
    let mut result = Vec::new();
    let mut group: Vec<String> = Vec::new();
    let flush = |group: &mut Vec<String>, result: &mut Vec<Passage>| {
        if !group.is_empty() { result.push(passage(group.join("\n"))); group.clear(); }
    };
    for paragraph in paragraphs {
        if paragraph.len() < SHORT_PARAGRAPH {
            if group.iter().map(|p| p.len() + 1).sum::<usize>() + paragraph.len() > PASSAGE_TARGET {
                flush(&mut group, &mut result);
            }
            group.push(paragraph);
            continue;
        }
        // Un titre juste avant un long paragraphe l'accompagne.
        let heading = group.last().filter(|p| heading_like(p)).is_some().then(|| group.pop()).flatten();
        flush(&mut group, &mut result);
        for (i, piece) in sentence_pieces(&paragraph).into_iter().enumerate() {
            result.push(passage(match (&heading, i) {
                (Some(h), 0) => format!("{h}\n{piece}"),
                _ => piece.to_owned(),
            }));
        }
    }
    flush(&mut group, &mut result);
    result
}
pub fn normalize(text: &str) -> String {
    text.nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect::<String>()
        .to_lowercase()
}
pub fn stem(text: &str) -> String {
    let s = Stemmer::create(Algorithm::French);
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(|t| normalize(&s.stem(t)))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod passage_tests {
    use super::*;
    fn texts(text: &str) -> Vec<String> { plain_passages(text).into_iter().map(|p| p.text).collect() }
    #[test]
    fn short_lines_keep_their_heading() {
        let budget = "Budget du projet\n\nBudget 2025\n\nMontant validé : 41 500 euros\n\nBudget 2026\n\nMontant validé : 48 000 euros";
        assert_eq!(texts(budget), ["Budget du projet\nBudget 2025\nMontant validé : 41 500 euros\nBudget 2026\nMontant validé : 48 000 euros"]);
        assert_eq!(texts("Ancienmot."), ["Ancienmot."]);
        assert_eq!(texts("  Une ligne\nsuivie d'une autre  \n\n\n"), ["Une ligne\nsuivie d'une autre"]);
    }
    #[test]
    fn long_paragraphs_are_cut_between_sentences() {
        let sentence = "Le comité rappelle que les comptes rendus doivent être diffusés sous huit jours. ";
        let long = sentence.repeat(40);
        let parts = texts(&format!("Décisions\n\n{long}"));
        assert!(parts.len() > 2, "{parts:?}");
        assert!(parts[0].starts_with("Décisions\nLe comité"));
        for part in &parts {
            assert!(part.len() <= PASSAGE_TARGET + 20, "{}", part.len());
            assert!(part.ends_with("huit jours."), "{part}");
        }
        assert_eq!(parts.join(" ").matches("huit jours").count(), 40);
        // Sans ponctuation, la coupe se fait sur un espace et ne perd aucun mot.
        let words = "mot ".repeat(1000);
        let parts = texts(&words);
        assert!(parts.iter().all(|p| p.len() <= PASSAGE_TARGET * 3 / 2), "{:?}", parts.iter().map(|p| p.len()).collect::<Vec<_>>());
        assert_eq!(parts.join(" ").split_whitespace().count(), 1000);
        let unbroken = "x".repeat(4000);
        assert_eq!(texts(&unbroken).concat(), unbroken);
    }
    #[test]
    fn many_short_paragraphs_stay_under_the_target() {
        let list = (0..60).map(|i| format!("Article {i} — une clause assez courte numéro {i}.")).collect::<Vec<_>>().join("\n\n");
        let parts = texts(&list);
        assert!(parts.len() >= 3);
        assert!(parts.iter().all(|p| p.len() <= PASSAGE_TARGET));
        assert_eq!(parts.join("\n").lines().count(), 60);
    }
}
