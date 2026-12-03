"""Capture tous les écrans et compose le dossier de maquette (scénario `maquette` de test_desktop.py).

Coffre temporaire rempli avec les exemples. Sortie : docs/maquette/ (PNG, PDF, page HTML).
"""

import html
import os
from pathlib import Path
import re
import shutil
import time
import traceback

from seed_examples import build_files

WIDTH, HEIGHT = 1280, 820

# (fichier, partie, titre, à quoi sert l'écran, points à réfléchir)
SCREENS = [
    ("01-creation", "Entrée", "Créer le coffre", "Premier lancement : choisir un mot de passe (4 caractères minimum).", "Rien n'explique la promesse du produit avant de demander un mot de passe."),
    ("02-phrase", "Entrée", "Phrase de récupération", "Les 12 mots à conserver, avec case à cocher obligatoire.", "Moment critique : sans mot de passe ni phrase, tout est perdu."),
    ("03-accueil-vide", "Accueil", "Accueil, coffre vide", "Un seul champ pour déposer ou demander.", "Premier usage : comment donner envie de déposer quelque chose ?"),
    ("04-deverrouillage", "Entrée", "Ouvrir le coffre", "Mot de passe, autre dossier, restauration, mot de passe oublié.", ""),
    ("05-accueil", "Accueil", "Accueil avec dépôts", "Champ, import de fichiers ou de dossier, liste des derniers dépôts.", "La liste devient longue : tri, filtres, aperçu du contenu ?"),
    ("06-saisie", "Accueil", "Saisie : note ou question", "Coffre devine note ou question ; le bouton secondaire inverse.", "La différence entre déposer et demander doit se voir immédiatement."),
    ("07-vocal", "Accueil", "Enregistrement vocal", "Deux fins possibles : garder le vocal, ou le poser comme question.", "Montrer qu'on enregistre : niveau du son, durée, annulation."),
    ("08-menu-depot", "Accueil", "Menu d'un dépôt", "Ouvrir, exporter en clair, supprimer.", ""),
    ("09-supprimer-depot", "Accueil", "Supprimer un dépôt", "Confirmation avant effacement.", ""),
    ("10-espaces", "Espaces", "Rail des espaces", "Une pastille par espace à gauche. Au survol : nom, dépôts, choses à trancher (badge orange). Sous-dossiers empilés derrière leur parent, dépliés au survol. Soleil/lune : mode clair ou sombre.", "Reconnaît-on un espace à sa seule initiale ?"),
    ("11-nouvel-espace", "Espaces", "Créer un espace", "Nom et option d'isolement, avec son explication.", "« Isolé » n'est pas un second mot de passe : le dire sans ambiguïté."),
    ("12-supprimer-espace", "Espaces", "Supprimer un espace", "Garder le contenu (remonté d'un niveau) ou tout supprimer.", "Action destructrice : hiérarchie des boutons."),
    ("13-accueil-isole", "Espaces", "Accueil d'un espace isolé", "Aperçu, état isolé, bouton pour retirer l'isolement.", "Comment sentir qu'on est dans une zone à part ?"),
    ("14-reponse-redigee", "Réponses", "Réponse rédigée", "Phrases vérifiées, chacune avec le numéro de sa source.", "Écran le plus important : confiance et accès à la preuve."),
    ("15-reponse-calcul", "Réponses", "Réponse calculée", "L'opération, puis l'origine de chaque nombre : document ou question.", "Rendre évident ce qui vient du coffre et ce qui vient de la personne."),
    ("16-extraits", "Réponses", "Extraits seulement", "Aucune réponse rédigée retenue : passages bruts.", "Aujourd'hui vécu comme un échec : comment le présenter utilement ?"),
    ("17-pas-trouve", "Réponses", "Pas trouvé", "Absence assumée, étendue de la recherche, passages proches.", "L'honnêteté sur l'absence est une promesse du produit."),
    ("18-source", "Réponses", "Panneau de la source citée", "La preuve s'ouvre à côté de la réponse, passage surligné.", ""),
    ("19-doc-texte", "Documents", "Document texte", "Contenu, entités repérées, classement dans un espace.", ""),
    ("20-doc-pdf", "Documents", "Document PDF", "Pages affichées et texte extrait.", ""),
    ("21-doc-image", "Documents", "Image", "Image et texte lu dedans.", ""),
    ("22-doc-tableau", "Documents", "Tableau", "Chaque ligne devient un passage avec son emplacement.", "Un tableau est présenté comme du texte : une vraie grille ?"),
    ("23-doc-vocal", "Documents", "Vocal et transcription", "Lecteur audio, transcription modifiable, noms à étiqueter.", "Les mots mal transcrits sont invisibles : comment les corriger vite ?"),
    ("24-apercu", "Synthèse", "Aperçu d'un espace", "En bref, carte, à suivre, ce qui a changé, à vérifier, notes personnelles.", "Page très longue : quoi montrer en premier ?"),
    ("33-a-trancher", "Synthèse", "À trancher", "Relations et faits proposés : confirmer, rejeter, annuler, voir la source.", "Quand et comment inviter à trancher sans insister ?"),
    ("25-graphe", "Connexions", "Graphe", "Points déplaçables, zoom, recherche, liste des nœuds.", "Lisibilité quand il y a des centaines de points."),
    ("26-graphe-selection", "Connexions", "Graphe, point sélectionné", "Voisins mis en avant, relations, preuves, création d'un lien.", ""),
    ("27-ontologie", "Connexions", "Ontologie", "Classes, membres et propriétés.", "Vocabulaire très technique pour un grand public."),
    ("28-faits", "Connexions", "Faits sourcés", "Chronologie, engagements, comparaisons à confirmer ou corriger.", ""),
    ("29-reglages-coffre", "Réglages", "Réglages : coffre", "Sauvegarde, export, dossier surveillé, mot de passe, réinitialisation.", "Trop de choses sur un seul niveau."),
    ("30-reglages-modeles", "Réglages", "Réglages : modèles locaux", "Installation des modèles d'IA et choix de la carte graphique.", "Noms de modèles incompréhensibles pour la plupart des gens."),
    ("31-reglages-dictee", "Réglages", "Réglages : dictée", "Moteur, langue, vocabulaire personnel.", ""),
    ("32-reglages-reseau", "Réglages", "Réglages : réseau", "Journal des connexions, preuve que tout reste local.", ""),
]


def maquette(page, call, tmp, root):
    out = root / "docs/maquette"
    shots = out / "captures"
    shutil.rmtree(shots, ignore_errors=True)
    shots.mkdir(parents=True)
    page.set_default_timeout(20000)
    cdp = page.context.new_cdp_session(page)

    def size(height=HEIGHT):
        cdp.send("Emulation.setDeviceMetricsOverride", {"width": WIDTH, "height": height, "deviceScaleFactor": 2, "mobile": False})
        time.sleep(0.5)

    def shot(name, full=False):
        if full:
            extra = page.evaluate("""()=>Math.max(0,...[document.scrollingElement,...document.querySelectorAll('main,.settings,.scroll')]
                .filter(Boolean).map(e=>e.scrollHeight-e.clientHeight))""")
            size(min(3200, HEIGHT + int(extra)))
        time.sleep(0.4)
        # Les captures sont partagées : aucun chemin personnel ne doit y figurer.
        page.evaluate("()=>document.querySelectorAll('.path').forEach(e=>e.textContent='D:/Exemple/Mon coffre')")
        page.screenshot(path=str(shots / f"{name}.png"), scale="device")
        if full:
            size()

    def button(name, exact=True):
        return page.get_by_role("button", name=name, exact=exact)

    def home():
        page.keyboard.press("Escape")
        page.keyboard.press("Escape")
        page.get_by_role("button", name="Coffre, accueil").click()
        page.get_by_label("Dépose ou demande").wait_for()

    def enter(name):
        home()
        pill = page.locator(".rail .pill").and_(page.get_by_role("button", name=re.compile(re.escape(name) + "[^/]*$"))).first
        if "kid" in pill.get_attribute("class"):
            pill.locator("xpath=..").locator(".pill").first.hover()
            time.sleep(0.4)
        pill.click()
        time.sleep(1)

    def ask(question):
        field = page.get_by_label("Dépose ou demande")
        field.fill(question)
        field.press("Control+Enter")
        page.locator(".reading h1").wait_for()
        page.locator(".reading .response, .reading .calculation, .reading blockquote, .reading h2:has-text('Pas')").first.wait_for(timeout=120000)
        time.sleep(1)

    def open_deposit(title):
        page.locator(".deposit-open").filter(has_text=title).first.click()
        time.sleep(2.5)

    def step(label, action):
        try:
            action()
            print("ok  ", label, flush=True)
        except Exception:
            print("RATÉ", label, traceback.format_exc().splitlines()[-1][:300], flush=True)

    size()
    shot("01-creation")
    path = call("inspect")["path"]
    page.locator("#secret").fill("exemple")
    button("Créer le coffre").click()
    page.locator(".phrase").wait_for()
    shot("02-phrase")
    page.locator("input[type=checkbox]").check()
    button("Ouvrir le coffre").click()
    page.get_by_label("Dépose ou demande").wait_for()
    shot("03-accueil-vide")
    button("Réglages").click()
    button("Verrouiller ou changer de coffre", False).click()
    page.get_by_role("heading", name="Ouvrir ton coffre").wait_for()
    shot("04-deverrouillage")

    # Remplissage par l'interface interne, coffre verrouillé côté écran.
    groups = build_files(tmp / "sources")
    sid = call("unlock", path=path, password="exemple")["session"]
    call("import_models", path=os.environ["COFFRE_TEST_MODELS"])
    ids = {"valorant": call("space_create", session=sid, name="Exemple Valorant", isolated=False)}
    ids["nova"] = call("space_create", session=sid, space=ids["valorant"], name="Équipe Nova (fictive)", isolated=False)
    ids["solaire"] = call("space_create", session=sid, name="Exemple Système solaire", isolated=False)
    ids["secret"] = call("space_create", session=sid, name="Exemple isolé (fictif)", isolated=True)
    for group, directory in groups.items():
        call("import", session=sid, space=ids[group], paths=sorted(str(p) for p in directory.iterdir()))
    while call("work", session=sid):
        pass
    for group in ["valorant", "nova"]:
        step("résumé " + group, lambda: call("page_summarize", session=sid, space=ids[group]))
    call("lock", session=sid)
    page.reload()
    size()
    page.locator("#secret").fill("exemple")
    button("Déverrouiller").click()
    page.locator(".deposit-row").first.wait_for()
    time.sleep(2)

    def accueil():
        shot("05-accueil", full=True)
        page.get_by_label("Dépose ou demande").fill("Quand est l'entraînement ?")
        shot("06-saisie")
        page.get_by_label("Dépose ou demande").fill("")
        button("Vocal").click()
        time.sleep(2.2)
        shot("07-vocal")
        page.keyboard.press("Escape")
        page.locator(".deposit-row").first.get_by_role("button", name=re.compile("^Actions pour")).click()
        shot("08-menu-depot")
        page.get_by_role("menuitem", name=re.compile("Supprimer")).click()
        shot("09-supprimer-depot")
        button("Annuler").click()

    def espaces():
        home()
        page.locator(".rail .pill").first.hover()
        shot("10-espaces")
        button("Nouvel espace").click()
        page.get_by_placeholder("Ex. Projet Atlas").fill("Projet Atlas")
        page.get_by_label("Isoler cet Espace").check()
        shot("11-nouvel-espace")
        enter("Exemple Valorant")
        button("Supprimer").click()
        shot("12-supprimer-espace")
        page.get_by_role("alertdialog").get_by_role("button", name="Annuler").click()
        enter("Exemple isolé (fictif)")
        shot("13-accueil-isole")

    def reponses():
        enter("Exemple Valorant")
        ask("Combien coûte le Vandal ?")
        shot("14-reponse-redigee")
        page.locator(".response .cite").first.click()
        time.sleep(2)
        shot("18-source")
        enter("Exemple isolé (fictif)")
        ask("J'ai 500 euros, combien me manque-t-il pour atteindre le budget d'Orion ?")
        shot("15-reponse-calcul")
        enter("Exemple Valorant")
        ask("Combien de sites possède la carte Haven ?")
        shot("16-extraits", full=True)
        enter("Exemple Valorant")
        ask("Quel est le salaire des joueurs de Jett ?")
        shot("17-pas-trouve", full=True)

    def documents():
        for name, space, title in [
            ("19-doc-texte", "Équipe Nova", "compte rendu"), ("20-doc-pdf", "Exemple Valorant", "guide des armes"),
            ("21-doc-image", "Exemple Valorant", "cartes (image)"), ("22-doc-tableau", "Exemple Valorant", "agents"),
            ("23-doc-vocal", "Équipe Nova", "changement"),
        ]:
            def one():
                enter(space)
                open_deposit(title)
                shot(name, full=True)
            step(name, one)

    def synthese():
        enter("Exemple Valorant")
        button("Aperçu").click()
        page.locator(".canvas g.node").first.wait_for()
        time.sleep(2)
        shot("24-apercu", full=True)

    def trancher():
        enter("Exemple Valorant")
        page.get_by_role("button", name=re.compile("^À trancher")).click()
        page.locator(".review article, .review .empty").first.wait_for()
        time.sleep(1)
        shot("33-a-trancher", full=True)

    def connexions():
        enter("Exemple Valorant")
        button("Liens").click()
        page.locator(".canvas g.node").first.wait_for()
        time.sleep(1.5)
        shot("25-graphe")
        page.locator('.canvas g.node[aria-label="Lina Moreau"] circle').last.click()
        shot("26-graphe-selection")
        button("Ontologie").click()
        time.sleep(1)
        shot("27-ontologie", full=True)
        button("Faits sourcés").click()
        page.get_by_role("navigation", name="Faits sourcés", exact=True).get_by_role("button", name="Engagements").click()
        time.sleep(1.5)
        shot("28-faits", full=True)

    def reglages():
        home()
        button("Réglages").click()
        shot("29-reglages-coffre", full=True)
        for name, tab in [("30-reglages-modeles", "Modèles locaux"), ("31-reglages-dictee", "Dictée"), ("32-reglages-reseau", "Réseau")]:
            page.locator(".settings nav").get_by_role("button", name=tab).click()
            time.sleep(1.5)
            shot(name, full=True)

    step("accueil", accueil)
    step("espaces", espaces)
    step("réponses", reponses)
    documents()
    step("synthèse", synthese)
    step("à trancher", trancher)
    step("connexions", connexions)
    step("réglages", reglages)
    missing = [s[0] for s in SCREENS if not (shots / f"{s[0]}.png").is_file()]
    print("captures :", len(SCREENS) - len(missing), "/", len(SCREENS), "manquantes :", missing)


INTRO = """<section class="cover"><h1>Coffre</h1><p class="lead">Maquette de l'application telle qu'elle est le 28 novembre 2026.</p>
<h2>Le produit en deux phrases</h2>
<p>Une application de bureau où l'on dépose n'importe quoi (note, fichier, image, tableau, vocal), chiffré et traité sur l'ordinateur.
On pose ensuite une question et Coffre répond <strong>en montrant la preuve</strong>, ou dit qu'il ne sait pas.</p>
<h2>Les cinq promesses</h2>
<ol><li>La source exacte de chaque réponse.</li><li>L'histoire d'une information : comment elle a changé.</li><li>Les engagements pris.</li>
<li>Les contradictions entre documents.</li><li>L'honnêteté quand la réponse n'y est pas.</li></ol>
<p class="note">Les points 2 à 4 ne reconnaissent aujourd'hui que quelques tournures de phrases.</p>
<h2>Ce que le design doit garder</h2>
<ul><li>Application Windows en fenêtre (captures en 1280 × 820, agrandies en hauteur pour les pages longues), thème sombre aujourd'hui.</li>
<li>Tout fonctionne hors ligne ; les réponses prennent de une à une dizaine de secondes.</li>
<li>Les états d'incertitude (extraits, pas trouvé, lecture incertaine, à vérifier) ne doivent pas disparaître pour « faire propre ».</li>
<li>Clavier utilisable : Entrée, Ctrl+K, Ctrl+O, Ctrl+V, Échap.</li></ul>
<h2>Grandes questions ouvertes</h2>
<ul><li>Comment rendre la différence entre « déposer » et « demander » évidente ?</li><li>Comment donner confiance dans une réponse en un coup d'œil ?</li>
<li>Où mettre Aperçu, Graphe, Ontologie et Faits sourcés, aujourd'hui éparpillés ?</li><li>Quels mots remplacer : « ontologie », « nœud », « modèle local » ?</li></ul>
</section>
<section><h1>Plan de navigation</h1><div class="map">
<div><h3>Entrée</h3><p>Créer → Phrase de récupération → Accueil<br>Ouvrir → Accueil</p></div>
<div><h3>Navigation (partout)</h3><p>Barre du haut : Coffre. (accueil). Rail à gauche : Tout le coffre, espaces, +, Liens, Réglages, mode clair/sombre</p></div>
<div><h3>Accueil</h3><p>Aperçu · Derniers dépôts · barre flottante (partout) : déposer, demander, vocal</p></div>
<div><h3>Demander</h3><p>Réponse rédigée, calcul, extraits ou pas trouvé → Source citée → Document</p></div>
<div><h3>Document</h3><p>Texte, PDF, image, tableau, vocal → Entité → autres documents</p></div>
<div><h3>Aperçu → Graphe</h3><p>Graphe · Ontologie · Faits sourcés</p></div></div></section>"""


def compose(out):
    """Page HTML puis PDF : une planche par écran, images incluses."""
    pages, index = [], []
    for name, part, title, role, think in SCREENS:
        if not (out / "captures" / f"{name}.png").is_file():
            continue
        number = name.split("-")[0]
        pages.append(
            f'<section class="screen"><header><span>{html.escape(part)} · écran {number}</span><h2>{html.escape(title)}</h2>'
            f"<p>{html.escape(role)}</p>" + (f'<p class="think">À réfléchir : {html.escape(think)}</p>' if think else "")
            + f'</header><img src="captures/{name}.png" alt="{html.escape(title)}"></section>'
        )
        index.append(f"<li><b>{number}</b> {html.escape(title)} <small>{html.escape(part)}</small></li>")
    style = """@page{size:A4 landscape;margin:12mm}*{box-sizing:border-box}
body{margin:0;font:11pt/1.45 'Segoe UI',sans-serif;color:#161616}section{break-after:page}h1{font-size:30pt;margin:0 0 6px}h2{font-size:14pt;margin:14px 0 4px}h3{margin:0 0 4px;font-size:11pt}
.lead{font-size:13pt;color:#555}.note,small{color:#666}.screen{height:185mm;display:flex;flex-direction:column;overflow:hidden}
.screen header span{font-size:9pt;color:#777;text-transform:uppercase;letter-spacing:.06em}.screen header h2{margin:2px 0}.screen header p{margin:2px 0}
.think{color:#8a4b00}.screen img{flex:1;min-height:0;width:100%;object-fit:contain;object-position:top;margin-top:8px}
.index{columns:2;list-style:none;padding:0}.map{display:grid;grid-template-columns:1fr 1fr;gap:14px;margin-top:18px}.map div{border:1px solid #bbb;border-radius:8px;padding:12px 16px}"""
    body = INTRO + '<section><h1>Les écrans</h1><ul class="index">' + "".join(index) + "</ul></section>" + "".join(pages)
    target = out / "Coffre-maquette.html"
    target.write_text(f'<!doctype html><html lang="fr"><meta charset="utf-8"><title>Coffre — maquette</title><style>{style}</style><body>{body}</body></html>', encoding="utf8")
    return target


if __name__ == "__main__":
    from playwright.sync_api import sync_playwright

    folder = Path(__file__).resolve().parents[1] / "docs/maquette"
    source = compose(folder)
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(channel="msedge")
        sheet = browser.new_page()
        sheet.goto(source.as_uri(), wait_until="load")
        sheet.pdf(path=str(folder / "Coffre-maquette.pdf"), prefer_css_page_size=True, print_background=True)
        browser.close()
    shutil.make_archive(str(folder.parent / "Coffre-maquette"), "zip", folder)
    print("PDF et archive prêts")
