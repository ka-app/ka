"""Compare les politiques d’affichage sur les mêmes sorties enregistrées, sans les afficher dans Coffre."""
import json
import re
from collections import Counter
from pathlib import Path
from examen_plan import OUT, normal

def simulate(rows):
    results = []
    for row in rows:
        answer = row["answer"]
        lines = answer.get("checkedLines", [])
        if not lines or all(line["verified"] for line in lines):
            continue
        kept = [line for line in lines if line["verified"]]
        def satisfies(lines):
            return bool(row["proofs"]) and all(any(
                line.get("index") is not None and
                row["files"][answer["hits"][line["index"]]["id"]] == file and
                f" {normal(value)} " in f" {normal(line['text'])} " and
                f" {normal(value)} " in f" {normal(answer['hits'][line['index']]['text'])} "
                for line in lines) for file, value in row["proofs"])
        results.append(dict(id=row["id"],mixed=bool(kept),b_complete=satisfies(kept),
                            c_contains_expected=satisfies(lines),trap=not row["proofs"]))
    return results

if __name__ == "__main__":
    rows=[json.loads(l) for l in (OUT/"reference.jsonl").read_text(encoding="utf8").splitlines()]
    results=simulate(rows)
    print({k:sum(r[k] for r in results) for k in ("mixed","b_complete","c_contains_expected","trap")},len(results))
    (OUT/"comparaison-affichage.json").write_text(json.dumps(results,indent=2),encoding="utf8")
