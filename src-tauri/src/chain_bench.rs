//! Banc de la chaîne recherche → réponse, avec les vrais modèles (tools/banc_chaine/run.py).
use crate::{engine::Engine, retrieval, vault::{Result, Vault}};
use rusqlite::OptionalExtension;
use serde_json::{Value, json};
use std::{io::Write, path::{Path, PathBuf}, time::Instant};

#[test]
#[ignore = "Requires local production models and the sidecars; run through tools/banc_chaine/run.py"]
fn chain_bench() -> Result<()> {
    let dir = PathBuf::from(std::env::var_os("COFFRE_BENCH_DIR").ok_or("COFFRE_BENCH_DIR absent")?);
    let out_path = PathBuf::from(std::env::var_os("COFFRE_BENCH_OUT").ok_or("COFFRE_BENCH_OUT absent")?);
    let base = Path::new(env!("CARGO_MANIFEST_DIR"));
    let models = std::env::var_os("COFFRE_TEST_MODELS").map(PathBuf::from).unwrap_or_else(|| base.join("../.build/models"));
    let engine = Engine::new(base.join("resources"), models);
    let root = tempfile::tempdir()?;
    let (mut v, _) = Vault::create(root.path(), "banc")?;
    let writer = std::env::var("COFFRE_BENCH_WRITER").unwrap_or_else(|_| "writer".into());
    v.db.execute("INSERT OR REPLACE INTO meta VALUES('writer_profile',?1)", [&writer])?;
    let mut names: Vec<_> = std::fs::read_dir(dir.join("corpus"))?.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    names.sort();
    for path in &names {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        v.import_in(&name, &std::fs::read(path)?, 0, None)?;
    }
    // Courriels, tableaux et PDF passent par le worker, comme l'action « work » de l'application.
    loop {
        let item = v.db.query_row("SELECT id,kind FROM items WHERE status='pending' ORDER BY created LIMIT 1", [],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).optional()?;
        let Some((uid, kind)) = item else { break };
        let (_, name, bytes) = v.source(&uid)?;
        let mut output = engine.worker(json!({"op":"extract","kind":kind,"name":name,"data":crate::engine::encoded(&bytes),"speech":{}}))?;
        if output.is_object() { output = output["passages"].take(); }
        let passages: Vec<crate::vault::Passage> = serde_json::from_value(output)?;
        v.finish(&uid, &passages)?;
    }
    let started = Instant::now();
    while retrieval::enrich(&mut v, &engine, "search")? {}
    let index_ms = started.elapsed().as_millis();
    let chunks: i64 = v.db.query_row("SELECT count(*) FROM chunks", [], |r| r.get(0))?;
    let mut out = std::fs::File::create(&out_path)?;
    writeln!(out, "{}", json!({"meta":true,"chunks":chunks,"indexMs":index_ms,"writer":writer}))?;
    let only = std::env::var("COFFRE_BENCH_ONLY").ok();
    for line in std::fs::read_to_string(dir.join("questions.jsonl"))?.lines() {
        let q: Value = serde_json::from_str(line)?;
        if only.as_deref().is_some_and(|ids| !ids.split(',').any(|id| q["id"] == id)) { continue; }
        let question = q["question"].as_str().unwrap_or("");
        let started = Instant::now();
        let mut first_sources = None;
        let result = retrieval::ask_with_sources(&v, &engine, question, None, None, |_| {
            first_sources = Some(started.elapsed().as_millis());
        });
        let total_ms = started.elapsed().as_millis();
        let row = match result {
            Ok(a) => json!({"id":q["id"],"mode":a["mode"],"lines":a["lines"],"written":a["written"],
                "hits":a["hits"].as_array().map(|h| h.iter().map(|x| json!({"title":x["title"],"score":x["score"],"text":x["text"]})).collect::<Vec<_>>()),
                "read":a["read"],"diagnostic":a["diagnostic"],"fallback":a["fallback"],"timing":a["timing"],
                "sourcesMs":first_sources,"totalMs":total_ms,"rawWriter":a["rawWriter"],"checkedLines":a["checkedLines"],"calc":a["calc"]}),
            Err(err) => json!({"id":q["id"],"error":err.to_string(),"totalMs":total_ms}),
        };
        println!("{} {} {}ms", q["id"], row["mode"], total_ms);
        writeln!(out, "{row}")?;
        out.flush()?;
    }
    Ok(())
}
