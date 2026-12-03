// SPDX-License-Identifier: Apache-2.0
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit},
};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};
use zeroize::Zeroizing;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn decrypt(key: &[u8], data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < 40 {
        return Err("Fichier incomplet".into());
    }
    XChaCha20Poly1305::new_from_slice(key)
        .map_err(|_| "Clé incorrecte")?
        .decrypt(XNonce::from_slice(&data[..24]), &data[24..])
        .map_err(|_| "Mot de passe incorrect ou fichier endommagé".into())
}
fn export(source: &Path, dest: &Path, password: &str, recovery: bool) -> Result<()> {
    if dest.exists() {
        return Err("La destination doit être un nouveau dossier.".into());
    }
    let source = source.canonicalize()?;
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()?;
    if parent.starts_with(&source) {
        return Err("Choisis une destination hors du coffre.".into());
    }
    // Une sauvegarde fermée peut ne pas avoir de fichier de verrou : on n'en crée pas dans la source.
    let _lock = match fs::File::open(source.join(".lock")) {
        Ok(lock) => {
            fs2::FileExt::try_lock_shared(&lock)
                .map_err(|_| "Verrouille le coffre dans l’application avant l’export.")?;
            Some(lock)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let h: Value = serde_json::from_slice(&fs::read(source.join("coffre.json"))?)?;
    if h["version"] != 1 {
        return Err("Version d’enveloppe inconnue".into());
    }
    let (salt, wrapped) = if recovery {
        ("recovery_salt", "recovery")
    } else {
        ("salt", "wrapped")
    };
    let mut wrap = Zeroizing::new([0u8; 32]);
    let secret = Zeroizing::new(if recovery {
        password
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    } else {
        password.to_owned()
    });
    Argon2::new(
        Algorithm::Argon2id,
        Version::V0x13,
        Params::new(65536, 3, 1, Some(32)).map_err(|e| e.to_string())?,
    )
    .hash_password_into(
        secret.as_bytes(),
        &hex::decode(h[salt].as_str().ok_or("Sel absent")?)?,
        wrap.as_mut(),
    )
    .map_err(|e| e.to_string())?;
    let key = Zeroizing::new(decrypt(
        wrap.as_ref(),
        &hex::decode(h[wrapped].as_str().ok_or("Clé absente")?)?,
    )?);
    let db =
        Connection::open_with_flags(source.join("vault.db"), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.execute_batch(&format!(
        "PRAGMA key=\"x'{}'\"; PRAGMA query_only=ON; BEGIN;",
        hex::encode(&*key)
    ))?;
    let ver: u32 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if !(1..=6).contains(&ver) {
        return Err("Version du schéma inconnue".into());
    }
    let stage = tempfile::tempdir_in(&parent)?;
    let mut q = db.prepare("SELECT id,original,hash FROM items ORDER BY id")?;
    let mut rows = q.query([])?;
    let mut count = 0;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let name: String = row.get(1)?;
        let hash: Option<String> = row.get(2)?;
        if !id.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-') {
            return Err("Identifiant invalide".into());
        }
        let bytes = if let Some(hash) = hash {
            if hash.len() != 64 || !hash.bytes().all(|c| c.is_ascii_hexdigit()) {
                return Err("Empreinte invalide".into());
            }
            decrypt(&key, &fs::read(source.join("blobs").join(hash))?)?
        } else {
            let body: Option<String> = if ver >= 2 {
                db.query_row("SELECT body FROM notes WHERE item=?1", [&id], |r| r.get(0))
                    .optional()?
            } else {
                None
            };
            match body {
                Some(text) => text.into_bytes(),
                None => db
                    .prepare("SELECT text FROM chunks WHERE item=?1 ORDER BY ord")?
                    .query_map([&id], |r| r.get::<_, String>(0))?
                    .collect::<rusqlite::Result<Vec<_>>>()?
                    .join("\n\n")
                    .into_bytes(),
            }
        };
        let leaf = Path::new(&name)
            .file_name()
            .and_then(|x| x.to_str())
            .ok_or("Nom de fichier incorrect")?;
        fs::write(stage.path().join(format!("{id}-{leaf}")), bytes)?;
        if ver >= 3 {
            if let Some(body) = db
                .query_row("SELECT body FROM voice_edits WHERE item=?1", [&id], |r| {
                    r.get::<_, String>(0)
                })
                .optional()?
            {
                fs::write(stage.path().join(format!("{id}-transcription.txt")), body)?;
            }
        }
        count += 1;
    }
    fs::rename(stage.path(), dest)?;
    println!("{count} dépôts exportés dans {}", dest.display());
    Ok(())
}
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() < 2 || args.len() > 3 {
        eprintln!("Usage : ka-export <dossier-coffre> <nouveau-dossier-export> [--recovery]");
        std::process::exit(2);
    }
    let recovery = args.get(2).is_some_and(|x| x == "--recovery");
    if args.len() == 3 && !recovery {
        // Une option mal tapée ne doit pas faire demander le mot de passe au lieu de la phrase.
        eprintln!("Option inconnue : {}", args[2].to_string_lossy());
        std::process::exit(2);
    }
    let res = (|| {
        use std::io::IsTerminal;
        let password = if std::io::stdin().is_terminal() {
            Zeroizing::new(rpassword::prompt_password(if recovery {
                "Phrase de récupération : "
            } else {
                "Mot de passe : "
            })?)
        } else {
            let mut line = Zeroizing::new(String::new());
            std::io::stdin().read_line(&mut line)?;
            while line.ends_with(['\r', '\n']) {
                line.pop();
            }
            line
        };
        export(
            &PathBuf::from(&args[0]),
            &PathBuf::from(&args[1]),
            &password,
            recovery,
        )
    })();
    if let Err(err) = res {
        eprintln!("{err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    //! Fabrique un coffre selon FORMAT.md, sans l'application, puis l'exporte.
    use super::*;
    use rusqlite::params;

    fn wrap(secret: &str, salt: &[u8], key: &[u8; 32]) -> String {
        let mut k = [0u8; 32];
        Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::new(65536, 3, 1, Some(32)).unwrap())
            .hash_password_into(secret.as_bytes(), salt, &mut k)
            .unwrap();
        hex::encode(seal(&k, key))
    }
    fn seal(key: &[u8], data: &[u8]) -> Vec<u8> {
        let nonce = [7u8; 24];
        let sealed = XChaCha20Poly1305::new_from_slice(key).unwrap().encrypt(XNonce::from_slice(&nonce), data).unwrap();
        [nonce.as_slice(), &sealed].concat()
    }
    fn vault(dir: &Path) -> Result<()> {
        let key = [42u8; 32];
        fs::create_dir_all(dir.join("blobs"))?;
        let header = serde_json::json!({"version":1,"salt":hex::encode([1u8;16]),"wrapped":wrap("0042",&[1;16],&key),
            "recovery_salt":hex::encode([2u8;16]),"recovery":wrap("abandon ability able",&[2;16],&key)});
        fs::write(dir.join("coffre.json"), header.to_string())?;
        let db = Connection::open(dir.join("vault.db"))?;
        db.execute_batch(&format!("PRAGMA key=\"x'{}'\";", hex::encode(key)))?;
        db.execute_batch("CREATE TABLE items(id TEXT PRIMARY KEY, title TEXT, kind TEXT, original TEXT, hash TEXT, created INTEGER, status TEXT, error TEXT);
            CREATE TABLE chunks(id INTEGER PRIMARY KEY, item TEXT, ord INTEGER, text TEXT);
            CREATE TABLE notes(item TEXT PRIMARY KEY, body TEXT);
            CREATE TABLE voice_edits(item TEXT PRIMARY KEY, body TEXT);
            PRAGMA user_version=6;")?;
        let pdf = b"%PDF-1.7 contenu";
        let hash = "a".repeat(64);
        fs::write(dir.join("blobs").join(&hash), seal(&key, pdf))?;
        let add = |id: &str, original: &str, hash: Option<&str>| db.execute("INSERT INTO items VALUES(?1,'t','k',?2,?3,0,'ready','')", params![id, original, hash]);
        add("0001", "dossier/contrat.pdf", Some(&hash))?;
        add("0002", "note.md", None)?;
        db.execute("INSERT INTO notes VALUES('0002','Ma note')", [])?;
        add("0003", "vocal.webm", None)?;
        db.execute("INSERT INTO chunks(item,ord,text) VALUES('0003',0,'Bonjour'),('0003',1,'Karim')", [])?;
        db.execute("INSERT INTO voice_edits VALUES('0003','Bonjour Karim, corrigé')", [])?;
        Ok(())
    }

    #[test]
    fn exports_files_notes_and_corrected_transcripts() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let source = tmp.path().join("coffre");
        vault(&source)?;
        // Ni mot de passe faux, ni destination dans le coffre, ni dossier déjà existant.
        assert!(export(&source, &tmp.path().join("x"), "faux", false).is_err());
        assert!(export(&source, &source.join("export"), "0042", false).is_err());
        assert!(export(&source, &source, "0042", false).is_err());
        // Sans fichier de verrou (sauvegarde fermée), l'export fonctionne et n'en crée pas.
        let out = tmp.path().join("export");
        export(&source, &out, "0042", false)?;
        assert!(!source.join(".lock").exists());
        assert_eq!(fs::read(out.join("0001-contrat.pdf"))?, b"%PDF-1.7 contenu");
        assert_eq!(fs::read_to_string(out.join("0002-note.md"))?, "Ma note");
        assert_eq!(fs::read_to_string(out.join("0003-vocal.webm"))?, "Bonjour\n\nKarim");
        assert_eq!(fs::read_to_string(out.join("0003-transcription.txt"))?, "Bonjour Karim, corrigé");
        assert_eq!(fs::read_dir(&out)?.count(), 4);
        // La phrase de récupération accepte majuscules et espaces en trop.
        let again = tmp.path().join("export-phrase");
        export(&source, &again, "  Abandon   ABILITY able ", true)?;
        assert_eq!(fs::read_dir(&again)?.count(), 4);
        Ok(())
    }

    #[test]
    fn an_open_vault_is_not_exported() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let source = tmp.path().join("coffre");
        vault(&source)?;
        let lock = fs::File::create(source.join(".lock"))?;
        fs2::FileExt::lock_exclusive(&lock)?;
        let refused = export(&source, &tmp.path().join("export"), "0042", false).unwrap_err().to_string();
        assert!(refused.contains("Verrouille"), "{refused}");
        assert!(!tmp.path().join("export").exists());
        Ok(())
    }
}
