"""Local French NER fixture. Run each engine in its own Python environment."""
from pathlib import Path
import json, sys, time, statistics, psutil
ROOT=Path(__file__).resolve().parents[1]
engine=sys.argv[1]
names=["Flavien Gouillon","Élodie Martin","Anne-Marie Le Gall","Jean Dupont","Fatima Ben Ali","Sophie Bernard","Luc Moreau","Camille Petit"]
orgs=["MapLibre","Orange","SNCF","Institut Pasteur","Banque de France","Air France","France Télévisions","Renault"]
cities=["Paris","Saint-Malo","Lyon","Aix-en-Provence","Bordeaux","Lille","Toulouse","Nantes"]
texts=[]; gold=set(); rels=set()
for i,(p,o,c) in enumerate(zip(names,orgs,cities)):
    for text, known, employed in [
        (f"{p} travaille chez {o} à {c}.",[(p,"person"),(o,"organization"),(c,"location")],True),
        (f"À {c}, {p} a seulement lu le communiqué de {o}.",[(p,"person"),(o,"organization"),(c,"location")],False),
        (["Le dossier orange est sur la table.","La carte indique une route départementale.","La réunion est prévue jeudi.","Le train avait dix minutes de retard.","J’ai noté le montant du devis.","Il faut ouvrir le document.","Les travaux débutent au printemps.","Le siège est en bois."][i],[],False),
    ]:
        idx=len(texts);texts.append(text);gold.update((idx,*x) for x in known)
        if employed:rels.add((idx,p,o))
corpus = sys.argv[2] if len(sys.argv)>2 else "fixture"
if corpus=="wiki":
    documents=json.loads((ROOT/".build/bench-speed/wikiner-sample.json").read_bytes())
    texts=[row["text"] for row in documents]
    gold={(i,name,label) for i,row in enumerate(documents) for name,label in row["entities"]}
elif corpus=="exam":
    from examen_preuves import build, PEOPLE, PROJECTS
    texts=[f["passage"] for f in build()[0] if f["value"] is not None]
    # Person-only scoring: these are the only named people in the generated dossier.
    gold={(i,name,"person") for i,t in enumerate(texts) for name in PEOPLE if name in t}
labels=["person","organization","location"]; start=time.perf_counter()
if engine=="bert":
    sys.path.insert(0,str(ROOT/"tools"));import worker
    folder=ROOT/".build/models/entities";worker.onnx_model(folder)
    def get():
        return {(i,e["name"],{"PER":"person","LOC":"location","ORG":"organization"}[e["label"]]) for i,row in enumerate(worker.inference(dict(op="entities",texts=texts),folder)) for e in row}
else:
    import torch
    torch.set_num_threads(4);folder=ROOT/".build/bench-models"/engine
    if engine=="gliner25":
        from gliner2 import AutoExtractor
        model=AutoExtractor.from_pretrained(str(folder),map_location="cpu")
        def get():
            return {(i,e,k) for i,t in enumerate(texts) for k,l in model.extract_entities(t,labels)["entities"].items() for e in l}
        def pairs(t):
            r=model.extract_relations(t,["works_for"]);return r.get("relation_extraction",r).get("works_for",[])
    else:
        from gliformer import GLiFormer
        model=GLiFormer.from_pretrained(str(folder),load_tokenizer=True).cpu().eval()
        def get():
            return {(i,e["text"],e["label"]) for i,l in enumerate(model.predict_entities(texts,labels,threshold=.5,batch_size=8)) for e in l}
        def pairs(t):
            r=model.inference(t,joint_relations={"employment":{"entities":labels,"relations":["works_for"]}},threshold=.5)
            return [(p["head"]["text"],p["tail"]["text"]) for p in r["joint_relex"][0]]
def stats(pred,truth):
    tp=len(pred&truth);return dict(tp=tp,fp=len(pred-truth),fn=len(truth-pred),precision=tp/max(1,len(pred)),recall=tp/len(truth))
res={"startup_s":time.perf_counter()-start};times=[]
for _ in range(3):
    t=time.perf_counter();pred=get();times.append(time.perf_counter()-t)
if corpus=="exam":pred={x for x in pred if x[2]=="person"}
res.update(seconds=statistics.median(times),entities=stats(pred,gold),files_mb=sum(p.stat().st_size for p in folder.rglob("*") if p.is_file())/1e6)
if engine!="bert" and corpus=="fixture":
    relation={(i,a,b) for i,t in enumerate(texts) for a,b in pairs(t)};res["relations"]=stats(relation,rels)
res["peak_ws_mb"]=psutil.Process().memory_info().peak_wset/1e6
print(json.dumps(res),flush=True);(ROOT/".build/bench-speed"/f"ner_{engine}_{corpus}.json").write_text(json.dumps(res))
