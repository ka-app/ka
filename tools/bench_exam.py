"""Score the local exam, keeping threshold calibration separate by project."""
import json
import re
import statistics
import sys
import time
from pathlib import Path
from examen_preuves import build
import worker

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / ".build/bench-speed"
facts, questions = build()
def terms(text):
    return set(re.findall(r"\w+", text.casefold()))
def stats(rows, t):
    tp = sum(y and score >= t for y, score in rows)
    fp = sum(not y and score >= t for y, score in rows)
    fn = sum(y and score < t for y, score in rows)
    return dict(tp=tp,fp=fp,fn=fn,tn=len(rows)-tp-fp-fn)
def threshold(rows):
    def loss(t):
        counts = stats(rows,t)
        return (counts["fp"]*4+counts["fn"],-t)
    return min([i/100 for i in range(101)],key=loss)
def run_rank(key, folder):
    report={}
    for n in [40,20]:
        scores={}; times=[]; available=[]; retained=[]
        for q in questions:
            pool=[f for f in facts if f["file"].startswith(q["split"]+"/") and f["value"] is not None]
            pool.sort(key=lambda f: -len(terms(q["question"]) & terms(f["passage"])))
            top=pool[:n];start=time.perf_counter()
            vals=worker.inference({"op":"rank","question":q["question"],"texts":[f["passage"] for f in top]},folder)
            times.append(time.perf_counter()-start)
            scores.setdefault(q["split"],[]).append((q["kind"]!="absence",max(vals)))
            if q["split"]=="examen" and q["proofs"]:
                gold={p["id"] for p in q["proofs"]}
                available.append(gold<=set(f["id"] for f in top))
                retained.append(gold<=set(top[i]["id"] for i in sorted(range(len(vals)),key=lambda j:-vals[j])[:8]))
        t=threshold(scores["reglage"])
        report[n]=dict(threshold=t,test=stats(scores["examen"],t),all_gold_in_candidates=sum(available),all_gold_in_top8=sum(retained),n_positive=len(available),median_s=statistics.median(times),p95_s=sorted(times)[int(.95*(len(times)-1))])
    return report
def verify(pack):
    out={}
    for split in ["reglage","examen"]:
        pairs=[];ys=[]
        for f in facts:
            if not f["file"].startswith(split) or f["value"] is None or f["file"].endswith(".wav"):continue
            src=f["passage"];pairs.append([src,src]);ys.append(True)
            fake=re.sub(r"\d+",lambda m:str(int(m[0])+11),src,count=1)
            if fake==src:fake=src.replace("responsable","exclu").replace("inconnue","certaine")
            if fake==src:continue
            pairs.append([src,fake]);ys.append(False)
        scores=worker.inference({"op":"verify","texts":pairs},pack)
        out[split]=list(zip(ys,scores))
    t=threshold(out["reglage"])
    return {"seuil":t,"controle":stats(out["examen"],t),"actuel_0.37":stats(out["examen"],.37)}
if __name__=="__main__":
    key=sys.argv[1]
    folder={"bge":".build/models/rank","horizon":".build/bench-models/rank-horizon","lupe":".build/bench-models/lupe"}
    verifiers={"verify":".build/models/verify","verify_minilm":".build/bench-models/minilm-nli"}
    result=verify(ROOT/verifiers[key]) if key in verifiers else run_rank(key,ROOT/folder[key])
    (OUT/f"exam_{key}.json").write_text(json.dumps(result,indent=2))
    print(json.dumps(result))
