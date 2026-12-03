"""Essai : transformer PIAF (réponse recopiée) en exemples au format de Coffre, avec une réponse en phrase.

La phrase est écrite par un modèle LOCAL sous licence Apache 2.0 (Qwen), jamais par un service en ligne.
Un programme rejette celles qui perdent la réponse ou ajoutent un nom, un nombre ou trop de texte.
Les refus associent la question à un autre paragraphe du même article qui ne contient pas la réponse :
« absente » n’est donc vérifié que mot pour mot, à contrôler à la relecture.

Usage : python tools/lora_piaf.py NOMBRE SORTIE.jsonl
"""
import json
import random
import re
import subprocess
import sys
import time
import unicodedata
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MODEL = ROOT / "Livraison/Modeles/writer_large/Qwen3.5-4B-Q4_K_M.gguf"
SERVER = ROOT / "src-tauri/resources/llama-gpu/llama-server.exe"
PORT = 8793
REWRITE = ("On te donne un passage, une question et la réponse exacte recopiée du passage. Écris la réponse à la question "
           "en une seule phrase courte et naturelle, en français, qui contient cette réponse exacte telle quelle. "
           "N’ajoute aucune information, même vraie, que la question ne demande pas. Écris uniquement la phrase.")


def plain(text):
    text = "".join(c for c in unicodedata.normalize("NFD", text.lower()) if not unicodedata.combining(c))
    return " ".join(re.findall(r"\w+", text))


def writer_prompt():
    """La consigne de rédaction de Coffre, lue dans le code pour rester identique."""
    source = (ROOT / "src-tauri/src/engine.rs").read_text(encoding="utf8")
    found = re.search(r'pub fn generate\(.*?self\.chat\(model, "((?:[^"\\]|\\.)*)"', source, re.S)
    assert found, "consigne introuvable"
    return found.group(1)


def refusal(sentence, answer, question, passage):
    """Pourquoi la phrase est rejetée, ou None."""
    if "\n" in sentence or len(re.findall(r"[.!?](?:\s|$)", sentence)) > 1:
        return "plusieurs phrases"
    if f" {plain(answer)} " not in f" {plain(sentence)} ":
        return "réponse perdue ou déformée"
    words = plain(sentence).split()
    if len(words) > len(plain(answer).split()) + 18:
        return "trop long"
    if len(words) < len(plain(answer).split()) + 2:
        return "pas une phrase"
    known = set(plain(question + " " + passage).split())
    for i, raw in enumerate(re.findall(r"\w+", sentence)):
        if (raw[0].isdigit() or (i and raw[0].isupper())) and plain(raw) not in known:
            return "nom ou nombre ajouté"
    return None


def rows():
    out = []
    for offset in range(0, 3835, 100):
        url = ("https://datasets-server.huggingface.co/rows?dataset=AgentPublic%2Fpiaf&config=plain_text&split=train"
               f"&offset={offset}&length=100")
        for attempt in range(4):
            try:
                out += [r["row"] for r in json.load(urllib.request.urlopen(url, timeout=60))["rows"]]
                break
            except OSError:
                if attempt == 3:
                    raise
                time.sleep(5)
    return out


def ask(system, user):
    body = {"temperature": 0, "max_tokens": 120,
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}]}
    request = urllib.request.Request(f"http://127.0.0.1:{PORT}/v1/chat/completions", json.dumps(body).encode(),
                                     {"Content-Type": "application/json"})
    return json.load(urllib.request.urlopen(request, timeout=180))["choices"][0]["message"]["content"].strip()


def line(system, question, title, passage, answer):
    user = json.dumps({"question": question, "passages": [{"id": "P1", "document": title, "passage": passage}]},
                      ensure_ascii=False)
    return {"messages": [{"role": "system", "content": system}, {"role": "user", "content": user},
                         {"role": "assistant", "content": answer}], "source": "PIAF (MIT)"}


def main(count, target):
    everything = rows()
    paragraphs = {}
    for r in everything:
        paragraphs.setdefault(r["title"], {})[r["context"]] = None
    random.seed(7)
    chosen = random.sample(everything, count)
    system = writer_prompt()
    server = subprocess.Popen([str(SERVER), "--host", "127.0.0.1", "--port", str(PORT), "--ctx-size", "4096",
                               "--parallel", "1", "--reasoning", "off", "--no-webui", "--offline",
                               "--n-gpu-layers", "99", "-m", str(MODEL)],
                              cwd=SERVER.parent, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    kept, dropped, refused = [], [], []
    try:
        for _ in range(600):
            try:
                urllib.request.urlopen(f"http://127.0.0.1:{PORT}/health", timeout=2)
                break
            except OSError:
                assert server.poll() is None, "le modèle local n’a pas démarré"
                time.sleep(0.5)
        for i, r in enumerate(chosen):
            answer, question, passage = r["answers"]["text"][0].strip(), r["question"].strip(), r["context"]
            sentence = ask(REWRITE, json.dumps({"passage": passage, "question": question, "réponse exacte": answer},
                                               ensure_ascii=False))
            reason = refusal(sentence, answer, question, passage)
            example = dict(question=question, short=answer, sentence=sentence)
            if reason:
                dropped.append(dict(example, reason=reason))
            else:
                kept.append((example, line(system, question, r["title"], passage, sentence + " [P1]")))
            others = [p for p in paragraphs[r["title"]] if p != passage and plain(answer) not in plain(p)]
            if i % 3 == 0 and others:
                refused.append(line(system, question, r["title"], random.choice(others), "PAS_TROUVE"))
    finally:
        server.terminate()
    with open(target, "x", encoding="utf8") as out:
        for item in [k[1] for k in kept] + refused:
            out.write(json.dumps(item, ensure_ascii=False) + "\n")
    Path(target).with_suffix(".relecture.json").write_text(
        json.dumps(dict(kept=[k[0] for k in kept], dropped=dropped), ensure_ascii=False, indent=1), encoding="utf8")
    print(f"{count} questions : {len(kept)} phrases gardées, {len(dropped)} rejetées, {len(refused)} refus fabriqués")


def check():
    passage = "La tour mesure 324 mètres et se trouve à Paris."
    question = "Quelle est la hauteur de la tour ?"
    assert refusal("La tour mesure 324 mètres.", "324 mètres", question, passage) is None
    for bad, why in [("La tour est très haute.", "réponse perdue ou déformée"), ("324 mètres.", "pas une phrase"),
                     ("La tour mesure 324 mètres depuis 1889.", "nom ou nombre ajouté"),
                     ("La tour mesure 324 mètres. Elle est belle.", "plusieurs phrases")]:
        assert refusal(bad, "324 mètres", question, passage) == why, bad
    assert "PAS_TROUVE" in writer_prompt()


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf8")
    check()
    main(int(sys.argv[1]), sys.argv[2])
