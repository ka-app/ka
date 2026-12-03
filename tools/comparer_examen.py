"""Compare deux traces de l'examen : verdicts, délais, et tout ce qui change. Usage : comparer_examen.py ref essai"""
import collections
import json
import sys

from examen_plan import OUT


def load(name):
    return [json.loads(line) for line in (OUT / f"{name}.jsonl").read_text(encoding="utf8").splitlines()]


def main():
    before, after = load(sys.argv[1]), load(sys.argv[2])
    assert [r["question"] for r in before] == [r["question"] for r in after]
    for name, rows in ((sys.argv[1], before), (sys.argv[2], after)):
        times = sorted(r["ms"] for r in rows)
        print(name, dict(collections.Counter(r["verdict"] for r in rows)))
        print("   étapes :", dict(collections.Counter(r["stage"] for r in rows if r["stage"])),
              f"| médiane {times[len(times) // 2]} ms, 95e {times[int(len(times) * 0.95)]} ms")
    for a, b in zip(before, after):
        said = lambda r: [l["text"] for l in r["answer"]["lines"]] if r["answer"]["mode"] == "answer" else []
        if a["verdict"] != b["verdict"] or said(a) != said(b):
            print(f"{b['id']:3} {a['verdict']} -> {b['verdict']} | {b['question']} | attendu {[p[1] for p in b['proofs']]}")
            for text in said(b):
                print("       ", text[:170])
    # Toute réponse rédigée sans preuve possible, ou à relire, doit être lue à la main.
    for row in after:
        if row["answer"]["mode"] == "answer" and (not row["proofs"] or row["verdict"] != "juste avec preuve"):
            print("À RELIRE", row["id"], row["question"], [l["text"] for l in row["answer"]["lines"]])


if __name__ == "__main__":
    main()
