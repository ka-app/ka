"""Coffre d'exemples multisource, à parcourir à la main (scénario `examples` de test_desktop.py).

Les faits connus (Valorant, système solaire) sont écrits de mémoire, sans vérification en ligne.
Tout ce qui touche à « Équipe Nova » et « Orion » est inventé.
Les vocaux sont lus par la voix française de Windows (SAPI), hors ligne.
"""

import base64
import json
import os
from pathlib import Path
import re
import subprocess
import time

from playwright.sync_api import expect

NOTES = {
    "Valorant - les bases.md": """# Valorant : les bases

Valorant est un jeu de tir tactique de Riot Games, sorti le 2 juin 2020.
Deux équipes de cinq joueurs s'affrontent : les attaquants et les défenseurs.
Les attaquants doivent poser le Spike. Il explose 45 secondes après la pose.
En mode classique, la première équipe à 13 manches gagne la partie.
Les agents sont répartis en quatre rôles : duelliste, initiateur, contrôleur et sentinelle.
""",
    "Nova - compte rendu du 3 novembre.txt": """Équipe Nova (équipe fictive) - compte rendu du 3 novembre 2026

Lina Moreau est responsable de la stratégie de l'équipe Nova.
Karim Benali est capitaine de l'équipe Nova.
Le prochain entraînement est fixé au 12 novembre.
Karim Benali s'engage à envoyer la composition pour Ascent avant le 10 novembre.
L'inscription au tournoi de Lyon coûte 40 euros par équipe.
""",
    "Nova - mise à jour du 15 novembre.eml": """From: organisation@tournoi.example
To: lina@nova.example
Date: Sun, 15 Nov 2026 10:00:00 +0100
Subject: Tournoi de Lyon : nouveau tarif
Content-Type: text/plain; charset=utf-8

Bonjour Lina,
Depuis le 15 novembre, l'inscription au tournoi de Lyon coûte 55 euros par équipe.
Le tournoi aura lieu le 6 décembre à Lyon.
""",
}
SOLAR_NOTE = {
    "Système solaire - les planètes.md": """# Les planètes

Le système solaire compte huit planètes : Mercure, Vénus, la Terre, Mars, Jupiter, Saturne, Uranus et Neptune.
Jupiter est la plus grande planète du système solaire.
Mars possède deux lunes, Phobos et Déimos.
Mercure est la planète la plus proche du Soleil.
""",
}
SECRET = {
    "Orion - budget secret (fictif).md": """# Orion (dossier fictif et isolé)

Le budget secret de l'équipe Orion est de 900 euros.
Orion prévoit de recruter Lina Moreau en janvier.
""",
}
AGENTS = [
    ["Agent", "Rôle", "Origine"],
    ["Jett", "Duelliste", "Corée du Sud"],
    ["Phoenix", "Duelliste", "Royaume-Uni"],
    ["Sage", "Sentinelle", "Chine"],
    ["Cypher", "Sentinelle", "Maroc"],
    ["Killjoy", "Sentinelle", "Allemagne"],
    ["Sova", "Initiateur", "Russie"],
    ["Breach", "Initiateur", "Suède"],
    ["Brimstone", "Contrôleur", "États-Unis"],
    ["Viper", "Contrôleur", "États-Unis"],
]
VOICES = {
    "valorant": {
        "Vocal - palmarès des Champions.wav": "Petit rappel du palmarès. En 2021, le Valorant Champions a été gagné par l'équipe Acend. En 2022, c'est l'équipe LOUD qui a gagné. En 2023, c'est Evil Geniuses. En 2024, c'est EDward Gaming.",
    },
    "nova": {
        "Vocal - changement d'entraînement.wav": "Salut, c'est un changement pour l'équipe Nova. L'entraînement est déplacé au dix-neuf novembre. Sur Ascent, Lina jouera Sova et Karim jouera Jett.",
    },
    "solaire": {
        "Vocal - la Lune.wav": "Neil Armstrong a marché sur la Lune le vingt et un juillet mille neuf cent soixante-neuf, en heure universelle. C'était la mission Apollo onze.",
    },
}
QUESTIONS = [
    ("valorant", "Quand est sorti Valorant ?"),
    ("valorant", "Combien coûte le Vandal ?"),
    ("valorant", "Quel est le rôle de Sage ?"),
    ("valorant", "Combien de sites possède la carte Haven ?"),
    ("valorant", "Qui a gagné le Valorant Champions 2022 ?"),
    ("valorant", "Quel est le salaire des joueurs de Jett ?"),
    ("nova", "Qui est responsable de la stratégie de l'équipe Nova ?"),
    ("nova", "Comment le prix d'inscription au tournoi de Lyon a-t-il évolué ?"),
    ("nova", "Quand est l'entraînement ?"),
    ("nova", "Quelle est la couleur du maillot de Nova ?"),
    ("solaire", "Combien de lunes possède Mars ?"),
    ("solaire", "Combien de temps Mars met-elle à tourner autour du Soleil ?"),
    ("solaire", "Quand Neil Armstrong a-t-il marché sur la Lune ?"),
    ("solaire", "Combien coûte le Vandal ?"),
    ("tout", "Quel est le budget secret de l'équipe Orion ?"),
]


def speak(path, sentence):
    script = (
        "Add-Type -AssemblyName System.Speech;"
        "$v=New-Object System.Speech.Synthesis.SpeechSynthesizer;"
        "$v.SelectVoice('Microsoft Hortense Desktop');"
        "$v.SetOutputToWaveFile($env:SEED_OUT);$v.Speak($env:SEED_TEXT);$v.Dispose()"
    )
    subprocess.run(["powershell", "-NoProfile", "-Command", script], check=True,
                   env=dict(os.environ, SEED_OUT=str(path), SEED_TEXT=sentence))


def pdf(path, title, rows):
    from reportlab.lib.pagesizes import A4
    from reportlab.pdfbase import pdfmetrics
    from reportlab.pdfbase.ttfonts import TTFont
    from reportlab.pdfgen import canvas

    pdfmetrics.registerFont(TTFont("Segoe", r"C:\Windows\Fonts\segoeui.ttf"))
    page = canvas.Canvas(str(path), pagesize=A4)
    page.setFont("Segoe", 18)
    page.drawString(60, 780, title)
    page.setFont("Segoe", 12)
    for i, row in enumerate(rows):
        page.drawString(60, 740 - i * 24, row)
    page.save()


def picture(path, title, rows):
    from PIL import Image, ImageDraw, ImageFont

    image = Image.new("RGB", (1100, 140 + 64 * len(rows)), "#f6f6f2")
    draw = ImageDraw.Draw(image)
    draw.text((48, 36), title, fill="#111", font=ImageFont.truetype(r"C:\Windows\Fonts\segoeuib.ttf", 40))
    body = ImageFont.truetype(r"C:\Windows\Fonts\segoeui.ttf", 30)
    for i, row in enumerate(rows):
        draw.text((48, 124 + 60 * i), row, fill="#222", font=body)
    image.save(path)


def build_files(folder):
    from openpyxl import Workbook

    groups = {name: folder / name for name in ["valorant", "nova", "solaire", "secret"]}
    for directory in groups.values():
        directory.mkdir(parents=True, exist_ok=True)
    for name, body in NOTES.items():
        target = groups["nova" if name.startswith("Nova") else "valorant"]
        (target / name).write_text(body, encoding="utf8")
    for name, body in SOLAR_NOTE.items():
        (groups["solaire"] / name).write_text(body, encoding="utf8")
    for name, body in SECRET.items():
        (groups["secret"] / name).write_text(body, encoding="utf8")
    pdf(groups["valorant"] / "Valorant - guide des armes.pdf", "Valorant : prix des armes en boutique", [
        "Le Classic est le pistolet de départ, il est gratuit.",
        "Le Ghost coûte 500 crédits.",
        "Le Sheriff coûte 800 crédits.",
        "Le Spectre coûte 1600 crédits.",
        "Le Vandal coûte 2900 crédits.",
        "Le Phantom coûte 2900 crédits.",
        "L'Operator coûte 4700 crédits.",
    ])
    pdf(groups["solaire"] / "Système solaire - durées.pdf", "Durée d'un tour autour du Soleil", [
        "La Terre fait le tour du Soleil en environ 365 jours.",
        "Mars fait le tour du Soleil en environ 687 jours.",
        "Vénus fait le tour du Soleil en environ 225 jours.",
        "Jupiter fait le tour du Soleil en environ 12 ans.",
    ])
    picture(groups["valorant"] / "Valorant - cartes (image).png", "Valorant : quelques cartes", [
        "Bind : 2 sites de pose, avec des téléporteurs.",
        "Haven : 3 sites de pose.",
        "Split : 2 sites de pose.",
        "Ascent : 2 sites de pose, ville inspirée de Venise.",
    ])
    picture(groups["nova"] / "Nova - message de Karim (image).png", "Discussion de l'équipe Nova (fictive)", [
        "Karim Benali : j'envoie la composition Ascent le 9 novembre.",
        "Lina Moreau : parfait, je la relis le soir même.",
    ])
    book = Workbook()
    for row in AGENTS:
        book.active.append(row)
    book.active.title = "Agents"
    book.save(groups["valorant"] / "Valorant - agents.xlsx")
    for group, clips in VOICES.items():
        for name, sentence in clips.items():
            speak(groups[group] / name, sentence)
    return groups


def examples(page, call, tmp, root):
    groups = build_files(tmp / "sources")
    path = call("inspect")["path"]
    sid = call("create", path=path, password="exemple")["session"]
    call("import_models", path=os.environ["COFFRE_TEST_MODELS"])
    ids = {}
    ids["valorant"] = call("space_create", session=sid, name="Exemple Valorant", isolated=False)
    ids["nova"] = call("space_create", session=sid, space=ids["valorant"], name="Équipe Nova (fictive)", isolated=False)
    ids["solaire"] = call("space_create", session=sid, name="Exemple Système solaire", isolated=False)
    ids["secret"] = call("space_create", session=sid, name="Exemple isolé (fictif)", isolated=True)
    for group, directory in groups.items():
        files = sorted(str(p) for p in directory.iterdir())
        result = call("import", session=sid, space=ids[group], paths=files)
        assert result["added"] == len(files), result
    while call("work", session=sid):
        pass
    report = {"sources": [], "questions": [], "summaries": {}}
    for row in call("list", session=sid) + call("list", session=sid, space=ids["secret"]):
        doc = call("document", session=sid, id=row["id"])
        report["sources"].append({"title": row["title"], "kind": row["kind"], "status": row["status"], "error": row["error"],
                                  "text": " | ".join(p["text"] for p in doc["passages"])})
    for group, question in QUESTIONS:
        answer = call("ask", session=sid, space=ids.get(group), question=question)
        report["questions"].append({
            "space": group, "question": question, "mode": answer["mode"],
            "lines": [{"text": l["text"], "source": answer["hits"][l["index"]]["title"] if l["index"] is not None else None} for l in answer["lines"]],
            "closest": [h["title"] for h in answer["hits"][:3]],
        })
    for group in ["valorant", "nova", "solaire"]:
        try:
            report["summaries"][group] = [l["text"] for l in call("page_summarize", session=sid, space=ids[group])["summary"]]
        except Exception as error:
            report["summaries"][group] = str(error)
    (root / ".build/exemples-rapport.json").write_text(json.dumps(report, ensure_ascii=False, indent=1), encoding="utf8")
    # Une question dictée est transcrite sans rien ajouter au coffre.
    clip = tmp / "sources" / "question.wav"
    speak(clip, "Combien coûte le Vandal ?")
    before = len(call("list", session=sid))
    heard = call("dictate", session=sid, data=base64.b64encode(clip.read_bytes()).decode())
    assert "Vandal".lower()[:4] in heard.lower() and len(call("list", session=sid)) == before, heard
    print("question dictée :", heard)
    call("lock", session=sid)


def diagnose(page, call, tmp, root):
    """Rejoue les questions sur le coffre gardé et montre à quelle étape une réponse est écartée."""
    path = call("inspect")["path"]
    sid = call("unlock", path=path, password="exemple")["session"]
    ids = {s["name"]: s["id"] for s in call("spaces", session=sid)}
    spaces = {"valorant": ids["Exemple Valorant"], "nova": ids["Équipe Nova (fictive)"], "solaire": ids["Exemple Système solaire"]}
    for group, question in QUESTIONS:
        a = call("ask", session=sid, space=spaces.get(group), question=question)
        print(chr(10) + "##", group, question, "->", a["mode"], "| faible:", a.get("weak"), "|", a.get("fallback", ""))
        print("   notes:", [(round(h.get("score") or 0, 2), h["title"][:28]) for h in a["hits"][:4]])
        print("   brut:", repr(a.get("rawWriter")), "| juge:", a.get("onTopic"))
        for line in a.get("checkedLines", []):
            print("   -", line["verified"], line.get("scoreNli"), line["index"], line["text"])
    call("lock", session=sid)


def interface(page, call, tmp, root):
    """Parcours à la souris sur une copie du coffre d'exemples : alignements, graphe, Espaces, question dictée."""
    shots = root / ".build/interface-captures"
    shots.mkdir(exist_ok=True)
    page.set_default_timeout(60000)
    page.locator("#secret").fill("exemple")
    page.get_by_role("button", name="Déverrouiller", exact=True).click()
    rail = page.get_by_role("navigation", name="Espaces", exact=True)
    rail.locator(".pill").first.wait_for()

    def enter(name):
        pill = rail.get_by_role("button", name=re.compile(re.escape(name) + "(, isolé)?$"))
        if "kid" in pill.get_attribute("class"):
            pill.locator("xpath=..").locator(".pill").first.hover()
            time.sleep(0.4)
        pill.click()

    def box(selector):
        return page.locator(selector).bounding_box()

    # Rail : pastilles de 36 px dans 44 px à 14 px du bord, contenu à 96 px, barre du bas hors de la zone qui défile.
    pill = box(".rail .pill >> nth=0")
    assert round(pill["width"]) == 36 and round(pill["x"] + 18) == 36, pill
    assert page.locator(".scroll").evaluate("e=>getComputedStyle(e).paddingLeft") == "96px"
    # Poupées russes : le sous-dossier dépasse à peine, se déplie au survol et au clavier, sans déplacer son parent.
    nest = page.locator(".family:has(.kid)")
    parent, kid = nest.locator(".pill").first, nest.locator(".kid").first
    page.mouse.move(600, 300)
    time.sleep(0.5)
    closed, top = kid.bounding_box(), parent.bounding_box()
    assert 7 < closed["y"] + closed["height"] - (top["y"] + top["height"]) < 13 and closed["width"] < top["width"], (top, closed)
    parent.hover()
    time.sleep(0.5)
    opened = kid.bounding_box()
    assert opened["y"] >= top["y"] + top["height"] + 5 and round(opened["width"]) == 30, (top, opened)
    assert parent.bounding_box() == top, "le parent a bougé au survol"
    page.screenshot(path=str(shots / "poupees-deplie.png"))
    kid.hover()
    expect(page.get_by_role("tooltip")).to_contain_text(" / ")
    page.mouse.move(600, 300)
    time.sleep(0.5)
    assert kid.bounding_box() == closed, (closed, kid.bounding_box())
    page.screenshot(path=str(shots / "poupees-replie.png"))
    parent.focus()
    page.keyboard.press("Tab")
    time.sleep(0.5)
    expect(kid).to_be_focused()
    assert round(kid.bounding_box()["width"]) == 30, "le clavier ne déplie pas le sous-dossier"
    kid.evaluate("e=>e.blur()")
    # Carrés arrondis partout ; Liens et Réglages sous les espaces, dans le rail.
    shapes = rail.locator("button:not(.kid)").evaluate_all("els=>els.map(e=>getComputedStyle(e).borderRadius)")
    assert set(shapes) == {"12px"}, shapes
    low_pill, links, gear = box(".rail-plus"), box(".rail-tool >> nth=0"), box(".rail-tool >> nth=1")
    assert low_pill["y"] < links["y"] < gear["y"] and links["x"] == gear["x"] == low_pill["x"], (low_pill, links, gear)
    # La barre flotte : aucun fond autour, la page continue derrière elle.
    assert page.locator(".dock").evaluate("e=>getComputedStyle(e).backgroundColor") == "rgba(0, 0, 0, 0)"
    assert box(".scroll")["y"] + box(".scroll")["height"] >= page.evaluate("innerHeight") - 1
    assert page.locator(".dock").evaluate("e=>!e.closest('.scroll')")
    before = box(".dock")
    page.locator(".scroll").evaluate("e=>e.scrollTop=e.scrollHeight")
    time.sleep(0.5)
    assert box(".dock") == before, "la barre du bas a bougé en défilant"
    assert abs(before["y"] + before["height"] + 16 - page.evaluate("innerHeight")) < 2, before
    last_row = box(".deposit-row >> nth=-1")
    assert last_row["y"] + last_row["height"] <= before["y"], ("le dernier dépôt reste caché sous la barre", last_row, before)
    page.locator(".scroll").evaluate("e=>e.scrollTop=0")
    assert page.evaluate("document.documentElement.scrollHeight<=innerHeight"), "la fenêtre entière défile"
    column, typing = box(".home .recent"), box(".dock .composer")
    assert abs(column["x"] - typing["x"]) <= 1 and abs(column["width"] - typing["width"]) <= 1, ("barre du bas décalée", column, typing)
    # Même contour pour tous les espaces au repos, isolés ou non, dans les deux modes.
    ring = lambda: set(page.locator(".rail .pill:not([aria-current])").evaluate_all("els=>els.map(e=>getComputedStyle(e).boxShadow)"))
    dark_ring = ring()
    assert len(dark_ring) == 1 and "none" not in dark_ring and "237, 237, 239" in next(iter(dark_ring)), dark_ring
    # Trou noir du champ : une seule teinte, en mouvement lent, inchangé pendant la saisie, fixe si les animations sont réduites.
    def pixels():
        return page.locator(".dock canvas.horizon").evaluate("""c=>{const d=c.getContext('2d').getImageData(0,0,c.width,c.height).data;
            let lit=0,tint=0,hash=0;for(let i=0;i<d.length;i+=4){if(d[i+3]>40){lit++;tint=Math.max(tint,Math.max(d[i],d[i+1],d[i+2])-Math.min(d[i],d[i+1],d[i+2]))}hash=(hash*31+d[i+3])|0}
            return {lit,tint,hash}}""")
    assert page.get_by_label("Dépose ou demande").get_attribute("placeholder") == "Dépose ou demande…"
    # Le cœur vide du trou noir est au milieu : les deux côtés sont à peu près aussi remplis.
    sides = page.locator(".dock canvas.horizon").evaluate("""c=>{const w=c.width,h=c.height,d=c.getContext('2d').getImageData(0,0,w,h).data;
        let left=0,right=0,core=0;for(let y=0;y<h;y++)for(let x=0;x<w;x++)if(d[(y*w+x)*4+3]>40){x<w/2?left++:right++;if(Math.hypot(x-w/2,y-h/2)<h*.09)core++}
        return {left,right,core,half:Math.PI*(h*.09)**2}}""")
    assert 0.6 < sides["left"] / sides["right"] < 1.7 and sides["core"] < sides["half"] * 0.35, sides
    first = pixels()
    time.sleep(1)
    assert first["lit"] > 200 and first["tint"] <= 12 and pixels()["hash"] != first["hash"], (first, pixels())
    veil = lambda: page.locator(".dock canvas.horizon").evaluate("e=>+getComputedStyle(e).opacity")
    assert abs(veil() - 0.72) < 0.01, veil()
    page.get_by_label("Dépose ou demande").fill("Bonjour")
    time.sleep(1.2)
    assert abs(veil() - 0.72) < 0.01, ("la saisie change l'animation", veil())
    page.screenshot(path=str(shots / "horizon-saisie.png"))
    page.get_by_label("Dépose ou demande").fill("")
    page.emulate_media(reduced_motion="reduce")
    time.sleep(2)
    # La première relecture fait changer le rendu du navigateur : on relit avant de comparer.
    for _ in range(4):
        pixels()
        time.sleep(0.4)
    frozen = pixels()["hash"]
    time.sleep(1.5)
    assert pixels()["hash"] == frozen, "l'animation continue malgré la réduction demandée"
    page.emulate_media(reduced_motion="no-preference")
    time.sleep(1.2)
    # Infobulle au survol puis au clavier.
    tip = page.get_by_role("tooltip")
    rail.locator(".pill").first.hover()
    expect(tip).to_contain_text("dépôt")
    page.mouse.move(600, 300)
    expect(tip).to_have_count(0)
    rail.get_by_role("button", name="Tout le coffre").focus()
    page.keyboard.press("Tab")
    expect(tip).to_contain_text("dépôt")
    expect(tip).to_contain_text("à trancher", timeout=1) if rail.locator(".pill").first.locator(".badge").count() else None
    page.screenshot(path=str(shots / "rail-infobulle.png"))
    page.keyboard.press("Enter")
    expect(rail.locator(".pill").first).to_have_attribute("aria-current", "page")
    page.locator(".rail .badge").first.wait_for()
    # Le formulaire de création se ferme quand on clique ailleurs.
    rail.get_by_role("button", name="Nouvel espace").click()
    page.screenshot(path=str(shots / "rail-creation.png"))
    page.mouse.click(900, 300)
    expect(page.get_by_role("form", name="Créer un espace")).to_have_count(0)

    enter("Exemple isolé (fictif)")
    boxes = [e.bounding_box() for e in page.locator(".space-bar > *").all()]
    assert len(boxes) == 7 and len({(round(b["y"]), round(b["height"])) for b in boxes}) == 1, boxes
    page.screenshot(path=str(shots / "accueil-isole.png"))
    chosen = rail.locator('.pill[aria-current="page"]')
    paint = lambda: chosen.evaluate("e=>[getComputedStyle(e).backgroundColor,getComputedStyle(e).color]")
    automatic = paint()
    page.get_by_role("button", name="Couleur", exact=True).click()
    page.get_by_role("button", name="Violet", exact=True).click()
    expect(chosen).to_have_css("background-color", "rgb(195, 166, 236)")
    page.screenshot(path=str(shots / "couleur.png"))
    page.get_by_label("Autre couleur").evaluate("e=>{e.value='#123456';e.dispatchEvent(new Event('change'))}")
    expect(chosen).to_have_css("background-color", "rgb(18, 52, 86)")
    expect(chosen).to_have_css("color", "rgb(255, 255, 255)")
    page.get_by_role("button", name="Automatique").click()
    expect(chosen).to_have_css("background-color", automatic[0])
    page.get_by_role("button", name="Terminé").click()
    page.get_by_role("button", name="Aperçu", exact=True).click()
    lock = page.locator(".title-lock").bounding_box()
    assert lock["width"] < 32, lock
    page.screenshot(path=str(shots / "apercu-isole.png"))
    page.locator("main .back").click()

    def spots():
        return page.locator(".canvas g.node").evaluate_all("els=>Object.fromEntries(els.map(e=>[e.getAttribute('aria-label'),e.getAttribute('transform')]))")

    def play(shot):
        page.locator(".canvas g.node").first.wait_for()
        page.locator(".canvas").scroll_into_view_if_needed()
        time.sleep(1.5)
        before = spots()
        assert len(before) >= 2, before
        names = list(before)
        node = page.locator(f'.canvas g.node[aria-label="{names[0]}"] circle').last
        node.click()
        time.sleep(0.8)
        assert spots() == before, ("un clic a réorganisé la carte", {k: (before.get(k), v) for k, v in spots().items() if before.get(k) != v})
        b = node.bounding_box()
        x, y = b["x"] + b["width"] / 2, b["y"] + b["height"] / 2
        page.mouse.move(x, y)
        page.mouse.down()
        page.mouse.move(x + 90, y + 50, steps=12)
        page.mouse.up()
        time.sleep(2.5)
        moved = node.bounding_box()
        assert abs(moved["x"] - b["x"] - 90) < 12 and abs(moved["y"] - b["y"] - 50) < 12, (b, moved)
        after = spots()
        page.locator(f'.canvas g.node[aria-label="{names[1]}"] circle').last.click()
        time.sleep(0.8)
        assert spots() == after, "un second clic a réorganisé la carte"
        page.screenshot(path=str(shots / shot))
        return after

    enter("Exemple Valorant")
    page.get_by_role("button", name="Aperçu", exact=True).click()
    play("apercu-carte.png")
    page.get_by_role("button", name="Liens", exact=True).click()
    kept = play("graphe.png")
    wide = page.locator(".graph-inspector").evaluate("e=>e.scrollWidth-e.clientWidth")
    assert wide <= 0, ("le panneau du graphe déborde de", wide)
    page.locator("main .back").click()
    page.get_by_role("button", name="Liens", exact=True).click()
    page.locator(".canvas g.node").first.wait_for()
    time.sleep(1)
    assert spots() == kept, "la disposition n'est pas gardée en revenant sur le graphe"
    page.locator("main .back").click()

    # Mode clair : mêmes écrans, fond clair et texte sombre.
    ground = lambda: page.evaluate("getComputedStyle(document.documentElement).backgroundColor")
    assert ground() == "rgb(15, 15, 15)", ground()
    rail.get_by_role("button", name="Mode clair").click()
    assert ground() == "rgb(244, 244, 245)", ground()
    page.mouse.move(600, 300)
    time.sleep(0.5)
    pale = ring()
    assert len(pale) == 1 and "23, 23, 26" in next(iter(pale)), pale
    assert page.locator("body").evaluate("e=>getComputedStyle(e).color") == "rgb(26, 26, 30)"
    time.sleep(0.5)
    page.screenshot(path=str(shots / "clair-graphe.png"))
    enter("Équipe Nova (fictive)")
    time.sleep(0.8)
    page.screenshot(path=str(shots / "clair-sous-dossier.png"))
    enter("Exemple Valorant")
    page.get_by_role("button", name="Aperçu", exact=True).click()
    page.locator(".canvas g.node").first.wait_for()
    time.sleep(1.5)
    page.screenshot(path=str(shots / "clair-apercu.png"))
    rail.get_by_role("button", name="Tout le coffre").click()
    time.sleep(0.8)
    page.screenshot(path=str(shots / "clair-accueil.png"))
    rail.get_by_role("button", name="Liens").click()
    page.locator(".canvas g.node").first.wait_for()
    time.sleep(1.5)
    page.screenshot(path=str(shots / "clair-liens.png"))
    rail.get_by_role("button", name="Tout le coffre").click()
    expect(page.locator(".home")).to_be_visible()
    page.locator(".deposit-open").filter(has_text="Vocal").first.click()
    time.sleep(2)
    page.screenshot(path=str(shots / "clair-vocal.png"))
    rail.get_by_role("button", name="Réglages").click()
    time.sleep(0.8)
    page.screenshot(path=str(shots / "clair-reglages.png"))
    page.keyboard.press("Escape")
    assert page.evaluate("localStorage.getItem('coffre-theme')") == "light"
    rail.get_by_role("button", name="Mode sombre").click()
    assert ground() == "rgb(15, 15, 15)"
    rail.get_by_role("button", name="Tout le coffre").click()

    # Fenêtre à sa taille minimale : rien ne se chevauche, la barre du bas reste entière.
    cdp = page.context.new_cdp_session(page)
    cdp.send("Emulation.setDeviceMetricsOverride", {"width": 580, "height": 430, "deviceScaleFactor": 1, "mobile": False})
    time.sleep(1)
    low, zone, gear = box(".dock"), box(".rail-zone"), box(".rail-tool >> nth=1")
    assert low["y"] + low["height"] <= 431, low
    assert gear["y"] + gear["height"] <= 431 and zone["x"] + zone["width"] <= 96, (gear, zone)
    assert box(".rail-spaces")["height"] >= 50
    assert page.locator(".scroll").evaluate("e=>e.clientHeight") > 150
    assert page.locator(".scroll").evaluate("e=>e.scrollWidth<=e.clientWidth"), "défilement horizontal"
    page.screenshot(path=str(shots / "fenetre-minimale.png"))
    cdp.send("Emulation.clearDeviceMetricsOverride")
    time.sleep(1)

    # « À trancher » : le compteur correspond à la liste, une décision le fait baisser et peut s'annuler.
    enter("Exemple Valorant")
    expect(page.locator(".home")).to_be_visible()
    badge = page.locator(".space-bar .count")
    expect(badge).to_be_visible()
    before = int(badge.inner_text())
    page.get_by_role("button", name=re.compile("^À trancher")).click()
    cards = page.locator(".review article")
    expect(cards).to_have_count(before)
    page.screenshot(path=str(shots / "a-trancher.png"))
    cards.first.get_by_role("button", name="Rejeter").click()
    expect(cards).to_have_count(before - 1)
    page.get_by_role("button", name="Annuler", exact=True).click()
    expect(cards).to_have_count(before)
    cards.first.get_by_role("button", name="Confirmer").click()
    expect(cards).to_have_count(before - 1)
    page.locator("main .back").click()
    if before > 1:
        expect(badge).to_have_text(str(before - 1))
    else:
        expect(badge).to_have_count(0)

    # Créer, renommer puis supprimer un Espace.
    rail.get_by_role("button", name="Tout le coffre").click()
    rail.get_by_role("button", name="Nouvel espace").click()
    page.get_by_placeholder("Ex. Projet Atlas").fill("Brouillon")
    page.get_by_role("button", name="Créer", exact=True).click()
    expect(rail.get_by_role("button", name="Brouillon", exact=True)).to_have_attribute("aria-current", "page")
    page.get_by_label("Dépose ou demande").fill("Une note à garder")
    # L'aspiration doit partir à l'envoi, avant que la note soit annoncée comme enregistrée.
    page.evaluate("""()=>{delete document.querySelector('.dock canvas').dataset.sent;window.__saved=0;
        new MutationObserver((_,o)=>{if(document.body.textContent.includes('Note déposée.')){window.__saved=performance.now();o.disconnect()}}).observe(document.body,{subtree:true,childList:true,characterData:true})
        window.__clicked=0;addEventListener('click',()=>window.__clicked=performance.now(),{capture:true,once:true})}""")
    page.get_by_role("button", name="Enregistrer la note").click()
    page.get_by_text("Note déposée.").wait_for()
    clicked, sent, saved = page.evaluate("[window.__clicked,+document.querySelector('.dock canvas').dataset.sent,window.__saved]")
    assert clicked <= sent <= saved and sent - clicked < 50, ("aspiration en retard", clicked, sent, saved)
    time.sleep(0.5)
    page.screenshot(path=str(shots / "horizon-aspiration.png"))
    page.get_by_role("button", name="Renommer", exact=True).click()
    page.get_by_label("Nouveau nom").fill("Essai renommé")
    page.get_by_label("Nouveau nom").press("Enter")
    expect(rail.get_by_role("button", name="Essai renommé", exact=True)).to_be_visible()
    page.get_by_role("button", name="Supprimer", exact=True).click()
    dialog = page.get_by_role("alertdialog")
    expect(dialog).to_contain_text("1 dépôt(s)")
    page.screenshot(path=str(shots / "suppression.png"))
    dialog.get_by_role("button", name="Garder le contenu").click()
    expect(page.get_by_text("Une note à garder").first).to_be_visible()

    # Question dictée avec le faux micro.
    expect(page.locator(".deposit-row").nth(1)).to_be_visible()
    time.sleep(1)
    count = page.locator(".deposit-row").count()
    page.get_by_role("button", name="Vocal", exact=True).click()
    time.sleep(1)
    page.screenshot(path=str(shots / "vocal.png"))
    time.sleep(3.5)
    page.get_by_role("button", name="Terminer", exact=True).click()
    page.locator(".reading h1").wait_for()
    expect(page.locator(".reading h1")).to_contain_text(re.compile("vandal", re.I))
    expect(page.locator("main .response")).to_be_visible(timeout=90000)
    page.screenshot(path=str(shots / "question-dictee.png"))
    page.get_by_role("button", name="Retour au champ").click()
    page.locator(".deposit-row").first.wait_for()
    time.sleep(1)
    now = page.locator(".deposit-row").all_inner_texts()
    assert len(now) == count, ("la question dictée a été gardée", count, now[:3])
    print("PASS interface")


CALCULATIONS = [
    ("secret", "Là, j'ai 500 euros. Il y a combien de différences avec le budget ? Il va me falloir combien pour atteindre le budget là ?", 400),
    ("secret", "J'ai 250 euros, combien me manque-t-il pour le budget d'Orion ?", 650),
    ("valorant", "Combien coûtent un Vandal et un Ghost au total ?", 3400),
    ("valorant", "J'ai 2000 crédits, combien me manque-t-il pour acheter l'Operator ?", 2700),
    ("valorant", "Quelle est la différence de prix entre l'Operator et le Sheriff ?", 3900),
    ("nova", "Combien coûtent 3 inscriptions au tournoi de Lyon au nouveau tarif du 15 novembre ?", 165),
    ("solaire", "Quelle est la différence en jours entre un tour de Mars et un tour de la Terre autour du Soleil ?", 322),
    # Pièges : aucun résultat ne doit être calculé.
    ("secret", "J'ai 500 euros, combien me manque-t-il pour payer le loyer ?", None),
    ("secret", "J'ai 500 euros, combien me manque-t-il pour le budget de Zeus ?", None),
    ("solaire", "J'ai 2000 crédits, combien me manque-t-il pour acheter l'Operator ?", None),
    ("valorant", "Combien coûtent un Vandal et une armure lourde au total ?", None),
    ("nova", "Combien me reste-t-il du budget transport après 3 trajets ?", None),
]


def calculations(page, call, tmp, root):
    path = call("inspect")["path"]
    sid = call("unlock", path=path, password="exemple")["session"]
    ids = {s["name"]: s["id"] for s in call("spaces", session=sid)}
    spaces = {"valorant": ids["Exemple Valorant"], "nova": ids["Équipe Nova (fictive)"],
              "solaire": ids["Exemple Système solaire"], "secret": ids["Exemple isolé (fictif)"]}
    good = 0
    for group, question, expected in CALCULATIONS:
        start = time.monotonic()
        a = call("ask", session=sid, space=spaces[group], question=question)
        seconds = time.monotonic() - start
        result = a["calc"]["result"] if a["mode"] == "calcul" else None
        ok = result == expected
        good += ok
        detail = [(t["value"], None if t["index"] is None else a["hits"][t["index"]]["title"]) for t in a["calc"]["terms"]] if result is not None else a.get("rawCalcul")
        print("OK " if ok else "KO ", f"{seconds:4.1f}s", group, question[:70], "->", a["mode"], result, detail)
    print(f"{good}/{len(CALCULATIONS)} attendus")
    call("lock", session=sid)

