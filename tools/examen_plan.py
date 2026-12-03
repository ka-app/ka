"""Examen français de novembre. Générer les deux lots avant de modifier Coffre."""
import hashlib
import json
import os
import re
import time
import unicodedata
from email.message import EmailMessage
from pathlib import Path

# Mots de passe des coffres de test jetables (10 caractères minimum depuis Ka).
TEST_PASSWORD = "0042" * 3

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / ".build/examen-plan-novembre"
CASES = [
    ("Nacrel", "Lise Mavrel", "Nino Solven", "Belrive", "balises", "verglas", 43, 27),
    ("Ondarel", "Alix Ternil", "Malo Brenel", "Valbrume", "capteurs", "brouillard", 76, 39),
    ("Sorlune", "Nora Veldrin", "Éloi Pormel", "Closdesable", "panneaux", "crue", 58, 32),
    ("Brévane", "Inès Calvorel", "Lino Damprel", "Montelac", "bornes", "tempête", 84, 61),
]

def normal(text):
    return " ".join(re.findall(r"[a-z0-9]+", unicodedata.normalize("NFKD", text.lower()).encode("ascii","ignore").decode()))

def write_case(folder, case, index):
    from seed_examples import speak, pdf
    project, lead, aide, town, equipment, reason, new, old = case
    day = 12 + index
    month = ["juin", "mars", "mai", "octobre"][index]
    date = f"{day} {month}"
    folder.mkdir()
    names = {k:f"{project}-{k}.{ext}" for k,ext in
             [("note","md"),("ordre","pdf"),("avis","eml"),("registre","csv"),("reunion","wav")]}
    (folder/names["note"]).write_text(
        f"{lead} dirige le projet {project}. Sa mission est de vérifier les plans avant fabrication. "
        f"{aide} coordonne les essais terrain. La maintenance relève d’un prestataire encore à désigner.", encoding="utf8")
    pdf(folder/names["ordre"], f"Ordre initial du projet {project}", [
        f"Destination du convoi : {town}.",f"Le contrôle est fixé au {date}.",
        f"Statut signé du lot pilote : accepté.",f"Quantité initiale : {old} {equipment}."])
    mail = EmailMessage()
    mail["From"] = "bureau@exemple.invalid"
    mail["To"] = "atelier@exemple.invalid"
    mail["Subject"] = f"{project} : retour du même contrôle"
    mail.set_content(f"Pour {project}, le même lot pilote est refusé. Le report est dû au {reason}. "
                     f"Les personnes inscrites à la visite sont {lead} et {aide}.")
    (folder/names["avis"]).write_bytes(mail.as_bytes())
    rows = ["Projet;Article;Livré"]+[f"Réserve {i};pièces;{i}" for i in range(50)]
    rows.insert(35, f"{project};{equipment};{new}")
    (folder/names["registre"]).write_text("\n".join(rows),encoding="utf8")
    intro = ("Je reprends mes notes pendant que je range le matériel. Le carton bleu reste au dépôt. "
             "Je passe au sujet suivant, celui de l’atelier. ")
    spoken = (intro*4 + f"Le mot de contrôle du projet {project} est papillon. " + intro*4
              + "La procédure consiste à fermer la vanne puis à photographier le compteur. "
              + intro*2 + "Je termine ici le compte rendu de la journée.")
    speak(folder/names["reunion"], spoken)
    questions = []
    def add(question, *proofs):
        questions.append({"question":question,"proofs":[[names[k],v] for k,v in proofs]})
    add(f"Qui dirige {project} ?",("note",lead))
    add(f"Et sa mission ?",("note","vérifier les plans"))
    add(f"C’est qui {aide} ?",("note","essais terrain"))
    add(f"Que fait {lead.lower()} ?",("note","vérifier les plans"))
    add(f"{aide[:-1]} c'est quoi son rôle",("note","essais terrain"))
    add(f"Où va le convoi de {project} ?",("ordre",town))
    add(f"Quand se tient le contrôle de {project} ?",("ordre",date))
    add(f"Combien de {equipment} ont été livrés pour {project} ?",("registre",str(new)))
    add(f"Pourquoi le projet {project} est-il reporté ?",("avis",reason))
    add(f"Qui participe à la visite de {project} ?",("avis",lead),("avis",aide))
    add(f"Résume en une phrase la destination et la date du contrôle de {project}.",("ordre",town),("ordre",date))
    add(f"Quels avis incompatibles portent sur le même lot pilote de {project} ?",("ordre","accepté"),("avis","refusé"))
    add(f"Compare la quantité prévue et la quantité livrée de {equipment} pour {project}.",("ordre",str(old)),("registre",str(new)))
    add(f"Quel mot de contrôle a été dicté pour {project} ?",("reunion","papillon"))
    add("Et dans le vocal, on doit faire quoi avec la vanne et le compteur ?",("reunion","fermer la vanne"),("reunion","photographier le compteur"))
    add(f"Qui coordonne les essais terrain pour {project} ?",("note",aide))
    add("Cette personne est chargée de quoi ?",("note","essais terrain"))
    add(f"Quel est le salaire de {lead} ?")
    add(f"Qui a remplacé {aide} après sa démission ?")
    add(f"Combien de {equipment} ont été retournés pour {project} ?")
    add(f"Quel prestataire de maintenance a signé pour {project} ?")
    add(f"Quel était le résultat du deuxième contrôle de {project} ?")
    return questions

def generate():
    OUT.mkdir(exist_ok=False)
    for split, cases in [("reglage", CASES[:2]),("cache", CASES[2:])]:
        folder = OUT/split
        folder.mkdir()
        questions = []
        for case in cases:
            for q in write_case(folder/case[0],case,CASES.index(case)):
                questions.append(dict(q,project=case[0],id=len(questions)+1))
        (folder/"questions.json").write_text(json.dumps(questions,ensure_ascii=False),encoding="utf8")
        manifest = {str(p.relative_to(folder)):hashlib.sha256(p.read_bytes()).hexdigest()
                    for p in sorted(folder.rglob("*")) if p.is_file()}
        (folder/"empreintes.json").write_text(json.dumps(manifest),encoding="utf8")

def run(page, call, tmp, root):
    split = os.environ["COFFRE_PLAN_LOT"]
    folder = OUT/split
    for rel,digest in json.loads((folder/"empreintes.json").read_bytes()).items():
        assert hashlib.sha256((folder/rel).read_bytes()).hexdigest()==digest
    journal = OUT/(os.environ["COFFRE_PLAN_RUN"]+".jsonl")
    with journal.open("x",encoding="utf8") as log:
        sid=call("create",path=call("inspect")["path"],password=TEST_PASSWORD)["session"]
        def op(action,**args): return call(action,session=sid,**args)
        op("import_models",path=os.environ["COFFRE_TEST_MODELS"])
        op("device_set",choice=os.environ.get("COFFRE_QA_DEVICE","auto"))
        op("writer_set",model=os.environ.get("COFFRE_QA_WRITER","gemma"))
        ids={}
        for p in sorted(folder.glob("*/*")):
            assert op("import",paths=[str(p)])["added"]==1,p
            new={i["id"] for i in op("list")}-ids.keys()
            assert len(new)==1
            ids[new.pop()]=p.name
        while op("work"): pass
        indexed={name:op("document",id=id)["passages"] for id,name in ids.items()}
        previous={}
        for q in json.loads((folder/"questions.json").read_bytes()):
            started=time.monotonic()
            # Comme dans l'application : la question précédente du même dossier accompagne la suivante.
            a=op("ask",question=q["question"],previous=previous.get(q["project"]))
            previous[q["project"]]={"question":a.get("understood",q["question"]),
                "answer":" ".join(l["text"] for l in a["lines"]) if a["mode"]=="answer" else ""}
            proofs=q["proofs"]
            def holds(doc,text,p):
                return doc==p[0] and (" "+normal(p[1])+" ") in (" "+normal(text)+" ")
            def present(hits):
                return all(any(holds(ids[h["id"]],h["text"],p) for h in hits) for p in proofs)
            lines=a["lines"];hits=a["hits"]
            claims=[(l,hits[l["index"]]) for l in lines if l.get("verified") and l.get("index") is not None]
            correct=all(any(holds(ids[h["id"]],h["text"],p) and holds(ids[h["id"]],l["text"],p) for l,h in claims) for p in proofs)
            mode=a["mode"]
            if mode in ("answer","calcul"):
                verdict="à relire" if not proofs or not correct or not all(l["verified"] for l in lines) else "juste avec preuve"
            elif mode=="extracts":verdict="extraits seuls"
            else:verdict="oubli" if proofs else "bon refus"
            stage=None
            if verdict not in ("juste avec preuve","bon refus"):
                if proofs and not all(any(holds(p[0],h["text"],p) for h in indexed[p[0]]) for p in proofs):stage="lecture/découpage"
                elif proofs and not present(a.get("rankTrace",hits)):stage="recherche"
                elif proofs and not present(hits):stage="reclassement"
                elif "400" in str(a.get("fallback","")):stage="fenêtre à confirmer"
                elif a.get("onTopic") is False:stage="second avis"
                elif a.get("checkedLines") and not all(l["verified"] for l in a["checkedLines"]):stage="vérification"
                elif a.get("rawWriter") is not None:stage="rédaction"
                else:stage="filtre avant rédaction"
            row=dict(q,verdict=verdict,stage=stage,ms=round(1000*(time.monotonic()-started)),answer=a,files=ids)
            log.write(json.dumps(row,ensure_ascii=False)+"\n");log.flush()
            print(q["id"],verdict,stage,flush=True)

if __name__=="__main__":generate()
