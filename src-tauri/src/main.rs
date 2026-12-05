#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod assist;
mod basics;
mod calc;
mod commercial;
mod engine;
mod evidence;
mod feedback;
mod entities;
mod graph;
mod hardware;
mod history;
mod ingest;
mod names;
mod people;
mod retrieval;
mod spaces;
mod tasks;
mod vault;
mod visual;
mod voice;
use engine::{Engine, decoded, encoded};
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use vault::{Passage, Result, Vault, now};

/// Identifiant technique de Ka : dossier des données, trousseau. Doit rester celui de `tauri.conf.json`.
pub const APP_ID: &str = "io.github.ka-app.desktop";
/// L'identifiant du temps de « Coffre » : ses modèles déjà téléchargés restent proposés à la réutilisation,
/// et un coffre mémorisé dans le trousseau sous ce nom s'ouvre encore.
pub const LEGACY_ID: &str = "fr.coffre.desktop";
struct AppState {
    vault: Mutex<Option<Vault>>,
    download: Mutex<()>,
    base: PathBuf,
    engine: Engine,
}
fn arg<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v[key]
        .as_str()
        .ok_or_else(|| format!("Champ manquant : {key}").into())
}
fn path_arg(v: &Value, key: &str) -> Result<PathBuf> {
    Ok(PathBuf::from(arg(v, key)?))
}
fn selected(s: &AppState) -> PathBuf {
    fs::read_to_string(s.base.join("selection"))
        .ok()
        .map(PathBuf::from)
        .unwrap_or_else(|| default_vault(&s.base))
}
/// Dossier du coffre quand aucun n'a été choisi. Les installations d'avant le renommage
/// gardent « Mon coffre » ; les nouvelles utilisent « Ka vault ».
fn default_vault(base: &Path) -> PathBuf {
    let old = base.join("Mon coffre");
    if old.exists() { old } else { base.join("Ka vault") }
}
/// Vrai si `dest`, qui peut ne pas exister encore, tombe dans le dossier `dir`.
/// Les deux chemins sont résolus sur le disque : un lien, une casse différente ou la forme `\\?\C:\`
/// de Windows ne suffisent pas à écrire en clair dans le coffre. Dans le doute, la réponse est oui.
fn inside(dest: &Path, dir: &Path) -> Result<bool> {
    let dir = dir.canonicalize()?;
    let mut probe = dest.to_path_buf();
    let mut rest = Vec::new();
    loop {
        if let Ok(real) = probe.canonicalize() {
            let full = rest.iter().rev().fold(real, |p: PathBuf, c| p.join(c));
            return Ok(full.starts_with(&dir));
        }
        // `..` ou une racine introuvable : on ne peut pas savoir où le chemin mène.
        let Some(name) = probe.file_name() else { return Ok(true) };
        rest.push(name.to_owned());
        if !probe.pop() || probe.as_os_str().is_empty() {
            return Ok(true);
        }
    }
}
/// Longueur minimale d'un nouveau mot de passe. Argon2id coûte environ 0,2 s par essai et par cœur :
/// un code à 4 chiffres tombe en quelques minutes à partir d'une copie de `coffre.json`.
/// Les coffres plus anciens à mot de passe court s'ouvrent toujours ; le trousseau évite de le retaper.
const MIN_PASSWORD: usize = 10;
fn strong(password: &str) -> Result<()> {
    let chars: Vec<char> = password.chars().collect();
    if chars.len() < MIN_PASSWORD {
        return Err(format!("Choisis un mot de passe d’au moins {MIN_PASSWORD} caractères. Une courte phrase marche bien.").into());
    }
    if chars.iter().all(|c| *c == chars[0]) {
        return Err("Ce mot de passe répète un seul caractère. Choisis-en un autre.".into());
    }
    Ok(())
}
/// Premier lancement sous le nom Ka : le coffre ouvert en dernier sous « Coffre » reste là où il est,
/// et Ka le propose au lieu d'un coffre vide. `base` est le dossier des données de Ka.
fn adopt_legacy(base: &Path) {
    let Some(old) = base.parent().map(|p| p.join(LEGACY_ID)) else { return };
    if base.join("selection").exists() || !old.is_dir() {
        return;
    }
    let previous = fs::read_to_string(old.join("selection"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| old.join("Mon coffre"));
    if previous.join("coffre.json").is_file() {
        let _ = fs::write(base.join("selection"), previous.to_string_lossy().as_bytes());
    }
}
fn opened(v: &Vault) -> Value {
    json!({"path":v.dir,"session":v.session,"items":v.list_in(None).unwrap_or(json!([]))})
}

fn device(v: &Vault) -> Result<String> {
    Ok(v.db.query_row("SELECT value FROM meta WHERE key='device'", [], |r| r.get(0)).optional()?.unwrap_or_else(|| "auto".into()))
}
/// Le moteur de dictée attendu par le composant Python.
fn speech() -> Value {
    json!({"model":"parakeet"})
}
fn restore_copy(dir: &Path, parent: &Path, pass: &str, recovery: bool) -> Result<Vault> {
    if parent.canonicalize()?.starts_with(dir.canonicalize()?) {
        return Err("Choisis un dossier en dehors de la sauvegarde.".into());
    }
    // A closed backup may omit the lock file. Never create one in the source.
    let _lock=match fs::File::open(dir.join(".lock")) {
        Ok(file)=>{fs2::FileExt::try_lock_shared(&file).map_err(|_|"Cette sauvegarde est ouverte.")?;Some(file)}
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>None,
        Err(e)=>return Err(e.into()),
    };
    let stage=tempfile::tempdir_in(parent)?;
    for name in ["coffre.json","vault.db","vault.db-journal","vault.db-wal"] {
        let file=dir.join(name);
        if name=="coffre.json" || name=="vault.db" || file.try_exists()? {fs::copy(file,stage.path().join(name))?;}
    }
    fs::create_dir(stage.path().join("blobs"))?;
    for file in fs::read_dir(dir.join("blobs"))? {
        let file=file?;
        if !file.file_type()?.is_file(){return Err("Entrée de sauvegarde inattendue.".into());}
        fs::copy(file.path(),stage.path().join("blobs").join(file.file_name()))?;
    }
    let checked=Vault::open(stage.path(),pass,recovery)?;
    if checked.db.query_row("PRAGMA integrity_check",[],|r|r.get::<_,String>(0))? != "ok" {return Err("Sauvegarde invalide.".into());}
    for item in checked.list()?.as_array().unwrap(){checked.source(arg(item,"id")?)?;}
    drop(checked);
    let target=parent.join(format!("Ka-restauré-{}",vault::id()));
    fs::rename(stage.path(),&target)?;
    Vault::open(&target,pass,recovery)
}
fn run(s: &AppState, app: &AppHandle, op: &str, a: Value) -> Result<Value> {
    if std::env::var_os("COFFRE_OFFLINE").is_some()
        && matches!(
            op,
            "update_check" | "update_verify" | "update_install" | "install" | "install_all"
        )
    {
        return Err("Mode hors ligne actif.".into());
    }
    let e = &s.engine;
    if matches!(
        op,
        "note"
            | "ask"
            | "assist"
            | "visual"
            | "draft_save"
            | "notebook"
            | "note_edit"
            | "record"
            | "import"
            | "watch_scan"
            | "document_tag"
            | "fact_review"
            | "voice_edit"
            | "name_decide"
            | "name_undo"
            | "people_rename"
            | "task_save"
            | "task_delete"
            | "people_undo"
            | "people_separate"
            | "people_distinct"
            | "retry"
            | "retry_failed"
            | "space_create"
            | "space_isolate"
            | "space_rename"
            | "space_color"
            | "space_icon"
            | "space_delete"
            | "dictate"
            | "page_notes"
            | "page_summarize"
            | "link_review"
            | "entity_suggest_decide"
            | "paste_image"
            | "move"
    ) && commercial::state(&s.base)?["active"] != true
    {
        if op == "watch_scan" {
            return Ok(Value::Null);
        }
        return Err("Essai terminé. Tes documents restent lisibles et exportables. Active ta licence dans Réglages.".into());
    }
    match op {
        "license_status" => {
            let mut info = commercial::state(&s.base)?;
            info["testPurchase"] = json!(option_env!("COFFRE_TEST_LICENSE").is_some());
            return Ok(info);
        }
        "test_purchase" => {
            return commercial::activate(
                &s.base,
                option_env!("COFFRE_TEST_LICENSE").ok_or("Achat de test indisponible.")?,
            );
        }
        "license_activate" => return commercial::activate(&s.base, arg(&a, "token")?),
        "update_check" | "update_verify" | "update_install" => {
            return commercial::update(app, &s.base, op);
        }
        "inspect" => {
            let p = a["path"]
                .as_str()
                .map(PathBuf::from)
                .unwrap_or_else(|| selected(s));
            let remembered = Vault::credential_id(&p)
                .is_ok_and(|id| s.base.join("trousseau").join(id).is_file());
            return Ok(
                json!({"exists":p.join("coffre.json").is_file(),"path":p,"remembered":remembered}),
            );
        }
        "packs" => return Ok(e.packs()),
        // Langue de l'interface : celle des réponses, résumés et visuels rédigés par l'IA.
        "locale_set" => {
            e.set_language(arg(&a, "locale")?);
            return Ok(Value::Null);
        }
        "speak" => {
            let text = arg(&a, "text")?;
            let voice = a["voice"].as_str().unwrap_or("ff_siwis");
            let lang = a["lang"].as_str().unwrap_or("fr");
            let speed = a["speed"].as_f64().unwrap_or(1.0) as f32;
            return e.speak(text, voice, lang, speed);
        }
        "window_theme" => {
            if let Some(w) = app.get_webview_window("main") {
                let light = a["theme"].as_str() == Some("light");
                let glass = a["glass"].as_str().unwrap_or("off");
                let border = a["border"].as_str().and_then(parse_hex_rgb);
                style_window(&w, light, glass, border);
            }
            return Ok(Value::Null);
        }
        "machine" => return Ok(hardware::describe(&s.base, &e.resources, |k| e.installed(k))),
        "profile_set" => {
            hardware::save(&s.base, arg(&a, "tier")?, a["updates"] == true)?;
            return Ok(hardware::describe(&s.base, &e.resources, |k| e.installed(k)));
        }
        "updates_set" => {
            hardware::set_updates(&s.base, a["on"] == true)?;
            return Ok(json!(hardware::updates_opt_in(&s.base)));
        }
        "models_context" => {
            let found = app.path().local_data_dir().ok()
                .map(|d| d.join(LEGACY_ID).join("modeles"))
                .filter(|d| *d != e.models)
                .and_then(|d| e.reusable(&d).map(|count| json!({"path":d,"count":count})));
            return Ok(json!({"offline":std::env::var_os("COFFRE_OFFLINE").is_some(),"reusable":found}));
        }
        "import_models" => {
            let _guard = s
                .download
                .try_lock()
                .map_err(|_| "Une installation est déjà en cours.")?;
            e.import_local(&path_arg(&a, "path")?)?;
            return Ok(e.packs());
        }
        "network_log" => {
            return Ok(json!(
                fs::read_to_string(e.models.join("reseau.log")).unwrap_or_default()
            ));
        }
        "install" | "install_all" => {
            let _download = s
                .download
                .try_lock()
                .map_err(|_| "Un téléchargement est déjà en cours.")?;
            let keys: Vec<&str> = if op == "install_all" {
                // Profil de la machine (choisi au premier lancement ou recommandé) : le modèle de rédaction suit la mémoire disponible.
                hardware::current(&s.base, &e.resources).0.packs
                .into_iter()
                .filter(|k| !e.installed(k))
                .collect()
            } else {
                vec![arg(&a, "key")?]
            };
            for (i, key) in keys.iter().enumerate() {
                let _ = app.emit(
                    "pack-step",
                    json!({"key":key,"step":i+1,"count":keys.len()}),
                );
                e.install(key, app)
                    .map_err(|err| format!("Installation de {key} interrompue. {err}"))?;
            }
            return Ok(e.packs());
        }
        "quit" => {
            e.stop();
            app.exit(0);
            return Ok(Value::Null);
        }
        _ => {}
    }
    let mut state = s.vault.lock().map_err(|_| "Ka indisponible")?;
    if matches!(op, "create" | "unlock" | "restore" | "keychain") {
        // Une interface rechargée (F5, plantage du moteur web) a perdu sa session sans verrouiller :
        // ouvrir redemande le secret, donc on ferme d'abord le coffre resté ouvert au lieu de bloquer.
        if state.take().is_some() {
            e.stop();
        }
        let dir = path_arg(&a, "path")?;
        let pass = a["password"].as_str().unwrap_or("");
        let recovery = a["recovery"] == true;
        let (v, phrase) = match op {
            "keychain" => (Vault::from_keychain(&dir)?, None),
            "create" => {
                strong(pass)?;
                let (v, p) = Vault::create(&dir, pass)?;
                (v, Some(p))
            }
            "restore" => {
                let parent = path_arg(&a, "target")?;
                (restore_copy(&dir, &parent, pass, recovery)?, None)
            }
            _ => (Vault::open(&dir, pass, recovery)?, None),
        };
        let mut out = opened(&v);
        out["phrase"] = json!(phrase);
        fs::write(s.base.join("selection"), v.dir.to_string_lossy().as_bytes())?;
        *state = Some(v);
        return Ok(out);
    }
    let v = state.as_mut().ok_or("Le coffre est verrouillé.")?;
    if a["session"] != v.session {
        return Err("Cette session est fermée.".into());
    }
    if op == "work" {
        let app = app.clone();
        return ingest::work(&s.vault, state, e, move |id, session| {
            let _ = app.emit("voice-analysis", json!({"id":id,"session":session}));
        });
    }
    if op == "warm" {
        let model = spaces::writer(v)?;
        e.prefer_cpu(device(v)? == "cpu");
        e.warm(&model, || drop(state))?;
        return Ok(Value::Null);
    }
    let scope = a["space"].as_str();
    if matches!(op, "ask" | "assist" | "visual" | "page_summarize") {
        e.prefer_cpu(device(v)? == "cpu");
    }
    Ok(match op {
        "device_get" => {
            let mut status = e.device_status();
            status["choice"] = json!(device(v)?);
            status
        }
        "device_set" => {
            let choice = arg(&a, "choice")?;
            if !["auto", "cpu"].contains(&choice) {
                return Err("Choix inconnu".into());
            }
            v.db.execute("INSERT OR REPLACE INTO meta VALUES ('device',?1)", [choice])?;
            e.prefer_cpu(choice == "cpu");
            json!(choice)
        }
        "reset_challenge" => {
            let nonce = vault::id();
            let challenge = format!(
                "EFFACER TOUT MON COFFRE {}",
                nonce[nonce.len() - 8..].to_uppercase()
            );
            v.reset_code = Some(challenge.clone());
            json!(challenge)
        }
        "reset_confirm" => {
            v.reset_contents(arg(&a, "confirmation")?)?;
            opened(v)
        }
        "voice_edit" => voice::edit(
            v,
            arg(&a, "id")?,
            arg(&a, "base")?,
            arg(&a, "text")?,
            a.get("tag")
                .map(|tag| -> Result<(&str, &str)> { Ok((arg(tag, "name")?, arg(tag, "label")?)) })
                .transpose()?,
        )?,
        "name_suggestions" => names::list(v, arg(&a, "id")?)?,
        "name_decide" => match a["ids"].as_array() {
            Some(ids) => {
                let ids: Vec<String> = ids.iter().filter_map(|i| i.as_str().map(str::to_owned)).collect();
                names::decide_many(v, &ids, arg(&a, "heard")?, arg(&a, "canonical")?, a["accept"] == true)?;
                Value::Null
            }
            None => names::decide(v, arg(&a, "id")?, arg(&a, "heard")?, arg(&a, "canonical")?, a["accept"] == true)?,
        },
        "name_undo" => names::undo(v, arg(&a, "id")?, arg(&a, "heard")?)?,
        "people" => people::overview(v, scope)?,
        "tasks" => tasks::list(v, scope)?,
        "task_save" => tasks::save(v, scope, &a)?,
        "task_delete" => {
            tasks::delete(v, scope, arg(&a, "id")?)?;
            Value::Null
        }
        "people_preview" => people::preview(v, scope, arg(&a, "old")?, arg(&a, "new")?, arg(&a, "kind")?)?,
        "people_rename" => people::rename(v, scope, arg(&a, "old")?, arg(&a, "new")?, arg(&a, "kind")?, a["text"] == true)?,
        "people_undo" => {
            people::undo(v, scope, a["entry"].as_i64().ok_or("Changement inconnu.")?)?;
            Value::Null
        }
        "people_separate" => {
            people::separate(v, scope, arg(&a, "alias")?)?;
            Value::Null
        }
        "people_distinct" => {
            people::distinct(v, scope, arg(&a, "a")?, arg(&a, "b")?)?;
            Value::Null
        }
        "document_tag" => voice::annotate(v, arg(&a, "id")?, arg(&a, "name")?, arg(&a, "label")?)?,
        "voice_rename" => voice::rename(v, arg(&a, "id")?, arg(&a, "title")?)?,
        "spaces" => spaces::list(v)?,
        "rail" => spaces::rail(v)?,
        "facts" => evidence::list(v, scope)?,
        "fact_review" => evidence::review(v, &a)?,
        "space_create" => spaces::create(v, arg(&a, "name")?, scope, a["isolated"] == true)?,
        "space_isolate" => spaces::isolate(v, arg(&a, "id")?, a["isolated"] == true, a["confirm"] == true)?,
        "space_rename" => spaces::rename(v, arg(&a, "id")?, arg(&a, "name")?)?,
        "space_color" => spaces::set_color(v, arg(&a, "id")?, arg(&a, "color")?)?,
        "space_icon" => spaces::set_icon(v, arg(&a, "id")?, arg(&a, "icon")?)?,
        "space_contents" => spaces::contents(v, arg(&a, "id")?)?,
        "space_delete" => spaces::delete(v, arg(&a, "id")?, a["keep"] == true)?,
        // Une question dictée est transcrite sans être gardée dans le coffre.
        "dictate" => {
            if !e.installed("parakeet") {
                return Err("Installe un modèle de dictée dans Modèles locaux.".into());
            }
            let bytes = decoded(arg(&a, "data")?)?;
            let mut output = e.worker(json!({"op":"extract","kind":"audio","name":"question.webm","data":encoded(&bytes),"speech":speech()}))?;
            if a["details"] == true {
                return Ok(if output.is_array() {json!({"passages":output})} else {output});
            }
            if output.is_object() {
                output = output["passages"].take();
            }
            let heard: Vec<Passage> = serde_json::from_value(output)?;
            json!(heard.iter().map(|p| p.text.trim()).collect::<Vec<_>>().join(" ").trim())
        }
        "page" => spaces::page(v, scope)?,
        "page_notes" => spaces::save_notes(v, scope, arg(&a, "notes")?, arg(&a, "base")?)?,
        "page_summarize" => spaces::summarize(v, e, scope)?,
        "link_review" => graph::review_link(v, scope, &a)?,
        "graph_link_named" => graph::add_named_link(v, scope, &a)?,
        "graph_bulk_link" => graph::bulk_link(v, scope, &a)?,
        "graph_hide_node" => graph::hide_node(v, scope, arg(&a, "id")?)?,
        "team_create" => graph::create_team(v, scope, &a)?,
        "voice_structure" => {
            let id = arg(&a, "id")?;
            let writer = spaces::writer(v)?;
            if !e.installed(&writer) {
                return Err("Installe un modèle de rédaction dans Modèles locaux.".into());
            }
            let kind: String = v.db.query_row("SELECT kind FROM items WHERE id=?1", [id], |r| r.get(0))?;
            let text = if kind == "audio" {
                voice::transcript(&v.db, id)?
            } else {
                let mut q = v.db.prepare("SELECT text FROM chunks WHERE item=?1 ORDER BY ord")?;
                let parts: Vec<String> = q.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
                parts.join("\n\n")
            };
            if text.trim().is_empty() {
                return Err("Aucun texte à structurer.".into());
            }
            e.structure_transcript(&text, &writer)?
        }
        "entity_page" => entities::page(v, scope, arg(&a, "id")?)?,
        "entity_suggestions" => entities::suggestions(v, scope, a["limit"].as_u64().unwrap_or(60).min(200) as usize)?,
        "entity_suggest_decide" => entities::decide(v, scope, &a)?,
        "entity_path" => entities::path(v, scope, arg(&a, "from")?, arg(&a, "to")?)?,
        "move" => spaces::move_item(v, arg(&a, "id")?, scope, a["confirm"] == true)?,
        "note_edit" => spaces::edit(v, &a)?,
        "notebook" => spaces::notebook(v, &a, scope)?,
        "writer_get" => json!(spaces::writer(v)?),
        "writer_set" => {
            let model = arg(&a, "model")?;
            if !["gemma", "writer", "writer_large"].contains(&model) {
                return Err("Profil inconnu".into());
            }
            v.db.execute(
                "INSERT OR REPLACE INTO meta VALUES ('writer_profile',?1)",
                [model],
            )?;
            json!(model)
        }
        "graph" => graph::scoped(v, scope)?,
        "change_password" => {
            let old_id = Vault::credential_id(&v.dir)?;
            let old_marker = s.base.join("trousseau").join(&old_id);
            strong(arg(&a, "next")?)?;
            v.change_password(arg(&a, "current")?, arg(&a, "next")?)?;
            let mut message = "Mot de passe modifié.".to_string();
            if old_marker.is_file() {
                let moved = (|| -> Result<()> {
                    v.remember()?;
                    fs::rename(
                        &old_marker,
                        s.base.join("trousseau").join(Vault::credential_id(&v.dir)?),
                    )?;
                    Ok(())
                })();
                let _ = keyring::Entry::new(APP_ID, &old_id)
                    .and_then(|entry| entry.delete_credential());
                if moved.is_err() {
                    message.push_str(" Réactive le trousseau dans les réglages.");
                }
            }
            json!(message)
        }
        "remember" => {
            let marker = s.base.join("trousseau").join(Vault::credential_id(&v.dir)?);
            if a["enabled"] == true {
                fs::create_dir_all(marker.parent().unwrap())?;
                v.remember()?;
                fs::write(marker, b"")?;
            } else {
                v.forget()?;
                if marker.is_file() {
                    fs::remove_file(marker)?;
                }
            }
            json!(a["enabled"] == true)
        }
        "lock" => {
            e.stop();
            state.take();
            Value::Null
        }
        "list" => v.list_in(scope)?,
        "paste_image" => {
            let bytes = decoded(arg(&a, "data")?)?;
            let extension = arg(&a, "extension")?;
            if !["png", "jpg", "webp", "bmp"].contains(&extension) {
                return Err("Format d’image non pris en charge.".into());
            }
            let title: String = v.db.query_row("SELECT strftime('Image collée du %d-%m-%Y à %Hh%M','now','localtime')", [], |r| r.get(0))?;
            let (id, added) = v.import_in(&format!("{title}.{extension}"), &bytes, now(), scope)?;
            json!({"id":id,"added":added})
        }
        "note" => json!(v.note_in(arg(&a, "text")?, scope)?),
        "import" => ingest::import_paths(
            v,
            a["paths"].as_array().ok_or("Chemins manquants")?,
            false,
            scope,
        )?,
        "record" => {
            let bytes = decoded(arg(&a, "data")?)?;
            let started = a["started"]
                .as_i64()
                .filter(|n| *n > 0 && *n <= now())
                .unwrap_or_else(now);
            let title: String = v.db.query_row(
                "SELECT strftime('Vocal du %d-%m-%Y à %Hh%M',?1,'unixepoch','localtime')",
                [started],
                |r| r.get(0),
            )?;
            let transcript: Option<Vec<Passage>> = a["transcript"].get("passages").cloned()
                .map(serde_json::from_value).transpose()?;
            let (id, added) = v.import_in(&format!("{title}.webm"), &bytes, started, scope)?;
            if added {
                if let Some(passages) = transcript {
                    v.finish(&id, &passages)?;
                    if let Some(warning) = a["transcript"]["warning"].as_str() {v.warn(&id,warning)?;}
                }
            }
            json!(id)
        }
        "document" => v.document(arg(&a, "id")?)?,
        "ask" => {
            let asked = arg(&a, "question")?;
            let understood = retrieval::resolve_follow_up(e, &spaces::writer(v)?, asked, &a["previous"]);
            let mut result = retrieval::ask_streaming(v, e, understood.as_deref().unwrap_or(asked), a["excludeItem"].as_str(), scope, |hits| {
                if let Some(request) = a["request"].as_str() {
                    let _ = app.emit_to("main", "question-sources", json!({"request":request,"hits":hits}));
                }
            }, &mut |text| {
                if let Some(request) = a["request"].as_str() {
                    let _ = app.emit_to("main", "question-draft", json!({"request":request,"text":text}));
                }
            })?;
            if let Some(understood) = understood {
                result["understood"] = json!(understood);
            }
            result
        }
        "assist" => assist::assist(v, e, arg(&a, "kind")?, arg(&a, "request")?, scope, |part, parts| {
            if let Some(request) = a["id"].as_str() {
                let _ = app.emit_to("main", "assist-progress", json!({"id":request,"part":part,"parts":parts}));
            }
        })?,
        "visual" => visual::visual(v, e, arg(&a, "kind")?, arg(&a, "request")?, scope)?,
        "draft_save" => json!(assist::save_draft(v, arg(&a, "text")?, scope)?),
        "feedback_save" => feedback::save(v, &a, &spaces::writer(v)?, scope)?,
        "feedback_summary" => feedback::summary(v)?,
        "feedback_export" => feedback::export(v, &path_arg(&a, "target")?)?,
        "feedback_clear" => {
            feedback::clear(v)?;
            Value::Null
        }
        "delete" => {
            v.remove(arg(&a, "id")?)?;
            Value::Null
        }
        "export" => {
            let (_, _, bytes) = v.source(arg(&a, "id")?)?;
            let dest = path_arg(&a, "target")?;
            if inside(&dest, &v.dir)? {
                return Err("Choisis un emplacement hors du coffre pour l’export en clair.".into());
            }
            fs::write(dest, bytes)?;
            Value::Null
        }
        "export_all" => {
            let parent = path_arg(&a, "target")?;
            if inside(&parent, &v.dir)? {
                return Err("Choisis un dossier hors du coffre.".into());
            }
            let target = parent.join(format!("Ka-export-{}", vault::id()));
            let stage = tempfile::tempdir_in(&parent)?;
            for item in v.list()?.as_array().into_iter().flatten() {
                let uid = arg(item, "id")?;
                let (_, name, data) = v.source(uid)?;
                let name = Path::new(&name)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("note.md");
                fs::write(stage.path().join(format!("{uid}-{name}")), data)?;
                if let Some(body) =
                    v.db.query_row("SELECT body FROM voice_edits WHERE item=?1", [uid], |r| {
                        r.get::<_, String>(0)
                    })
                    .optional()?
                {
                    fs::write(stage.path().join(format!("{uid}-transcription.txt")), body)?;
                }
            }
            fs::rename(stage.path(), &target)?;
            json!(target)
        }
        "backup" => {
            let parent = path_arg(&a, "target")?;
            // Une sauvegarde rangée dans le coffre disparaît avec lui.
            if inside(&parent, &v.dir)? {
                return Err("Choisis un dossier hors du coffre pour la sauvegarde.".into());
            }
            json!(v.backup(&parent)?)
        }
        "raw" => {
            let (_, _, data) = v.source(arg(&a, "id")?)?;
            json!(encoded(&data))
        }
        "render" => {
            let (kind, _, data) = v.source(arg(&a, "id")?)?;
            if kind != "pdf" {
                return Err("Document PDF requis".into());
            }
            e.worker(json!({"op":"render","kind":kind,"data":encoded(&data),"page":a["page"]}))?
        }
        "watch_set" => {
            let path = arg(&a, "path")?;
            if !path.is_empty() {
                let dir = Path::new(path).canonicalize()?;
                let vault = v.dir.canonicalize()?;
                if dir.starts_with(&vault) || vault.starts_with(dir) {
                    return Err("Choisis un dossier distinct du coffre.".into());
                }
            }
            v.db.execute("INSERT OR REPLACE INTO meta VALUES ('watch',?1)", [path])?;
            json!(path)
        }
        "watch_get" => json!(
            v.db.query_row("SELECT value FROM meta WHERE key='watch'", [], |r| r
                .get::<_, String>(0))
                .optional()?
        ),
        "watch_scan" => {
            let path =
                v.db.query_row("SELECT value FROM meta WHERE key='watch'", [], |r| {
                    r.get::<_, String>(0)
                })
                .optional()?
                .unwrap_or_default();
            if path.is_empty() {
                Value::Null
            } else {
                ingest::import_paths(v, &[json!(path)], true, None)?
            }
        }
        "entity" => {
            // Un nom réuni à d’autres montre aussi les dépôts où il porte ses anciens noms.
            let wanted = arg(&a, "norm")?;
            let merged = people::aliases(v, &spaces::domain(v, scope)?)?;
            let mut norms: Vec<&str> = merged.iter().filter(|(_, (c, _))| vault::normalize(c) == wanted).map(|(a, _)| a.as_str()).collect();
            // Une case réunit parfois plusieurs types détectés pour la même écriture.
            let any_label = !norms.is_empty() || ["PER", "ORG", "LOC", "PROJECT", "TERM", "NAME"].contains(&arg(&a, "label")?);
            norms.push(wanted);
            let mut q=v.db.prepare(&format!("SELECT DISTINCT i.id,i.title,i.created,i.kind FROM mentions m JOIN chunks c ON c.id=m.chunk JOIN items i ON i.id=c.item WHERE m.norm IN (SELECT value FROM json_each(?1)) AND (?4 OR m.label=?2) AND {} ORDER BY i.created DESC", vault::visible(3)))?;
            json!(q.query_map(params![json!(norms).to_string(),arg(&a,"label")?,scope,any_label],|r|Ok(json!({"id":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,"created":r.get::<_,i64>(2)?,"kind":r.get::<_,String>(3)?})))?.collect::<rusqlite::Result<Vec<_>>>()?)
        }
        "retry" => {
            ingest::retry(v, Some(arg(&a, "id")?))?;
            Value::Null
        }
        "retry_failed" => json!(ingest::retry(v, None)?),
        "ingest_status" => ingest::status(v)?,
        _ => return Err("Action inconnue".into()),
    })
}
#[tauri::command]
async fn action(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    op: String,
    args: Value,
) -> std::result::Result<Value, String> {
    let s = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        run(&s, &app, &op, args).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let s = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some((r, g, b))
}

#[cfg(target_os = "windows")]
fn style_window(
    w: &tauri::WebviewWindow,
    light: bool,
    glass: &str,
    border_rgb: Option<(u8, u8, u8)>,
) {
    #[repr(C)]
    struct Margins {
        left: i32,
        right: i32,
        top: i32,
        bottom: i32,
    }
    #[repr(C)]
    struct DwmBlurBehind {
        flags: u32,
        enable: i32,
        rgn_blur: *mut core::ffi::c_void,
        transition_on_maximized: i32,
    }
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut core::ffi::c_void,
            attr: u32,
            value: *const core::ffi::c_void,
            size: u32,
        ) -> i32;
        fn DwmExtendFrameIntoClientArea(
            hwnd: *mut core::ffi::c_void,
            margins: *const Margins,
        ) -> i32;
        fn DwmEnableBlurBehindWindow(
            hwnd: *mut core::ffi::c_void,
            blur_behind: *const DwmBlurBehind,
        ) -> i32;
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateRectRgn(x1: i32, y1: i32, x2: i32, y2: i32) -> *mut core::ffi::c_void;
        fn DeleteObject(ho: *mut core::ffi::c_void) -> i32;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowExW(
            parent: *mut core::ffi::c_void,
            after: *mut core::ffi::c_void,
            class_name: *const u16,
            window_name: *const u16,
        ) -> *mut core::ffi::c_void;
        fn GetWindowLongPtrW(hwnd: *mut core::ffi::c_void, index: i32) -> isize;
        fn SetWindowLongPtrW(hwnd: *mut core::ffi::c_void, index: i32, new_long: isize) -> isize;
        fn SetLayeredWindowAttributes(
            hwnd: *mut core::ffi::c_void,
            cr_key: u32,
            alpha: u8,
            flags: u32,
        ) -> i32;
        fn SetWindowPos(
            hwnd: *mut core::ffi::c_void,
            insert_after: *mut core::ffi::c_void,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
    }
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWA_CAPTION_COLOR: u32 = 35;
    const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
    const DWMWA_COLOR_NONE: u32 = 0xFFFFFFFE;
    const DWMWCP_ROUND: u32 = 2;
    const DWMSBT_NONE: u32 = 1;
    const DWMSBT_MAINWINDOW: u32 = 2;
    const DWMSBT_TRANSIENTWINDOW: u32 = 3;
    const DWM_BB_ENABLE: u32 = 1;
    const DWM_BB_BLURREGION: u32 = 2;
    const GWL_STYLE: i32 = -16;
    const GWL_EXSTYLE: i32 = -20;
    const WS_CLIPSIBLINGS: isize = 0x0400_0000;
    const WS_EX_LAYERED: isize = 0x0008_0000;
    const LWA_ALPHA: u32 = 0x0000_0002;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_FRAMECHANGED: u32 = 0x0020;

    let backdrop = match glass {
        "acrylic" => DWMSBT_TRANSIENTWINDOW,
        "mica" => DWMSBT_MAINWINDOW,
        _ => DWMSBT_NONE,
    };
    let is_clear = glass == "clear";
    let needs_alpha = is_clear || backdrop != DWMSBT_NONE;

    let bg = if needs_alpha {
        tauri::window::Color(0, 0, 0, 0)
    } else if light {
        tauri::window::Color(250, 250, 250, 255)
    } else {
        tauri::window::Color(23, 23, 23, 255)
    };
    let _ = w.set_background_color(Some(bg));

    if let Ok(hwnd) = w.hwnd() {
        let raw = hwnd.0 as *mut core::ffi::c_void;
        let dark: i32 = if light { 0 } else { 1 };
        // COLORREF au format 0x00BBGGRR : liseré neutre ou assorti au thème (remplace la bordure d'accent Windows).
        let border: u32 = match border_rgb {
            Some((r, g, b)) => ((b as u32) << 16) | ((g as u32) << 8) | (r as u32),
            None => {
                if light {
                    0x00D8D4D4
                } else {
                    0x00282828
                }
            }
        };
        unsafe {
            // Rend la bande de redimensionnement haute de Tauri visuellement invisible (sans couper le WebView2),
            // tout en gardant le redimensionnement par le bord supérieur.
            let class_w: Vec<u16> = "TAURI_DRAG_RESIZE_BORDERS\0".encode_utf16().collect();
            let drag = FindWindowExW(raw, core::ptr::null_mut(), class_w.as_ptr(), core::ptr::null());
            if !drag.is_null() {
                let st = GetWindowLongPtrW(drag, GWL_STYLE);
                if (st & WS_CLIPSIBLINGS) != 0 {
                    SetWindowLongPtrW(drag, GWL_STYLE, st & !WS_CLIPSIBLINGS);
                }
                let ex = GetWindowLongPtrW(drag, GWL_EXSTYLE);
                if (ex & WS_EX_LAYERED) == 0 {
                    SetWindowLongPtrW(drag, GWL_EXSTYLE, ex | WS_EX_LAYERED);
                    SetLayeredWindowAttributes(drag, 0, 1, LWA_ALPHA);
                    SetWindowPos(
                        drag,
                        core::ptr::null_mut(),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                    );
                }
            }

            DwmSetWindowAttribute(
                raw,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&dark as *const i32).cast(),
                core::mem::size_of::<i32>() as u32,
            );
            DwmSetWindowAttribute(
                raw,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&DWMWCP_ROUND as *const u32).cast(),
                core::mem::size_of::<u32>() as u32,
            );
            DwmSetWindowAttribute(
                raw,
                DWMWA_CAPTION_COLOR,
                (&DWMWA_COLOR_NONE as *const u32).cast(),
                core::mem::size_of::<u32>() as u32,
            );
            DwmSetWindowAttribute(
                raw,
                DWMWA_BORDER_COLOR,
                (&border as *const u32).cast(),
                core::mem::size_of::<u32>() as u32,
            );

            if is_clear {
                // Mode Transparent : vraie transparence par pixel laissant voir le bureau et les fenêtres derrière Ka.
                let _ = w.set_effects(None);
                DwmSetWindowAttribute(
                    raw,
                    DWMWA_SYSTEMBACKDROP_TYPE,
                    (&DWMSBT_NONE as *const u32).cast(),
                    core::mem::size_of::<u32>() as u32,
                );
                let none = Margins {
                    left: 0,
                    right: 0,
                    top: 0,
                    bottom: 0,
                };
                DwmExtendFrameIntoClientArea(raw, &none);
                let region = CreateRectRgn(0, 0, -1, -1);
                let clear_bb = DwmBlurBehind {
                    flags: DWM_BB_ENABLE | DWM_BB_BLURREGION,
                    enable: 1,
                    rgn_blur: region,
                    transition_on_maximized: 0,
                };
                DwmEnableBlurBehindWindow(raw, &clear_bb);
                if !region.is_null() {
                    DeleteObject(region);
                }
            } else if backdrop != DWMSBT_NONE {
                // Mode Glace (Acrylique) ou Voile doux (Mica) via DWM natif Windows 11.
                let off_blur = DwmBlurBehind {
                    flags: DWM_BB_ENABLE,
                    enable: 0,
                    rgn_blur: core::ptr::null_mut(),
                    transition_on_maximized: 0,
                };
                DwmEnableBlurBehindWindow(raw, &off_blur);
                let full = Margins {
                    left: -1,
                    right: -1,
                    top: -1,
                    bottom: -1,
                };
                DwmExtendFrameIntoClientArea(raw, &full);
                let hr = DwmSetWindowAttribute(
                    raw,
                    DWMWA_SYSTEMBACKDROP_TYPE,
                    (&backdrop as *const u32).cast(),
                    core::mem::size_of::<u32>() as u32,
                );
                if hr != 0 {
                    // Repli Windows 10 lorsque DWMWA_SYSTEMBACKDROP_TYPE n'est pas disponible.
                    let _ = w.set_effects(
                        tauri::window::EffectsBuilder::new()
                            .effect(tauri::window::Effect::Acrylic)
                            .build(),
                    );
                }
            } else {
                let _ = w.set_effects(None);
                let off_blur = DwmBlurBehind {
                    flags: DWM_BB_ENABLE,
                    enable: 0,
                    rgn_blur: core::ptr::null_mut(),
                    transition_on_maximized: 0,
                };
                DwmEnableBlurBehindWindow(raw, &off_blur);
                DwmSetWindowAttribute(
                    raw,
                    DWMWA_SYSTEMBACKDROP_TYPE,
                    (&DWMSBT_NONE as *const u32).cast(),
                    core::mem::size_of::<u32>() as u32,
                );
                let none = Margins {
                    left: 0,
                    right: 0,
                    top: 0,
                    bottom: 0,
                };
                DwmExtendFrameIntoClientArea(raw, &none);
            }
        }
    }
}
#[cfg(target_os = "macos")]
fn style_window(
    w: &tauri::WebviewWindow,
    light: bool,
    glass: &str,
    _border_rgb: Option<(u8, u8, u8)>,
) {
    let effect = match glass {
        "acrylic" => Some(tauri::window::Effect::HudWindow),
        "mica" => Some(tauri::window::Effect::UnderWindowBackground),
        _ => None,
    };
    let needs_alpha = glass == "clear" || effect.is_some();
    let bg = if needs_alpha {
        tauri::window::Color(0, 0, 0, 0)
    } else if light {
        tauri::window::Color(250, 250, 250, 255)
    } else {
        tauri::window::Color(23, 23, 23, 255)
    };
    let _ = w.set_background_color(Some(bg));
    let _ = w.set_effects(effect.map(|e| tauri::window::EffectsBuilder::new().effect(e).build()));
}
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn style_window(
    _w: &tauri::WebviewWindow,
    _light: bool,
    _glass: &str,
    _border_rgb: Option<(u8, u8, u8)>,
) {
}

fn focus(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        let _ = w.emit("capture", ());
    }
}
fn main() {
    let mut builder = tauri::Builder::default();
    if option_env!("COFFRE_UPDATE_PUBKEY").is_some() {
        builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    }
    if std::env::var_os("COFFRE_DATA_DIR").is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| focus(app)));
    }
    builder
        // Le micro ne s'ouvre qu'au clic sur « Vocal » : la fenêtre de permission du moteur web fait doublon.
        .on_permission_request(|_, kind| match kind {
            tauri::webview::PermissionKind::Microphone => tauri::webview::PermissionResponse::Allow,
            _ => tauri::webview::PermissionResponse::Default,
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _, event| {
                    if event.state == ShortcutState::Pressed {
                        focus(app);
                    }
                })
                .build(),
        )
        .setup(|app| {
            let base = std::env::var_os("COFFRE_DATA_DIR")
                .map(PathBuf::from)
                .unwrap_or(app.path().app_local_data_dir()?);
            fs::create_dir_all(&base)?;
            if std::env::var_os("COFFRE_DATA_DIR").is_none() {
                adopt_legacy(&base);
            }
            commercial::state(&base).map_err(|e| e.to_string())?;
            let resources = app.path().resource_dir()?.join("resources");
            {
                // Détection de la machine en arrière-plan : `--list-devices` peut prendre quelques secondes.
                let (base, resources) = (base.clone(), resources.clone());
                std::thread::spawn(move || hardware::init_default_writer(&base, &resources));
            }
            let engine = Engine::new(resources, base.join("modeles"));
            app.manage(Arc::new(AppState {
                vault: Mutex::new(None),
                download: Mutex::new(()),
                engine,
                base,
            }));
            if let Some(w) = app.get_webview_window("main") {
                style_window(&w, false, "off", None);
            }
            let _ = app
                .global_shortcut()
                .register("CommandOrControl+Shift+Space");
            Ok(())
        })
        .on_window_event(|w, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = w.hide();
                let _ = w.emit("conceal", ());
                let app = w.app_handle().clone();
                tauri::async_runtime::spawn_blocking(move || {
                    if let Ok(mut s) = app.state::<Arc<AppState>>().vault.lock() {
                        s.take();
                        app.state::<Arc<AppState>>().engine.stop();
                    }
                });
            }
        })
        .invoke_handler(tauri::generate_handler![action])
        .run(tauri::generate_context!())
        .expect("Démarrage de Ka");
}

#[cfg(test)]
mod chain_bench;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod eval_bench;
