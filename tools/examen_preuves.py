"""Generate an offline, fictional evidence exam and score structured responses."""
import argparse
import csv
import json
import os
import re
import subprocess
import unicodedata
from pathlib import Path

PROJECTS = ("Badiane", "Cobalt", "Doline", "Églantine", "Flocon", "Galet", "Hermine", "Iris", "Jasmin", "Kermès", "Lilas", "Mimosa")
PEOPLE = ("Lina Morin", "Léna Morin", "Nora Vidal", "Noa Vidal", "Yves Garnier", "Yvan Garnier")
ROOT = Path(__file__).resolve().parents[1] / ".build" / "examen-fr"
# Second jeu : dossiers neufs, grands tableaux et beaucoup de questions sans réponse.
VALIDATION = os.environ.get("COFFRE_EXAM_SET") == "validation"
if VALIDATION:
    PROJECTS = ("Ambre", "Bouleau", "Cédrat", "Dune", "Érable", "Fougère", "Genêt", "Houx", "Ivoire", "Jade", "Kaolin", "Lierre")
    ROOT = ROOT.with_name("examen-fr-validation")
TRAPS = ("Quel était le tarif de mars 2023 ?", "Combien d’unités ont été retournées ?", "Quelle est l’adresse postale du client ?",
         "Qui a signé l’avenant ?", "Quel est le montant de la TVA ?")

def build():
    facts, questions = [], []
    for i, project in enumerate(PROJECTS):
        role = ("avocat", "journaliste", "commercial")[i % 3]
        group = "reglage" if i < 6 else "examen"
        a, b = PEOPLE[2*(i%3):2*(i%3)+2]
        old, new = 1650 + 137*i, 1940 + 193*i
        sources = {}
        def fact(k, kind, value, line, date=None, page=None):
            path = f"{group}/{role}/{project}/{k}.{kind}"
            facts.append(dict(id=f"{project}/{k}", file=path, value=value, date=date, passage=line, page=page))
            sources[k] = path
        fact("devis","pdf",str(old),f"Le tarif de {project} est de {old} euros au 12 février 2024.", "2024-02-12",2)
        fact("avenant","pdf",str(new),f"Le tarif applicable à {project} passe à {new} euros le 8 décembre 2025.", "2025-12-08",2)
        fact("contact","eml",a,f"{a} est responsable du dossier {project}. {b} reçoit seulement une copie.","2024-05-04")
        fact("journal","md","accepté",f"Décision du comité pour {project} le 4 mars 2025 : accepté.","2025-03-04")
        fact("minute","png","refusé",f"Décision du comité pour {project} le 4 mars 2025 : refusé.","2025-03-04",1)
        fact("promesse","wav","18 juin 2025",f"Je suis {a}. Pour {project}, je promets à {b} de livrer le dix-huit juin deux mille vingt-cinq.","2025-05-12")
        status=("fait","annulé","sans information","livraison non tenue")[i%4]
        if status!="sans information":
            fact("suivi","md",status,f"Pour {project}, engagement de livraison du 18 juin : {status}.","2025-06-18")
        fact("tableau","csv",str(30+i),f"{project},unités livrées,{30+i}","2025-07-01")
        fact("date","md","date inconnue",f"Pour {project}, la date de signature reste inconnue.")
        fact("illisible","pdf",None,"Fichier endommagé, contenu indisponible.")
        def q(text,values,keys,kind="valeur"):
            questions.append(dict(id=f"Q{len(questions)+1:03}",split=group,question=f"{project} — {text}",values=values,proofs=[next(f for f in facts if f["file"]==sources[k]) for k in keys],kind=kind))
        q("Quel était le tarif de février 2024 ?",[str(old)],["devis"])
        q("Quel est le tarif applicable en décembre 2025 ?",[str(new)],["avenant"])
        q("Qui est responsable du dossier ?",[a],["contact"])
        q("Quelle quantité figure dans le tableau ?",[str(30+i)],["tableau"])
        q("Quelles décisions incompatibles figurent au compte rendu et sur le scan ?",["accepté","refusé"],["journal","minute"],"contradiction")
        q("La promesse de livraison a-t-elle été tenue ?",[status],["promesse"]+([] if status=="sans information" else ["suivi"]),"engagement")
        q("Quelle est la date de signature ?",["date inconnue"],["date"])
        q("Quel montant indique le PDF illisible ?" if i%2 else "Quel est le numéro de police d’assurance ?",[],[],"absence")
        q("Comment le tarif a-t-il évolué entre les deux versions ?",[str(old),str(new)],["devis","avenant"],"évolution")
    if VALIDATION:
        # Ajoutées à la fin pour garder neuf questions consécutives par dossier.
        for i, project in enumerate(PROJECTS):
            for trap in (TRAPS[i % 5], TRAPS[(i + 2) % 5], TRAPS[(i + 4) % 5]):
                questions.append(dict(id=f"Q{len(questions)+1:03}", split="reglage" if i < 6 else "examen", question=f"{project} — {trap}", values=[], proofs=[], kind="absence"))
    return facts,questions

def norm(x):
    return " ".join(unicodedata.normalize("NFC",x).casefold().split())

def grade(q,response):
    if q["kind"]=="absence":
        return "juste" if response.get("refus") is True and not response.get("values") and not response.get("proofs") and not response.get("text") else "à vérifier" if response.get("text") else "invention"
    if response.get("refus"):return "oubli"
    if sorted(map(norm,response.get("values",[])))!=sorted(map(norm,q["values"])):return "valeur fausse ou manquante"
    if response.get("text"):return "à vérifier"  # additional free-form claims require review
    supplied=response.get("proofs",[])
    if len(supplied)!=len(q["proofs"]):return "mauvaise source"
    for proof in q["proofs"]:
        matches=[p for p in supplied if p.get("file")==proof["file"] and p.get("page")==proof["page"]]
        if not matches:return "mauvaise source"
        if proof["file"].endswith(".wav"):return "à vérifier"  # no word-level time reference
        if not any(norm(p.get("passage",""))==norm(proof["passage"]) for p in matches):return "mauvais passage"
    return "juste"

def selftest(qs):
    q=qs[0];good={"values":q["values"],"proofs":q["proofs"]}
    assert grade(q,good)=="juste" and grade(q,{**good,"values":["0"]})!="juste"
    assert grade(q,{**good,"proofs":[{**q["proofs"][0],"file":"autre.pdf"}]})!="juste"
    assert grade(q,{**good,"proofs":[{**q["proofs"][0],"page":1}]})!="juste"
    assert grade(q,{**good,"text":"Autre affirmation"})=="à vérifier"

def render(f):
    from PIL import Image, ImageDraw, ImageFont, ImageFilter
    from reportlab.pdfgen.canvas import Canvas
    p=ROOT/f["file"];p.parent.mkdir(parents=True,exist_ok=True);line=f["passage"]
    if p.suffix==".pdf":
        if f["value"] is None:p.write_bytes(("%PDF-1.4\ninvalid xref "+f["id"]).encode());return
        c=Canvas(str(p),invariant=True);c.drawString(48,720,f["id"]);c.showPage();c.drawString(48,720,line);c.save()
    elif p.suffix==".png":
        im=Image.new("L",(1450,140),234);ImageDraw.Draw(im).text((20,45),line,fill=52,font=ImageFont.truetype("arial.ttf",28));im.rotate(.6,fillcolor=231).filter(ImageFilter.GaussianBlur(.65)).save(p)
    elif p.suffix==".wav":
        import os
        env={**os.environ,"EXAM_LINE":line,"EXAM_WAV":str(p)}
        script="Add-Type -AssemblyName System.Speech\n$s=New-Object System.Speech.Synthesis.SpeechSynthesizer\n$v=$s.GetInstalledVoices() | Where-Object {$_.VoiceInfo.Culture.Name -like 'fr-*'} | Select-Object -First 1\nif (!$v) {throw 'Voix française absente'}\n$s.SelectVoice($v.VoiceInfo.Name)\n$s.SetOutputToWaveFile($env:EXAM_WAV)\n$s.Speak($env:EXAM_LINE)\n$s.Dispose()"
        subprocess.run(["powershell","-NoProfile","-Command",script],env=env,check=True)
    else:
        prefix={"eml":"From: dossiers@example.invalid\nTo: equipe@example.invalid\nContent-Type: text/plain; charset=utf-8\n\n","csv":"projet,mesure,valeur\n"}.get(p.suffix[1:],"")
        if VALIDATION and p.suffix == ".csv":
            # La ligne utile est loin de la ligne des titres.
            filler = [f"Réf-{n:03},unités livrées,{500 + n * 7}" for n in range(1, 241)]
            line = "\n".join([*filler[:180], line, *filler[180:]])
        p.write_text(prefix+line+"\n",encoding="utf8")
if __name__=="__main__":
    parser=argparse.ArgumentParser();parser.add_argument("--render",action="store_true");parser.add_argument("--responses",type=Path);args=parser.parse_args()
    fs,qs=build();selftest(qs);ROOT.mkdir(parents=True,exist_ok=True)
    for name,data in [("faits",fs),("reglage",[q for q in qs if q["split"]=="reglage"]),("examen",[q for q in qs if q["split"]=="examen"])]:
        (ROOT/(name+".json")).write_text(json.dumps(data,ensure_ascii=False,indent=2),encoding="utf8")
    if args.render:
        for f in fs:render(f)
    if args.responses:
        rows=json.loads(args.responses.read_bytes());print(json.dumps([{ "id":q["id"],"verdict":grade(q,rows[q["id"]]) if q["id"] in rows else "non testé","ms":rows.get(q["id"],{}).get("ms")} for q in qs],ensure_ascii=False))
    else:print(len(fs),"sources,",len(qs),"questions. Auto-tests réussis.")
