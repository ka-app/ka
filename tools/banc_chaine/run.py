"""Lance le banc de la chaîne et compte les résultats.

    python tools/banc_chaine/run.py --label avant [--only D01,D02]
    python tools/banc_chaine/run.py --score .build/banc-chaine/avant.jsonl

Une réponse juste : mode « answer », toutes les phrases vérifiées, chaque valeur attendue présente
dans les phrases, et au moins une phrase citant le document attendu. Une réponse affichée sur une
question sans preuve compte comme réponse inventée. La version rédigée non prouvée (« written »)
n'est jamais présentée comme trouvée : elle ne compte ni comme bonne réponse ni comme invention.
"""
import argparse
import json
import os
import statistics
import subprocess
import sys
import unicodedata
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
from corpus import write as write_chaine  # noqa: E402


def norm(text):
    text = unicodedata.normalize("NFD", str(text)).casefold()
    text = "".join(c for c in text if not unicodedata.combining(c))
    return " ".join(text.replace(" ", " ").replace(" ", " ").split())


def compact(text):
    return norm(text).replace(" ", "")


def score(path):
    questions = {q["id"]: q for q in map(json.loads, (BENCH / "questions.jsonl").read_text(encoding="utf8").splitlines())}
    rows = [json.loads(l) for l in Path(path).read_text(encoding="utf8").splitlines()]
    meta = rows[0] if rows and rows[0].get("meta") else {}
    rows = [r for r in rows if not r.get("meta")]
    good = invented = wrong = recall = recall3 = answered = errors = 0
    n_answer = n_refusal = 0
    times, sources = [], []
    detail = []
    for r in rows:
        q = questions[r["id"]]
        if r.get("error"):
            errors += 1
        times.append(r["totalMs"] / 1000)
        if r.get("sourcesMs") is not None:
            sources.append(r["sourcesMs"] / 1000)
        lines = r.get("lines") or []
        shown = r.get("mode") == "answer"
        hits = [h["title"] for h in (r.get("hits") or [])]
        verdict = ""
        if q["kind"] == "answer":
            n_answer += 1
            recall += q["source"] in hits
            recall3 += q["source"] in hits[:3]
            text = compact(" ".join(l["text"] for l in lines))
            cited = {hits[l["index"]] for l in lines if l.get("index") is not None and l["index"] < len(hits)}
            ok = shown and all(any(compact(x) in text for x in v.split("|")) for v in q["values"]) and q["source"] in cited \
                and not any(compact(v) in text for v in q.get("forbidden", []))
            good += ok
            answered += shown
            wrong += shown and not ok
            verdict = "juste" if ok else ("fausse" if shown else "sans réponse")
        else:
            n_refusal += 1
            invented += shown
            verdict = "INVENTÉE" if shown else "refus"
        detail.append((r["id"], verdict, q["question"], " ".join(l["text"] for l in lines)[:140]))
    p = lambda xs, k: sorted(xs)[min(len(xs) - 1, int(k * (len(xs) - 1)))] if xs else 0
    summary = dict(
        justes=f"{good}/{n_answer}", fausses=wrong, inventees=f"{invented}/{n_refusal}",
        rappel_source_top8=f"{recall}/{n_answer}", rappel_source_top3=f"{recall3}/{n_answer}", erreurs=errors,
        latence_mediane_s=round(statistics.median(times), 2) if times else None, latence_p90_s=round(p(times, .9), 2),
        sources_mediane_s=round(statistics.median(sources), 2) if sources else None,
        passages=meta.get("chunks"), indexation_s=round(meta.get("indexMs", 0) / 1000, 1),
    )
    return summary, detail


BENCH = ROOT / ".build" / "banc-chaine"


def select(name):
    """« chaine » : notes propres (tools/banc_chaine). « vrac » : courriels, vocaux, PDF (tools/banc_vrac)."""
    global BENCH
    if name == "vrac":
        sys.path.insert(0, str(ROOT / "tools" / "banc_vrac"))
        import importlib
        BENCH = ROOT / ".build" / "banc-vrac"
        return importlib.import_module("corpus_vrac").write
    return write_chaine

if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--label")
    ap.add_argument("--only")
    ap.add_argument("--score")
    ap.add_argument("--release", action="store_true")
    ap.add_argument("--set", choices=["chaine", "vrac"], default="chaine", help="lot de réglage")
    ap.add_argument("--writer", help="profil de rédaction (gemma, writer, writer_large)")
    args = ap.parse_args()
    select(args.set)(BENCH)
    if args.score:
        out = Path(args.score)
    else:
        out = BENCH / f"{args.label}.jsonl"
        env = dict(os.environ, COFFRE_BENCH_DIR=str(BENCH), COFFRE_BENCH_OUT=str(out))
        if args.only:
            env["COFFRE_BENCH_ONLY"] = args.only
        if args.writer:
            env["COFFRE_BENCH_WRITER"] = args.writer
        cmd = ["cargo", "test", "--manifest-path", str(ROOT / "src-tauri/Cargo.toml"), "chain_bench", "--", "--ignored", "--nocapture"]
        if args.release:
            cmd.insert(2, "--release")
        subprocess.run(cmd, env=env, check=True)
    summary, detail = score(out)
    for row in detail:
        print(" | ".join(row))
    print(json.dumps(summary, ensure_ascii=False, indent=1))
    out.with_suffix(".summary.json").write_text(json.dumps(summary, ensure_ascii=False, indent=1), encoding="utf8")
