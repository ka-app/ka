//! Banc d'évaluation des réponses (eval/). Lancé par `python3 eval/run_eval.py`, jamais par `cargo test` seul.
//!
//! Le test crée un coffre jetable, importe le dossier en vrac avec les mêmes fonctions que l'application
//! (`Vault::import_in`, extraction par le worker, `retrieval::enrich`), puis pose chaque question avec
//! `retrieval::ask_with_sources`, la fonction appelée par l'action « ask » de l'interface.
//! Chaque réponse brute est écrite en JSONL ; la notation se fait en Python.
use super::*;
use std::{collections::HashSet, io::Write as _, time::{Instant, UNIX_EPOCH}};

fn env_path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key).map(PathBuf::from)
}

/// Même traitement que l'action « work » de `main.rs`, sans les événements d'interface.
fn extract_pending(v: &mut Vault, e: &Engine) -> Result<bool> {
    let item = v.db.query_row("SELECT id,kind FROM items WHERE status='pending' ORDER BY created LIMIT 1", [],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).optional()?;
    let Some((uid, kind)) = item else { return Ok(false) };
    let res: Result<()> = (|| {
        let (_, name, bytes) = v.source(&uid)?;
        let mut output = e.worker(json!({"op":"extract","kind":kind,"name":name,"data":encoded(&bytes),"speech":speech()}))?;
        let warning = output["warning"].as_str().map(str::to_owned);
        if output.is_object() {
            output = output["passages"].take();
        }
        let p: Vec<vault::Passage> = serde_json::from_value(output)?;
        v.finish(&uid, &p)?;
        if let Some(warning) = warning {
            v.warn(&uid, &warning)?;
        }
        Ok(())
    })();
    if let Err(err) = res {
        v.db.execute("UPDATE items SET status='error',error=?1 WHERE id=?2", params![err.to_string(), uid])?;
    }
    Ok(true)
}

#[test]
#[ignore = "Banc d'évaluation : lancer avec python3 eval/run_eval.py"]
fn eval_bench() -> Result<()> {
    let project = Path::new(env!("CARGO_MANIFEST_DIR"));
    let corpus = env_path("COFFRE_EVAL_CORPUS").ok_or("COFFRE_EVAL_CORPUS manquant")?;
    let questions = env_path("COFFRE_EVAL_QUESTIONS").ok_or("COFFRE_EVAL_QUESTIONS manquant")?;
    let out_path = env_path("COFFRE_EVAL_OUT").ok_or("COFFRE_EVAL_OUT manquant")?;
    let models = env_path("COFFRE_EVAL_MODELS").unwrap_or_else(|| project.join("../.build/models"));
    let e = Engine::new(project.join("resources"), models);
    if let Some(source) = env_path("COFFRE_EVAL_IMPORT_MODELS") {
        // Vérifie les empreintes du catalogue et pose les marqueurs de révision, comme « Installer depuis un dossier local ».
        e.import_local(&source)?;
    }
    // Langue de l'interface simulée (« en » : l'IA rédige en anglais). Par défaut, français comme la base.
    if let Ok(locale) = std::env::var("COFFRE_EVAL_LOCALE") {
        e.set_language(&locale);
    }
    if std::env::var("COFFRE_EVAL_DEVICE").as_deref() == Ok("cpu") {
        e.prefer_cpu(true);
    }
    let root = tempfile::tempdir()?;
    let (mut v, _) = Vault::create(&root.path().join("coffre"), "banc evaluation")?;
    let writer = std::env::var("COFFRE_EVAL_WRITER").unwrap_or_else(|_| spaces::writer(&v).unwrap_or_default());
    v.db.execute("INSERT OR REPLACE INTO meta VALUES ('writer_profile',?1)", [&writer])?;
    let packs: Vec<&str> = ["search", "rank", "verify", "entities", "gemma", "writer", "writer_large", "parakeet"]
        .into_iter().filter(|k| e.installed(k)).collect();

    // 1. Import du dossier en vrac, dans l'ordre alphabétique pour rester reproductible.
    let started = Instant::now();
    let mut files: Vec<PathBuf> = walkdir::WalkDir::new(&corpus).into_iter().filter_map(|x| x.ok())
        .filter(|x| x.file_type().is_file()).map(|x| x.into_path()).collect();
    files.sort();
    let mut sources = serde_json::Map::new();
    let mut skipped = Vec::new();
    for path in &files {
        let rel = path.strip_prefix(&corpus)?.to_string_lossy().replace('\\', "/");
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("fichier");
        if vault::kind(name).is_none() {
            skipped.push(json!(rel));
            continue;
        }
        let changed = fs::metadata(path)?.modified()?.duration_since(UNIX_EPOCH)?.as_secs() as i64;
        let (uid, added) = v.import_in(name, &fs::read(path)?, changed, None)?;
        if added {
            sources.insert(uid, json!(rel));
        } else {
            skipped.push(json!(format!("{rel} (doublon)")));
        }
    }
    let import_ms = started.elapsed().as_millis();
    // 2. Extraction (PDF, OCR, courriels, tableaux) puis index de sens et noms.
    while extract_pending(&mut v, &e)? {}
    let extract_ms = started.elapsed().as_millis() - import_ms;
    let mut batches = 0;
    while retrieval::enrich(&mut v, &e, "search")? || retrieval::enrich(&mut v, &e, "entities")? {
        batches += 1;
    }
    let index_ms = started.elapsed().as_millis() - import_ms - extract_ms;
    let errors: Vec<Value> = {
        let mut q = v.db.prepare("SELECT id,error FROM items WHERE status='error' OR error<>''")?;
        q.query_map([], |r| Ok(json!({"id":r.get::<_,String>(0)?,"error":r.get::<_,String>(1)?})))?
            .collect::<rusqlite::Result<_>>()?
    };
    let chunks: i64 = v.db.query_row("SELECT count(*) FROM chunks", [], |r| r.get(0))?;
    let header = json!({"type":"setup","packs":packs,"writer":writer,"files":sources.len(),"skipped":skipped,"errors":errors,
        "chunks":chunks,"importMs":import_ms,"extractMs":extract_ms,"indexMs":index_ms,"indexBatches":batches,
        "sources":sources,"os":std::env::consts::OS});
    println!("Préparation : {}", header);
    let mut out = fs::File::create(&out_path)?;
    writeln!(out, "{header}")?;

    // 3. Questions, une à une, dans l'ordre du fichier. La première paie le démarrage des moteurs.
    let only: Option<HashSet<String>> = std::env::var("COFFRE_EVAL_ONLY").ok()
        .map(|s| s.split(',').map(str::to_owned).collect());
    let limit: usize = std::env::var("COFFRE_EVAL_LIMIT").ok().and_then(|s| s.parse().ok()).unwrap_or(usize::MAX);
    let text = fs::read_to_string(&questions)?;
    let mut asked = 0;
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        if asked >= limit { break; }
        let q: Value = serde_json::from_str(line)?;
        let id = q["id"].as_str().unwrap_or("?").to_owned();
        if only.as_ref().is_some_and(|set| !set.contains(&id)) { continue; }
        asked += 1;
        let start = Instant::now();
        let mut sources_ms = None;
        let result = retrieval::ask_with_sources(&v, &e, q["question"].as_str().unwrap_or(""), None, None, |_| {
            sources_ms = Some(start.elapsed().as_millis());
        });
        let ms = start.elapsed().as_millis();
        let row = match result {
            Ok(mut answer) => {
                for hit in answer["hits"].as_array_mut().into_iter().flatten() {
                    let file = sources.get(hit["id"].as_str().unwrap_or("")).cloned().unwrap_or(Value::Null);
                    hit["file"] = file;
                }
                json!({"type":"answer","id":id,"ms":ms,"sourcesMs":sources_ms,"answer":answer})
            }
            Err(err) => json!({"type":"answer","id":id,"ms":ms,"error":err.to_string()}),
        };
        writeln!(out, "{row}")?;
        out.flush()?;
        println!("{id} {} {:.2} s", row["answer"]["mode"].as_str().or(row["error"].as_str()).unwrap_or("?"), ms as f64 / 1000.);
    }
    e.stop();
    Ok(())
}
