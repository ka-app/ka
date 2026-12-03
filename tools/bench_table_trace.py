"""Trace the app's returned candidates on calibration projects only."""
import json
import os
from pathlib import Path
from examen_preuves import ROOT, build

# Mots de passe des coffres de test jetables (10 caractères minimum depuis Ka).
TEST_PASSWORD = "0042" * 3


def table_trace(page, call, tmp, root):
    label=os.environ["COFFRE_TABLE_RUN"]
    assert label.isidentifier()
    out=root/".build/bench-speed"/f"table_trace_{label}.jsonl"
    facts,questions=build()
    sid=call("create",path=call("inspect")["path"],password=TEST_PASSWORD)["session"]
    call("import_models",path=str(root/"Livraison/Modeles"))
    ids={}
    for f in facts:
        if not f["file"].startswith("reglage/"):continue
        call("import",session=sid,paths=[str(ROOT/f["file"])])
        for item in call("list",session=sid):
            ids.setdefault(item["id"],f["file"])
    while call("work",session=sid):pass
    with out.open("x",encoding="utf8") as stream:
        for q in questions:
            if q["split"]!="reglage":continue
            ans=call("ask",session=sid,question=q["question"])
            hits=[dict(rank=i+1,file=ids[h["id"]],text=h["text"],score=h.get("score"),anchor=h.get("anchor"),cid=h["cid"])
                  for i,h in enumerate(ans.get("rankTrace",ans["hits"]))]
            row=dict(id=q["id"],question=q["question"],mode=ans["mode"],timing=ans["timing"],candidates=hits,lines=ans["lines"],
                     raw=ans.get("rawWriter"),nli=ans.get("checkedLines"),on_topic=ans.get("onTopic"),weak=ans.get("weak"))
            stream.write(json.dumps(row,ensure_ascii=False)+"\n");stream.flush()
            print(q["id"],ans["mode"],hits[0]["score"] if hits else None,flush=True)
