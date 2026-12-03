"""Windows release smoke test. Isolates the vault, model cache and WebView profile."""

from contextlib import contextmanager
import json
import base64
import io
import wave
import os
from pathlib import Path
import re
import socket
import subprocess
import tempfile
import time
import urllib.request

from playwright.sync_api import expect, sync_playwright

# Mots de passe des coffres de test jetables (10 caractères minimum depuis Ka).
TEST_PASSWORD = "0042" * 3
TEST_PASSWORD_NEXT = "0123" * 3

root = Path(__file__).resolve().parents[1]
exe = Path(
    os.environ.get("COFFRE_TEST_EXE", root / "src-tauri/target/release/ka.exe")
)
@contextmanager
def test_directory():
    # COFFRE_QA_DIR : dossier gardé après le passage (coffre d'exemples).
    if kept := os.environ.get("COFFRE_QA_DIR"):
        yield kept
        return
    folder = tempfile.TemporaryDirectory(prefix="coffre-qa-")
    try:
        yield folder.name
    finally:
        for attempt in range(40):
            try:
                folder.cleanup()
                break
            except OSError:
                if attempt == 39:
                    raise
                time.sleep(0.5)


with test_directory() as t:
    tmp = Path(t)
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    env = dict(
        os.environ,
        COFFRE_DATA_DIR=str(tmp / "data"),
        WEBVIEW2_USER_DATA_FOLDER=str(tmp / "webview"),
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=f"--remote-debugging-address=127.0.0.1 --remote-debugging-port={port} " + os.environ.get("COFFRE_QA_BROWSER_ARGS", ""),
    )
    startup = subprocess.STARTUPINFO()
    startup.dwFlags |= subprocess.STARTF_USESHOWWINDOW
    startup.wShowWindow = 0
    proc = subprocess.Popen([str(exe)], env=env, startupinfo=startup)
    try:
        url = f"http://127.0.0.1:{port}"
        for _ in range(120):
            if proc.poll() is not None:
                raise RuntimeError(f"Coffre a quitté au démarrage (code {proc.returncode})")
            try:
                tabs = json.load(urllib.request.urlopen(url + "/json/list", timeout=1))
                if any("tauri.localhost" in i.get("url", "") for i in tabs):
                    break
            except OSError:
                pass
            time.sleep(0.25)
        with sync_playwright() as playwright:
            browser = playwright.chromium.connect_over_cdp(url)
            page = next(
                p
                for ctx in browser.contexts
                for p in ctx.pages
                if "tauri.localhost" in p.url
            )
            page.set_default_timeout(90000)
            page.get_by_role("heading", name=re.compile("(Créer|Ouvrir) ton coffre")).wait_for()

            def call(op, **args):
                return page.evaluate(
                    "([op,args])=>window.__TAURI_INTERNALS__.invoke('action',{op,args})",
                    [op, args],
                )

            if scenario := os.environ.get("COFFRE_QA_SCENARIO"):
                from bench_who import who, roles, classer
                from bench_assist import assist
                from bench_app_exam import exam
                if os.environ.get("COFFRE_PLAN_LOT"):
                    from examen_plan import run as plan_exam
                from bench_table_trace import table_trace
                from bench_sealed import sealed
                from bench_import import bulk, robustness
                from seed_examples import examples, diagnose, interface, calculations
                from maquette import maquette
                from test_v1 import offline_demo, commerce, migration, warm_start, proof_reader, integrity, proof_response, names, names_voice, people, long_lists, board, gallery, big_graph, sidebar, visuals, voice_menu, all_spaces, travel_scope
                try:
                    {"assist": assist, "classer": classer, "who": who, "roles": roles, "travel_scope": travel_scope, "all_spaces": all_spaces, "voice_menu": voice_menu, "demo": offline_demo, "commerce": commerce, "migration": migration, "warm": warm_start, "exam": exam, "bulk": bulk, "robustness":robustness,"reader":proof_reader,"tables":table_trace,"sealed":sealed,"integrity":integrity,"examples":examples,"diagnose":plan_exam if os.environ.get("COFFRE_PLAN_LOT") else diagnose,"interface":interface,"calculations":calculations,"maquette":maquette,"proof_response":proof_response,"names":names,"names_voice":names_voice,"people":people,"long_lists":long_lists,"board":board,"gallery":gallery,"big_graph":big_graph,"sidebar":sidebar,"visuals":visuals}[scenario](page, call, tmp, root)
                finally:
                    try:
                        call("quit")
                    except Exception:
                        if proc.poll() is None:
                            proc.wait(timeout=5)
                raise SystemExit(0)
            path = call("inspect")["path"]
            page.locator("#secret").fill(TEST_PASSWORD)
            page.get_by_role("button", name="Créer le coffre", exact=True).click()
            recovery = page.locator(".phrase").inner_text()
            page.locator("input[type=checkbox]").check()
            page.get_by_role("button", name="Ouvrir le coffre", exact=True).click()
            page.get_by_role("button", name="Réglages", exact=True).click()
            page.get_by_role(
                "button", name="Changer le mot de passe", exact=False
            ).click()
            page.get_by_label("Mot de passe actuel").fill(TEST_PASSWORD)
            page.get_by_label("Nouveau mot de passe").fill(TEST_PASSWORD_NEXT)
            page.get_by_role("button", name="Modifier le mot de passe").click()
            page.get_by_text("Mot de passe modifié.", exact=True).wait_for()
            page.get_by_role("button", name="Coffre", exact=True).click()
            page.get_by_role(
                "button", name="Verrouiller ou changer de coffre", exact=False
            ).click()
            page.get_by_role("heading", name="Ouvrir ton coffre").wait_for()
            first = call("unlock", path=path, password=TEST_PASSWORD_NEXT)
            first["phrase"] = recovery
            assert len(first["phrase"].split()) == 12
            txt = tmp / "Réunion.md"
            txt.write_text(
                "# Réunion\n\nLe chantier Nacre utilise du bois de hêtre.",
                encoding="utf8",
            )
            pdf = root / "tools/fixtures/Avenant Atlas.pdf"
            fixtures = [str(txt), str(pdf)]
            sid = first["session"]
            assert call("import", session=sid, paths=fixtures)["added"] == len(fixtures)
            while call("work", session=sid):
                pass
            item = next(x for x in call("list", session=sid) if x["kind"] == "pdf")
            doc = call("document", id=item["id"], session=sid)
            assert doc["passages"][-1]["page"] == 2, doc
            assert (
                len(call("render", id=item["id"], page=2, session=sid)["image"]) > 100
            )
            backup = call("backup", target=str(tmp), session=sid)
            call("lock", session=sid)
            restored = call(
                "restore",
                path=backup,
                target=str(tmp),
                password=first["phrase"],
                recovery=True,
            )
            assert len(restored["items"]) == len(fixtures)
            call("lock", session=restored["session"])
            export_dir = tmp / "export"
            subprocess.run(
                [
                    str(root / "src-tauri/target/release/ka-export.exe"),
                    backup,
                    str(export_dir),
                ],
                input=b"0123\n",
                check=True,
                capture_output=True,
            )
            assert next(export_dir.glob("*.md")).read_bytes() == txt.read_bytes()
            if model_dir := os.environ.get("COFFRE_TEST_MODELS"):
                installed = call("import_models", path=model_dir)
                assert "voice" not in {p["key"] for p in installed}
                assert "parakeet" in {p["key"] for p in installed}
                assert len(installed) == 8 and all(p["ready"] for p in installed if p["key"] != "writer_large")
                opened = call("unlock", path=path, password=TEST_PASSWORD_NEXT)
                sid = opened["session"]
                while call("work", session=sid):
                    pass
                result = call(
                    "ask",
                    session=sid,
                    question="Quelle est la date de livraison du contrat Atlas ?",
                )
                assert result["mode"] == "answer", result
                assert any(
                    l["verified"] and "17 juin" in l["text"] for l in result["lines"]
                ), result
                assert result["hits"][0]["page"] == 2
                if audio_path := os.environ.get("COFFRE_TEST_AUDIO"):
                    silence = io.BytesIO()
                    with wave.open(silence, "wb") as audio:
                        audio.setparams((1, 2, 16000, 0, "NONE", "not compressed"))
                        audio.writeframes(bytes(3 * 16000 * 2))
                    silent_id = call(
                        "record",
                        session=sid,
                        started=1700000000,
                        data=base64.b64encode(silence.getvalue()).decode(),
                    )
                    while call("work", session=sid):
                        pass
                    silent = call("document", session=sid, id=silent_id)
                    assert (
                        silent["title"].startswith("Vocal du ")
                        and " à " in silent["title"]
                    )
                    assert (
                        silent["transcript"] == ""
                        and silent["passages"] == []
                        and "Aucune parole" in silent["error"]
                    )
                    assert not any(
                        e["source"] == "doc:" + silent_id
                        for e in call("graph", session=sid)["edges"]
                    )
                    call("delete", session=sid, id=silent_id)
                    assert call("import", session=sid, paths=[audio_path])["added"] == 1
                    while call("work", session=sid):
                        pass
                    vocal = next(
                        i for i in call("list", session=sid) if i["kind"] == "audio"
                    )
                    audio_doc = call("document", id=vocal["id"], session=sid)
                    assert "MapLibre" in " ".join(
                        p["text"] for p in audio_doc["passages"]
                    ), audio_doc
                    audio_edges = call("graph", session=sid)["edges"]
                    assert any(
                        edge["kind"] == "mentions"
                        and edge["source"] == "doc:" + vocal["id"]
                        and edge["target"] == "TERM:maplibre"
                        and edge["proofs"][0]["item"] == vocal["id"]
                        for edge in audio_edges
                    )
                    scoped = call(
                        "ask",
                        session=sid,
                        question=audio_doc["passages"][0]["text"],
                        excludeItem=vocal["id"],
                    )
                    assert all(hit["id"] != vocal["id"] for hit in scoped["hits"])

                call("lock", session=sid)
            page.reload()
            page.locator("#secret").fill(TEST_PASSWORD_NEXT)
            page.get_by_role("button", name="Déverrouiller", exact=True).click()
            field = page.get_by_role("textbox", name="Dépose ou demande")
            page.get_by_role("button", name="Agrandir", exact=True).click()
            page.get_by_role("button", name="Restaurer la fenêtre", exact=True).click()
            page.get_by_role("button", name="Agrandir", exact=True).wait_for()
            if os.environ.get("COFFRE_TEST_BATCH") and model_dir:
                # Simulate two interrupted downloads in this temporary profile only.
                for key in ("entities", "verify"):
                    folder = tmp / "data/modeles" / key
                    (folder / ".installed").unlink()
                    (folder / "config.json").unlink()
                page.get_by_role("button", name="Réglages", exact=True).click()
                page.get_by_role("button", name="Modèles locaux").click()
                page.get_by_role("button", name="Tout installer").click()
                expect(page.locator(".confirmation")).to_contain_text("2 modèle(s)")
                page.get_by_role("button", name="Télécharger les modèles").click()
                page.get_by_text(
                    "Tous les modèles sont installés.", exact=True
                ).wait_for(timeout=180000)
                log = call("network_log")
                assert [
                    line.split()[-1]
                    for line in log.splitlines()
                    if "modèle vérifié" in line
                ] == ["entities", "verify"]
                page.get_by_role("button", name="Fermer", exact=True).click()
            if os.environ.get("COFFRE_TEST_AUDIO") and model_dir:
                page.locator(".item-row").filter(has_text="Vocal").first.click()
                page.get_by_role("button", name="Retranscrire ce vocal").click()
                page.locator(".voice-activity .playing").wait_for(timeout=15000)
                transcript = page.get_by_role("textbox", name="Transcription complète")
                reading = page.locator(".transcript-text")
                expect(reading.locator('button[data-kind="TERM"]').filter(has_text="MapLibre")).to_be_visible(timeout=90000)
                expect(page.get_by_role("button", name="Télécharger le vocal")).to_be_visible()
                page.get_by_role("button", name="Écouter le vocal").click()
                page.get_by_role("button", name="Mettre en pause").click()
                page.get_by_role("button", name="Modifier", exact=True).click()
                body = "Flavien Gouillon travaille chez Acme Labs."
                transcript.fill(body)
                transcript.press("Enter")
                expect(reading).to_contain_text("Flavien Gouillon")
                person = reading.get_by_role("button", name="Flavien Gouillon · Personne · Modifier le type")
                person.wait_for(timeout=90000)
                person.click()
                page.locator(".type-options").get_by_role("button", name="Organisation").click()
                corrected = reading.locator('button[data-kind="ORG"]').filter(has_text="Flavien Gouillon")
                expect(corrected).to_have_count(1)
                page.get_by_role("button", name="Modifier", exact=True).click()
                transcript.evaluate(
                    """(el)=>{el.focus();el.setSelectionRange(el.value.indexOf("Acme"),el.value.indexOf("Acme")+9);el.dispatchEvent(new Event("select",{bubbles:true}))}"""
                )
                page.get_by_label("Type de l’entité").select_option("ORG")
                page.get_by_role("button", name="Classer la sélection").click()
                expect(reading.locator('button[data-kind="ORG"]').filter(has_text="Acme Labs")).to_have_count(1)
                page.get_by_role("button", name="Renommer le vocal").click()
                page.get_by_label("Titre du vocal").fill("Entretien avec Flavien")
                page.get_by_role("button", name="Valider", exact=True).click()
                page.get_by_role("heading", name="Entretien avec Flavien").wait_for()
                page.get_by_role("button", name="Retour", exact=True).click()
                page.locator(".item-row").filter(has_text="Entretien avec Flavien").click()
                expect(reading).to_have_text(body)
                expect(corrected).to_have_count(1)
                corrected.click()
                page.locator(".type-options").get_by_role("button", name="Personne").click()
                expect(person).to_be_visible()
                if os.environ.get("COFFRE_TEST_BATCH"):
                    page.screenshot(animations="disabled", path=str(root / ".build/coffre-transcription.png"))
                page.get_by_role("button", name="Retour", exact=True).click()
            height = field.bounding_box()["height"]
            field.fill("\n".join(["Ligne de test"] * 8))
            assert field.bounding_box()["height"] > height
            assert field.evaluate("(el) => getComputedStyle(el).resize") == "none"
            field.fill("")
            assert abs(field.bounding_box()["height"] - height) < 2
            actions = page.get_by_role("button", name=re.compile("^Actions pour ")).first
            actions.click()
            page.get_by_role("menuitem", name="Supprimer").click()
            page.get_by_role("alertdialog").get_by_role("button", name="Annuler").click()
            if os.environ.get("COFFRE_TEST_BATCH"):
                page.screenshot(animations="disabled", path=str(root / ".build/coffre-depots.png"))
            field.fill("Le projet Atlas utilise MapLibre.")
            field.press("Enter")
            page.get_by_role("button", name="Demander plutôt ?").wait_for()
            page.get_by_role("button", name="Liens", exact=True).click()
            page.get_by_role("button", name="Ontologie").click()
            page.get_by_role("heading", name="Ontologie du coffre").wait_for()
            page.locator(".catalogue-tabs").get_by_role(
                "button", name="Relations"
            ).click()
            expect(page.locator(".schema-fields")).to_contain_text("Lecture inverse")
            page.get_by_role("navigation", name="Vue des connexions").get_by_role(
                "button", name="Graphe"
            ).click()
            page.get_by_role("textbox", name="Chercher un nœud").fill("MapLibre")
            page.locator(".node-result").filter(has_text="Terme").first.click()
            relation = (
                page.locator(".graph-relation")
                .filter(
                    has=page.get_by_role(
                        "button", name="Atlas utilise MapLibre", exact=True
                    )
                )
                .first
            )
            relation.locator("summary").click()
            if os.environ.get("COFFRE_TEST_BATCH"):
                capture = root / ".build" / "coffre-graphe.png"
                capture.parent.mkdir(exist_ok=True)
                page.screenshot(animations="disabled", path=str(capture))

            relation.locator(".source-jump").first.click()
            expect(page.locator(".passages .quoted")).to_contain_text(
                "Le projet Atlas utilise MapLibre."
            )
            page.get_by_role("button", name="Retour", exact=True).click()
            page.get_by_role("button", name="Accueil", exact=True).click()
            field.fill("Tu peux me rappeler le jour de la réunion")
            page.get_by_role("button", name="Poser la question", exact=False).wait_for()
            field.fill("Le projet Sillage prévoit une réunion le jeudi.")
            field.press("Enter")
            page.get_by_role("button", name="Demander plutôt ?").wait_for()
            field.fill("Quel jour a lieu la réunion du projet Sillage")
            field.press("Enter")
            page.locator("summary", has_text="Consulter les passages").click()
            page.locator("blockquote").first.get_by_role("button").click()
            expect(page.get_by_role("dialog", name="Source citée")).to_contain_text(
                "jeudi"
            )
            page.keyboard.press("Escape")
            page.keyboard.press("Control+k")
            field.fill("Orbites intergalactiques ?")
            field.press("Enter")
            page.locator("main .response, main .answer-origin").filter(has_text=re.compile("pas trouvé|trouvé aucun passage|pas pu établir|à côté", re.I)).first.wait_for()
            page.keyboard.press("Control+k")
            page.get_by_role("button", name="Réglages", exact=True).click()
            page.get_by_role("button", name="Réseau", exact=True).click()
            if os.environ.get("COFFRE_TEST_BATCH") and model_dir:
                event = page.locator(".network-event").filter(has_text="Vérification des phrases").first
                event.locator("summary").click()
                expect(event).to_contain_text("huggingface.co")
                expect(event).to_contain_text("config.json")
                page.screenshot(animations="disabled", path=str(root / ".build/coffre-reseau.png"))
            else:
                page.get_by_text(
                    "Aucune connexion externe journalisée.", exact=True
                ).wait_for()
            page.get_by_role("button", name="Fermer", exact=True).click()
            page.get_by_role("button", name="Réglages", exact=True).click()
            page.get_by_role("button", name="Réinitialiser le coffre…").click()
            challenge = page.locator(".reset-area code").inner_text()
            reset = page.get_by_role("button", name="Effacer définitivement")
            expect(reset).to_be_disabled()
            page.get_by_label("Phrase de réinitialisation").fill(challenge)
            reset.click()
            expect(page.locator(".recent")).to_contain_text("Ton coffre est vide")
            assert not page.locator(".item-row").count()
            page.get_by_role("button", name="Réglages", exact=True).click()
            page.get_by_role(
                "button", name="Verrouiller ou changer de coffre", exact=False
            ).click()
            page.get_by_role("heading", name="Ouvrir ton coffre").wait_for()
            try:
                call("quit")
            except Exception as closing:
                # La fenêtre peut se fermer avant de répondre ; seul un arrêt normal est accepté.
                if type(closing).__name__ != "TargetClosedError":
                    raise
            assert proc.wait(timeout=10) == 0, proc.returncode
            print(
                "PASS — Coffre Windows : mot de passe, fenêtre, réglages de dictée, graphe, ontologie, sources, questions, sauvegarde et verrouillage."
            )
    finally:
        if proc.poll() is None:
            try:
                proc.wait(timeout=4)
            except subprocess.TimeoutExpired:
                proc.terminate()
                proc.wait(timeout=10)
        time.sleep(1)
