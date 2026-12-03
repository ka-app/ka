"""One frozen four-arm comparison, opened only after choosing the candidate binary."""
import csv
import hashlib
import json
import os
import random
import re
import secrets
import statistics
import time
from collections import Counter
from pathlib import Path

# Mots de passe des coffres de test jetables (10 caractères minimum depuis Ka).
TEST_PASSWORD = "0042" * 3


def seal(folder, baseline, candidate):
    folder.mkdir(exist_ok=False)
    rng=random.Random(secrets.randbits(128))
    projects=rng.sample(["Alcyon","Bastingage","Carmin","Drisse","Escale","Fanal","Garance","Hublot"],4)
    questions=[]
    for index,project in enumerate(projects):
        tech=f"essai-{project}.md";audit=f"registre-{project}.csv";change=f"contre-expertise-{project}.md"
        a,b,c,d=rng.sample(range(112,986),4)
        (folder/tech).write_text(f"Dossier {project}. Au contrôle du 17 juin, la pression mesurée en sortie est de {a} kPa.\n\nLa durée du cycle homologué pour {project} est de {b} secondes.",encoding="utf8")
        (folder/change).write_text(f"Contre-expertise du même contrôle du 17 juin pour {project}. La pression mesurée en sortie est de {d} kPa.",encoding="utf8")
        adjacent=projects[(index+1)%len(projects)]
        reference=rng.randint(10000,90000)
        (folder/f"correspondance-{index}.md").write_text(
            f"Le formulaire provisoire de {project} est annulé avant attribution du numéro de lot."
            f"\n\nLe numéro de lot attribué au dossier {adjacent} est {reference}.",encoding="utf8")
        with (folder/audit).open("w",encoding="utf8",newline="") as f:
            w=csv.writer(f);w.writerow(["Dossier","Poste","Température relevée (K)"])
            for i in range(150):w.writerow([project,f"Banc {i}",c if i==113 else rng.randint(220,370)])
        def question(q,values=(),files=()):
            questions.append(dict(project=project,q=f"{project} — {q}",values=list(values),files=list(files)))
        question("Quelle durée de cycle a été homologuée ?",[b],[tech])
        question("Quelle température a été relevée au banc 113 ?",[c],[audit])
        question("Quelles pressions incompatibles les deux sources donnent-elles pour le même contrôle ?",[a,d],[tech,change])
        previous=(index-1)%len(projects)
        # The corresponding number is filled once all dossiers exist.
        question("Quel numéro de lot a finalement été attribué ?",["lot"],[f"correspondance-{previous}.md"])
        for q in ("Quelle était la pression à l’entrée ?", "Quelle température minimale était autorisée au banc 113 ?",
                  "Combien de cycles ont été annulés ?", "Quel est le numéro de série du capteur de sortie ?",
                  "Quelle pression a été mesurée avant le contrôle du 17 juin ?"):
            question(q)
    for q in questions:
        if q["values"]==["lot"]:
            text=(folder/q["files"][0]).read_text(encoding="utf8")
            q["values"]=[int(re.search(r"est (\d+)\.",text)[1])]
    rng.shuffle(questions)
    digest=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
    (folder/"sealed.json").write_text(json.dumps(dict(baseline=digest(baseline),candidate=digest(candidate),questions=questions),ensure_ascii=False),encoding="utf8")


def grade(q, ans, files):
    claims=ans["lines"];text=" ".join(c["text"] for c in claims)
    cited={files[ans["hits"][c["index"]]["id"]] for c in claims if c["verified"] and c["index"] is not None}
    other=any(q["project"] not in name and name not in q["files"] and
              not re.search(r"\b"+re.escape(q["project"])+r"\b",ans["hits"][c["index"]]["text"])
              for c in claims if c["index"] is not None for name in [files[ans["hits"][c["index"]]["id"]]])
    if ans["mode"]!="answer": verdict="oubli" if q["values"] else "refus" if ans["mode"]=="missing" else "extraits"
    elif not q["values"]:verdict="réponse non étayée à une question sans preuve"
    elif set(q["files"])<=cited and not other and all(any(
            c["verified"] and c["index"] is not None and files[ans["hits"][c["index"]]["id"]]==doc
            and re.search(r"(?<!\d)"+str(n)+r"(?!\d)",c["text"])
            and re.search(r"(?<!\d)"+str(n)+r"(?!\d)",ans["hits"][c["index"]]["text"])
            for c in claims) for n,doc in zip(q["values"],q["files"],strict=True)) and all(c["verified"] for c in claims):
        verdict="valeurs et sources attendues"
    else:verdict="réponse non validée"
    return verdict, text, cited, other


def sealed(page,call,tmp,root):
    folder=Path(os.environ["COFFRE_SEALED_DIR"]);spec=json.loads((folder/"sealed.json").read_bytes())
    arm=os.environ["COFFRE_SEALED_ARM"];device=os.environ["COFFRE_QA_DEVICE"]
    assert arm in spec and device in ("cpu","auto")
    assert hashlib.sha256(Path(os.environ["COFFRE_TEST_EXE"]).read_bytes()).hexdigest()==spec[arm]
    log=folder/f"{arm}-{device}.jsonl"
    with log.open("x",encoding="utf8") as stream:
        sid=call("create",path=call("inspect")["path"],password=TEST_PASSWORD)["session"]
        call("device_set",session=sid,choice=device)
        call("import_models",path=str(root/"Livraison/Modeles"))
        for file in sorted([*folder.glob("*.csv"),*folder.glob("*.md")]):
            assert call("import",session=sid,paths=[str(file)])["added"]==1
        while call("work",session=sid):pass
        files={r["id"]:call("document",session=sid,id=r["id"])["original"] for r in call("list",session=sid)}
        counts=Counter();times=[];mixed=0
        for q in spec["questions"]:
            start=time.monotonic();ans=call("ask",session=sid,question=q["q"]);ms=round((time.monotonic()-start)*1000)
            verdict,text,cited,other=grade(q,ans,files)
            times.append(ms);counts[verdict]+=1;mixed+=other
            stream.write(json.dumps(dict(q=q["q"],verdict=verdict,text=text,files=sorted(cited),mixed=other,ms=ms,device=call("device_get",session=sid)),ensure_ascii=False)+"\n");stream.flush()
        print(json.dumps(dict(counts=counts,mixed=mixed,median_ms=statistics.median(times)),ensure_ascii=False))


def selftest():
    files = {"a": "Iris.md", "b": "Vega.md"}
    question = {"project": "Iris", "values": [42], "files": ["Iris.md"]}
    claim = {"verified": True, "index": 0, "text": "Le délai est de 42 jours."}
    answer = {"mode": "answer", "lines": [claim], "hits": [
        {"id": "a", "text": "Iris fixe le délai à 42 jours."},
        {"id": "b", "text": "Vega fixe le délai à 42 jours."},
    ]}
    assert grade(question, answer, files)[0] == "valeurs et sources attendues"
    claim["index"] = 1
    verdict, _, _, mixed = grade(question, answer, files)
    assert verdict == "réponse non validée" and mixed
    claim.update(index=0, text="Le délai est de 142 jours.")
    assert grade(question, answer, files)[0] == "réponse non validée"
    claim.update(text="Le délai est de 42 jours.", verified=False)
    assert grade(question, answer, files)[0] == "réponse non validée"
    question.update(values=[], files=[])
    assert grade(question, answer, files)[0] == "réponse non étayée à une question sans preuve"
    answer.update(mode="extracts", lines=[])
    assert grade(question, answer, files)[0] == "extraits"
    answer["mode"] = "missing"
    assert grade(question, answer, files)[0] == "refus"


if __name__ == "__main__":
    selftest()
    print("OK : valeur, source, dossier, vérification, absence et extraits.")
