"""Exercise the installed Rust IPC pipeline on a disposable French exam vault."""
import json
import statistics
import time
from pathlib import Path
from examen_preuves import ROOT, build, norm

# Mots de passe des coffres de test jetables (10 caractères minimum depuis Ka).
TEST_PASSWORD = "0042" * 3

def exam(page, call, tmp, root):
    import os
    facts, questions = build()
    out = root / ".build/bench-speed"
    if run := os.environ.get("COFFRE_QA_RUN"):
        if not run.isidentifier():raise ValueError("Nom de série invalide")
        out=out/run
        out.mkdir(exist_ok=True)
    journal=out/"exam-app.jsonl"
    if journal.exists():
        raise FileExistsError(f"Série déjà enregistrée : {journal}. Choisir un nouveau nom pour un autre binaire.")
    path = call("inspect")["path"]
    sid = call("create", path=path, password=TEST_PASSWORD)["session"]
    assert call("writer_get", session=sid) == "gemma"
    if device := os.environ.get("COFFRE_QA_DEVICE"):
        call("device_set", session=sid, choice=device)
    print("Coffre temporaire créé. Import des modèles locaux.", flush=True)
    call("import_models",path=os.environ["COFFRE_TEST_MODELS"])
    call("writer_set",session=sid,model=os.environ.get("COFFRE_QA_WRITER","gemma"))
    print("Modèles vérifiés. Import des dossiers fictifs.", flush=True)
    sources, errors, scopes = {}, {}, {}
    ids=set()
    for qsplit in ["reglage","examen"]:
        scopes[qsplit]=call("space_create",session=sid,name=qsplit)
        for f in facts:
            if not f["file"].startswith(qsplit+"/"):continue
            try:
                call("import",session=sid,paths=[str(ROOT/f["file"])],space=scopes[qsplit])
                current={i["id"] for i in call("list",session=sid)}
                added=current-ids
                if len(added)==1:sources[added.pop()]=f["file"]
                else:errors[f["file"]]="Aucun nouvel identifiant (doublon ou format ignoré)"
                ids=current
            except Exception as e:errors[f["file"]]=str(e)
    (out/"exam-import.json").write_text(json.dumps(dict(errors=errors,sources=sources),ensure_ascii=False),encoding="utf8")
    print(f"{len(sources)} pièces importées, {len(errors)} échecs. Indexation.",flush=True)
    batches=0
    while call("work",session=sid):
        batches+=1
        if batches%20==0:print(f"Indexation : {batches} lots.", flush=True)
    # Reopen to evict all sidecars. Direct IPC leaves the UI at its locked screen.
    def reopen(s):
        call("lock",session=s)
        return call("unlock",path=path,password=TEST_PASSWORD)["session"]
    rows=[]
    for ix,q in enumerate(questions):
        cold=ix%9==0
        if cold:sid=reopen(sid)
        start=time.perf_counter()
        ans=call("ask",session=sid,space=scopes[q["split"]],question=q["question"])
        ms=1000*(time.perf_counter()-start)
        cited=[ans["hits"][l["index"]] for l in ans["lines"] if l.get("verified") and l.get("index") is not None]
        text=" ".join(l["text"] for l in ans["lines"])
        # Une ligne de tableau est réécrite avec ses titres : on exige alors chaque cellule.
        def holds(proof, text):
            parts = proof["passage"].split(",") if proof["file"].endswith(".csv") else [proof["passage"]]
            return all(norm(part) in norm(text) for part in parts)
        source_ok=all(any(sources.get(h["id"])==p["file"] and (p["page"] is None or h.get("page")==p["page"]) and holds(p,h["text"]) for h in cited) for p in q["proofs"])
        import re
        value_ok=all(re.search(r"(?<!\w)"+re.escape(norm(v))+r"(?!\w)",norm(text)) for v in q["values"])
        if q["kind"]=="absence":
            verdict="refus correct" if ans["mode"]=="missing" else "à vérifier"
        elif ans["mode"]=="missing":verdict="oubli"
        elif not source_ok:verdict="preuve absente ou incorrecte"
        elif not value_ok:verdict="valeur manquante"
        elif len(cited)==1 and norm(text).strip(". ")==norm(q["proofs"][0]["passage"]).strip(". "):verdict="juste"
        else:verdict="à vérifier"
        row=dict(id=q["id"],split=q["split"],cold=cold,ms=ms,timing=ans.get("timing",{}),verdict=verdict,text=text,source_ok=source_ok,value_ok=value_ok,
            mode=ans["mode"],question=q["question"],kind=q["kind"],written=ans.get("written"),proofs=[dict(file=sources.get(h["id"]),page=h.get("page"),start=h.get("start"),passage=h["text"]) for h in cited])
        rows.append(row)
        with journal.open("a",encoding="utf8") as log:log.write(json.dumps(row,ensure_ascii=False)+"\n")
        print(f"{q['id']} {verdict} ({ms/1000:.2f} s)", flush=True)
    from collections import Counter
    result={}
    for cold in (True,False):
        subset=[r for r in rows if r["cold"]==cold];timings={}
        for field in ["ms","sourcesReadyMs","retrievalMs","rankMs","writerMs","verifyMs"]:
            series=sorted([r.get(field,r["timing"].get(field)) for r in subset if field in r or field in r["timing"]])
            if series:timings[field]=[round(statistics.median(series)),round(series[int(.95*(len(series)-1))])]
        result["cold" if cold else "warm"]=timings
    result["control"]=Counter(r["verdict"] for r in rows if r["split"]=="examen")
    (out/"exam-app.json").write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding="utf8")
    print(json.dumps(result,ensure_ascii=False))
