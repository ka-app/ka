use crate::vault::{Result, now};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::{Signature, VerifyingKey};
use rusqlite::Connection;
use serde_json::{Value, json};
use std::{fs, io::Write, path::Path};
use tauri_plugin_updater::UpdaterExt;

const DAY: i64 = 86400;
const KEY: Option<&str> = option_env!("COFFRE_LICENSE_PUBKEY");
fn verify(key: &str, token: &str) -> Result<Value> {
    let (body, sig) = token
        .trim()
        .split_once('.')
        .ok_or("Format de licence incorrect")?;
    let payload = URL_SAFE_NO_PAD.decode(body)?;
    let bytes: [u8; 32] = URL_SAFE_NO_PAD
        .decode(key)?
        .try_into()
        .map_err(|_| "Clé publique invalide")?;
    VerifyingKey::from_bytes(&bytes)?.verify_strict(
        &payload,
        &Signature::from_slice(&URL_SAFE_NO_PAD.decode(sig)?)?,
    )?;
    let claims: Value = serde_json::from_slice(&payload)?;
    if claims["product"] != "coffre-desktop"
        || claims["version"] != 1
        || claims["transaction"].as_str().unwrap_or("").is_empty()
        || claims["issued"].as_i64().is_none_or(|i| i > now() + 300)
        || claims["updatesUntil"].as_i64().is_none()
    {
        return Err("Licence incompatible.".into());
    }
    Ok(claims)
}
fn ledger(base: &Path) -> Result<Connection> {
    let db = Connection::open(base.join("licence.sqlite"))?;
    db.busy_timeout(std::time::Duration::from_secs(5))?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS installation(id INTEGER PRIMARY KEY CHECK(id=1),started INTEGER NOT NULL,latest INTEGER NOT NULL,license TEXT);")?;
    db.execute(
        "INSERT OR IGNORE INTO installation VALUES(1,?1,?1,NULL)",
        [now()],
    )?;
    Ok(db)
}
pub fn state(base: &Path) -> Result<Value> {
    let Some(key) = KEY else {
        return Ok(json!({"mode":"preview","active":true}));
    };
    let db = ledger(base)?;
    let (start, last, token): (i64, i64, Option<String>) = db.query_row(
        "SELECT started,latest,license FROM installation WHERE id=1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    if let Some(claims) = token.and_then(|s| verify(key, &s).ok()) {
        return Ok(json!({"mode":"licensed","active":true,"updatesUntil":claims["updatesUntil"]}));
    }
    let t = now();
    if t > last {
        db.execute("UPDATE installation SET latest=max(latest,?1)", [t])?;
    }
    let remaining = (start + 14 * DAY - last.max(t)).max(0);
    let active = remaining > 0 && t + 300 >= last;
    Ok(
        json!({"mode":if active{"trial"}else{"expired"},"active":active,"days":(remaining+DAY-1)/DAY}),
    )
}
pub fn activate(base: &Path, token: &str) -> Result<Value> {
    if token.len() > 16384 {
        return Err("Licence trop longue.".into());
    }
    verify(
        KEY.ok_or("Cette version de développement ne demande pas de licence.")?,
        token,
    )?;
    ledger(base)?.execute(
        "UPDATE installation SET license=?1 WHERE id=1",
        [token.trim()],
    )?;
    state(base)
}
pub fn update(app: &tauri::AppHandle, base: &Path, op: &str) -> Result<Value> {
    let end =
        option_env!("COFFRE_UPDATE_URL").ok_or("Le canal de distribution n’est pas configuré.")?;
    let key = option_env!("COFFRE_UPDATE_PUBKEY").ok_or("Clé de mise à jour absente.")?;
    let ent = state(base)?;
    // Une préversion (bêta, sans clé de licence) suit le canal sans condition de licence.
    let preview = ent["mode"] == "preview";
    if ent["mode"] != "licensed" && !preview {
        return Err(
            "Une licence activée est nécessaire pour les mises à jour commerciales.".into(),
        );
    }
    let url = tauri::Url::parse(end)?;
    if url.scheme() != "https" {
        return Err("Le canal doit utiliser HTTPS.".into());
    }
    fs::create_dir_all(base.join("modeles"))?;
    writeln!(
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(base.join("modeles/reseau.log"))?,
        "{} vérification des mises à jour {}",
        now(),
        url.host_str().unwrap_or("")
    )?;
    let mut builder = app.updater_builder().pubkey(key);
    if url.host_str() == Some("127.0.0.1") {
        if let Some(pem) = option_env!("COFFRE_LOCAL_UPDATE_CA") {
            let cert = reqwest::Certificate::from_pem(pem.as_bytes())?;
            builder = builder.configure_client(move |client| {
                client.no_proxy().add_root_certificate(cert.clone())
            });
        }
    }
    let updater = builder.endpoints(vec![url])?.build()?;
    tauri::async_runtime::block_on(async {
        let Some(release) = updater.check().await? else {
            return Ok(json!({"available":false}));
        };
        let published = release
            .date
            .ok_or("Date de publication absente.")?
            .unix_timestamp();
        if !preview && published > ent["updatesUntil"].as_i64().unwrap_or(0) {
            return Err(
                "Cette version est postérieure à la période de mises à jour de ta licence.".into(),
            );
        }
        if op == "update_verify" {
            release.download(|_, _| {}, || {}).await?;
        }
        if op == "update_install" {
            release.download_and_install(|_, _| {}, || {}).await?;
        }
        Ok(json!({"available":true,"version":release.version}))
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    #[test]
    fn authenticates_exact_license_payload() {
        let sk = SigningKey::from_bytes(&[11; 32]);
        let key = URL_SAFE_NO_PAD.encode(sk.verifying_key().as_bytes());
        let raw=br#"{"product":"coffre-desktop","version":1,"transaction":"txn_test","issued":1,"updatesUntil":2}"#;
        let sig = URL_SAFE_NO_PAD.encode(sk.sign(raw).to_bytes());
        assert!(verify(&key, &format!("{}.{sig}", URL_SAFE_NO_PAD.encode(raw))).is_ok());
        assert!(verify(&key, &format!("{}.{sig}", URL_SAFE_NO_PAD.encode(b"{}"))).is_err());
    }
}
