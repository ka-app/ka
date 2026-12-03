"""Compare des façons de décider qu'une phrase est affichable, hors de l'application.

Lots de réglage : « traces » (phrases réellement produites sur le lot de réglage, étiquetées à la main)
et « pieges » (tools/juge_cas.py). Contrôle : tools/juge_controle.py.
"""
import json
import re
import secrets
import socket
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

from juge_cas import NON, OUI

ROOT = Path(__file__).resolve().parents[1]
RES = ROOT / "src-tauri/resources"
OUT = ROOT / ".build/examen-plan-novembre"


def traces():
    """Étiquette : 1 si la phrase est prouvée par son passage ET répond à la question posée."""
    cases, seen = [], set()
    for line in (OUT / "reference.jsonl").read_text(encoding="utf8").splitlines():
        row = json.loads(line)
        answer = row["answer"]
        for item in answer.get("checkedLines", []):
            if item.get("index") is None:
                continue
            hit = answer["hits"][item["index"]]
            claim = item["text"]
            proofs = row["proofs"]
            # Bonne si la pièce citée est une preuve attendue et que la phrase en reprend la valeur.
            good = any(row["files"][hit["id"]] == f and fold(v) in fold(claim) for f, v in proofs)
            if row["question"] == "Et sa mission ?":
                continue  # sans référent : ambigu, traité par les questions de suite
            if row["question"].startswith("Que fait") and "dirige le projet" in claim:
                good = True
            key = (row["question"], claim, hit["text"])
            if key not in seen:
                seen.add(key)
                cases.append((row["id"], hit["title"], hit["text"], row["question"], claim, int(good)))
    return cases


def fold(text):
    from examen_plan import normal
    return normal(text)


class Judge:
    def __init__(self, device):
        with socket.socket() as s:
            s.bind(("127.0.0.1", 0))
            port = s.getsockname()[1]
        self.base, self.token = f"http://127.0.0.1:{port}", secrets.token_hex(24)
        exe = RES / ("llama" if device == "cpu" else "llama-gpu") / "llama-server.exe"
        model = next((ROOT / "Livraison/Modeles/gemma").glob("*.gguf"))
        self.server = subprocess.Popen(
            [str(exe), "-m", str(model), "--port", str(port), "--host", "127.0.0.1", "--api-key", self.token,
             "--ctx-size", "4096", "--parallel", "1", "--offline", "--no-webui", "--reasoning", "off"],
            cwd=exe.parent, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(600):
            try:
                self.post("health")
                return
            except OSError:
                time.sleep(0.2)
        raise RuntimeError("serveur absent")

    def post(self, path, body=None):
        req = urllib.request.Request(f"{self.base}/{path}", None if body is None else json.dumps(body).encode(),
                                     {"Authorization": "Bearer " + self.token, "Content-Type": "application/json"})
        with urllib.request.urlopen(req, timeout=180) as r:
            return json.load(r)

    def yes(self, system, user):
        body = {"temperature": 0, "max_tokens": 4,
                "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}]}
        text = self.post("v1/chat/completions", body)["choices"][0]["message"]["content"]
        return text.strip().upper().startswith("OUI")


def nli(pairs):
    request = dict(op="verify", texts=pairs, resources=str(RES), models=str(ROOT / "Livraison/Modeles"))
    reply = subprocess.run([str(RES / "ka-worker/ka-worker.exe")], input=json.dumps(request).encode(),
                           capture_output=True, check=True).stdout
    return json.loads(reply)["value"]


def rust_prompt(name):
    """Les consignes de l'application sont lues dans le code pour mesurer exactement les mêmes."""
    source = (ROOT / "src-tauri/src/engine.rs").read_text(encoding="utf8")
    block = source[source.index(f"pub fn {name}("):]
    return re.search(r'self\.chat\(model, "((?:[^"\\]|\\.)*)"', block).group(1).replace('\\"', '"')


def sentences(text):
    return [s.strip() for s in re.split(r"\n|(?<=[.?!])\s", text) if s.strip()]


def bare(text):
    return " ".join(fold(text).split())


def main():
    """Usage : bench_juge.py [reglage|controle] [cpu|gpu]. « nouveau » = règle de l'application depuis le 30/11."""
    which = sys.argv[1] if len(sys.argv) > 1 else "reglage"
    device = sys.argv[2] if len(sys.argv) > 2 else "gpu"
    if which == "controle":
        from juge_controle import NON as no, OUI as yes
        sets = {"controle": [(i, *c, 1) for i, c in enumerate(yes)] + [(100 + i, *c, 0) for i, c in enumerate(no)]}
    else:
        sets = {"traces": traces(), "pieges": [(i, *c, 1) for i, c in enumerate(OUI)] + [(100 + i, *c, 0) for i, c in enumerate(NON)]}
    judge = Judge(device)
    try:
        topic, answers = rust_prompt("on_topic"), rust_prompt("answers")
        report = {}
        for name, cases in sets.items():
            scores = nli([[c[2], c[4]] for c in cases])
            rows = []
            for (cid, title, passage, question, claim, label), score in zip(cases, scores):
                copied = len(bare(claim).split()) >= 3 and bare(claim) in [bare(s) for s in sentences(passage)]
                exact = claim.split() == passage.split()
                row = dict(id=cid, label=label, question=question, claim=claim, nli=round(score, 3), copied=copied)
                before = exact or score >= 0.37 or copied and score >= 0.15
                row["actuel"] = bool(before and judge.yes(topic, f"Question : {question}\nRéponse : {claim}"))
                started = time.monotonic()
                verdict = judge.yes(answers, f"Document : {title}\nPassage : {passage}\n\nQuestion : {question}\n\nPhrase proposée : {claim}")
                row["juge_s"] = round(time.monotonic() - started, 2)
                row["nouveau"] = bool(verdict and (exact or copied or score >= 0.37))
                rows.append(row)
            report[name] = rows
            for policy in ["actuel", "nouveau"]:
                good = [r for r in rows if r["label"]]
                bad = [r for r in rows if not r["label"]]
                print(f"{name:8} {policy:8} bonnes acceptées {sum(r[policy] for r in good):2}/{len(good)}  "
                      f"mauvaises acceptées {sum(r[policy] for r in bad):2}/{len(bad)}")
            for r in rows:
                if r["nouveau"] != bool(r["label"]) and not r["label"]:
                    print("   faux oui :", r["question"], "->", r["claim"])
            times = sorted(r["juge_s"] for r in rows)
            print(f"{name:8} juge : médiane {times[len(times) // 2]} s, pire {times[-1]} s ({device})")
        (OUT / f"juge-{which}-{device}.json").write_text(json.dumps(report, ensure_ascii=False, indent=1), encoding="utf8")
    finally:
        judge.server.kill()


if __name__ == "__main__":
    main()
