"""Additional flows for the Windows release smoke harness (isolated profiles)."""

import base64
import datetime as dt
import http.server
import json
import os
import re
from pathlib import Path
import shutil
import sqlite3
import ssl
import subprocess
import threading
import time
from playwright.sync_api import expect, Error

# Mots de passe des coffres de test jetables (10 caractères minimum depuis Ka).
TEST_PASSWORD = "0042" * 3


def proof_reader(page,call,tmp,root):
    fixture=root/".build/examen-fr/reglage/avocat/Badiane"
    path=call("inspect")["path"]
    sid=call("create",path=path,password=TEST_PASSWORD)["session"]
    assert not call("spaces",session=sid)
    names=["devis.pdf","contact.eml","tableau.csv"]
    assert call("import",session=sid,paths=[str(fixture/n) for n in names])["added"]==3
    while call("work",session=sid):pass
    for row in call("list",session=sid):
        doc=call("document",session=sid,id=row["id"])
        assert row["status"]=="ready" and doc["passages"],row
    call("lock",session=sid)
    page.reload()
    page.locator("#secret").fill(TEST_PASSWORD)
    page.get_by_role("button",name="Déverrouiller",exact=True).click()
    page.get_by_role("button",name="Espaces",exact=True).click()
    drawer=page.get_by_role("navigation",name="Choisir un espace")
    expect(drawer.get_by_role("button")).to_have_count(1)
    page.get_by_text("Nouvel espace",exact=True).click()
    page.get_by_placeholder("Ex. Projet Atlas").fill("Recette")
    page.get_by_role("button",name="Créer",exact=True).click()
    page.get_by_role("button",name="Espaces",exact=True).click()
    expect(drawer.get_by_role("button",name="Recette")).to_be_visible()
    drawer.get_by_role("button",name="Tout le coffre").click()
    page.get_by_text("devis",exact=True).first.click()
    page.get_by_role("button",name="Suivante",exact=True).click()
    panel=page.get_by_role("region",name="Document source")
    toggle=panel.get_by_role("button",name="Texte de la page",exact=False)
    expect(toggle).to_have_attribute("aria-expanded","false")
    toggle.click()
    p=panel.locator(".passages p").first
    expect(p).to_contain_text("Badiane")
    p.evaluate("""p=>{const walker=document.createTreeWalker(p,NodeFilter.SHOW_TEXT);
        let node;while((node=walker.nextNode()) && !node.textContent.includes('Badiane')){}
        if(!node)throw Error('Texte du projet introuvable');
        const pos=node.textContent.indexOf('Badiane');
        const r=new Range();r.setStart(node,pos);r.setEnd(node,pos+7);const s=getSelection();
        s.removeAllRanges();s.addRange(r);p.dispatchEvent(new MouseEvent('mouseup',{bubbles:true}));}""")
    panel.get_by_label("Type d’entité").select_option("PROJECT")
    panel.get_by_role("button",name="Enregistrer",exact=True).click()
    expect(panel.get_by_role("button",name="Badiane",exact=True)).to_be_visible()
    page.get_by_role("button",name="Graphe",exact=True).first.click()
    page.get_by_role("button",name="Faits sourcés",exact=True).click()
    expect(page.locator(".evidence-view h4").filter(has_text="1650")).to_be_visible()
    page.locator(".evidence-view").get_by_role("button",name="Confirmer",exact=True).first.click()
    expect(page.locator(".evidence-view article small").filter(has_text="confirmé")).to_be_visible()
    print("PASS : espace unique, création, trois formats, page suivante, annotation Projet et confirmation sourcée",flush=True)

def integrity(page,call,tmp,root):
    """Validate the exact packaged app through IPC on a disposable encrypted vault."""
    import hashlib
    path=call("inspect")["path"]
    sid=call("create",path=path,password=TEST_PASSWORD)["session"]
    space=call("space_create",session=sid,name="Équipe")
    source=call("note",session=sid,space=space,text="Le contrôle est prévu jeudi.")
    passage=call("document",session=sid,id=source)["passages"][0]
    book=call("notebook",session=sid,question="Suivi",entries=[dict(source=source,cid=passage["cid"],quote=passage["text"],text="Jeudi.")])
    original=call("document",session=sid,id=book)
    for isolated in [True,False]:
        prompt=call("space_isolate",session=sid,id=space,isolated=isolated)
        assert original["title"] in prompt["confirm"]
        call("space_isolate",session=sid,id=space,isolated=isolated,confirm=True)
        doc=call("document",session=sid,id=book)
        assert doc["body"]==original["body"] and (doc["refs"][0]["source"] is None)==isolated
    backup=Path(call("backup",session=sid,target=str(tmp)))
    def fingerprint():
        return {p.relative_to(backup):hashlib.sha256(p.read_bytes()).hexdigest() for p in backup.rglob("*") if p.is_file()}
    before=fingerprint()
    call("lock",session=sid)
    renamed=tmp/"Archive de la semaine"
    backup.rename(renamed)
    backup=renamed
    try:call("unlock",path=str(backup),password=TEST_PASSWORD)
    except Error as error:assert "Restaurer une sauvegarde" in str(error)
    else:raise AssertionError("Une sauvegarde renommée s’est ouverte en place.")
    assert fingerprint()==before
    try:call("restore",path=str(backup),target=str(tmp),password="incorrect")
    except Error:pass
    else:raise AssertionError("Un mot de passe erroné a ouvert le coffre.")
    assert fingerprint()==before
    restored=call("restore",path=str(backup),target=str(tmp),password=TEST_PASSWORD)
    assert call("document",session=restored["session"],id=book)["body"]==original["body"]
    assert fingerprint()==before
    print("PASS : consentement, provenance, copie restaurée, empreintes et refus du mot de passe.",flush=True)

def travel_scope(page, call, tmp, root):
    sid = call("create", path=call("inspect")["path"], password=TEST_PASSWORD)["session"]
    def op(action, **args):
        return call(action, session=sid, **args)
    op("import_models", path=str(root/"Livraison/Modeles"))
    parent = op("space_create", name="Travail")
    folder = op("space_create", name="Athos", space=parent)
    source = op("note", space=folder, text="Le 5 décembre, Léa Martin et Hugo Bernard iront ensemble à Paris pour le salon.")
    op("note", text="Je vais être livré le cinq décembre.")
    op("note", text="Mon bureau et mon écran vont être livrés le 5 décembre.")
    while op("work"): pass
    question = "Qui ira à Paris le 5 décembre ?"
    for isolated in (True, False):
        op("space_isolate", id=parent, isolated=isolated, confirm=True)
        for scope in (folder, None):
            result = op("ask", question=question, space=scope)
            visible = not isolated or scope == folder
            hits = [h["id"] for h in result["hits"]]
            print("isolé", isolated, "global" if scope is None else "Athos", result["mode"], "source présente", source in hits, flush=True)
            assert (source in hits) == visible
            if visible:
                assert result["mode"] == "answer" and any(
                    l["verified"] and hits[l["index"]] == source and "Martin" in l["text"] and "Bernard" in l["text"]
                    for l in result["lines"]), result["lines"]
            else:
                assert result["mode"] != "answer" and not result.get("focusedSpace")
    op("space_isolate", id=parent, isolated=True, confirm=True)
    op("lock")
    page.reload()
    page.locator("#secret").fill(TEST_PASSWORD)
    page.get_by_role("button", name="Déverrouiller", exact=True).click()
    page.get_by_label("Dépose ou demande").fill(question)
    page.get_by_role("button", name="Poser la question", exact=False).click()
    page.get_by_text("Quels espaces ont été recherchés ?", exact=True).click()
    expect(page.locator(".scope-details").filter(has_text="Quels espaces")).to_contain_text("Travail / Athos")
    expect(page.locator(".scope-details p").last).to_contain_text("Exclus par isolement")
    expect(page.locator(".sealed-notice")).to_contain_text("Travail / Athos")
    page.screenshot(path=str(root / ".build/interface-captures/recherche-isolee.png"))
    print("PASS : même question et source vérifiée, cloison héritée et explication à l’écran.")

def all_spaces(page, call, tmp, root):
    session = call("create", path=call("inspect")["path"], password=TEST_PASSWORD)["session"]
    call("import_models", path=str(root/"Livraison/Modeles"))
    def op(operation, **args):
        return call(operation, session=session, **args)
    archive = op("space_create", name="Archives")
    parent = op("space_create", name="Activités")
    child = op("space_create", name="Livraisons", space=parent)
    secret = op("space_create", name="Privé", isolated=True)
    hidden = op("note", space=secret, text="Le code de livraison du projet Atlas est 9999.")
    for i in range(56):
        op("note", space=archive, text=f"Code de livraison du projet Atlas. Formulaire vide numéro {i}.")
    source = op("note", space=child, text="Le code de livraison du projet Atlas est 7314. "
        + "Le transporteur le communique au chauffeur avant son arrivée sur le site. " * 4)
    q = "Quel est le code de livraison du projet Atlas ?"
    for scope in (child, None):
        a = op("ask", space=scope, question=q)
        ids = [h["id"] for h in a["hits"]]
        print("global" if scope is None else "sous-dossier", a["mode"], "source présente",source in ids,flush=True)
        assert hidden not in ids and any(l["verified"] and "7314" in l["text"] and
            ids[l["index"]] == source for l in a["lines"]), a["lines"]
    op("lock")
    page.reload()
    page.locator("#secret").fill(TEST_PASSWORD)
    page.get_by_role("button", name="Déverrouiller", exact=True).click()
    rail = page.get_by_role("navigation", name="Espaces")
    rail.get_by_role("button", name="Activités", exact=True).hover()
    rail.get_by_role("button", name="Déplier Activités").click()
    rail.get_by_role("button", name=re.compile("Livraisons")).click(button="right")
    menu = page.get_by_role("menu")
    expect(menu.get_by_role("menuitem")).to_have_count(3)
    assert menu.evaluate("""e=>{const s=getComputedStyle(e),b=e.getBoundingClientRect();
        return s.backgroundColor.startsWith('rgb(') && parseFloat(s.borderTopWidth)>=1 &&
        e.contains(document.elementFromPoint(b.x+b.width/2,b.y+b.height/2))}""")
    page.keyboard.press("Escape")
    expect(menu).to_have_count(0, timeout=3000)
    rail.get_by_role("button",name="Tout le coffre").click()
    expect(page.locator(".home-name")).to_have_text("Tout le coffre")
    assert page.locator("h1").evaluate("e=>!e.dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,cancelable:true}))")
    print("PASS : recherche globale, isolation, menu opaque au premier plan et clic droit hors dossier.")

def voice_menu(page, call, tmp, root):
    from seed_examples import speak
    path = call("inspect")["path"]
    sid = call("create", path=path, password=TEST_PASSWORD)["session"]
    parent = call("space_create", session=sid, name="Atelier")
    call("space_create", session=sid, name="Plans", space=parent)
    call("import_models", path=str(root/"Livraison/Modeles"))
    call("lock", session=sid)
    page.reload()
    page.locator("#secret").fill(TEST_PASSWORD)
    page.get_by_role("button", name="Déverrouiller", exact=True).click()
    rail = page.get_by_role("navigation", name="Espaces")
    rail.get_by_role("button", name="Atelier", exact=True).hover()
    rail.get_by_role("button", name="Déplier Atelier").click()
    rail.get_by_role("button", name=re.compile("Plans")).click(button="right")
    page.get_by_role("menuitem", name="Renommer").click()
    page.get_by_label("Nouveau nom").fill("Archives")
    page.get_by_label("Nouveau nom").press("Enter")
    rail.get_by_role("button", name=re.compile("Archives")).click(button="right")
    page.get_by_role("menuitem", name="Supprimer").click()
    page.get_by_role("alertdialog").get_by_role("button", name="Annuler").click()
    for index, sentence in enumerate(["Combien coûte le Vandal", "La livraison du colis est prévue vendredi."]):
        wav = tmp/f"phrase-{index}.wav"
        speak(wav, sentence)
        duration = page.evaluate("""async encoded => {
          const ctx = new AudioContext();
          const clip = await ctx.decodeAudioData(Uint8Array.from(atob(encoded), c=>c.charCodeAt(0)).buffer);
          navigator.mediaDevices.getUserMedia = async () => {
            await ctx.resume(); const source = ctx.createBufferSource();
            const output = ctx.createMediaStreamDestination();
            source.buffer=clip; source.connect(output); source.start(ctx.currentTime+0.25); return output.stream;
          }; return clip.duration;
        }""", base64.b64encode(wav.read_bytes()).decode())
        page.get_by_role("button", name="Vocal", exact=True).click()
        stop = page.get_by_role("button", name="Terminer", exact=True)
        stop.wait_for()
        time.sleep(duration + 0.65)
        stop.click()
        if index == 0:
            expect(page.locator(".reading h1")).to_contain_text(re.compile("combien", re.I), timeout=90000)
            page.get_by_role("button", name="Retour au champ").click()
            assert page.locator(".deposit-row").count() == 0
        else:
            expect(page.locator("main")).to_contain_text(re.compile("livraison", re.I), timeout=90000)
    print("PASS : menu sous-dossier, question Parakeet sans dépôt, information transcrite et conservée.")

def proof_response(page, call, tmp, root):
    """Exercise the delivered executable, model catalog and sidecars together."""
    sid = call("create", path=call("inspect")["path"], password=TEST_PASSWORD)["session"]
    call("import_models", path=str(root/"Livraison/Modeles"))
    source = call("note", session=sid, text="Le contrat Atlas fixe la date de livraison au 17 juin 2027.")
    call("note", session=sid, text="La société Rivage organise un atelier le 9 mars 2026 à Bordeaux.")
    while call("work", session=sid):
        pass
    answer = call("ask", session=sid, question="Quelle est la date de livraison du contrat Atlas ?")
    assert answer["mode"] == "answer", answer
    assert any(line["verified"] and "17 juin 2027" in line["text"] and
               answer["hits"][line["index"]]["id"] == source for line in answer["lines"]), answer
    absent = call("ask", session=sid, question="Quelle est la couleur du véhicule du projet Atlas ?")
    assert absent["mode"] in ("extracts", "missing") and not absent["lines"], absent
    assert absent["summary"] and "réponse" in absent["summary"]
    # Toujours un texte écrit par le modèle, jamais présenté comme prouvé, sans le mot technique du verdict.
    written = absent["written"]
    assert written["kind"] in ("check", "near", "missing") and written["lines"], absent
    assert not any(l["text"].startswith("INFO") or l.get("verified") for l in written["lines"]), written
    # Un retour garde ce qui a été affiché et les passages lus ; il s'exporte, puis s'efface.
    assert answer["read"] and written["read"], (answer, written)
    call("feedback_save", session=sid, id="essai", rating="down", reasons=["faux"], expected="",
         question="Quelle est la couleur du véhicule du projet Atlas ?", answer=absent)
    out = call("feedback_export", session=sid, target=str(tmp))
    line = json.loads(Path(out["path"]).read_text(encoding="utf8"))
    assert out["count"] == 1 and line["writer"] == "gemma" and line["written"]["read"] and line["hits"][0]["text"], line
    call("feedback_clear", session=sid)
    assert call("feedback_summary", session=sid)["total"] == 0
    call("lock", session=sid)
    page.reload()
    page.locator("#secret").fill(TEST_PASSWORD)
    page.get_by_role("button", name="Déverrouiller", exact=True).click()
    for question, proved in [("Quelle est la date de livraison du contrat Atlas ?", True),
                             ("Quelle est la couleur du véhicule du projet Atlas ?", False)]:
        field = page.get_by_label("Dépose ou demande")
        field.fill(question)
        field.press("Enter")
        response = page.locator("main .response")
        expect(response).to_contain_text("17 juin 2027" if proved else re.compile("pas trouvé|pas pu établir|couleur", re.I), timeout=90000)
        proofs = page.locator("details").filter(has=page.locator("summary", has_text="Consulter les passages"))
        if not proved:
            page.screenshot(path=str(root / ".build/interface-captures/reponse-redigee.png"))
        assert not proofs.evaluate("e => e.open")
        if proved:
            response.get_by_role("button", name="Ouvrir la source 1").click()
            expect(page.get_by_role("dialog", name="Source citée")).to_contain_text("17 juin 2027")
            page.keyboard.press("Escape")
        if proved:
            page.get_by_role("button", name="Bonne réponse", exact=True).click()
            expect(page.get_by_text("Retour gardé dans ton coffre.")).to_be_visible()
        else:
            page.get_by_role("button", name="Mauvaise réponse", exact=True).click()
            page.get_by_label("hors-sujet").check()
            page.get_by_label("Ce qu’il fallait répondre").fill("La couleur n’est écrite nulle part.")
            page.screenshot(path=str(root / ".build/interface-captures/retour-pouces.png"))
            page.get_by_role("button", name="Enregistrer la correction").click()
            expect(page.get_by_text("Merci, la correction est gardée")).to_be_visible()
        proofs.locator("summary").click()
        expect(proofs.locator("blockquote").first).to_be_visible()
        page.keyboard.press("Control+k")
    page.get_by_role("button", name="Réglages", exact=True).click()
    expect(page.get_by_text("2 retour(s) · 1 pouce(s) en haut · 1 en bas.")).to_be_visible()
    expect(page.get_by_text("Motifs : hors-sujet : 1.")).to_be_visible()
    page.get_by_text("Mes retours sur les réponses").scroll_into_view_if_needed()
    page.screenshot(path=str(root / ".build/interface-captures/retour-bilan.png"))
    print("PASS : date avec citation vérifiée, question sans preuve, pouces et bilan.", flush=True)

def names(page, call, tmp, root):
    """Un long récit reste une note ; un nom mal écrit est proposé, puis corrigé seul au vocal suivant."""
    path = call("inspect")["path"]
    sid = call("create", path=path, password=TEST_PASSWORD)["session"]
    reference = call("note", session=sid, text="Le projet Athos est suivi par Lise Mavrel.")
    call("document_tag", session=sid, id=reference, name="Athos", label="PROJECT")
    call("document_tag", session=sid, id=reference, name="Lise Mavrel", label="PER")
    call("lock", session=sid)
    page.reload()
    page.locator("#secret").fill(TEST_PASSWORD)
    page.get_by_role("button", name="Déverrouiller", exact=True).click()
    story = ("Là, du coup, on est lundi. Il faut que je termine des détails sur la maquette Atos. "
             "Il reste quelques bugs, et honnêtement je ne sais plus tout. Il faudrait que je demande à Lise "
             "s'il faut des accès pour la démo, ou si les vidéos ça suffit ?")
    field = page.get_by_label("Dépose ou demande")
    field.fill(story)
    expect(page.get_by_role("button", name="Enregistrer la note")).to_be_visible()
    field.press("Enter")
    expect(page.get_by_text("Note déposée.")).to_be_visible()
    panel = page.get_by_role("region", name="Noms à vérifier")
    expect(panel).to_contain_text("« Atos », est-ce « Athos » ?")
    expect(panel).to_contain_text("« Lise », est-ce « Lise Mavrel » ?")
    page.screenshot(path=str(root / ".build/interface-captures/noms-proposes.png"))
    panel.get_by_role("button", name="Oui, remplacer Atos par Athos").click()
    expect(panel).not_to_contain_text("« Atos »")
    panel.get_by_role("button", name="Oui, remplacer Lise par Lise Mavrel").click()
    expect(panel).to_have_count(0)
    page.get_by_role("button", name=re.compile("^Là, du coup")).click()
    shown = page.get_by_role("region", name="Document source")
    expect(shown).to_contain_text("la maquette Athos")
    expect(shown).to_contain_text("demande à Lise Mavrel")
    page.screenshot(path=str(root / ".build/interface-captures/noms-remplaces.png"))
    print("PASS : récit gardé en note, deux noms proposés et remplacés.", flush=True)


def names_voice(page, call, tmp, root):
    path = call("inspect")["path"]
    sid = call("create", path=path, password=TEST_PASSWORD)["session"]
    reference = call("note", session=sid, text="Le projet Athos avance bien.")
    call("document_tag", session=sid, id=reference, name="Athos", label="PROJECT")
    def heard(label):
        said = [{"text": "Bonjour à tous.", "page": 0, "start": 0, "end": 2, "rects": None, "uncertain": False},
                {"text": "Le projet Atos reprend " + label + ".", "page": 0, "start": 31, "end": 34, "rects": None, "uncertain": False}]
        data = base64.b64encode(("RIFF" + label).encode()).decode()
        return call("record", session=sid, data=data, started=None, space=None, transcript={"passages": said})
    first = heard("lundi")
    assert call("name_suggestions", session=sid, id=first)["suggestions"][0]["canonical"] == "Athos"
    out = call("name_decide", session=sid, id=first, heard="Atos", canonical="Athos", accept=True)
    assert not out["suggestions"], out
    doc = call("document", session=sid, id=first)
    assert "Athos" in doc["passages"][1]["text"] and doc["passages"][1]["start"] == 31, doc["passages"]
    second = heard("mardi")
    fixes = call("name_suggestions", session=sid, id=second)["fixes"]
    assert fixes == [{"heard": "Atos", "canonical": "Athos"}], fixes
    assert "Athos" in call("document", session=sid, id=second)["transcript"]
    out = call("name_undo", session=sid, id=second, heard="Atos")
    assert not out["fixes"] and not out["suggestions"], out
    assert "Atos" in call("document", session=sid, id=second)["transcript"]
    third = heard("jeudi")
    assert call("name_suggestions", session=sid, id=third) == {"suggestions": [], "fixes": []}
    print("PASS : vocal corrigé après un oui, repères gardés, annulation retenue.", flush=True)


def people(page, call, tmp, root):
    """Retour à la même hauteur, suppression depuis la fiche, doublons réunis, renommage partout puis annulé."""
    path = call("inspect")["path"]
    sid = call("create", path=path, password=TEST_PASSWORD)["session"]
    def person(text, name):
        item = call("note", session=sid, text=text)
        call("document_tag", session=sid, id=item, name=name, label="PER")
        return item
    for n in range(30):
        call("note", session=sid, text=f"Dépôt de remplissage numéro {n} pour allonger la liste.")
        time.sleep(0.01)
    person("Marina Potdevin prépare la salle.", "Marina Potdevin")
    person("Marina Pot de vin apporte les clés.", "Marina Pot de vin")
    person("Marina Potdevine viendra samedi.", "Marina Potdevine")
    call("lock", session=sid)
    page.reload()
    page.locator("#secret").fill(TEST_PASSWORD)
    page.get_by_role("button", name="Déverrouiller", exact=True).click()
    expect(page.locator(".deposit-row")).to_have_count(3)
    page.get_by_role("button", name=re.compile("^Voir les [0-9]+ dépôts")).click()
    # La liste entière défile dans sa case, et la page autour : les deux comptent.
    box = page.locator(".scroll")
    top = lambda: page.evaluate("() => ['.scroll', '.home .deposits'].reduce((n, s) => n + (document.querySelector(s)?.scrollTop ?? 0), 0)")
    def reaches(wanted, margin):
        for _ in range(60):
            if abs(top() - wanted) < margin:
                return
            time.sleep(0.05)
        raise AssertionError(f"hauteur {top()} au lieu de {wanted}")
    target = page.get_by_role("button", name=re.compile("^Dépôt de remplissage numéro 8 "))
    target.scroll_into_view_if_needed()
    before = top()
    assert before > 300, before
    target.click()
    expect(page.get_by_role("region", name="Document source")).to_contain_text("numéro 8 ")
    reaches(0, 5)
    page.get_by_role("button", name="Retour", exact=True).click()
    reaches(before, 5)
    before = top()
    # Supprimer depuis la fiche : retour à la liste, à la même hauteur.
    target.click()
    page.get_by_role("button", name="Supprimer ce dépôt").click()
    page.get_by_role("alertdialog").get_by_role("button", name="Supprimer", exact=True).click()
    expect(target).to_have_count(0)
    expect(page.get_by_role("region", name="Document source")).to_have_count(0)
    reaches(before, 90)
    box.evaluate("e => e.scrollTop = 0")
    page.get_by_role("button", name="À trancher").first.click()
    review = page.get_by_role("region", name="Noms et personnes")
    expect(review.locator("article").first).to_be_visible()
    page.screenshot(path=str(root / ".build/interface-captures/personnes-a-trancher.png"))
    pair = review.locator("article").filter(has_text="« Marina Pot de vin » (").filter(has_text="et « Marina Potdevin » (")
    if not pair.count():
        pair = review.locator("article").filter(has_text="le même nom écrit autrement").first
    pair.get_by_role("button", name="Oui, garder « Marina Potdevin »", exact=True).click()
    expect(review).to_contain_text("1 endroit(s) seront réécrits")
    review.get_by_role("button", name="Confirmer", exact=True).click()
    expect(review.locator("article").filter(has_text="Pot de vin »")).to_have_count(0)
    page.get_by_role("button", name=re.compile("^Historique")).click()
    history = page.get_by_role("region", name="Historique des changements")
    expect(history).to_contain_text("« Marina Pot de vin » est devenu « Marina Potdevin »")
    # Ontologie : renommer partout, puis annuler.
    page.get_by_role("button", name="Liens", exact=True).click()
    page.get_by_role("button", name="Ontologie").click()
    catalogue = page.locator(".catalogue")
    catalogue.get_by_role("button", name="Marina Potdevine", exact=True).click()
    rename = page.get_by_role("region", name="Renommer ou fusionner")
    rename.get_by_label(re.compile("^Renommer ou fusionner")).fill("Marina Potdevin")
    rename.get_by_role("button", name="Voir ce qui changera").click()
    expect(rename).to_contain_text("Fusion avec « Marina Potdevin ». 1 endroit(s) seront réécrits")
    page.screenshot(path=str(root / ".build/interface-captures/personnes-fusion.png"))
    rename.get_by_role("button", name="Fusionner", exact=True).click()
    expect(catalogue.get_by_role("button", name="Marina Potdevine", exact=True)).to_have_count(0)
    expect(rename).to_contain_text("Réuni avec « Marina Potdevine »")
    rename.get_by_role("button", name=re.compile("^Annuler")).click()
    expect(catalogue.get_by_role("button", name="Marina Potdevine", exact=True)).to_be_visible()
    # Dans l'historique, un refus et une fusion ancienne s'annulent chacun de leur côté.
    page.get_by_role("button", name="Accueil", exact=True).first.click()
    page.get_by_role("button", name="À trancher").first.click()
    refused = review.locator("article").filter(has_text="Marina Potdevine").first
    refused.get_by_role("button", name="Non, ils sont différents").click()
    page.get_by_role("button", name=re.compile("^Historique")).click()
    expect(history.locator("li")).to_have_count(2)
    page.screenshot(path=str(root / ".build/interface-captures/historique.png"))
    history.get_by_role("button", name=re.compile("^Annuler : « Marina Pot de vin » est devenu")).click()
    expect(history.locator("li")).to_have_count(1)
    expect(history).to_contain_text("restent à part")
    history.get_by_role("button", name=re.compile("^Annuler : .*restent à part")).click()
    expect(history).to_contain_text("Aucun changement")
    page.get_by_role("button", name=re.compile("^Noms et personnes")).click()
    expect(review.locator("article").filter(has_text="« Marina Pot de vin »").first).to_be_visible()
    print("PASS : hauteur retrouvée, suppression depuis la fiche, doublons réunis, renommage annulé.", flush=True)


def long_lists(page, call, tmp, root):
    """Beaucoup de dépôts : trois sur l'accueil, et « À trancher » qui ne bouge pas pendant l'indexation."""
    path = call("inspect")["path"]
    sid = call("create", path=path, password=TEST_PASSWORD)["session"]
    call("import_models", path=str(root / "Livraison/Modeles"))
    for n in range(150):
        call("note", session=sid, text=f"Karim Ostel{n} travaille chez Rivage{n}. Lise Dorval{n} utilise MapLibre{n} pour le suivi du chantier.")
    call("lock", session=sid)
    page.reload()
    page.locator("#secret").fill(TEST_PASSWORD)
    page.get_by_role("button", name="Déverrouiller", exact=True).click()
    expect(page.locator(".deposit-row")).to_have_count(3)
    shots = root / ".build/interface-captures"
    page.screenshot(path=str(shots / "accueil-fenetre.png"))
    page.set_viewport_size({"width": 1920, "height": 1040})
    time.sleep(0.6)
    page.screenshot(path=str(shots / "accueil-plein-ecran.png"))
    page.get_by_role("button", name="Voir les 150 dépôts").click()
    expect(page.locator(".deposit-row")).to_have_count(150)
    page.locator(".recent").get_by_role("button", name="Réduire", exact=True).click()
    expect(page.locator(".deposit-row")).to_have_count(3)
    page.get_by_role("button", name="Aperçu").click()
    page.locator("main.overview .card").first.wait_for(timeout=90000)
    page.screenshot(path=str(shots / "apercu-plein-ecran.png"))
    page.get_by_role("button", name="Accueil", exact=True).first.click()
    page.get_by_role("button", name="À trancher").first.click()
    page.get_by_role("button", name=re.compile("^Relations et faits")).click()
    expect(page.locator("main.review .cards article:visible").first).to_be_visible(timeout=90000)
    page.screenshot(path=str(shots / "a-trancher-plein-ecran.png"))
    box = page.locator(".scroll")
    box.evaluate("e => e.scrollTop = 0")
    page.mouse.move(960, 400)
    seen = []
    for _ in range(40):
        page.mouse.wheel(0, 160)
        time.sleep(0.12)
        seen.append(round(box.evaluate("e => e.scrollTop")))
    bottom = box.evaluate("e => e.scrollHeight - e.clientHeight")
    assert all(b >= a for a, b in zip(seen, seen[1:])), seen
    assert all(b - a <= 200 for a, b in zip(seen, seen[1:])), seen
    # Au milieu de la page, l'indexation continue sans déplacer la lecture.
    box.evaluate("e => e.scrollTop = Math.min(600, e.scrollHeight - e.clientHeight)")
    held, height = box.evaluate("e => e.scrollTop"), box.evaluate("e => e.scrollHeight")
    time.sleep(8)
    assert abs(box.evaluate("e => e.scrollTop") - held) < 2, (held, box.evaluate("e => e.scrollTop"))
    stale = page.get_by_text("Coffre a lu du nouveau.").count()
    assert stale or box.evaluate("e => e.scrollHeight") == height
    print(f"PASS : trois dépôts par défaut, défilement régulier (bas {bottom}), page immobile pendant la lecture (bandeau {stale}).", flush=True)


def board(page, call, tmp, root):
    """Accueil : rappels, propositions de l'IA à valider, bloc-notes et relations propres à chaque espace."""
    path = call("inspect")["path"]
    sid = call("create", path=path, password=TEST_PASSWORD)["session"]
    call("import_models", path=str(root / "Livraison/Modeles"))
    work = call("space_create", session=sid, name="Travail")
    work = work if isinstance(work, str) else work["id"]
    call("note", session=sid, space=work, text="Karim Ostel travaille chez Rivage. Karim Ostel utilise MapLibre.")
    call("note", session=sid, space=work, text="Lise Mavrel est responsable de Nour Belkacem. Paul Verdin travaille chez Nordim.")
    call("note", session=sid, text="Le traiteur confirme le repas de samedi.")
    crowd = ["Lise Mavrel", "Nour Belkacem", "Théo Garnier", "Inès Rocher", "Paul Verdin", "Sami Doucet", "Chloé Barbier", "Hugo Lemaire"]
    for first in range(0, 8, 2):
        names_here = crowd[first:first + 4]
        item = call("note", session=sid, space=work, text="Réunion avec " + ", ".join(names_here) + ".")
        for person in names_here:
            call("document_tag", session=sid, id=item, name=person, label="PER")
    call("note", session=sid, text="Réunion de lundi. Il faut envoyer le devis à Lise Mavrel avant vendredi. Il faut aussi réserver la salle pour samedi.")
    while call("work", session=sid):
        pass
    call("lock", session=sid)
    page.reload()

    def unlock():
        page.locator("#secret").fill(TEST_PASSWORD)
        page.get_by_role("button", name="Déverrouiller", exact=True).click()

    unlock()
    reminders = page.get_by_role("region", name="Rappels", exact=True)
    todos = page.get_by_role("region", name="À faire", exact=True)
    notes = page.get_by_role("textbox", name="Bloc-notes de cet espace")
    graph = page.get_by_role("region", name="Carte des relations")
    yesterday = (dt.date.today() - dt.timedelta(days=1)).isoformat()
    # Un rappel se pose sur le jour choisi dans le calendrier.
    day = reminders.locator(f'.day[data-day="{yesterday}"]')
    day.click()
    expect(day).to_have_attribute("data-selected", "true")
    reminders.get_by_role("textbox", name="Nouveau rappel").fill("Rappeler la mairie")
    reminders.get_by_role("button", name=re.compile("^Ajouter le ")).click()
    expect(reminders).to_contain_text("En retard")
    expect(reminders.locator(".badge")).to_have_text("1")
    expect(day.locator("i.late")).to_have_count(1)
    reminders.get_by_role("button", name="Tout voir").click()
    expect(day).not_to_have_attribute("data-selected", "true")
    # Une tâche sans date reste dans « À faire ».
    field = todos.get_by_role("textbox", name="Nouvelle tâche")
    field.fill("Acheter des piles")
    field.press("Enter")
    todos.get_by_role("checkbox", name="Faite : Acheter des piles").click()
    expect(todos).to_contain_text("Faites (1)")
    expect(reminders).not_to_contain_text("Acheter des piles")
    # Une modification : le texte et l'heure.
    reminders.get_by_role("button", name="Rappeler la mairie", exact=True).click()
    reminders.get_by_label("Texte de la tâche").fill("Rappeler la mairie pour la salle")
    reminders.get_by_label("Heure", exact=True).fill("09:30")
    reminders.get_by_role("button", name="Enregistrer", exact=True).click()
    expect(reminders).to_contain_text("à 09 h 30")
    # Donner une date fait passer la tâche dans les rappels ; la retirer la ramène.
    field.fill("Réserver le car")
    field.press("Enter")
    todos.get_by_role("button", name="Réserver le car", exact=True).click()
    todos.get_by_role("button", name="Date du rappel").click()
    pop = page.locator(".date-pop")
    page.screenshot(path=str(root / ".build/interface-captures/tableau-choix-date.png"))
    pop.locator(f'.day[data-day="{dt.date.today().isoformat()}"]').click()
    expect(pop).to_have_count(0)
    todos.get_by_role("button", name="Enregistrer", exact=True).click()
    expect(reminders).to_contain_text("Réserver le car")
    expect(todos).not_to_contain_text("Réserver le car")
    reminders.get_by_role("button", name="Réserver le car", exact=True).click()
    reminders.get_by_role("button", name="Date du rappel").click()
    pop.get_by_role("button", name="Sans date").click()
    reminders.get_by_role("button", name="Enregistrer", exact=True).click()
    expect(todos).to_contain_text("Réserver le car")
    expect(reminders).not_to_contain_text("Réserver le car")
    # L'importance se choisit sur la ligne et range la liste.
    for label in ["Ranger les chaises", "Payer l'abonnement"]:
        field.fill(label)
        field.press("Enter")
        expect(todos.get_by_role("button", name=label, exact=True)).to_be_visible()
    # Sans importance, la dernière ajoutée est en tête.
    listed = todos.locator(".row .text")
    expect(listed).to_have_text(["Payer l'abonnement", "Ranger les chaises", "Réserver le car"])

    def importance(card, task, level):
        card.get_by_role("button", name=task, exact=True).hover()
        card.get_by_role("button", name="Importance : " + task, exact=True).click()
        page.get_by_role("menuitem", name=level).click()

    importance(todos, "Réserver le car", "Urgent")
    expect(listed).to_have_text(["Réserver le car", "Payer l'abonnement", "Ranger les chaises"])
    # « Faible » fait descendre sous les tâches sans importance.
    importance(todos, "Payer l'abonnement", "Faible")
    expect(listed).to_have_text(["Réserver le car", "Ranger les chaises", "Payer l'abonnement"])
    # Cocher puis rouvrir ne fait pas perdre l'importance.
    todos.get_by_role("checkbox", name="Faite : Réserver le car").click()
    todos.get_by_text(re.compile("^Faites")).click()
    todos.get_by_role("checkbox", name="Rouvrir : Réserver le car").click()
    expect(todos.locator(".row").filter(has_text="Réserver le car").locator(".level")).to_have_text("Urgent")
    todos.get_by_text(re.compile("^Faites")).click()
    # Un rappel proche passe devant un urgent plus lointain ; dans le même groupe, l'urgent monte.
    soon = lambda n: (dt.date.today() + dt.timedelta(days=n)).isoformat()
    for text, due, level in [("Visite lointaine", soon(30), "urgent"), ("Colis à retirer", soon(2), ""), ("Abonnement à résilier", soon(5), "urgent")]:
        reminders.get_by_role("textbox", name="Nouveau rappel").fill(text)
        target = reminders.locator(f'.day[data-day="{due}"]')
        for _ in range(3):
            if target.count():
                break
            reminders.get_by_role("button", name="Mois suivant").click()
        target.first.click()
        # Le menu du nouveau rappel n’est là qu’une fois un texte saisi.
        if level:
            reminders.get_by_role("button", name="Importance du nouveau rappel").click()
            page.get_by_role("menuitem", name="Urgent").click()
        reminders.get_by_role("button", name=re.compile("^Ajouter le ")).click()
        reminders.get_by_role("button", name="Tout voir").click()
        expect(reminders.get_by_role("button", name=text, exact=True)).to_be_visible()
    expect(reminders.locator(".row .text")).to_have_text(["Rappeler la mairie pour la salle", "Abonnement à résilier", "Colis à retirer", "Visite lointaine"])
    expect(reminders.locator("h4")).to_have_text(["Maintenant", "Dans les 7 jours", "Plus tard"])
    # Plus aucun jour choisi : sa pastille s'efface ; un drapeau vide ne se montre qu'au survol.
    expect(reminders.locator(".fluid-chosen.on")).to_have_count(0)
    page.mouse.move(2, 2)
    page.evaluate("() => document.activeElement.blur()")
    empty = reminders.locator(".row").filter(has_text="Colis à retirer").locator(".flag")
    expect(empty).to_have_css("opacity", "0")
    reminders.get_by_text("Colis à retirer").hover()
    expect(empty).to_have_css("opacity", "1")
    page.mouse.move(2, 2)
    page.screenshot(path=str(root / ".build/interface-captures/tableau-importance.png"))
    # L'IA propose ; rien n'entre dans la liste sans un oui.
    todos.get_by_role("button", name="Proposer avec l’IA").click()
    proposals = todos.locator(".proposal")
    expect(proposals.first).to_be_visible(timeout=180000)
    offered = proposals.count()
    shots = root / ".build/interface-captures"
    page.screenshot(path=str(shots / "tableau-propositions.png"))
    first = proposals.first.locator(".main > span").inner_text()
    todos.get_by_role("button", name="Ajouter : " + first, exact=True).click()
    expect(todos.get_by_role("button", name=first, exact=True)).to_be_visible()
    expect(proposals).to_have_count(offered - 1)
    if offered > 1:
        second = proposals.first.locator(".main > span").inner_text()
        todos.get_by_role("button", name="Refuser : " + second, exact=True).click()
        expect(proposals).to_have_count(offered - 2)
    notes.fill("Idée : réserver la grande salle.")
    expect(page.get_by_role("region", name="Bloc-notes")).to_contain_text("Enregistré")
    expect(graph.locator('.node[aria-label="Karim Ostel"]')).to_be_visible(timeout=90000)
    # Deux propositions au plus sur l'accueil ; un oui s'annule, le reste se vérifie sur son écran.
    decide = graph.get_by_role("group", name="À trancher")
    expect(decide.locator("li")).to_have_count(2)
    every = decide.get_by_role("button", name=re.compile("^Tout vérifier"))
    waiting = int(re.search(r"\d+", every.inner_text()).group())
    asked = decide.locator("li .claim").first.inner_text()
    decide.get_by_role("button", name=re.compile("^Confirmer : ")).first.click()
    expect(every).to_have_text(re.compile(rf"\({waiting - 1}\)"))
    decide.get_by_role("button", name="Annuler", exact=True).click()
    expect(every).to_have_text(re.compile(rf"\({waiting}\)"))
    expect(decide).to_contain_text(asked)
    every.click()
    expect(page.locator("main.review .cards article:visible").first).to_be_visible(timeout=60000)
    page.get_by_role("button", name="Accueil", exact=True).first.click()
    # Le même graphe que sur son écran.
    expect(graph.locator(".node").first).to_be_visible()
    small = sorted(graph.locator(".node").evaluate_all("els => els.map(e => e.getAttribute('aria-label'))"))
    graph.get_by_role("button", name="Ouvrir le graphe").click()
    large = page.locator(".graph-canvas .node")
    expect(large.first).to_be_visible()
    assert sorted(large.evaluate_all("els => els.map(e => e.getAttribute('aria-label'))")) == small, small
    page.get_by_role("button", name="Accueil", exact=True).first.click()
    box = page.locator(".scroll")
    def placed(width, height, name):
        page.set_viewport_size({"width": width, "height": height})
        time.sleep(0.8)
        box.evaluate("e => e.scrollTop = 0")
        time.sleep(0.4)
        page.screenshot(path=str(shots / f"accueil-{name}.png"))
        left = page.locator(".home > .reminders").bounding_box()
        recent = page.locator(".home > .recent").bounding_box()
        rows = [page.locator(".home .deposit-row").nth(i).bounding_box() for i in range(page.locator(".home .deposit-row").count())]
        assert all(b["y"] > a["y"] and abs(b["x"] - a["x"]) < 2 for a, b in zip(rows, rows[1:])), (name, "dépôts empilés", rows)
        if width >= 900:
            assert recent["x"] >= left["x"] + left["width"] and abs(recent["y"] - left["y"]) < 2, (name, "à droite", left, recent)
        # Rien ne dépasse de sa case.
        spill = page.evaluate("""() => [...document.querySelectorAll('.home > .panel')].flatMap(panel => {
            const frame = panel.getBoundingClientRect();
            return [...panel.children].filter(c => !c.matches('.fluid-hover,.fluid-chosen'))
              .map(c => [panel.className, c.className, c.getBoundingClientRect().bottom - frame.bottom, c.getBoundingClientRect().right - frame.right])
              .filter(([, , low, wide]) => low > 1 || wide > 1)})""")
        assert not spill, (name, spill)
        assert box.evaluate("e => e.scrollWidth <= e.clientWidth + 1"), (name, "défilement horizontal")
        expect(graph.locator(".node").first).to_be_visible()
        frame = graph.locator(".canvas > svg").bounding_box()
        for i in range(graph.locator(".node").count()):
            dot = graph.locator(".node circle:not(.halo)").nth(i).bounding_box()
            assert frame["x"] <= dot["x"] and dot["x"] + dot["width"] <= frame["x"] + frame["width"] and \
                frame["y"] <= dot["y"] and dot["y"] + dot["height"] <= frame["y"] + frame["height"], (name, "point hors de la carte", frame, dot)
    placed(1020, 740, "fenetre")
    page.mouse.move(600, 400)
    box.evaluate("e => e.scrollTop = e.scrollHeight")
    time.sleep(0.4)
    page.screenshot(path=str(shots / "accueil-fenetre-bas.png"))
    placed(1366, 768, "portable")
    placed(800, 700, "etroit")
    placed(1020, 740, "fenetre")
    page.set_viewport_size({"width": 1920, "height": 1040})
    time.sleep(1.5)
    # Retour sur la carte après avoir changé d'écran : elle se recadre.
    page.get_by_role("button", name="Aperçu").click()
    page.get_by_role("button", name="Accueil", exact=True).first.click()
    placed(1920, 1040, "plein-ecran")
    page.screenshot(path=str(shots / "tableau-plein-ecran.png"))
    page.get_by_role("button", name="Mode clair", exact=True).click()
    time.sleep(0.6)
    page.screenshot(path=str(shots / "tableau-clair.png"))
    page.get_by_role("button", name="Mode sombre", exact=True).click()
    time.sleep(0.3)
    at = {name: page.locator(f".home > .{name}").bounding_box() for name in ["reminders", "recent", "todos", "graph", "notes"]}
    bottom = lambda b: b["y"] + b["height"]
    close = lambda a, b: abs(a - b) < 2
    # Trois colonnes égales : rappels, puis dépôts et « À faire », puis graphe et bloc-notes.
    assert close(at["reminders"]["width"], at["recent"]["width"]) and close(at["recent"]["width"], at["graph"]["width"]), at
    assert at["reminders"]["x"] < at["recent"]["x"] < at["graph"]["x"], at
    assert close(at["recent"]["x"], at["todos"]["x"]) and close(at["graph"]["x"], at["notes"]["x"]), at
    # Mêmes hauts, même coupe au milieu, mêmes bas.
    assert close(at["reminders"]["y"], at["recent"]["y"]) and close(at["recent"]["y"], at["graph"]["y"]), at
    assert close(bottom(at["recent"]), bottom(at["graph"])) and close(at["todos"]["y"], at["notes"]["y"]), at
    assert close(bottom(at["reminders"]), bottom(at["todos"])) and close(bottom(at["todos"]), bottom(at["notes"])), at
    dock = page.locator(".dock .composer").bounding_box()
    assert bottom(at["notes"]) <= dock["y"], (at, dock)
    # Les quatre cases de droite ont la même taille.
    four = [at[name] for name in ["recent", "todos", "graph", "notes"]]
    assert all(close(b["height"], four[0]["height"]) and close(b["width"], four[0]["width"]) for b in four) and four[0]["height"] >= 340, at
    # Chaque espace a ses tâches, son bloc-notes et ses relations.
    page.get_by_role("button", name="Travail", exact=True).click()
    expect(notes).to_have_value("")
    expect(reminders).not_to_contain_text("Rappeler la mairie")
    # Les rappels notés ailleurs ne semblent pas perdus : leur nombre est dit, et un bouton y mène.
    expect(reminders.locator(".elsewhere")).to_contain_text(re.compile(r"^\s*[1-9]\d* rappels? en dehors de cet espace"))
    reminders.get_by_role("button", name="Voir dans « Tout le coffre »").click()
    expect(reminders).to_contain_text("Rappeler la mairie pour la salle")
    expect(reminders.locator(".elsewhere")).to_have_count(0)
    page.get_by_role("button", name="Travail", exact=True).click()
    expect(graph.locator('.node[aria-label="Rivage"]')).to_be_visible()
    notes.fill("Note propre au travail")
    # Changer d'espace sans attendre : la saisie est quand même gardée.
    page.get_by_role("button", name="Tout le coffre", exact=True).click()
    expect(notes).to_have_value("Idée : réserver la grande salle.")
    page.get_by_role("button", name="Travail", exact=True).click()
    expect(notes).to_have_value("Note propre au travail")
    page.get_by_role("button", name="Tout le coffre", exact=True).click()
    # Verrouiller puis rouvrir : tout est relu depuis le coffre.
    page.get_by_role("button", name="Réglages", exact=True).click()
    page.get_by_role("button", name="Verrouiller ou changer de coffre").click()
    unlock()
    expect(reminders).to_contain_text("Rappeler la mairie pour la salle", timeout=30000)
    expect(notes).to_have_value("Idée : réserver la grande salle.")
    print(f"PASS : rappel en retard, {offered} proposition(s) de l'IA validées une à une, bloc-notes et relations par espace.", flush=True)


def gallery(page, call, tmp, root):
    """Les mêmes écrans avec les mêmes données inventées, pour comparer deux versions de l'interface."""
    out = root / ".build/interface-captures" / os.environ["COFFRE_GALLERY"]
    out.mkdir(parents=True, exist_ok=True)
    path = call("inspect")["path"]
    sid = call("create", path=path, password=TEST_PASSWORD)["session"]
    call("import_models", path=str(root / "Livraison/Modeles"))
    crowd = ["Lise Mavrel", "Nour Belkacem", "Théo Garnier", "Inès Rocher", "Paul Verdin", "Sami Doucet", "Chloé Barbier", "Hugo Lemaire"]
    for first in range(0, 8, 2):
        names_here = crowd[first:first + 4]
        item = call("note", session=sid, text="Réunion avec " + ", ".join(names_here) + ". On prépare la salle.")
        for person in names_here:
            call("document_tag", session=sid, id=item, name=person, label="PER")
    for text, name in [("Karim Ostel travaille chez Rivage. Karim Ostel utilise MapLibre.", "Karim Ostel"), ("Lise Mavrel est responsable de Nour Belkacem.", "Lise Mavrel"), ("Marina Potdevin apporte les clés.", "Marina Potdevin"), ("Marina Pot de vin confirme.", "Marina Pot de vin")]:
        item = call("note", session=sid, text=text)
        call("document_tag", session=sid, id=item, name=name, label="PER")
    call("space_create", session=sid, name="Travail")
    for n, label in enumerate(["Rappeler la mairie pour la salle", "Envoyer le devis à Lise Mavrel", "Réserver le traiteur pour samedi", "Préparer les badges", "Vérifier le projecteur", "Acheter des piles", "Imprimer les plans de table", "Confirmer le nombre de places", "Prévenir le gardien", "Ranger les clés"]):
        call("task_save", session=sid, text=label, due="2026-11-29" if n == 0 else ("2026-12-%02d" % (n + 1) if n < 4 else ""),
             **({"priority": {2: "urgent", 3: "low", 5: "high", 6: "urgent", 7: "low"}[n]} if n in (2, 3, 5, 6, 7) else {}))
    call("page_notes", session=sid, notes=chr(10).join(["Idées pour samedi :", "- grande salle si plus de 40 personnes", "- demander un micro"]), base="")
    while call("work", session=sid):
        pass
    call("lock", session=sid)
    page.reload()
    page.locator("#secret").fill(TEST_PASSWORD)
    page.get_by_role("button", name="Déverrouiller", exact=True).click()

    def shot(name, wait=1.2):
        time.sleep(wait)
        page.screenshot(path=str(out / f"{name}.png"))

    def home():
        page.get_by_role("button", name="Tout le coffre", exact=True).first.click()
        page.locator(".scroll").evaluate("e => e.scrollTop = 0")

    page.set_viewport_size({"width": 1920, "height": 1040})
    expect(page.get_by_role("region", name="Carte des relations").locator(".node").first).to_be_visible(timeout=90000)
    shot("01-accueil", 3)
    page.get_by_role("region", name="Rappels", exact=True).get_by_text("Préparer les badges").hover()
    shot("02-accueil-survol", 0.6)
    cal = page.get_by_role("region", name="Rappels", exact=True)
    cal.locator('.day[data-day="2026-12-02"]').click()
    shot("14-jour-choisi", 0.8)
    cal.get_by_role("button", name="Tout voir").click()
    page.get_by_role("region", name="À faire", exact=True).get_by_role("button", name="Vérifier le projecteur", exact=True).click()
    page.get_by_role("button", name="Date du rappel").click()
    shot("15-choix-date", 0.8)
    page.keyboard.press("Escape")
    page.get_by_role("button", name="Annuler", exact=True).click()
    page.get_by_role("button", name=re.compile("^Voir les ")).click()
    shot("16-tous-les-depots", 0.8)
    page.locator(".recent").get_by_role("button", name="Réduire", exact=True).click()
    page.locator(".home .deposit-row").first.click(button="right")
    shot("03-menu", 0.8)
    page.keyboard.press("Escape")
    page.get_by_role("button", name="À trancher").first.click()
    expect(page.locator("main.review")).to_be_visible()
    shot("04-a-trancher", 2)
    page.get_by_role("button", name=re.compile("^Relations et faits")).click()
    shot("05-relations", 0.8)
    page.get_by_role("button", name="Réglages", exact=True).click()
    shot("06-reglages", 1.5)
    page.get_by_role("button", name="Fermer", exact=True).first.click()
    page.get_by_role("button", name="Liens", exact=True).click()
    shot("07-graphe", 3)
    page.get_by_role("button", name="Ontologie").click()
    shot("08-ontologie", 1)
    home()
    page.get_by_role("button", name=re.compile("^Karim Ostel travaille")).first.click() if page.get_by_role("button", name=re.compile("^Karim Ostel travaille")).count() else page.locator(".home .deposit-open").first.click()
    shot("09-document", 1.5)
    home()
    field = page.get_by_label("Dépose ou demande")
    field.fill("Qui apporte les clés ?")
    field.press("Enter")
    shot("10-recherche", 0.35)
    expect(page.get_by_role("button", name="Bonne réponse")).to_be_visible(timeout=120000)
    shot("11-reponse", 0.8)
    home()
    page.set_viewport_size({"width": 1020, "height": 740})
    shot("12-accueil-fenetre", 2)
    page.set_viewport_size({"width": 1920, "height": 1040})
    page.get_by_role("button", name="Mode clair", exact=True).click()
    shot("13-accueil-clair", 2)
    page.get_by_role("button", name="Mode sombre", exact=True).click()
    print("PASS : galerie enregistrée.", flush=True)


def big_graph(page, call, tmp, root):
    """Beaucoup de points : la carte s'ouvre sur l'ensemble, sur l'accueil et sur son écran."""
    path = call("inspect")["path"]
    sid = call("create", path=path, password=TEST_PASSWORD)["session"]
    call("import_models", path=str(root / "Livraison/Modeles"))
    firsts = ["Lise", "Nour", "Théo", "Inès", "Paul", "Sami", "Chloé", "Hugo", "Karim", "Marina"]
    lasts = ["Mavrel", "Belkacem", "Garnier", "Rocher", "Verdin", "Doucet", "Barbier", "Lemaire", "Ostel", "Dorval"]
    crowd = [f"{a} {b}" for a in firsts for b in lasts][:80]
    for n in range(0, 80, 3):
        here = (crowd + crowd)[n:n + 4]
        item = call("note", session=sid, text=f"Point numéro {n} avec " + ", ".join(here) + ".")
        for person in here:
            call("document_tag", session=sid, id=item, name=person, label="PER")
    while call("work", session=sid):
        pass
    call("lock", session=sid)
    page.reload()
    page.locator("#secret").fill(TEST_PASSWORD)
    page.get_by_role("button", name="Déverrouiller", exact=True).click()
    page.set_viewport_size({"width": 1920, "height": 1040})
    shots = root / ".build/interface-captures"

    def seen(box):
        """Taille d'une unité du dessin à l'écran, et nombre de points dans le cadre."""
        return box.evaluate("""svg => {
            const frame = svg.getBoundingClientRect();
            const dots = [...svg.querySelectorAll('.node circle:not(.halo)')].map(c => c.getBoundingClientRect());
            return { scale: svg.querySelector('g').getScreenCTM().a, total: dots.length,
              inside: dots.filter(d => d.left >= frame.left && d.right <= frame.right && d.top >= frame.top && d.bottom <= frame.bottom).length };
        }""")

    for name, graph, opener in [
        ("accueil", page.get_by_role("region", name="Carte des relations"), None),
        ("ecran", page.locator(".graph-canvas"), "Liens"),
    ]:
        if opener:
            page.get_by_role("button", name=opener, exact=True).click()
        svg = graph.locator(".canvas > svg")
        expect(graph.locator(".node").nth(60)).to_be_attached(timeout=90000)
        time.sleep(2.5)
        start = seen(svg)
        page.screenshot(path=str(shots / f"gros-graphe-{name}.png"))
        assert start["inside"] == start["total"], (name, start)
        graph.hover()
        graph.get_by_role("button", name="Tout voir").click()
        time.sleep(0.8)
        whole = seen(svg)
        assert whole["inside"] == whole["total"] and abs(whole["scale"] - start["scale"]) < 0.02, (name, start, whole)
        print(f"{name} : ouverture {start}, tout voir {whole}", flush=True)
    print("PASS : gros graphe montré en entier à l'ouverture.", flush=True)


def sidebar(page, call, tmp, root):
    """La barre latérale : repliée et visible au repos, ouverte au survol, dossiers dépliables, apparence au choix."""
    path = call("inspect")["path"]
    sid = call("create", path=path, password=TEST_PASSWORD)["session"]

    def make(name, parent=None):
        made = call("space_create", session=sid, name=name, space=parent)
        return made if isinstance(made, str) else made["id"]

    work = make("Activités")
    make("Livraisons", work)
    make("Planning", work)
    clients = make("Clients")
    make("Devis 2026", make("Rivage", clients))
    make("Hôtel des Pins")
    call("note", session=sid, space=work, text="Karim Ostel travaille chez Rivage.")
    call("space_icon", session=sid, id=clients, icon="icon:users")
    call("lock", session=sid)
    page.reload()
    page.locator("#secret").fill(TEST_PASSWORD)
    page.get_by_role("button", name="Déverrouiller", exact=True).click()
    page.set_viewport_size({"width": 1920, "height": 1040})
    shots = root / ".build/interface-captures/menu"
    shots.mkdir(parents=True, exist_ok=True)
    rail = page.get_by_role("navigation", name="Espaces", exact=True)
    width = lambda: round(rail.bounding_box()["width"])
    away = lambda: page.mouse.move(900, 500)

    def until(done):
        for _ in range(60):
            if done():
                return
            time.sleep(0.05)
        raise AssertionError(f"largeur de la barre : {width()}")

    def shot(name, wait=0.8):
        time.sleep(wait)
        page.screenshot(path=str(shots / f"{name}.png"))

    away()
    time.sleep(1.5)
    # Au survol, l'icône de chaque bouton fait son geste (une règle CSS qui ne vise plus rien se verrait ici).
    still = []
    for name in ["Vocal", "Déposer un fichier", "Importer un dossier", "Aperçu", "À trancher", "Résumer", "Liste à faire", "Préparer des notes", "Conseils", "Ouvrir le graphe", "Proposer avec l’IA"]:
        button = page.get_by_role("button", name=re.compile("^" + re.escape(name))).first
        away()
        time.sleep(0.1)
        button.hover()
        time.sleep(0.12)
        if not button.evaluate("e => e.getAnimations({subtree: true}).some(a => (a.animationName || '').startsWith('icon-'))"):
            still.append(name)
    assert not still, still
    away()
    # Au repos : une barre étroite, pleine hauteur, avec un fond et un liseré.
    assert width() == 64 and rail.bounding_box()["height"] > 900, rail.bounding_box()
    assert rail.evaluate("e => { const s = getComputedStyle(e); return s.backgroundColor !== 'rgba(0, 0, 0, 0)' && parseFloat(s.borderTopWidth) >= 1 }")
    home_x = page.locator(".home").bounding_box()["x"]
    shot("01-repliee")
    activities = rail.get_by_role("button", name="Activités", exact=True)
    sub = rail.get_by_role("button", name="Activités / Livraisons", exact=True)
    expect(sub).to_have_count(0)
    # Le survol l'élargit par-dessus la page : rien ne bouge sous la souris ni dans la page.
    spot = activities.bounding_box()
    activities.hover()
    until(lambda: width() > 250)
    time.sleep(0.4)
    after = activities.bounding_box()
    assert abs(after["y"] - spot["y"]) < 1 and abs(after["x"] - spot["x"]) < 1, (spot, after)
    assert abs(page.locator(".home").bounding_box()["x"] - home_x) < 1
    rail.get_by_role("button", name="Déplier Activités").click()
    expect(sub).to_be_visible()
    rail.get_by_role("button", name="Déplier Clients").click()
    rail.get_by_role("button", name="Déplier Rivage").click()
    expect(rail.get_by_role("button", name=re.compile("Devis 2026$"))).to_be_visible()
    shot("02-ouverte")
    # Entre deux lignes il y a de l'air, et le voile du survol y reste allumé au lieu de clignoter.
    first, second = activities.bounding_box(), sub.bounding_box()
    gap = second["y"] - (first["y"] + first["height"])
    assert 2 <= gap <= 8, gap
    page.mouse.move(first["x"] + 80, first["y"] + first["height"] + gap / 2)
    time.sleep(0.2)
    expect(rail.locator(".tree > .fluid-hover.on")).to_have_count(1)
    sub.click()
    expect(sub).to_have_attribute("aria-current", "page")
    shot("03-sous-dossier")
    away()
    until(lambda: width() < 70)
    shot("04-repliee-avec-dossiers")
    # Replié par sa flèche, un dossier le reste.
    activities.hover()
    rail.get_by_role("button", name="Replier Clients").click()
    expect(rail.get_by_role("button", name="Clients / Rivage", exact=True)).to_have_count(0)
    # Gardée ouverte, elle prend sa place et la page se décale ; le choix survit au rechargement.
    rail.get_by_role("button", name="Garder le menu ouvert").click()
    away()
    time.sleep(0.8)
    assert width() > 250 and page.locator(".home").bounding_box()["x"] >= rail.bounding_box()["x"] + width()
    dock = page.locator(".dock .composer").bounding_box()
    assert dock["x"] >= rail.bounding_box()["x"] + width(), dock
    assert page.locator(".scroll").evaluate("e => e.scrollWidth <= e.clientWidth + 1")
    shot("05-gardee-ouverte")
    rail.get_by_role("button", name="Replier le menu").click()
    away()
    until(lambda: width() < 70)
    # Créer un espace : nom, emoji et couleur.
    rail.get_by_role("button", name="Nouvel espace").click()
    form = page.get_by_role("form", name="Créer un espace")
    form.get_by_label("Nom").fill("Maison")
    form.get_by_role("button", name="Emoji", exact=True).click()
    form.get_by_role("button", name="Emoji 🏠").click()
    form.get_by_role("button", name="Vert", exact=True).click()
    shot("06-creation-emoji")
    form.get_by_role("button", name="Icône", exact=True).click()
    shot("07-creation-icone", 0.5)
    form.get_by_role("button", name="Emoji", exact=True).click()
    form.get_by_role("button", name="Créer", exact=True).click()
    expect(rail.get_by_role("button", name="Maison", exact=True)).to_have_attribute("aria-current", "page")
    expect(rail.get_by_role("button", name="Maison", exact=True).locator(".space-mark")).to_have_text("🏠")
    # Changer l'apparence : un emoji tapé, puis la lettre, puis une icône.
    rail.get_by_role("button", name="Maison", exact=True).click(button="right")
    page.get_by_role("menuitem", name="Icône et couleur").click()
    sheet = page.get_by_role("dialog", name="Icône et couleur")
    sheet.get_by_label("Un autre emoji").fill("🦊")
    mark = rail.get_by_role("button", name="Maison", exact=True).locator(".space-mark")
    expect(mark).to_have_text("🦊")
    sheet.get_by_label("Un autre emoji").fill("abc")
    expect(mark).to_have_text("🦊")
    sheet.get_by_role("button", name="Lettre", exact=True).click()
    expect(mark).to_have_text("M")
    sheet.get_by_role("button", name="Rose", exact=True).click()
    expect(sheet.get_by_role("button", name="Rose", exact=True)).to_have_attribute("aria-pressed", "true")
    shot("08-apparence-lettre")
    sheet.get_by_role("button", name="Icône", exact=True).click()
    sheet.get_by_role("button", name="Icône house").click()
    expect(mark.locator("svg")).to_have_count(1)
    shot("09-apparence-icone")
    page.keyboard.press("Escape")
    expect(sheet).to_have_count(0)
    # Verrouiller puis rouvrir : l'apparence vient du coffre.
    rail.get_by_role("button", name="Réglages", exact=True).click()
    page.get_by_role("button", name="Verrouiller ou changer de coffre").click()
    page.locator("#secret").fill(TEST_PASSWORD)
    page.get_by_role("button", name="Déverrouiller", exact=True).click()
    expect(rail.get_by_role("button", name="Maison", exact=True).locator(".space-mark svg")).to_have_count(1, timeout=30000)
    # Petite fenêtre : pas d'épingle, et la barre ouverte tient dans l'écran.
    page.set_viewport_size({"width": 1020, "height": 740})
    time.sleep(0.8)
    rail.get_by_role("button", name="Tout le coffre", exact=True).hover()
    until(lambda: width() > 250)
    expect(rail.get_by_role("button", name="Garder le menu ouvert")).to_be_disabled()
    shot("10-petite-fenetre")
    rail.get_by_role("button", name="Nouvel espace").click()
    box = page.get_by_role("form", name="Créer un espace").bounding_box()
    assert box["x"] >= 0 and box["x"] + box["width"] <= 1020 and box["y"] >= 0 and box["y"] + box["height"] <= 740, box
    shot("11-petite-fenetre-creation")
    page.keyboard.press("Escape")
    page.set_viewport_size({"width": 1920, "height": 1040})
    page.get_by_role("button", name="Mode clair", exact=True).click()
    rail.get_by_role("button", name="Activités", exact=True).hover()
    shot("12-clair-ouverte")
    away()
    shot("13-clair-repliee")
    rail.get_by_role("button", name="Mode sombre", exact=True).click()
    print("PASS : barre repliée visible, ouverture au survol sans saut, dossiers, épingle, lettre, icône et emoji.", flush=True)


def visuals(page, call, tmp, root):
    """Réponses en visuel, avec le vrai moteur : des dossiers inventés mêlés dans un même coffre."""
    path = call("inspect")["path"]
    sid = call("create", path=path, password=TEST_PASSWORD)["session"]
    call("import_models", path=str(root / "Livraison/Modeles"))
    notes = [
        "Devis Bricodel du 3 mars : peinture du hall, 1 240 euros.",
        "Devis Rivage du 5 mars : peinture du hall, 980 euros.",
        "Devis Nordim du 9 mars : peinture du hall, 1 410 euros.",
        "Kermesse : la location de la sono a coûté 320 euros.",
        "Les boissons de la kermesse ont coûté 185 euros et les crêpes 94 euros.",
        "La décoration de la kermesse est revenue à 57 euros.",
        "Chantier de la salle des fêtes : le 14 avril, le carrelage a été posé.",
        "Chantier de la salle des fêtes : la démolition a commencé le 2 avril.",
        "Chantier de la salle des fêtes : la réception est prévue le 30 avril.",
        "Chantier de la salle des fêtes : le 9 avril, l’électricien a tiré les câbles.",
        "La Salle Atrium se loue 450 euros la journée.",
        "La Salle Verrière se loue 600 euros la journée.",
        "La Salle des Pins n’a pas encore envoyé son tarif de location.",
        "Fête de l’école : Karim Ostel prend en charge le barbecue.",
        "Fête de l’école : Lise Mavrel s’occupe des tickets.",
        "Fête de l’école : Nour Belkacem installe les bancs et Paul Verdin range le matériel.",
        "Offre Lumo : 29,90 euros par mois, engagement 12 mois.",
        "Offre Fibrel : 34 euros par mois, sans engagement.",
        "Offre Cablia : 24,50 euros par mois, engagement 24 mois.",
    ]
    for text in notes:
        call("note", session=sid, text=text)
        time.sleep(0.02)
    while call("work", session=sid):
        pass
    # demande, forme attendue, paires attendues (nom, valeur)
    asked = [
        ("Compare les devis de peinture du hall", "table", [("Bricodel", "1240"), ("Rivage", "980"), ("Nordim", "1410")]),
        ("Fais un graphique des dépenses de la kermesse", "bars", [("sono", "320"), ("boissons", "185"), ("crêpes", "94"), ("décoration", "57")]),
        ("Fais la chronologie du chantier de la salle des fêtes", "timeline", [("démol", "2 avril"), ("câbles", "9 avril"), ("carrelage", "14 avril"), ("réception", "30 avril")]),
        ("Compare le prix de location des salles", "table", [("Atrium", "450"), ("Verrière", "600")]),
        ("Fais un tableau de qui fait quoi à la fête de l’école", "table", [("Karim", "barbecue"), ("Lise", "tickets"), ("Nour", "bancs"), ("Paul", "matériel")]),
        ("Compare les offres internet", "table", [("Lumo", "29,90"), ("Fibrel", "34"), ("Cablia", "24,50")]),
    ]
    plain = lambda s: re.sub(r"(?<=\d)[ \u00a0\u202f](?=\d{3}\b)", "", s.lower())
    report = []
    for request, kind, wanted in asked:
        started = time.time()
        try:
            out = call("visual", session=sid, kind=kind, request=request)
        except Exception as error:
            report.append({"request": request, "error": str(error)[:1500]})
            continue
        lines = [plain(r["label"] + " | " + r["value"]) for r in out["rows"]]
        found = [(a, b) for a, b in wanted if any(a.lower() in l and re.search(r"(?<![\d,])" + re.escape(b) + r"(?![\d])", l) for l in lines)]
        # Garantie à tenir quoi que l'IA écrive : chaque ligne dessinée a une source qui contient ses nombres.
        for r in out["rows"]:
            source = plain(out["hits"][r["index"]]["title"] + " " + out["hits"][r["index"]]["text"])
            for number in re.findall(r"\d+(?:,\d+)?", plain(r["value"])):
                assert number in source, (request, r, source)
        wrong = [l for l in lines if not any(a.lower() in l and b in l for a, b in wanted)]
        report.append({"request": request, "kind": out["kind"], "expected": len(wanted), "found": len(found), "rows": [f'{r["label"]} | {r["value"]}' for r in out["rows"]],
                       "others": wrong, "read": [h["text"][:50] for h in out["hits"]], "rejected": [f'{r["label"]} | {r["value"]}' for r in out["rejected"]], "missing": out["missing"], "note": out["note"], "seconds": round(time.time() - started, 1)})
    (root / ".build/essai-openui/visuels.json").write_text(json.dumps(report, ensure_ascii=False, indent=1), encoding="utf-8")
    for r in report:
        print("VISUEL", json.dumps(r, ensure_ascii=False), flush=True)

    # À l'écran : la demande tapée dans la barre, puis les boutons sous une réponse.
    call("lock", session=sid)
    page.reload()
    page.locator("#secret").fill(TEST_PASSWORD)
    page.get_by_role("button", name="Déverrouiller", exact=True).click()
    page.set_viewport_size({"width": 1920, "height": 1040})
    shots = root / ".build/interface-captures/visuels"
    shots.mkdir(parents=True, exist_ok=True)
    field = page.get_by_label("Dépose ou demande")
    for number, (request, kind, _) in enumerate(asked, 1):
        page.get_by_role("button", name="Tout le coffre", exact=True).first.click()
        field.fill(request)
        expect(page.get_by_role("button", name=re.compile("^Préparer le visuel"))).to_be_visible()
        field.press("Enter")
        done = page.locator(".visual-page .card, .visual-page [role=status].note, .feedback")
        expect(done.first).to_be_visible(timeout=180000)
        time.sleep(1.2)
        page.screenshot(path=str(shots / f"{number}.png"))
        if page.locator(".visual-page .card").count():
            page.locator(".visual-page .card").screenshot(path=str(shots / f"carte-{number}.png"))
    # La source d'une ligne s'ouvre.
    page.get_by_role("button", name="Tout le coffre", exact=True).first.click()
    field.fill(asked[0][0])
    field.press("Enter")
    cite = page.locator(".visual-page .card .cite").first
    expect(cite).to_be_visible(timeout=180000)
    cite.click()
    expect(page.get_by_role("dialog", name="Source citée")).to_contain_text("Devis")
    page.keyboard.press("Escape")
    # Sous une réponse ordinaire, « Voir en » propose les trois formes.
    page.get_by_role("button", name="Tout le coffre", exact=True).first.click()
    field.fill("Quel est le tarif de la Salle Atrium ?")
    field.press("Enter")
    shapes = page.get_by_role("group", name="Voir en visuel")
    expect(shapes).to_be_visible(timeout=180000)
    page.screenshot(path=str(shots / "reponse-voir-en.png"))
    shapes.get_by_role("button", name="Tableau").click()
    expect(page.locator(".visual-page .card, .visual-page [role=status].note").first).to_be_visible(timeout=180000)
    print("PASS : visuels demandés, sources ouvertes, boutons sous la réponse.", flush=True)


def migration(page, call, tmp, root):
    path = os.environ["COFFRE_QA_MIGRATE"]
    if not Path(path).exists():
        sid = call("create", path=path, password=TEST_PASSWORD)["session"]
        call("note", session=sid, text="Le chantier v3 compte sept fenêtres.")
    else:
        sid = call("unlock", path=path, password=TEST_PASSWORD)["session"]
        items = call("list", session=sid)
        assert len(items) == 1 and not items[0]["space"]
        doc = call("document", session=sid, id=items[0]["id"])
        assert doc["body"] == "Le chantier v3 compte sept fenêtres."
        assert not call("spaces", session=sid)
        work = call("space_create",session=sid,name="Travail")
        call("move", id=doc["id"], space=work, session=sid)
        assert call("list", session=sid)[0]["space"] == work
    call("lock", session=sid)
    print("PASS : fixture de migration", flush=True)


def commerce(page, call, tmp, root):
    keys = root / ".build/local-commerce"
    token = (keys / "licence-test.txt").read_text().strip()
    assert call("license_status")["days"] == 14
    sid = call("create", path=call("inspect")["path"], password=TEST_PASSWORD)["session"]
    note = call("note", text="Essai de lecture", session=sid)
    with sqlite3.connect(tmp / "data/licence.sqlite") as db:
        db.execute("UPDATE installation SET started=started-15*86400")
    db.close()
    assert call("license_status")["mode"] == "expired"

    def refused(op, **args):
        try:
            call(op, **args)
        except Error:
            return
        raise AssertionError(op + " accepté")

    refused("note", text="essai expiré", session=sid)
    assert call("document", id=note, session=sid)["body"] == "Essai de lecture"
    refused("license_activate", token=token[:-10] + "invalid")
    call("lock", session=sid)
    page.reload()
    page.locator("#secret").fill(TEST_PASSWORD)
    page.get_by_role("button", name="Déverrouiller", exact=True).click()
    page.get_by_role("button", name="Réglages", exact=True).click()
    expect(page.get_by_text("Essai terminé", exact=True)).to_be_visible()
    page.get_by_label("Licence Coffre").fill(token)
    page.get_by_role("button", name="Activer hors ligne").click()
    expect(page.get_by_text("Licence activée", exact=True)).to_be_visible()
    assert call("license_status")["mode"] == "licensed"
    directory = tmp / "update"
    directory.mkdir()
    package = directory / "fixture.bin"
    if artifact := os.environ.get("COFFRE_TEST_UPDATE_ARTIFACT"):
        # Copy before corrupting the test response. Preserve the release artifact.
        shutil.copyfile(artifact, package)
        signature = Path(artifact + ".sig").read_text().strip()
    else:
        package.write_bytes(b"fixture de mise a jour locale")
        signer = root / "node_modules/@tauri-apps/cli/tauri.js"
        subprocess.run(
            [
                "node",
                str(signer),
                "signer",
                "sign",
                "-f",
                str(keys / "update.key"),
                str(package),
            ],
            check=True,
            stdout=subprocess.DEVNULL,
        )
        signature = Path(str(package) + ".sig").read_text().strip()
    version = "0.2.0" if artifact else "9.0.0"
    meta = dict(
        version=version,
        pub_date=dt.datetime.now(dt.timezone.utc).isoformat(),
        platforms={
            "windows-x86_64": dict(
                url="https://127.0.0.1:19876/fixture.bin",
                signature=signature,
            )
        },
    )
    (directory / "latest.json").write_text(json.dumps(meta))

    class Handler(http.server.SimpleHTTPRequestHandler):
        def __init__(self, *args, **kwargs):
            super().__init__(*args, directory=str(directory), **kwargs)

        def log_message(self, *args):
            pass

    with http.server.ThreadingHTTPServer(("127.0.0.1", 19876), Handler) as server:
        tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        tls.load_cert_chain(keys / "tls.pem", keys / "tls.key")
        server.socket = tls.wrap_socket(server.socket, server_side=True)
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            assert call("update_check")["version"] == version
            assert call("update_verify")["available"]
            package.write_bytes(b"altered")
            refused("update_verify")
        finally:
            server.shutdown()
            thread.join()
    print(
        "PASS : 14 jours, expiration, licence Ed25519 et mise à jour signée sur HTTPS local",
        flush=True,
    )


def offline_demo(page, call, tmp, root):
    assert os.environ.get("COFFRE_OFFLINE") == "1"
    path = call("inspect")["path"]
    sid = call("create", path=path, password=TEST_PASSWORD)["session"]
    call("import_models", path=os.environ["COFFRE_TEST_MODELS"])
    work = call("space_create",session=sid,name="Travail")
    personal = call("space_create",session=sid,name="Perso")
    folder = call("space_create", session=sid, name="Atlas", space=work)
    audio_file = tmp / "Point équipe.wav"
    subprocess.run(
        [
            "ffmpeg",
            "-nostdin",
            "-loglevel",
            "error",
            "-i",
            os.environ["COFFRE_TEST_AUDIO"],
            "-af",
            "adelay=3500:all=1",
            str(audio_file),
        ],
        check=True,
    )
    call(
        "import",
        session=sid,
        paths=[
            str(root / "tools/fixtures/Avenant Atlas.pdf"),
            str(audio_file),
        ],
        space=folder,
    )
    call(
        "note",
        session=sid,
        text="L’équipe Atlas utilise MapLibre pour la carte.",
        space=folder,
    )
    call(
        "note",
        session=sid,
        text="Le contrat privé prévoit une autre date.",
        space=personal,
    )
    print("Indexation du coffre de démonstration", flush=True)
    while call("work", session=sid):
        pass
    vocal = next(i for i in call("list", session=sid) if i["kind"] == "audio")
    passage = call("document", session=sid, id=vocal["id"])["passages"][-1]
    assert passage["start"] > 1, passage
    call(
        "notebook",
        session=sid,
        space=folder,
        question="Carnet de la réunion",
        entries=[
            dict(
                text=passage["text"],
                quote=passage["text"],
                source=vocal["id"],
                cid=passage["cid"],
            )
        ],
    )
    call("lock", session=sid)
    page.reload()
    page.locator("#secret").fill(TEST_PASSWORD)
    page.get_by_role("button", name="Déverrouiller", exact=True).click()
    field = page.get_by_role("textbox", name="Dépose ou demande")
    field.wait_for()
    browser = page.context.new_cdp_session(page)
    browser.send("Network.enable")
    browser.send(
        "Network.emulateNetworkConditions",
        {"offline": True, "latency": 0, "downloadThroughput": 0, "uploadThroughput": 0},
    )
    assert page.evaluate("navigator.onLine") is False
    try:
        call("install", key="writer")
    except Error as err:
        assert "hors ligne" in str(err)
    else:
        raise AssertionError("Téléchargement autorisé")
    dest = tmp / "frames"
    dest.mkdir()
    frames = []

    def frame(event):
        file = dest / f"{len(frames):05}.jpg"
        file.write_bytes(base64.b64decode(event["data"]))
        frames.append((file, time.monotonic()))
        browser.send("Page.screencastFrameAck", {"sessionId": event["sessionId"]})

    print("Capture du parcours local", flush=True)
    browser.on("Page.screencastFrame", frame)
    browser.send(
        "Page.startScreencast",
        {
            "format": "jpeg",
            "quality": 90,
            "maxWidth": 1200,
            "maxHeight": 900,
            "everyNthFrame": 2,
        },
    )
    start = time.monotonic()

    def pause(ms=1200):
        page.wait_for_timeout(ms)

    page.get_by_role("button", name="Espaces", exact=True).click()
    pause()
    page.locator(".space-drawer").get_by_role(
        "button", name="Atlas", exact=True
    ).click()
    pause()
    expect(page.locator(".deposits")).not_to_contain_text("contrat privé")
    field.fill("Quelle est la date de livraison du contrat Atlas ?")
    pause()
    field.press("Enter")
    save = page.get_by_role("button", name="Enregistrer dans un carnet")
    save.wait_for()
    pause(2500)
    page.get_by_role("button", name=re.compile(r"^Ouvrir la source ")).first.click()
    expect(page.get_by_role("dialog", name="Source citée")).to_be_visible()
    pause(1900)
    page.keyboard.press("Escape")
    save.click()
    page.get_by_role("button", name="Modifier la note").click()
    title = page.get_by_label("Titre", exact=True)
    title.fill("Carnet du projet Atlas")
    text = page.get_by_label("Texte de la note")
    text.fill(text.input_value() + "\n- [ ] Relire l’avenant")
    pause(1300)
    page.get_by_role("button", name="Enregistrer", exact=True).click()
    check = page.get_by_role("checkbox", name="Relire l’avenant")
    check.check()
    expect(check).to_be_checked()
    pause()
    page.locator(".note-ref").first.click()
    expect(page.locator(".page-image img")).to_be_visible()
    pause(1600)
    page.get_by_role("button", name="Graphe", exact=True).click()
    expect(page.get_by_role("button", name="Ontologie")).to_be_visible()
    pause(2000)
    page.get_by_role("button", name="Accueil", exact=True).click()
    page.locator(".item-row").filter(has_text="Carnet de la réunion").click()
    page.locator(".note-ref").first.click()
    page.wait_for_function(
        "(start) => (document.querySelector('audio')?.currentTime ?? 0) >= start - 0.15",
        arg=passage["start"],
    )
    expect(page.locator(".transcript-text")).to_contain_text(passage["text"])
    pause(1600)
    page.get_by_role("button", name="Retour", exact=True).click()
    expect(page.get_by_role("heading", name="Carnet de la réunion")).to_be_visible()
    page.get_by_role("button", name="Retour", exact=True).click()
    page.locator(".item-row").filter(has_text="Carnet du projet Atlas").click()
    expect(check).to_be_checked()
    pause(1000)
    browser.send("Page.stopScreencast")
    if not frames:
        raise RuntimeError("Aucune image capturée")
    elapsed = time.monotonic() - start
    # Keep each static screen readable and abbreviate long waits for inference.
    intervals = [
        min(
            3.0,
            max(
                0.001,
                (frames[i + 1][1] if i + 1 < len(frames) else start + elapsed) - at,
            ),
        )
        for i, (_, at) in enumerate(frames)
    ]
    scale = 60 / sum(intervals)
    manifest = []
    for (file, _), duration in zip(frames, intervals):
        manifest += ["file '" + file.name + "'", "duration " + str(duration * scale)]
    manifest.append("file '" + frames[-1][0].name + "'")
    (dest / "frames.txt").write_text("\n".join(manifest))
    output = root / "Livraison/Coffre-demo-hors-ligne.mp4"
    subprocess.run(
        [
            "ffmpeg",
            "-nostdin",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "concat",
            "-safe",
            "0",
            "-i",
            str(dest / "frames.txt"),
            "-vf",
            "fps=25,pad=ceil(iw/2)*2:ceil(ih/2)*2,tpad=stop_mode=clone:stop_duration=2",
            "-t",
            "60",
            "-c:v",
            "libx264",
            "-crf",
            "19",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
            str(output),
        ],
        check=True,
    )
    print(
        "PASS : carnet, citations PDF, cases, espaces, graphe et 60 s de capture hors ligne",
        flush=True,
    )

def warm_start(page, call, tmp, root):
    call("import_models", path=os.environ["COFFRE_TEST_MODELS"])
    sid = call("create", path=call("inspect")["path"], password=TEST_PASSWORD)["session"]
    call("lock", session=sid)
    page.reload()
    page.locator("#secret").fill(TEST_PASSWORD)
    page.get_by_role("button", name="Déverrouiller", exact=True).click()
    page.get_by_role("button", name="Espaces", exact=True).click()
    expect(page.get_by_role("button", name="Tout le coffre", exact=True)).to_be_visible()
    # Observe this QA installation's children before submitting any question.
    deadline = time.monotonic() + 60
    expected_dir = Path(os.environ["COFFRE_TEST_EXE"]).resolve().parent
    while time.monotonic() < deadline:
        result = subprocess.check_output([
            "powershell", "-NoProfile", "-Command",
            "Get-Process -Name llama-server,ka-worker -ErrorAction SilentlyContinue | ForEach-Object Path; exit 0"
        ], text=True)
        names = {Path(line).name for line in result.splitlines() if Path(line).is_relative_to(expected_dir)}
        if names == {"llama-server.exe", "ka-worker.exe"}:
            break
        page.wait_for_timeout(500)
    else:
        raise AssertionError("Les deux moteurs doivent démarrer avant la première question")
    page.get_by_role("button", name="Fermer les espaces").click()
    page.get_by_role("button", name="Réglages", exact=True).click()
    page.get_by_role("button", name="Simuler un achat").click()
    expect(page.get_by_text("Licence activée", exact=True)).to_be_visible()
    assert call("license_status")["mode"] == "licensed"
    print("PASS : espaces sur coffre vide et achat simulé", flush=True)
