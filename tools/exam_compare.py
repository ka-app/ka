"""Compare des passages d'examen avec le même barème : bonne valeur et bons documents, inventions, mélanges."""
import collections
import json
import sys
from examen_preuves import build

_, questions = build()
byq = {q["id"]: q for q in questions}
for path in sys.argv[1:]:
    rows = [json.loads(line) for line in open(path, encoding="utf8")]
    for split in ("reglage", "examen"):
        count, answered, mixed = collections.Counter(), [], []
        for r in rows:
            if r["split"] != split:
                continue
            q = byq[r["id"]]
            project = q["question"].split(" — ")[0]
            if any(p["file"] and f"/{project}/" not in p["file"] for p in r["proofs"]):
                mixed.append(r["id"])
            if q["kind"] == "absence":
                count["pièges refusés" if r["mode"] == "missing" else "pièges avec réponse affichée"] += 1
                if r["mode"] != "missing":
                    answered.append(f"{r['id']} [{r['mode']}] {q['question']} -> {r['text'][:110]}")
                continue
            cited = {p["file"] for p in r["proofs"]}
            need = {p["file"] for p in q["proofs"]}
            if r["mode"] != "answer":
                count["sans réponse"] += 1
            elif r["value_ok"] and need <= cited:
                count["bonne valeur et bons documents"] += 1
            elif cited & need:
                count["bon document, réponse incomplète ou autre formulation"] += 1
            else:
                count["mauvais document"] += 1
        print(path.split("bench-speed")[-1], split, dict(count), "| mélanges :", mixed)
        for line in answered:
            print("    piège :", line)
