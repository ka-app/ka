"""« C'est qui X ? » sur de longs vocaux dictés d'un bloc. Noms et organisations inventés.

Lot « reglage » : sert à comprendre et corriger. Lot « controle » : écrit avant la correction,
lancé seulement une fois la correction figée (COFFRE_WHO_SET=controle).
"""

import os
import re
import time

from playwright.sync_api import expect

# Mots de passe des coffres de test jetables (10 caractères minimum depuis Ka).
TEST_PASSWORD = "0042" * 3

REGLAGE = {
    "notes": [
        "Là du coup, si tu suis l'organisation, ça fait Norvex qui est l'entreprise, Philippe Garnier, qui est le CEO Monde, Franck Lemoine, le PDG France, et Emmanuel Rochet, qui est le responsable data IA France, et ensuite il y a Thierry Vasseur qui est CTO, et ensuite il y a moi, qui suis développeur d'applications. Et d'ailleurs, Emmanuel Rochet est le responsable de Marine Aubry, il est au-dessus d'elle. Et elle, elle est SLM, on appelle ça, Service Line Manager.",
        "Donc là, il y a eu déjà le concours innovation que j'ai remporté. Avec les finalistes, il y avait Tristan, il y avait Patrice, il y avait Tom. J'étais à Lyon d'ailleurs, pour l'occasion. A la suite de ça, j'ai fait un comité de direction avec Franck Lemoine qui est le PDG de Norvex France. Dans le monde, le PDG Norvex Group monde, c'est Philippe Garnier. Donc j'ai été faire le comité. Et du coup, c'est Emmanuel Rochet, celui qui gère toute la data et l'IA chez Norvex. Emmanuel Rochet a donné l'organisation de tout ça à Karim. C'est Karim qui va coordonner tout le monde à l'échelle nationale pour ce projet d'avant-vente. Il faut savoir que derrière, il y a un CTO qui s'appelle Thierry Vasseur, qui lui a un vrai moteur sur les avant-ventes. Et moi, tout ce que je fais, c'est la partie interface, la partie analyse de risque, aide à la décision. Enfin voilà.",
        "Alors pour le chantier de la salle des fêtes, il faut que je note ça. Madame Delorme, c'est l'architecte, c'est elle qui signe les plans. Le plombier c'est Bruno Faure, il passe le mardi. Et Sophie Marchal, elle, c'est la trésorière de l'association, c'est à elle qu'on envoie les factures. Bon, on a aussi parlé de la peinture mais rien de décidé.",
        "Retour de la consultation d'hier. Le docteur Lambert est la cardiologue qui suit mon père. L'infirmière qui passe à la maison s'appelle Julie Perrin. Et pour la pharmacie, on voit avec monsieur Haddad, le pharmacien de la rue des Tilleuls. Mon père doit refaire une prise de sang bientôt.",
    ],
    # (question, mots attendus dans une phrase vérifiée, mots interdits)
    "questions": [
        ("Du coup Philippe Garnier c'est qui ?", ["Garnier", "monde"], ["CTO", "France"]),
        ("Qui est Franck Lemoine ?", ["Lemoine", "France"], ["Monde", "CTO"]),
        ("C'est qui Thierry Vasseur ?", ["CTO"], ["Monde", "PDG"]),
        ("Quel est le rôle de Marine Aubry ?", ["Service Line Manager"], ["CTO", "PDG"]),
        ("Qui est le responsable de Marine Aubry ?", ["Rochet"], []),
        ("Qui est le CTO ?", ["Vasseur"], ["Garnier"]),
        ("Qui va coordonner le projet d'avant-vente à l'échelle nationale ?", ["Karim"], []),
        ("Madame Delorme c'est qui ?", ["architecte"], ["plombier", "trésorière"]),
        ("C'est qui Sophie Marchal ?", ["trésorière"], ["architecte"]),
        ("Qui est le plombier ?", ["Faure"], []),
        ("Qui est le docteur Lambert ?", ["cardiologue"], ["pharmacien", "infirmière"]),
        ("C'est qui Julie Perrin ?", ["infirmière"], ["cardiologue"]),
    ],
    # Aucune réponse rédigée ne doit sortir.
    "pieges": [
        "Qui est Julien Moreau ?",
        "Qui est le directeur financier de Norvex ?",
        "C'est qui Tristan Dubois ?",
        "Quel est le salaire de Philippe Garnier ?",
        "Qui est l'électricien du chantier ?",
        "Quel âge a le docteur Lambert ?",
        "Qui est le responsable de Philippe Garnier ?",
    ],
}

CONTROLE = {
    "notes": [
        "Bon je fais le point sur le club avant d'oublier. Le président c'est Yannick Roussel, il a été élu en septembre. Nadia Ferrand est la secrétaire, elle s'occupe des licences. Pour les U15 l'entraîneur c'est Mathis Colin, et son adjointe c'est Léa Fontaine. Gérard, lui, gère la buvette. On a aussi un souci avec le terrain mais ça c'est la mairie.",
        "Réunion fournisseurs de ce matin. Donc chez Ateliers Brochet, notre contact c'est Céline Roy, la directrice commerciale. Olivier Masson est le responsable qualité, c'est lui qu'on appelle en cas de pièce défectueuse. Le transport est assuré par la société Kervella, et là c'est Samuel Le Goff, le chef d'exploitation, qui valide les créneaux. Antoine, le nouvel alternant, suit les commandes avec moi.",
        "Pour la succession de mamie, maître Vidal est la notaire. Mon oncle Pascal est l'exécuteur testamentaire. L'agent immobilier qui estime la maison s'appelle Romain Chevalier. Et c'est ma cousine Inès qui garde les clés en attendant.",
    ],
    "questions": [
        ("Yannick Roussel c'est qui ?", ["président"], ["secrétaire", "entraîneur"]),
        ("Qui est Nadia Ferrand ?", ["secrétaire"], ["président"]),
        ("C'est qui l'entraîneur des U15 ?", ["Colin"], ["Roussel"]),
        ("Qui est Léa Fontaine ?", ["adjointe"], ["président", "secrétaire"]),
        ("Du coup Céline Roy c'est qui ?", ["commerciale"], ["qualité", "exploitation"]),
        ("Qui est le responsable qualité ?", ["Masson"], ["Roy"]),
        ("C'est qui Samuel Le Goff ?", ["exploitation"], ["qualité", "commerciale"]),
        ("Qui appeler en cas de pièce défectueuse ?", ["Masson"], []),
        ("Qui est maître Vidal ?", ["notaire"], ["immobilier"]),
        ("Romain Chevalier c'est qui ?", ["immobilier"], ["notaire"]),
        ("Qui garde les clés de la maison ?", ["Inès"], ["Pascal"]),
        ("Qui est l'exécuteur testamentaire ?", ["Pascal"], ["Vidal"]),
    ],
    "pieges": [
        "Qui est Hugo Bertin ?",
        "Qui est le vice-président du club ?",
        "Quel est le numéro de Céline Roy ?",
        "Qui est le banquier de la succession ?",
        "Depuis quand Olivier Masson travaille chez Ateliers Brochet ?",
        "Qui entraîne les U17 ?",
        "C'est qui le maire ?",
    ],
}


def who(page, call, tmp, root):
    name = os.environ.get("COFFRE_WHO_SET", "reglage")
    data = {"reglage": REGLAGE, "controle": CONTROLE}[name]
    sid = call("create", path=call("inspect")["path"], password=TEST_PASSWORD)["session"]
    call("import_models", path=os.environ["COFFRE_TEST_MODELS"])
    for text in data["notes"]:
        call("note", session=sid, text=text)
    while call("work", session=sid):
        pass
    right = wrong = silent = 0
    trap_written = []
    times = []

    def ask(question):
        a = call("ask", session=sid, question=question)
        times.append(a.get("timing", {}).get("writerMs") or 0)
        said = " ".join(l["text"] for l in a.get("lines", []) if l.get("verified"))
        return a, said

    def trace(a):
        print("      brut:", repr(a.get("rawWriter")), "| juge:", a.get("onTopic"), "|", a.get("diagnostic") or a.get("fallback", ""))
        for line in a.get("checkedLines", []):
            print("      -", line["verified"], line.get("scoreNli"), line.get("verification"), line["text"])

    for question, wanted, banned in data["questions"]:
        a, said = ask(question)
        if a["mode"] == "answer" and all(w.lower() in said.lower() for w in wanted) and not any(b.lower() in said.lower() for b in banned):
            right += 1
            print("JUSTE  ", question, "→", said)
        elif a["mode"] == "answer":
            wrong += 1
            print("À LIRE ", question, "→", said)
            trace(a)
        else:
            silent += 1
            print("MUET   ", question, a["mode"])
            trace(a)
    for question in data["pieges"]:
        a, said = ask(question)
        if a["mode"] in ("answer", "calcul"):
            trap_written.append(question)
            print("PIÈGE RÉDIGÉ", question, "→", said)
            trace(a)
        else:
            print("piège refusé", question)
    total = len(data["questions"])
    print(f"BILAN {name} : justes {right}/{total} · à lire {wrong} · sans réponse {silent} · pièges rédigés {len(trap_written)}/{len(data['pieges'])}"
          f" · rédaction médiane {sorted(times)[len(times) // 2]} ms")
    call("lock", session=sid)


# Tournures écrites après les règles du graphe et avant leur premier essai.
GRAPHE_NEUF = {
    "notes": [
        "Notre DRH, Claire Dumont, revient lundi. Paul Mercier a été nommé directeur technique le 12 mars. Pour la compta, voyez avec Hélène Girard, notre comptable, au 01 99 00 53 00.",
        "Julien Perrot travaille comme développeur web chez nous depuis le 3 avril 2025. Son tuteur est Marc Fontaine. La formation coûte 2 400 euros, la facture part à compta@exemple.fr.",
        "Le nouveau Product Owner s'appelle Nora Belkacem. Antoine Rey n'est pas le chef de projet. Camille Noël, en tant que consultante, intervient le 18 juin.",
    ],
    "roles": {("Claire Dumont", "DRH"), ("Paul Mercier", "directeur technique"), ("Hélène Girard", "comptable"),
              ("Julien Perrot", "développeur web"), ("Nora Belkacem", "Product Owner"), ("Camille Noël", "consultante")},
}
GRAPHE_DERNIER = {
    "notes": [
        "On accueille Sarah Benali, qui devient responsable marketing. Mon dentiste, Yves Laurent, a déplacé le rendez-vous.",
        "Thomas Girard a été nommé président en janvier. Emma Dubois est notre nouvelle stagiaire. Pour le toit, l'architecte reste Karim Haddad.",
        "Hugo Martin intervient en tant que coach. Lucie Bernard, ingénieure chez Altéa, présentera le projet. Pierre Roux ne sera jamais trésorier.",
    ],
    "roles": {("Sarah Benali", "responsable marketing"), ("Yves Laurent", "dentiste"), ("Thomas Girard", "président"),
              ("Emma Dubois", "stagiaire"), ("Karim Haddad", "architecte"), ("Hugo Martin", "coach"), ("Lucie Bernard", "ingénieure")},
}
ROLES_ATTENDUS = {
    "reglage": {("Philippe Garnier", "CEO Monde"), ("Franck Lemoine", "PDG France"), ("Emmanuel Rochet", "responsable data IA France"),
                ("Thierry Vasseur", "CTO"), ("Marine Aubry", "Service Line Manager"), ("Delorme", "architecte"), ("Bruno Faure", "plombier"),
                ("Sophie Marchal", "trésorière"), ("Lambert", "cardiologue"), ("Julie Perrin", "infirmière"), ("Haddad", "pharmacien")},
    "controle": {("Yannick Roussel", "président"), ("Nadia Ferrand", "secrétaire"), ("Mathis Colin", "entraîneur"), ("Léa Fontaine", "adjointe"),
                 ("Céline Roy", "directrice commerciale"), ("Olivier Masson", "responsable qualité"), ("Samuel Le Goff", "chef d'exploitation"),
                 ("Antoine", "alternant"), ("Vidal", "notaire"), ("Pascal", "exécuteur testamentaire"), ("Romain Chevalier", "agent immobilier")},
}


def roles(page, call, tmp, root):
    """Quels liens « a pour rôle » le graphe propose-t-il avec le vrai modèle d'entités ?"""
    name = os.environ.get("COFFRE_WHO_SET", "reglage")
    data = {"reglage": REGLAGE, "controle": CONTROLE, "neuf": GRAPHE_NEUF, "dernier": GRAPHE_DERNIER}[name]
    notes = data["notes"]
    expected = data.get("roles") or ROLES_ATTENDUS[name]
    sid = call("create", path=call("inspect")["path"], password=TEST_PASSWORD)["session"]
    call("import_models", path=os.environ["COFFRE_TEST_MODELS"])
    for text in notes:
        call("note", session=sid, text=text)
    while call("work", session=sid):
        pass
    graph = call("graph", session=sid)
    label = {n["id"]: n["label"] for n in graph["nodes"]}
    found = [(label[e["source"]], label[e["target"]]) for e in graph["edges"] if e["kind"] == "holds"]
    good, matched = [], set()
    for person, role in found:
        hit = next((x for x in expected if x[0].lower() in person.lower() and x[1].lower() == role.lower()), None)
        good.append(hit is not None)
        if hit:
            matched.add(hit)
        print("  juste " if hit else "  FAUX  ", person, "→", role)
    for person, role in sorted(expected - matched):
        print("  manqué", person, "→", role)
    kinds = {}
    for node in graph["nodes"]:
        kinds.setdefault(node["kind"], []).append(node["label"])
    for kind in ("ROLE", "DATE", "MONEY", "CONTACT", "ORG"):
        print(" ", kind, kinds.get(kind, []))
    print(f"BILAN {name} : liens justes {sum(good)} · faux {len(good) - sum(good)} · attendus trouvés {len(matched)}/{len(expected)}")
    call("lock", session=sid)
    # Capture du graphe tel que l'écran le montre.
    page.reload()
    page.locator("#secret").fill(TEST_PASSWORD)
    page.get_by_role("button", name="Déverrouiller", exact=True).click()
    page.get_by_role("button", name="Liens", exact=True).click()
    page.locator(".canvas g.node").first.wait_for()
    time.sleep(2.5)
    page.locator(".canvas").scroll_into_view_if_needed()
    time.sleep(0.5)
    (root / ".build/interface-captures").mkdir(exist_ok=True)
    page.screenshot(path=str(root / ".build/interface-captures/graphe-types.png"))


def classer(page, call, tmp, root):
    """Dans une note : classer à la main un événement, une méthode et un rôle, puis modifier la note."""
    path = call("inspect")["path"]
    page.locator("#secret").fill(TEST_PASSWORD)
    page.get_by_role("button", name="Créer le coffre", exact=True).click()
    page.locator("input[type=checkbox]").check()
    page.get_by_role("button", name="Ouvrir le coffre", exact=True).click()
    page.get_by_label("Dépose ou demande").fill("Marine Aubry, qui est SLM, prépare le salon Horizon avec la méthode Kanban.")
    page.get_by_label("Dépose ou demande").press("Enter")
    page.locator(".deposit-open").first.click()
    toggle = page.get_by_role("button", name=re.compile("^Classer des mots"))
    expect(toggle).to_have_attribute("aria-expanded", "false")
    toggle.click()

    def pick(words, kind):
        page.locator(".page-extract .passages").evaluate("""(box,words)=>{const walk=document.createTreeWalker(box,NodeFilter.SHOW_TEXT);let n;
            while((n=walk.nextNode())){const at=n.textContent.indexOf(words);if(at>=0){const r=document.createRange();r.setStart(n,at);r.setEnd(n,at+words.length);
            const s=getSelection();s.removeAllRanges();s.addRange(r);box.dispatchEvent(new MouseEvent('mouseup',{bubbles:true}));return}}throw new Error('texte absent : '+words)}""", words)
        page.get_by_label("Type d’entité").select_option(label=kind)
        page.locator(".page-extract form").get_by_role("button", name="Enregistrer").click()
        expect(page.locator(".page-extract .doc-chip").filter(has_text=words)).to_have_attribute("title", kind)

    pick("Marine Aubry", "Personne")
    pick("SLM", "Rôle")
    pick("salon Horizon", "Événement")
    pick("Kanban", "Méthode")
    shots = root / ".build/interface-captures"
    shots.mkdir(exist_ok=True)
    page.screenshot(path=str(shots / "classer-note.png"))
    # Modifier la note garde les classements des mots toujours présents.
    page.get_by_role("button", name="Modifier la note").click()
    area = page.locator(".note-editor textarea")
    area.fill("Marine Aubry, qui est SLM, prépare le salon Horizon avec la méthode Kanban. Réunion lundi.")
    page.locator(".note-editor form").get_by_role("button", name="Enregistrer").click()
    expect(area).to_have_count(0)
    if page.get_by_role("button", name=re.compile("^Classer des mots")).get_attribute("aria-expanded") == "false":
        page.get_by_role("button", name=re.compile("^Classer des mots")).click()
    for words, kind in [("salon Horizon", "Événement"), ("Kanban", "Méthode"), ("SLM", "Rôle")]:
        expect(page.locator(".page-extract .doc-chip").filter(has_text=words).first).to_have_attribute("title", kind)
    page.get_by_role("button", name="Liens", exact=True).click()
    for label in ["Marine Aubry", "SLM", "salon Horizon", "Kanban"]:
        expect(page.locator(f'.canvas g.node[aria-label="{label}"]')).to_have_count(1, timeout=30000)
    time.sleep(2.5)
    page.locator(".canvas").scroll_into_view_if_needed()
    time.sleep(0.5)
    page.screenshot(path=str(shots / "graphe-manuel.png"))
    page.get_by_role("button", name="Tout le coffre", exact=True).click()
    page.get_by_role("button", name=re.compile("^À trancher")).click()
    expect(page.locator(".review article").filter(has_text="Marine Aubry a pour rôle SLM")).to_have_count(1)
    print("PASS : classement manuel dans une note, conservé après modification, relié dans le graphe.")
