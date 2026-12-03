use super::*;

#[test]
fn vault_roundtrip_and_purge() -> Result<()> {
    let root = tempfile::tempdir()?;
    let dir = root.path().join("original");
    let (mut v, recovery) = Vault::create(&dir, "mot de passe test")?;
    let note = v.note("Le client Atlas accepte un délai de trente jours.")?;
    let bytes = b"Un avenant confidentiel donne un plafond de 800 euros.";
    let (file, added) = v.import("avenant.md", bytes, now())?;
    assert!(added);
    assert!(!v.import("copie.md", bytes, now())?.1);
    let e = Engine::new(root.path().into(), root.path().join("modeles"));
    let a = retrieval::ask(&v, &e, "Quel délai le client Atlas accepte-t-il ?", None)?;
    assert_eq!(a["mode"], "extracts");
    assert_eq!(a["hits"][0]["id"], note);
    assert_eq!(
        retrieval::ask(&v, &e, "orbite martienne", None)?["mode"],
        "missing"
    );
    assert!(Vault::open(&dir, "mot de passe test", false).is_err());
    let backup = v.backup(root.path())?;
    let blob = fs::read_dir(dir.join("blobs"))?.next().unwrap()?.path();
    assert!(!fs::read(&blob)?.windows(9).any(|x| x == b"avenant c"));
    v.remove(&file)?;
    assert!(!blob.exists());
    assert!(v.document(&file).is_err());
    assert_eq!(
        retrieval::ask(&v, &e, "plafond", None)?["hits"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    drop(v);
    assert!(!fs::read(dir.join("vault.db"))?.starts_with(b"SQLite format 3"));
    assert!(Vault::open(&dir, "mauvais mot de passe", false).is_err());
    let recovered = Vault::open(&dir, &recovery, true)?;
    assert!(recovered.document(&note).is_ok());
    assert!(Vault::open(&backup, "mot de passe test", false).is_err(), "Une sauvegarde ne doit jamais s'ouvrir en place.");
    let renamed=root.path().join("archives du mois");
    fs::rename(&backup,&renamed)?;
    assert!(Vault::open(&renamed, "mot de passe test", false).is_err());
    let restored = restore_copy(&renamed, root.path(), "mot de passe test", false)?;
    assert_eq!(restored.source(&file)?.2, bytes);
    // A backup from before the marker existed still has its generated name.
    fs::remove_file(renamed.join(".coffre-backup"))?;
    fs::rename(&renamed,&backup)?;
    assert!(Vault::open(&backup, &recovery, true).is_err());
    Ok(())
}

#[test]
fn feedback_stays_with_its_documents() -> Result<()> {
    let root = tempfile::tempdir()?;
    let (mut v, _) = Vault::create(&root.path().join("coffre"), "test correct")?;
    let kept = v.note("La clé est chez le voisin.")?;
    let gone = v.note("Le devis Atlas vaut 800 euros.")?;
    let send = |id: &str, doc: &str, rating: Value, scope: Option<&str>, v: &Vault| feedback::save(v, &json!({
        "id":id,"rating":rating,"question":"Où est la clé ?","reasons":["hors-sujet","motif inventé"],"expected":"Chez le voisin.",
        "answer":{"mode":"missing","written":{"kind":"near","lines":[]},"hits":[{"id":doc,"title":"Note","text":"extrait"}],"read":[0]}}), "gemma", scope);
    send("a", &kept, json!("down"), None, &v)?;
    send("a", &kept, json!("down"), None, &v)?;
    send("b", &gone, json!("up"), None, &v)?;
    let s = feedback::summary(&v)?;
    assert_eq!((s["total"].as_u64(), s["down"].as_u64(), s["reasons"]["hors-sujet"].as_u64()), (Some(2), Some(1), Some(1)));
    assert!(s["reasons"].as_object().unwrap().len() == 1 && s["shownWhenDown"]["à côté"] == 1);
    assert!(send("c", &kept, json!("peut-être"), None, &v).is_err());
    v.remove(&gone)?;
    assert_eq!(feedback::summary(&v)?["total"], 1);
    // Un document passé dans un Espace isolé emporte son retour hors de l'export en clair.
    let sealed = spaces::create(&v, "Privé", None, true)?;
    let sealed = sealed.as_str().or(sealed["id"].as_str()).unwrap().to_owned();
    send("d", "aucun", json!("up"), Some(&sealed), &v)?;
    let out = feedback::export(&v, root.path())?;
    assert_eq!((out["count"].as_u64(), out["excluded"].as_u64()), (Some(1), Some(1)));
    v.db.execute("UPDATE items SET space_id=?1 WHERE id=?2", rusqlite::params![sealed, kept])?;
    assert_eq!(feedback::export(&v, root.path())?["count"], 0);
    assert!(feedback::export(&v, &v.dir).is_err());
    send("a", &kept, Value::Null, None, &v)?;
    assert_eq!(feedback::summary(&v)?["total"], 1);
    feedback::clear(&v)?;
    assert_eq!(feedback::summary(&v)?["total"], 0);
    Ok(())
}

#[test]
fn ingestion_error_is_recoverable() -> Result<()> {
    let root = tempfile::tempdir()?;
    let (mut v, _) = Vault::create(root.path(), "test correct")?;
    assert!(v.import("vide.txt", b"", now()).is_err());
    let (id, _) = v.import("scan.pdf", b"historique chiffre", now())?;
    assert_eq!(v.document(&id)?["status"], "pending");
    let p = Passage {
        text: "Document numérisé".into(),
        page: 2,
        start: 0.,
        end: 0.,
        rects: json!([[0.1, 0.2, 0.3, 0.04]]),
        uncertain: true,
    };
    v.finish(&id, &[p])?;
    let doc = v.document(&id)?;
    assert_eq!(doc["passages"][0]["page"], 2);
    v.finish(&id, &[])?;
    assert!(v.document(&id)?["passages"].as_array().unwrap().is_empty());
    Ok(())
}

#[test]
#[ignore = "Requires the local model cache and the packaged Windows inference worker"]
fn local_models_end_to_end() -> Result<()> {
    let project = Path::new(env!("CARGO_MANIFEST_DIR"));
    let e = Engine::new(project.join("resources"), project.join("../.build/models"));
    let root = tempfile::tempdir()?;
    let (mut v, _) = Vault::create(root.path(), "essai modèles")?;
    assert_eq!(spaces::writer(&v)?, "gemma");
    assert!(e.installed("gemma"));
    let no_answer = e.generate("Quelle est la couleur de la voiture ?", &[json!({"title":"Atlas","text":"La livraison du contrat aura lieu le 17 juin."})], "gemma")?;
    assert!(no_answer.contains("PAS_TROUVE"), "{no_answer}");
    v.note("Le contrat Atlas fixe la date de livraison au 17 juin 2027.")?;
    v.note("La société Rivage organise un atelier le 9 mars 2026 à Bordeaux.")?;
    assert!(retrieval::enrich(&mut v, &e, "search")?);
    assert!(retrieval::enrich(&mut v, &e, "entities")?);
    let result = retrieval::ask(
        &v,
        &e,
        "Quelle est la date de livraison du contrat Atlas ?",
        None,
    )?;
    println!("{}", serde_json::to_string_pretty(&result)?);
    assert!(
        result["hits"][0]["text"]
            .as_str()
            .unwrap()
            .contains("17 juin")
    );
    assert_eq!(result["mode"], "answer");
    assert_eq!(result["lines"][0]["verified"], true);
    Ok(())
}

#[test]
fn four_character_password_and_rotation() -> Result<()> {
    let dir = tempfile::tempdir()?;
    assert!(Vault::create(dir.path(), "123").is_err());
    let (mut vault, phrase) = Vault::create(dir.path(), "0042")?;
    let id = vault.note("Mon contenu")?;
    assert!(vault.change_password("9999", "0123").is_err());
    assert!(vault.change_password("0042", "123").is_err());
    vault.change_password("0042", "0123")?;
    drop(vault);
    assert!(Vault::open(dir.path(), "0042", false).is_err());
    assert!(
        Vault::open(dir.path(), "0123", false)?
            .document(&id)
            .is_ok()
    );
    assert!(
        Vault::open(dir.path(), &phrase, true)?
            .document(&id)
            .is_ok()
    );
    Ok(())
}

#[test]
fn edited_audio_annotations_indexes_and_reset() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut v, phrase) = Vault::create(dir.path(), "0042")?;
    let (id, _) = v.import("essai.wav", b"original-audio-test", now())?;
    v.finish(&id, &vault::plain_passages("Ancienmot."))?;
    let body = "Lou travaille chez MapLibre.";
    let doc = voice::edit(&mut v, &id, "Ancienmot.", body, Some(("MapLibre", "ORG")))?;
    assert_eq!(doc["transcript"], body);
    assert_eq!(doc["annotations"][0]["label"], "ORG");
    assert!(voice::edit(&mut v, &id, "Ancienmot.", "perdu", None).is_err());
    assert!(
        voice::edit(
            &mut v,
            &id,
            body,
            "Texte à annuler",
            Some(("Absent", "LOC"))
        )
        .is_err()
    );
    assert_eq!(v.document(&id)?["transcript"], body);
    let g = graph::snapshot(&v)?;
    assert!(
        g["edges"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["kind"] == "works" && e["target"] == "ORG:maplibre")
    );
    assert!(
        !g["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["id"] == "TERM:maplibre")
    );
    let old: i64 = v.db.query_row(
        "SELECT count(*) FROM chunks_fts WHERE chunks_fts MATCH 'Ancienmot'",
        [],
        |r| r.get(0),
    )?;
    assert_eq!(old, 0);
    voice::rename(&v, &id, "Réunion")?;
    assert_eq!(v.document(&id)?["title"], "Réunion");
    assert_eq!(v.source(&id)?.2, b"original-audio-test");
    voice::edit(
        &mut v,
        &id,
        body,
        "Lou est à Paris.",
        Some(("Paris", "LOC")),
    )?;
    assert_eq!(v.document(&id)?["annotations"].as_array().unwrap().len(), 1);
    let session = v.session.clone();
    assert!(v.reset_contents("").is_err());
    v.reset_code = Some("CONFIRMATION".into());
    assert!(v.reset_contents("confirmation").is_err());
    assert!(v.document(&id).is_ok());
    v.db.execute("INSERT INTO meta VALUES ('watch','non vide')", [])?;
    v.reset_contents("CONFIRMATION")?;
    assert_ne!(session, v.session);
    assert!(v.reset_contents("CONFIRMATION").is_err());
    for table in [
        "items",
        "chunks",
        "chunks_fts",
        "chunk_vec",
        "annotations",
        "voice_edits",
        "mentions",
        "oplog",
    ] {
        let count: i64 =
            v.db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))?;
        assert_eq!(count, 0, "{table}");
    }
    assert_eq!(fs::read_dir(dir.path().join("blobs"))?.count(), 0);
    drop(v);
    assert_eq!(Vault::open(dir.path(), &phrase, true)?.list()?, json!([]));
    Ok(())
}

#[test]
fn existing_audio_migrates_to_readable_title_and_rechecks_old_credit() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut v, _) = Vault::create(dir.path(), "1234")?;
    let (id, _) = v.import("Vocal 1700000000.webm", b"ancienne capture", 1700000000)?;
    v.finish(
        &id,
        &vault::plain_passages("Sous-titres réalisés par la communauté d'Amara.org"),
    )?;
    v.db.execute_batch("DROP TABLE notebook_refs; DROP VIEW space_domain; DROP VIEW sealed_spaces; DROP TABLE space_pages; DROP TABLE graph_links; DROP VIEW space_tree; DROP INDEX items_space; ALTER TABLE items DROP COLUMN space_id; DROP TABLE entity_aliases; DROP TABLE spaces; DROP TABLE voice_edits; DROP TABLE annotations; PRAGMA user_version=2;")?;
    drop(v);
    let mut v = Vault::open(dir.path(), "1234", false)?;
    let doc = v.document(&id)?;
    assert_eq!(doc["status"], "pending");
    assert!(doc["title"].as_str().unwrap().starts_with("Vocal du "));
    v.finish(&id, &[])?;
    assert_eq!(v.document(&id)?["transcript"], "");
    assert!(graph::snapshot(&v)?["edges"].as_array().unwrap().is_empty());
    Ok(())
}

#[test]
#[ignore = "Requires the packaged local entity model"]
fn split_audio_name_migrates_and_reclassification_survives_indexing() -> Result<()> {
    let project = Path::new(env!("CARGO_MANIFEST_DIR"));
    let engine = Engine::new(project.join("resources"), project.join("../.build/models"));
    let dir = tempfile::tempdir()?;
    let (mut vault, _) = Vault::create(dir.path(), "0042")?;
    let (id, _) = vault.import("conversation.wav", b"audio", now())?;
    let passage = |text: &str, start, end| Passage {
        text: text.into(),
        start,
        end,
        page: 0,
        rects: Value::Null,
        uncertain: false,
    };
    let parts = [
        passage("Je travaille avec Flavien", 0., 2.),
        passage("Gouillon à Paris.", 2., 4.),
        passage("Alice arrive.", 4., 5.),
    ];
    let tx = vault.db.transaction()?;
    Vault::insert_chunks(&tx, &id, &parts)?;
    tx.execute("DELETE FROM meta WHERE key='entities_full_names_v1'", [])?;
    tx.commit()?;
    drop(vault);
    let mut vault = Vault::open(dir.path(), "0042", false)?;
    let doc = vault.document(&id)?;
    assert_eq!(doc["passages"].as_array().unwrap().len(), 2);
    assert_eq!(doc["passages"][0]["end"], 4.);
    assert!(retrieval::enrich(&mut vault, &engine, "entities")?);
    let doc = vault.document(&id)?;
    let names = doc["entities"].as_array().unwrap();
    assert!(
        names
            .iter()
            .any(|e| e["name"] == "Flavien Gouillon" && e["label"] == "PER"),
        "{names:?}"
    );
    assert!(
        !names
            .iter()
            .any(|e| e["name"] == "Flavien" || e["name"] == "Gouillon")
    );
    let body = doc["transcript"].as_str().unwrap();
    voice::edit(
        &mut vault,
        &id,
        body,
        body,
        Some(("Flavien Gouillon", "ORG")),
    )?;
    vault.db.execute("UPDATE chunks SET entity_indexed=0", [])?;
    assert!(retrieval::enrich(&mut vault, &engine, "entities")?);
    let graph = graph::snapshot(&vault)?;
    let nodes = graph["nodes"].as_array().unwrap();
    assert!(nodes.iter().any(|n| n["id"] == "ORG:flavien gouillon"));
    assert!(!nodes.iter().any(|n| matches!(
        n["id"].as_str(),
        Some("PER:flavien" | "PER:gouillon" | "PER:flavien gouillon")
    )));
    Ok(())
}

#[test]
fn unfinished_index_transaction_recovers_on_test_copy() -> Result<()> {
    const ENV_KEY:&str="COFFRE_QA_CRASH_COPY";
    if let Some(path)=std::env::var_os(ENV_KEY) {
        let path=Path::new(&path);
        assert!(path.join("fixture-crash-test").is_file());
        let v=Vault::open(path,"0042",false)?;
        v.db.execute_batch("BEGIN IMMEDIATE; UPDATE chunks SET text='transaction interrompue'")?;
        std::process::exit(32);
    }
    let root=tempfile::tempdir()?;
    let dir=root.path().join("original");
    let (mut vault,_)=Vault::create(&dir,"0042")?;
    let data="Un texte de contrôle pour la reprise.";
    let (id,_)=vault.import("rapport.txt",data.as_bytes(),now())?;
    let copy=root.path().join("copie");
    std::fs::create_dir(&copy)?;
    drop(vault);
    for entry in walkdir::WalkDir::new(&dir).min_depth(1) {
        let entry=entry?;
        let target=copy.join(entry.path().strip_prefix(&dir)?);
        if entry.file_type().is_dir(){std::fs::create_dir_all(target)?;}else{std::fs::copy(entry.path(),target)?;}
    }
    std::fs::write(copy.join("fixture-crash-test"),b"QA")?;
    let status=std::process::Command::new(std::env::current_exe()?)
        .args(["--exact","tests::unfinished_index_transaction_recovers_on_test_copy"])
        .env(ENV_KEY,&copy).status()?;
    assert_eq!(status.code(),Some(32));
    let mut vault=Vault::open(&copy,"0042",false)?;
    assert_eq!(vault.document(&id)?["passages"][0]["text"],data);
    assert!(!vault.import("rapport.txt",data.as_bytes(),now())?.1);
    assert_eq!(vault.list()?.as_array().unwrap().len(),1);
    Ok(())
}
#[test]
fn sourced_facts_follow_their_proofs() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut v, _) = Vault::create(dir.path(), "0042")?;
    let quote="Le tarif de Badiane est de 1650 euros au 12 février 2024.";
    let item=v.note(quote)?;
    let facts=evidence::list(&mut v,None)?;
    let first=&facts[0];
    assert_eq!(first["fields"]["date"],"2024-02-12");
    assert_eq!(first["fields"]["subject"],"Badiane");
    assert_eq!(first["review"],"proposé");
    let mut change=json!({"id":first["id"],"review":"confirmé","fields":first["fields"]});
    change["fields"]["subject"]=json!("Projet Badiane");
    evidence::review(&v,&change)?;
    v.finish(&item,&vault::plain_passages(quote))?;
    drop(v);
    let mut v=Vault::open(dir.path(),"0042",false)?;
    let rows=evidence::list(&mut v,None)?;
    assert_eq!(rows.as_array().unwrap().len(),1);
    assert_eq!(rows[0]["review"],"confirmé");
    assert_eq!(rows[0]["fields"]["subject"],"Projet Badiane");
    assert!(rows[0]["cid"].is_i64());
    v.finish(&item,&vault::plain_passages("Ancien tarif retiré."))?;
    assert!(evidence::list(&mut v,None)?[0]["cid"].is_null());
    assert!(evidence::review(&v,&change).is_err());
    v.remove(&item)?;
    assert_eq!(evidence::list(&mut v,None)?,json!([]));
    Ok(())
}
#[test]
fn spaces_notes_and_citations_survive_reopening() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut v, _) = Vault::create(dir.path(), "0055")?;
    assert_eq!(spaces::list(&v)?.as_array().unwrap().len(), 0);
    v.db.execute_batch(
        "INSERT INTO spaces(id,name,parent) VALUES ('work','Travail',NULL),('personal','Perso',NULL)",
    )?;
    let folder = spaces::create(&v, "Atlas", Some("work"), false)?
        .as_str()
        .unwrap()
        .to_owned();
    let id = v.note_in("Atlas utilise Rivage.", Some(&folder))?;
    v.note_in("Atlas utilise Sillage.", Some("personal"))?;
    let engine = Engine::new(dir.path().into(), dir.path().join("missing"));
    for (scope, expected) in [(Some("work"), 1), (Some("personal"), 1), (None, 2)] {
        let a = retrieval::ask_in(&v, &engine, "Atlas utilise", None, scope)?;
        assert_eq!(a["hits"].as_array().unwrap().len(), expected);
        if scope == Some("work") {
            assert_eq!(a["hits"][0]["id"], id);
        }
        let g = graph::scoped(&v, scope)?;
        assert_eq!(
            g["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|n| n["kind"] == "DOC")
                .count(),
            expected
        );
    }
    let corrected = voice::annotate(&mut v, &id, "Atlas", "PROJECT")?;
    assert!(
        corrected["entities"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["label"] == "PROJECT" && e["name"] == "Atlas")
    );
    let doc = v.document(&id)?;
    let cid = &doc["passages"][0]["cid"];
    let a = json!({"question":"Atlas","entries":[{"text":"Atlas utilise Rivage.","quote":"Atlas utilise Rivage.","source":id,"cid":cid}]});
    let notebook = spaces::notebook(&mut v, &a, Some(&folder))?
        .as_str()
        .unwrap()
        .to_string();
    let before = v.document(&notebook)?;
    let change = json!({"id":notebook,"baseTitle":before["title"],"title":"Synthèse Atlas","base":before["body"],"body":format!("{}\n- [ ] Vérifier",before["body"].as_str().unwrap())});
    spaces::edit(&mut v, &change)?;
    assert!(spaces::edit(&mut v, &change).is_err());
    drop(v);
    let mut v = Vault::open(dir.path(), "0055", false)?;
    let doc = v.document(&notebook)?;
    assert_eq!(doc["refs"][0]["cid"], *cid);
    assert_eq!(doc["title"], "Synthèse Atlas");
    v.remove(&id)?;
    assert!(v.document(&notebook)?["refs"][0]["cid"].is_null());
    Ok(())
}
#[test]
#[ignore = "Requires local production models and the packaged sidecars"]
fn model_scope_and_large_profile() -> Result<()> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"));
    let engine = Engine::new(base.join("resources"), base.join("../.build/models"));
    let dir = tempfile::tempdir()?;
    let (mut v, _) = Vault::create(dir.path(), "1345")?;
    v.db.execute_batch(
        "INSERT INTO spaces(id,name,parent) VALUES ('work','Travail',NULL),('personal','Perso',NULL)",
    )?;
    let expected = v.note_in(
        "Le projet Atlas livre la commande le 17 juin 2027.",
        Some("work"),
    )?;
    v.note_in(
        "Le projet Atlas livre la commande le 21 novembre 2029.",
        Some("personal"),
    )?;
    assert!(retrieval::enrich(&mut v, &engine, "search")?);
    v.db.execute(
        "INSERT INTO meta VALUES('writer_profile','writer_large')",
        [],
    )?;
    let a = retrieval::ask_in(
        &v,
        &engine,
        "Quand le projet Atlas livre-t-il la commande ?",
        None,
        Some("work"),
    )?;
    assert_eq!(a["mode"], "answer", "{a}");
    assert!(
        a["hits"]
            .as_array()
            .unwrap()
            .iter()
            .all(|h| h["id"] == expected)
    );
    Ok(())
}

#[test]
fn isolated_space_never_leaks() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut v, _) = Vault::create(dir.path(), "0077")?;
    let open = spaces::create(&v, "Travail", None, false)?.as_str().unwrap().to_string();
    let sealed = spaces::create(&v, "Secret", Some(&open), true)?.as_str().unwrap().to_string();
    let inner = spaces::create(&v, "Pièces", Some(&sealed), false)?.as_str().unwrap().to_string();
    let public = v.note_in("Lina Morin est responsable du projet Atlas. Le tarif du projet Atlas est de 100 euros.", Some(&open))?;
    let hidden = v.note_in("Nora Vidal est responsable du projet Zircon. Le tarif du projet Zircon est de 900 euros.", Some(&inner))?;
    let engine = Engine::new(dir.path().into(), dir.path().join("missing"));
    // Depuis « Tout le coffre » et depuis le parent : rien de l'Espace isolé, nulle part.
    for scope in [None, Some(open.as_str())] {
        for (what, value) in [
            ("liste", v.list_in(scope)?),
            ("graphe", graph::scoped(&v, scope)?),
            ("faits", evidence::list(&mut v, scope)?),
            ("question", retrieval::ask_in(&v, &engine, "tarif projet Zircon Nora", None, scope)?["hits"].clone()),
        ] {
            let text = value.to_string();
            // Pas « 900 » seul : ces trois chiffres tombent parfois par hasard dans un identifiant.
            assert!(!text.contains("Zircon") && !text.contains("Nora") && !text.contains("900 euros") && !text.contains(&hidden), "fuite {what}: {text}");
        }
    }
    // Depuis l'intérieur : rien de l'extérieur.
    for scope in [Some(sealed.as_str()), Some(inner.as_str())] {
        let all = format!("{}{}{}{}", v.list_in(scope)?, graph::scoped(&v, scope)?, evidence::list(&mut v, scope)?,
            retrieval::ask_in(&v, &engine, "tarif projet Atlas", None, scope)?["hits"]);
        assert!(all.contains("Zircon") && !all.contains(&public) && !all.contains("100 euros"), "{all}");
    }
    // Un même fichier de l'autre côté n'est pas signalé « déjà présent ».
    let (a, new_a) = v.import_in("x.txt", b"Contenu commun", now(), Some(&inner))?;
    let (b, new_b) = v.import_in("x.txt", b"Contenu commun", now(), None)?;
    assert!(new_a && new_b && a != b);
    // Un carnet ne copie rien à travers la cloison.
    let cid = v.document(&hidden)?["passages"][0].clone();
    let request = json!({"question":"Zircon","entries":[{"text":"x","quote":cid["text"],"source":hidden,"cid":cid["cid"]}]});
    assert!(spaces::notebook(&mut v, &request, None).is_err());
    let notebook = spaces::notebook(&mut v, &request, Some(&inner))?.as_str().unwrap().to_string();
    // Sortir un dépôt demande une confirmation et coupe les citations croisées.
    let asked = spaces::move_item(&mut v, &hidden, None, false)?;
    assert!(asked["confirm"].as_str().unwrap().contains("carnet"), "{asked}");
    assert!(!v.list_in(None)?.to_string().contains(&hidden));
    assert!(spaces::move_item(&mut v, &hidden, None, true)?.is_null());
    assert!(v.list_in(None)?.to_string().contains(&hidden));
    assert!(v.document(&notebook)?["refs"][0]["source"].is_null());
    // Retirer l'isolement demande aussi une confirmation.
    assert!(spaces::isolate(&mut v, &sealed, false, false)?["confirm"].is_string());
    assert!(!v.list_in(None)?.to_string().contains(&notebook));
    spaces::isolate(&mut v, &sealed, false, true)?;
    assert!(v.list_in(None)?.to_string().contains(&notebook));
    Ok(())
}

#[test]
fn corrected_links_and_notes_survive_reopening() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (v, _) = Vault::create(dir.path(), "0088")?;
    let mut v = v;
    v.note("Lina Morin est responsable du projet Atlas. Léa travaille chez Rivage.")?;
    v.note("Le projet Atlas et le projet Boussole sont revus ensemble.")?;
    let edges = |v: &Vault| -> Result<Vec<(String, String)>> {
        Ok(graph::scoped(v, None)?["edges"].as_array().unwrap().iter().filter(|e| e["kind"] != "mentions")
            .map(|e| (e["kind"].as_str().unwrap().to_string(), e["status"].as_str().unwrap().to_string())).collect())
    };
    let before = edges(&v)?;
    assert!(before.contains(&("responsable".into(), "proposé".into())), "{before:?}");
    assert!(before.contains(&("together".into(), "".into())), "{before:?}");
    let all = graph::scoped(&v, None)?;
    let role = all["edges"].as_array().unwrap().iter().find(|e| e["kind"] == "responsable").unwrap().clone();
    let (source, target) = (role["source"].clone(), role["target"].clone());
    graph::review_link(&v, None, &json!({"source":source,"target":target,"kind":"responsable","state":"rejeté"}))?;
    graph::review_link(&v, None, &json!({"source":source,"target":target,"kind":"pilote","state":"ajouté"}))?;
    spaces::save_notes(&v, None, "À relire lundi", "")?;
    assert!(spaces::save_notes(&v, None, "écrasement", "").is_err());
    drop(v);
    let v = Vault::open(dir.path(), "0088", false)?;
    let after = edges(&v)?;
    assert!(!after.iter().any(|e| e.0 == "responsable"), "{after:?}");
    assert!(after.contains(&("pilote".into(), "ajouté".into())), "{after:?}");
    assert_eq!(spaces::page(&v, None)?["notes"], "À relire lundi");
    Ok(())
}

#[test]
#[ignore = "Requires the entity model under .build/models/entities"]
fn safety_import_identical_and_bad_hash() -> Result<()> {
    let tmp=tempfile::tempdir()?;
    let models=tmp.path().join("models");
    let pack=models.join("entities");
    let catalog=engine::catalog();
    for file in catalog["entities"]["files"].as_array().unwrap(){
        let rel=file["name"].as_str().unwrap();
        let dst=pack.join(rel);
        fs::create_dir_all(dst.parent().unwrap())?;
        fs::hard_link(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.build/models/entities").join(rel),dst)?;
    }
    let engine=Engine::new(tmp.path().into(),models.clone());
    engine.import_local(&models)?;
    assert!(engine.installed("entities"));
    fs::remove_file(pack.join(".installed"))?;
    let bad=tmp.path().join("bad/entities");
    fs::create_dir_all(&bad)?;
    let first=catalog["entities"]["files"][0]["name"].as_str().unwrap();
    fs::create_dir_all(bad.join(first).parent().unwrap())?;
    fs::write(bad.join(first),b"incorrect")?;
    let previous=fs::read(pack.join(first))?;
    assert!(engine.import_local(bad.parent().unwrap()).is_err());
    assert_eq!(fs::read(pack.join(first))?,previous);
    assert!(!engine.installed("entities"));
    Ok(())
}
#[test]
fn safety_restore_leaves_v5_unchanged() -> Result<()> {
    use sha2::{Digest,Sha256};
    let tmp=tempfile::tempdir()?;
    let src=tmp.path().join("backup");let dst=tmp.path().join("restored");
    fs::create_dir(&dst)?;
    let (mut v,_)=Vault::create(&src,"0042")?;
    let (item,_)=v.import("exemple.txt",b"contenu original",now())?;
    v.db.execute_batch("DROP VIEW space_domain; DROP VIEW sealed_spaces; DROP VIEW space_tree;
        ALTER TABLE spaces DROP COLUMN isolated; DROP TABLE space_pages; DROP TABLE graph_links;
        CREATE VIEW space_tree AS SELECT id AS ancestor,id AS child FROM spaces; PRAGMA user_version=5;")?;
    drop(v);
    let snapshot=|| -> Result<std::collections::BTreeMap<PathBuf,String>> {
        let mut result=std::collections::BTreeMap::new();
        for file in walkdir::WalkDir::new(&src) {
            let file=file?;
            if file.file_type().is_file(){result.insert(file.path().strip_prefix(&src)?.to_owned(),hex::encode(Sha256::digest(fs::read(file.path())?)));}
        }
        Ok(result)
    };
    let before=snapshot()?;
    assert!(restore_copy(&src,&dst,"xxxx",false).is_err());
    assert_eq!(snapshot()?,before);
    let restored=restore_copy(&src,&dst,"0042",false)?;
    assert_eq!(restored.source(&item)?.2,b"contenu original");
    assert_eq!(snapshot()?,before);
    Ok(())
}
#[test]
fn safety_isolation_keeps_provenance() -> Result<()> {
    let tmp=tempfile::tempdir()?;
    let (mut v,_)=Vault::create(tmp.path(),"0042")?;
    let folder=spaces::create(&v,"Dossier",None,false)?.as_str().unwrap().to_owned();
    let item=v.note_in("Contenu à citer.",Some(&folder))?;
    let p=v.document(&item)?["passages"][0].clone();
    let book=spaces::notebook(&mut v,&json!({"question":"Mon dossier","entries":[{"text":"Copie","source":item,"cid":p["cid"],"quote":p["text"]}]}),None)?.as_str().unwrap().to_owned();
    let before=v.document(&book)?;
    for isolated in [true,false]{
        let msg=spaces::isolate(&mut v,&folder,isolated,false)?;
        assert!(msg["confirm"].as_str().unwrap_or("").contains(before["title"].as_str().unwrap()));
        spaces::isolate(&mut v,&folder,isolated,true)?;
        let after=v.document(&book)?;
        assert_eq!(before["body"],after["body"]);
        assert_eq!(after["refs"][0]["source"].is_null(),isolated);
        assert_eq!(v.db.query_row("SELECT source FROM notebook_refs WHERE item=?1",[&book],|r|r.get::<_,String>(0))?,item);
    }
    spaces::isolate(&mut v,&folder,true,true)?;
    let moving=spaces::move_item(&mut v,&item,None,false)?;
    assert!(moving["confirm"].as_str().unwrap().contains(before["title"].as_str().unwrap()));
    spaces::move_item(&mut v,&item,None,true)?;
    assert_eq!(v.document(&book)?["refs"][0]["source"],item);
    Ok(())
}
#[test]
fn older_vault_reindexes_its_tables() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut v, _) = Vault::create(dir.path(), "0099")?;
    let (id, _) = v.import("stock.md", b"projet,valeur\nAtlas,3", now())?;
    let p=v.document(&id)?["passages"][0].clone();
    let book=spaces::notebook(&mut v,&json!({"question":"Quantité","entries":[{"text":"Trois","source":id,"cid":p["cid"],"quote":p["text"]}]}),None)?.as_str().unwrap().to_owned();
    v.db.execute("INSERT INTO sourced_facts(item,page,start,quote,kind,fields,review) VALUES(?1,0,0,?2,'quantité','{}','confirmé')",params![id,p["text"].as_str().unwrap()])?;
    // Rejoue l'état d'un coffre en version 5, où un CSV était un texte déjà prêt.
    v.db.execute_batch("UPDATE items SET original='stock.csv';
        DROP VIEW space_domain; DROP VIEW sealed_spaces; DROP VIEW space_tree;
        ALTER TABLE spaces DROP COLUMN isolated; DROP TABLE space_pages; DROP TABLE graph_links;
        CREATE VIEW space_tree AS SELECT id AS ancestor,id AS child FROM spaces;
        PRAGMA user_version=5;")?;
    drop(v);
    let mut v = Vault::open(dir.path(), "0099", false)?;
    let doc = v.document(&id)?;
    assert_eq!((doc["kind"].as_str(), doc["status"].as_str()), (Some("tableau"), Some("pending")));
    assert_eq!(v.source(&id)?.2, b"projet,valeur\nAtlas,3");
    let after=if let Some(resources)=std::env::var_os("COFFRE_QA_PACKAGED_RESOURCES") {
        let engine=Engine::new(resources.into(),dir.path().join("sans-modeles"));
        let (kind,name,data)=v.source(&id)?;
        let output=engine.worker(json!({"op":"extract","kind":kind,"name":name,"data":encoded(&data)}))?;
        let rows=serde_json::from_value::<Vec<Passage>>(output.get("passages").unwrap_or(&output).clone())?;
        assert!(rows.iter().any(|r|r.text.contains("Atlas") && r.text.contains("ligne 2")));
        rows
    } else {vault::plain_passages("Ligne 2 · projet : Atlas · valeur : 3")};
    v.finish(&id,&after)?;
    assert_eq!(v.document(&book)?["refs"][0]["needsReview"],true);
    let facts=evidence::list(&mut v,None)?;
    assert!(facts[0]["cid"].is_null());
    assert_eq!(facts[0]["review"],"confirmé");
    Ok(())
}

#[test]
#[ignore = "Requires local production models and the packaged sidecars"]
fn spoken_date_is_found_whatever_the_wording() -> Result<()> {
    let project = Path::new(env!("CARGO_MANIFEST_DIR"));
    let engine = Engine::new(project.join("resources"), project.join("../.build/models"));
    let root = tempfile::tempdir()?;
    let (mut v, _) = Vault::create(root.path(), "essai dates")?;
    let spoken = v.note("Je vais être livré le cinq décembre.")?;
    v.note("Bon, c'est possible que là il n'arrive pas à faire le lien. Je ne comprends pas comment tout fonctionne et pourquoi là ça marche pas.")?;
    while retrieval::enrich(&mut v, &engine, "search")? {}
    let mut failures = Vec::new();
    for question in ["quand la livraison ?", "Quand est la livraison ?", "quand je suis livré ?", "Quelle est la date de livraison ?"] {
        let a = retrieval::ask(&v, &engine, question, None)?;
        println!("{question} -> {} {}", a["mode"], a["lines"]);
        if a["mode"] != "answer" || a["hits"][0]["id"] != spoken || !a["lines"].to_string().contains("décembre") {
            failures.push(format!("{question}: {a}"));
        }
    }
    for question in ["quand le paiement ?", "quand la réunion ?", "quand la livraison a-t-elle été annulée ?", "qui assure la livraison ?", "quelle est la couleur de la voiture ?"] {
        let a = retrieval::ask(&v, &engine, question, None)?;
        println!("{question} -> {} {}", a["mode"], a["lines"]);
        if a["mode"] == "answer" {
            failures.push(format!("{question}: réponse inventée {}", a["lines"]));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
    Ok(())
}

#[test]
fn space_color_is_validated_and_leaves_with_its_space() {
    let root = tempfile::tempdir().unwrap();
    let mut v = Vault::create(&root.path().join("coffre"), "1234").unwrap().0;
    let parent = crate::spaces::create(&v, "Couleur", None, false).unwrap().as_str().unwrap().to_owned();
    let child = crate::spaces::create(&v, "Dedans", Some(&parent), false).unwrap().as_str().unwrap().to_owned();
    for bad in ["rouge", "#12345", "#12345g", "#123456; x", "#éééa"] {
        assert!(crate::spaces::set_color(&v, &parent, bad).is_err(), "{bad}");
    }
    assert!(crate::spaces::set_color(&v, "absent", "#123456").is_err());
    crate::spaces::set_color(&v, &parent, "#123456").unwrap();
    crate::spaces::set_color(&v, &child, "#ABCDEF").unwrap();
    assert_eq!(crate::spaces::list(&v).unwrap()[0]["color"], "#123456");
    crate::spaces::set_color(&v, &parent, "").unwrap();
    assert!(crate::spaces::list(&v).unwrap()[0]["color"].is_null());
    crate::spaces::delete(&mut v, &parent, false).unwrap();
    let left: u32 = v.db.query_row("SELECT count(*) FROM meta WHERE key LIKE 'space_color:%'", [], |r| r.get(0)).unwrap();
    assert_eq!(left, 0);
}

#[test]
fn renaming_and_deleting_spaces_never_loses_kept_deposits() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let (mut v, _) = Vault::create(&tmp.path().join("coffre"), "0042")?;
    let space = |v: &Vault, name: &str, parent: Option<&str>| -> Result<String> {
        Ok(crate::spaces::create(v, name, parent, false)?.as_str().unwrap().to_string())
    };
    let top = space(&v, "Atos", None)?;
    let middle = space(&v, "Clients", Some(&top))?;
    // Même nom que son parent : le remonter ne doit pas heurter le dossier en cours de suppression.
    let leaf = space(&v, "Clients", Some(&middle))?;
    space(&v, "Autre", None)?;
    let kept = v.note_in("Note du dossier Clients", Some(&middle))?;
    let deep = v.note_in("Note du sous-dossier", Some(&leaf))?;
    assert!(crate::spaces::rename(&v, &top, "autre").is_err());
    crate::spaces::rename(&v, &top, "ATOS")?;
    assert_eq!(crate::spaces::contents(&v, &top)?["items"], 2);
    crate::spaces::delete(&mut v, &middle, true)?;
    assert_eq!(v.list_in(Some(&top))?.as_array().unwrap().len(), 2);
    assert!(v.document(&kept).is_ok());
    let (blob, _) = v.import_in("preuve.txt", b"contenu", crate::vault::now(), Some(&leaf))?;
    crate::spaces::delete(&mut v, &top, false)?;
    for id in [kept, deep, blob] {
        assert!(v.document(&id).is_err());
    }
    assert_eq!(std::fs::read_dir(v.dir.join("blobs"))?.count(), 0);
    assert_eq!(crate::spaces::list(&v)?.as_array().unwrap().len(), 1);
    Ok(())
}

#[test]
fn a_model_copy_with_a_wrong_fingerprint_is_refused() -> Result<()> {
    // Même contrôle que le test ci-dessus, sans les vrais poids : il tourne partout, CI comprise.
    let tmp = tempfile::tempdir()?;
    let models = tmp.path().join("models");
    let engine = Engine::new(tmp.path().into(), models.clone());
    let catalog = engine::catalog();
    let first = catalog["entities"]["files"][0]["name"].as_str().unwrap();
    let bad = tmp.path().join("bad/entities");
    fs::create_dir_all(bad.join(first).parent().unwrap())?;
    fs::write(bad.join(first), b"incorrect")?;
    let refused = engine.import_local(bad.parent().unwrap()).unwrap_err().to_string();
    assert!(refused.contains("Empreinte incorrecte"), "{refused}");
    assert!(!engine.installed("entities"));
    assert!(!models.join("entities").join(first).exists());
    assert!(engine.import_local(&tmp.path().join("vide")).is_err());
    Ok(())
}

#[test]
fn plain_exports_and_backups_never_land_inside_the_vault() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path().join("coffre");
    let (_v, _) = Vault::create(&dir, "0042")?;
    let outside = tmp.path().join("dehors");
    fs::create_dir(&outside)?;
    // Fichier pas encore créé, dans un sous-dossier absent, à travers `.` : toujours dans le coffre.
    for target in [dir.join("export.pdf"), dir.join("blobs/x.pdf"), dir.join("absent/plus/loin.txt"), dir.join("./x.txt"), dir.clone()] {
        assert!(inside(&target, &dir)?, "{}", target.display());
    }
    // `..` qui ne peut pas être résolu : refusé par prudence.
    assert!(inside(&dir.join("absent/../../dehors/x.txt"), &dir)?);
    for target in [outside.join("export.pdf"), outside.clone(), tmp.path().join("nouveau/export.pdf"), tmp.path().join("coffre-voisin/x")] {
        assert!(!inside(&target, &dir)?, "{}", target.display());
    }
    #[cfg(unix)]
    {
        // Un lien vers le coffre ne contourne pas le contrôle.
        let link = tmp.path().join("raccourci");
        std::os::unix::fs::symlink(&dir, &link)?;
        assert!(inside(&link.join("export.pdf"), &dir)?);
    }
    Ok(())
}

#[test]
fn creating_a_space_twice_or_under_a_missing_parent_says_why() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let (v, _) = Vault::create(&tmp.path().join("coffre"), "0042")?;
    let top = crate::spaces::create(&v, "Travail", None, false)?;
    let top = top.as_str().unwrap();
    for (name, parent) in [("travail", None), (" TRAVAIL ", None)] {
        let refused = crate::spaces::create(&v, name, parent, false).unwrap_err().to_string();
        assert!(refused.contains("déjà ce nom"), "{refused}");
    }
    // Le même nom reste possible ailleurs dans l'arbre.
    crate::spaces::create(&v, "Travail", Some(top), false)?;
    let refused = crate::spaces::create(&v, "Notes", Some("inconnu"), false).unwrap_err().to_string();
    assert!(refused.contains("parent"), "{refused}");
    assert_eq!(crate::spaces::list(&v)?.as_array().unwrap().len(), 2);
    Ok(())
}

#[test]
fn new_passwords_are_long_enough_but_old_short_ones_still_open() -> Result<()> {
    for weak in ["", "0042", "123456789", "aaaaaaaaaaaa"] {
        assert!(strong(weak).is_err(), "{weak}");
    }
    for good in ["ka-test-0042", "ma petite phrase", "éèêëàâäôöç"] {
        assert!(strong(good).is_ok(), "{good}");
    }
    // Un coffre créé avant la règle garde son code court.
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path().join("coffre");
    drop(Vault::create(&dir, "0042")?);
    assert!(Vault::open(&dir, "0042", false).is_ok());
    Ok(())
}

#[test]
fn ka_finds_the_vault_last_opened_as_coffre() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let (old, new) = (tmp.path().join(LEGACY_ID), tmp.path().join(APP_ID));
    fs::create_dir_all(&new)?;
    // Rien sous l'ancien nom : rien à reprendre.
    adopt_legacy(&new);
    assert!(!new.join("selection").exists());
    // Coffre par défaut de l'ancienne version.
    drop(Vault::create(&old.join("Mon coffre"), "0042")?);
    adopt_legacy(&new);
    assert_eq!(fs::read_to_string(new.join("selection"))?, old.join("Mon coffre").to_string_lossy());
    // Un choix déjà fait sous Ka n'est jamais remplacé.
    fs::write(new.join("selection"), "ailleurs")?;
    let elsewhere = tmp.path().join("Pro");
    drop(Vault::create(&elsewhere, "0042")?);
    fs::write(old.join("selection"), elsewhere.to_string_lossy().as_bytes())?;
    adopt_legacy(&new);
    assert_eq!(fs::read_to_string(new.join("selection"))?, "ailleurs");
    fs::remove_file(new.join("selection"))?;
    adopt_legacy(&new);
    assert_eq!(fs::read_to_string(new.join("selection"))?, elsewhere.to_string_lossy());
    Ok(())
}
