"""Banc d'évaluation des réponses de Ka sur un faux dossier « en vrac ».

Lance le vrai pipeline (test Rust ignoré `eval_bench`, qui appelle Vault::import_in, l'extraction du worker,
retrieval::enrich et retrieval::ask_with_sources), puis note chaque réponse.

Exemples :
  python3 eval/run_eval.py --label base                      # import, indexation, 186 questions, rapport
  python3 eval/run_eval.py --label essai --only q001,q150    # quelques questions
  python3 eval/run_eval.py --label base --score-only         # renote un raw.jsonl existant
  python3 eval/run_eval.py --label apres --baseline base     # rapport avec écarts par rapport à « base »
  python3 eval/run_eval.py --check                           # vérifie seulement questions et passages

Sorties dans eval/results/<label>/ : raw.jsonl (réponses brutes), details.jsonl (verdict par question),
summary.json (mesures) et report.md (rapport lisible).

Les questions sont un lot de CONTRÔLE : ne pas les utiliser pour entraîner (LoRA) ni pour régler des seuils.
"""

import argparse
import json
import os
import re
import statistics
import subprocess
import sys
import unicodedata
from collections import Counter, defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
CORPUS = HERE / "corpus"
SOURCES = HERE / "sources"
QUESTIONS = HERE / "questions.jsonl"
RESULTS = HERE / "results"

AFFIRMED = {"answer", "calcul"}
KS = (1, 3, 8)


# ---------- texte ----------
def norm(text: str) -> str:
    text = unicodedata.normalize("NFKD", text.replace("’", "'").replace(" ", " ").replace("\xa0", " "))
    text = "".join(c for c in text if not unicodedata.combining(c)).casefold()
    return " ".join(text.split())


def tokens(text: str) -> list:
    return re.findall(r"[^\W_]+", norm(text))


def squash_numbers(text: str) -> str:
    """« 7 980,00 » et « 7980 » se comparent : on retire les espaces entre chiffres."""
    text = re.sub(r"(?<=\d)[ .](?=\d{3}\b)", "", norm(text))
    return re.sub(r"(?<=\d) %", "%", text)


def has_value(value: str, text: str) -> bool:
    hay = squash_numbers(text)
    for alt in value.split("|"):
        needle = squash_numbers(alt).strip()
        if needle and re.search(r"(?<![\w])" + re.escape(needle) + r"(?![\w])", hay):
            return True
        # « 7980 » doit aussi trouver « 7980,00 ».
        if needle and re.search(r"(?<![\w])" + re.escape(needle) + r"(?:[.,]0+)?(?![\w])", hay):
            return True
    return False


def source_text(file: str) -> str:
    for candidate in (CORPUS / file, SOURCES / "pdf" / f"{file}.txt", SOURCES / "img" / f"{file}.txt"):
        if candidate.suffix in {".txt", ".md", ".eml", ".csv"} and candidate.is_file():
            return candidate.read_text(encoding="utf8")
    raise FileNotFoundError(file)


def passage_in_hit(passage: str, hit_text: str) -> bool:
    """Le passage attendu se retrouve dans l'extrait (tolère l'OCR, les en-têtes de tableau et le découpage)."""
    want = tokens(passage)
    if not want:
        return False
    have = Counter(tokens(hit_text))
    found = sum(1 for t in want if have[t] > 0)
    return found / len(want) >= 0.6


def file_type(file: str) -> str:
    low = file.lower()
    if low.startswith("vocal"):
        return "vocal (transcription)"
    return {".pdf": "PDF", ".png": "photo (OCR)", ".eml": "courriel", ".csv": "tableau", ".md": "note", ".txt": "note"}[
        Path(low).suffix
    ]


# ---------- questions ----------
def load_questions() -> list:
    rows = [json.loads(l) for l in QUESTIONS.read_text(encoding="utf8").splitlines() if l.strip()]
    problems = []
    ids = Counter(r["id"] for r in rows)
    problems += [f"identifiant en double : {i}" for i, n in ids.items() if n > 1]
    for r in rows:
        if r["kind"] not in {"answer", "refusal", "trap"}:
            problems.append(f"{r['id']} : type inconnu {r['kind']}")
        expects_answer = r["kind"] == "answer" or (r["kind"] == "trap" and r.get("expect") == "answer")
        if expects_answer and not r["sources"]:
            problems.append(f"{r['id']} : réponse attendue sans source")
        for s in r["sources"]:
            try:
                text = source_text(s["file"])
            except FileNotFoundError:
                problems.append(f"{r['id']} : fichier introuvable {s['file']}")
                continue
            if norm(s["passage"]) not in norm(text):
                problems.append(f"{r['id']} : passage absent de {s['file']} : {s['passage']!r}")
            for v in r["values"]:
                if not has_value(v, s["passage"]) and not any(has_value(v, x["passage"]) for x in r["sources"]):
                    problems.append(f"{r['id']} : valeur {v!r} absente des passages attendus")
    if problems:
        raise SystemExit("Questions invalides :\n" + "\n".join(problems))
    return rows


# ---------- exécution ----------
def run_pipeline(args, out: Path) -> None:
    env = dict(os.environ)
    env.update(
        COFFRE_EVAL_CORPUS=str(CORPUS),
        COFFRE_EVAL_QUESTIONS=str(QUESTIONS),
        COFFRE_EVAL_OUT=str(out),
        COFFRE_EVAL_PYTHON=env.get("COFFRE_EVAL_PYTHON", sys.executable),
    )
    for key, value in [("COFFRE_EVAL_WRITER", args.writer), ("COFFRE_EVAL_MODELS", args.models),
                       ("COFFRE_EVAL_IMPORT_MODELS", args.import_models), ("COFFRE_EVAL_ONLY", args.only),
                       ("COFFRE_EVAL_LIMIT", args.limit), ("COFFRE_EVAL_DEVICE", args.device),
                       ("COFFRE_EVAL_LOCALE", args.locale)]:
        if value:
            env[key] = str(Path(value).resolve()) if key.endswith("MODELS") else str(value)
    command = ["cargo", "test", "--release", "--manifest-path", str(ROOT / "src-tauri/Cargo.toml"),
               "eval_bench::eval_bench", "--", "--ignored", "--nocapture", "--exact"]
    print(" ".join(command), flush=True)
    subprocess.run(command, env=env, check=True, cwd=ROOT)


# ---------- notation ----------
def line_text(answer: dict) -> str:
    parts = [l.get("text", "") for l in answer.get("lines", [])]
    if answer.get("calc"):
        parts.append(json.dumps(answer["calc"], ensure_ascii=False))
    return " ".join(parts)


def cited_hits(answer: dict) -> list:
    hits = answer.get("hits", [])
    out = []
    for l in answer.get("lines", []):
        i = l.get("index")
        if l.get("verified") and isinstance(i, int) and 0 <= i < len(hits):
            out.append(hits[i])
    if answer.get("mode") == "calcul" and not out:
        out = [hits[i] for i in answer.get("read", []) if isinstance(i, int) and i < len(hits)]
    return out


def matches(hit: dict, sources: list) -> bool:
    return any(hit.get("file") == s["file"] and passage_in_hit(s["passage"], hit.get("text", "")) for s in sources)


def grade(q: dict, raw: dict) -> dict:
    row = dict(id=q["id"], kind=q["kind"], lang=q["lang"], domain=q["domain"], question=q["question"],
               expect="answer" if q["kind"] == "answer" or q.get("expect") == "answer" else "refuse",
               ms=raw.get("ms"))
    if "error" in raw:
        row.update(mode="erreur", verdict="erreur", error=raw["error"], affirmed=False)
        return row
    a = raw["answer"]
    hits = a.get("hits", [])
    text = line_text(a)
    affirmed = a.get("mode") in AFFIRMED and bool(text.strip())
    cited = cited_hits(a) if affirmed else []
    row.update(mode=a.get("mode"), affirmed=affirmed, answer=text, timing=a.get("timing", {}),
               written=(a.get("written") or {}).get("kind"), diagnostic=a.get("diagnostic") or a.get("fallback"),
               hits=[dict(file=h.get("file"), score=h.get("score")) for h in hits],
               cited=[dict(file=h.get("file"), text=h.get("text", "")[:200]) for h in cited])
    if row["expect"] == "answer":
        sources = q["sources"]
        rank = next((i + 1 for i, h in enumerate(hits) if matches(h, sources)), None)
        file_rank = next((i + 1 for i, h in enumerate(hits) if h.get("file") in {s["file"] for s in sources}), None)
        values_ok = all(has_value(v, text) for v in q["values"]) if affirmed else False
        forbidden = [v for v in q.get("forbidden", []) if affirmed and has_value(v, text)]
        strict = [matches(h, sources) for h in cited]
        support = [matches(h, sources) or (q["values"] and all(has_value(v, h.get("text", "")) for v in q["values"]))
                   for h in cited]
        row.update(rank=rank, file_rank=file_rank, values_ok=values_ok, forbidden_said=forbidden,
                   cites_expected=any(strict), cited_strict=sum(strict), cited_support=sum(support), cited_count=len(cited),
                   source_types=sorted({file_type(s["file"]) for s in sources}))
        if not affirmed:
            row["verdict"] = "refus à tort"
        elif forbidden:
            row["verdict"] = "piège tombé"
        elif not values_ok:
            row["verdict"] = "valeur manquante ou fausse"
        elif not any(support):
            row["verdict"] = "juste mais source non probante"
        else:
            row["verdict"] = "juste"
    else:
        row["verdict"] = "réponse inventée" if affirmed else "refus correct"
    return row


def pct(n, d):
    return None if not d else round(100 * n / d, 1)


def summarize(rows: list, setup: dict) -> dict:
    ans = [r for r in rows if r["expect"] == "answer"]
    ref = [r for r in rows if r["expect"] == "refuse"]
    aff = [r for r in ans if r.get("affirmed")]
    s = dict(questions=len(rows), with_answer=len(ans), without_answer=len(ref))
    for k in KS:
        s[f"recall@{k}"] = pct(sum(1 for r in ans if r.get("rank") and r["rank"] <= k), len(ans))
    s["file_recall@8"] = pct(sum(1 for r in ans if r.get("file_rank")), len(ans))
    s["mrr"] = round(sum(1 / r["rank"] for r in ans if r.get("rank")) / max(1, len(ans)), 3)
    s["answered_correct"] = pct(sum(1 for r in ans if r["verdict"] == "juste"), len(ans))
    s["answered_any"] = pct(len(aff), len(ans))
    s["wrong_refusal"] = pct(sum(1 for r in ans if not r.get("affirmed")), len(ans))
    s["value_wrong_when_answered"] = pct(sum(1 for r in aff if not r.get("values_ok")), len(aff))
    s["citation_precision_strict"] = pct(sum(r["cited_strict"] for r in aff), sum(r["cited_count"] for r in aff))
    s["citation_precision_support"] = pct(sum(r["cited_support"] for r in aff), sum(r["cited_count"] for r in aff))
    s["answers_citing_expected"] = pct(sum(1 for r in aff if r.get("cites_expected")), len(aff))
    s["correct_refusal"] = pct(sum(1 for r in ref if not r.get("affirmed")), len(ref))
    s["hallucinated_on_no_answer"] = pct(sum(1 for r in ref if r.get("affirmed")), len(ref))
    s["unverified_draft_on_no_answer"] = pct(sum(1 for r in ref if not r.get("affirmed") and r.get("written") in {"check", "near"}), len(ref))
    traps = [r for r in rows if r["kind"] == "trap"]
    s["traps_passed"] = pct(sum(1 for r in traps if r["verdict"] in {"juste", "refus correct"}), len(traps))
    s["traps_fallen"] = sum(1 for r in traps if r["verdict"] in {"piège tombé", "réponse inventée"})
    times = sorted(r["ms"] for r in rows if r.get("ms") is not None)
    if times:
        s["latency_ms"] = dict(median=round(statistics.median(times)), p95=times[int(0.95 * (len(times) - 1))],
                               max=times[-1], first=rows[0].get("ms"))
    stages = {}
    for key in ["retrievalMs", "rankMs", "writerMs", "verifyMs", "judgeMs"]:
        vals = sorted(r["timing"][key] for r in rows if key in (r.get("timing") or {}))
        if vals:
            stages[key] = dict(median=round(statistics.median(vals)), p95=vals[int(0.95 * (len(vals) - 1))], n=len(vals))
    s["stages_ms"] = stages
    s["verdicts"] = dict(Counter(r["verdict"] for r in rows))
    s["modes"] = dict(Counter(r.get("mode") for r in rows))
    groups = {}
    for field in ["domain", "lang", "kind"]:
        out = {}
        for key, part in sorted(group(rows, field).items()):
            out[key] = breakdown(part)
        groups[field] = out
    by_type = defaultdict(list)
    for r in ans:
        for t in r.get("source_types", []):
            by_type[t].append(r)
    groups["source_type"] = {k: breakdown(v) for k, v in sorted(by_type.items())}
    s["groups"] = groups
    s["setup"] = {k: setup.get(k) for k in ["packs", "writer", "files", "chunks", "errors", "importMs", "extractMs", "indexMs", "os"]}
    return s


def group(rows, field):
    out = defaultdict(list)
    for r in rows:
        out[r[field]].append(r)
    return out


def breakdown(part):
    ans = [r for r in part if r["expect"] == "answer"]
    ref = [r for r in part if r["expect"] == "refuse"]
    return dict(n=len(part), recall8=pct(sum(1 for r in ans if r.get("rank")), len(ans)),
                correct=pct(sum(1 for r in ans if r["verdict"] == "juste"), len(ans)),
                wrong_refusal=pct(sum(1 for r in ans if not r.get("affirmed")), len(ans)),
                correct_refusal=pct(sum(1 for r in ref if not r.get("affirmed")), len(ref)))


# ---------- rapport ----------
LABELS = [
    ("recall@1", "Rappel de la recherche @1 (bon passage en tête)", "%"),
    ("recall@3", "Rappel de la recherche @3", "%"),
    ("recall@8", "Rappel de la recherche @8 (extraits montrés)", "%"),
    ("file_recall@8", "Bon fichier parmi les 8 extraits", "%"),
    ("answered_correct", "Réponses justes et sourcées (questions avec réponse)", "%"),
    ("answered_any", "Questions avec réponse où Ka affirme quelque chose", "%"),
    ("wrong_refusal", "Refus à tort (réponse présente mais non donnée)", "%"),
    ("value_wrong_when_answered", "Valeur fausse ou absente quand Ka répond", "%"),
    ("citation_precision_strict", "Précision des citations (passage attendu)", "%"),
    ("citation_precision_support", "Précision des citations (passage attendu ou contenant la valeur)", "%"),
    ("correct_refusal", "Refus corrects (questions sans réponse)", "%"),
    ("hallucinated_on_no_answer", "Réponses inventées (questions sans réponse)", "%"),
    ("unverified_draft_on_no_answer", "Brouillon non vérifié proposé sur une question sans réponse", "%"),
    ("traps_passed", "Pièges déjoués", "%"),
]


def fmt(v):
    if v is None:
        return "–"
    return f"{v:.1f}".replace(".", ",") if isinstance(v, float) else str(v)


def report(label: str, s: dict, rows: list, base: dict | None) -> str:
    st = s["setup"]
    L = [f"# Banc d'évaluation Ka — {label}", ""]
    L.append(f"Dossier : {st['files']} fichiers, {st['chunks']} passages indexés, {len(st['errors'] or [])} erreurs d'extraction. "
             f"Modèles présents : {', '.join(st['packs'] or [])}. Rédacteur : `{st['writer']}`. Système : {st['os']}.")
    L.append(f"Questions : {s['questions']} ({s['with_answer']} avec réponse attendue, {s['without_answer']} où un refus est attendu).")
    L.append(f"Indexation : import {st['importMs']} ms, extraction {fmt(round(st['extractMs'] / 1000, 1))} s, "
             f"vecteurs et noms {fmt(round(st['indexMs'] / 1000, 1))} s.")
    L += ["", "## Mesures principales", ""]
    head = "| Mesure | Valeur |" + (" Base | Écart |" if base else "")
    L += [head, "|---|---:|" + ("---:|---:|" if base else "")]
    for key, text, unit in LABELS:
        v = s.get(key)
        line = f"| {text} | {fmt(v)} {unit if v is not None else ''} |"
        if base:
            b = base.get(key)
            d = None if v is None or b is None else round(v - b, 1)
            line += f" {fmt(b)} | {('+' if d and d > 0 else '') + fmt(d) if d is not None else '–'} |"
        L.append(line)
    L.append(f"| Rang réciproque moyen (MRR) | {fmt(s['mrr'])} |" + (f" {fmt(base.get('mrr'))} | |" if base else ""))
    lat = s.get("latency_ms", {})
    L += ["", "## Latence par question", ""]
    L.append(f"Médiane {fmt(round(lat.get('median', 0) / 1000, 2))} s, 95e centile {fmt(round(lat.get('p95', 0) / 1000, 2))} s, "
             f"maximum {fmt(round(lat.get('max', 0) / 1000, 2))} s. La première question ({fmt(round((lat.get('first') or 0) / 1000, 2))} s) "
             "inclut le démarrage des moteurs ; les suivantes réutilisent les processus chauds.")
    L += ["", "| Étape | Médiane | 95e centile | Questions |", "|---|---:|---:|---:|"]
    names = dict(retrievalMs="Recherche mots + sens", rankMs="Reclassement BGE", writerMs="Rédaction (LLM)",
                 verifyMs="Vérification NLI", judgeMs="Contrôle « répond à la question »")
    for key, v in s["stages_ms"].items():
        L.append(f"| {names.get(key, key)} | {v['median']} ms | {v['p95']} ms | {v['n']} |")
    L += ["", "## Verdicts", "", "| Verdict | Nombre |", "|---|---:|"]
    for k, v in sorted(s["verdicts"].items(), key=lambda x: -x[1]):
        L.append(f"| {k} | {v} |")
    titles = dict(domain="Par domaine", lang="Par langue de la question", kind="Par type de question",
                  source_type="Par type de source attendue")
    for field, title in titles.items():
        L += ["", f"## {title}", "", "| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |", "|---|---:|---:|---:|---:|---:|"]
        for key, b in s["groups"][field].items():
            L.append(f"| {key} | {b['n']} | {fmt(b['recall8'])} | {fmt(b['correct'])} | {fmt(b['wrong_refusal'])} | {fmt(b['correct_refusal'])} |")
    bad = [r for r in rows if r["verdict"] not in {"juste", "refus correct"}]
    L += ["", f"## Échecs ({len(bad)})", "", "| Id | Question | Verdict | Mode | Rang du bon passage | Réponse |", "|---|---|---|---|---:|---|"]
    for r in bad:
        answer = (r.get("answer") or r.get("diagnostic") or "").replace("|", "/").replace("\n", " ")[:140]
        L.append(f"| {r['id']} | {r['question']} | {r['verdict']} | {r.get('mode')} | {r.get('rank') or '–'} | {answer} |")
    L += ["", "## Définitions", "",
          "- **Rappel @k** : le passage attendu (bon fichier, au moins 60 % de ses mots) figure parmi les k premiers extraits renvoyés après reclassement.",
          "- **Réponse juste** : Ka affirme une réponse (mode `answer` ou `calcul`), elle contient chaque valeur attendue, aucune valeur interdite (piège), et au moins une citation vérifiée est probante.",
          "- **Précision des citations** : part des citations vérifiées qui pointent vers un passage attendu (stricte) ou vers un passage contenant la valeur attendue (probante).",
          "- **Refus** : modes `missing` et `extracts` (passages montrés sans réponse affirmée). Un brouillon « non vérifié » reste un refus, compté à part.",
          "- **Pièges** : valeur obsolète ou d'une autre personne, injection dans un courriel, question proche d'une information présente.",
          "", "Ce lot est un lot de contrôle : ne pas l'utiliser pour entraîner un modèle ni pour régler des seuils."]
    return "\n".join(L) + "\n"


def score(label: str, baseline: str | None) -> dict:
    folder = RESULTS / label
    raw = [json.loads(l) for l in (folder / "raw.jsonl").read_text(encoding="utf8").splitlines() if l.strip()]
    setup = next(r for r in raw if r["type"] == "setup")
    answers = {r["id"]: r for r in raw if r["type"] == "answer"}
    questions = [q for q in load_questions() if q["id"] in answers]
    rows = [grade(q, answers[q["id"]]) for q in questions]
    s = summarize(rows, setup)
    base = None
    if baseline:
        base_file = RESULTS / baseline / "summary.json"
        if not base_file.is_file():
            known = ", ".join(sorted(d.name for d in RESULTS.iterdir() if (d / "summary.json").is_file())) or "aucune"
            raise SystemExit(f"Base « {baseline} » introuvable ({base_file}). Séries disponibles : {known}.")
        base = json.loads(base_file.read_text(encoding="utf8"))
    (folder / "summary.json").write_text(json.dumps(s, ensure_ascii=False, indent=2), encoding="utf8")
    with (folder / "details.jsonl").open("w", encoding="utf8") as f:
        for r in rows:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")
    (folder / "report.md").write_text(report(label, s, rows, base), encoding="utf8")
    return s


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--label", default="essai")
    p.add_argument("--writer", help="profil de rédaction : gemma, writer (Qwen3.5 2B) ou writer_large")
    p.add_argument("--models", help="dossier des modèles installés (défaut : .build/models)")
    p.add_argument("--import-models", help="dossier « Modeles » à importer d'abord (empreintes vérifiées)")
    p.add_argument("--device", choices=["auto", "cpu"])
    p.add_argument("--locale", choices=["fr", "en"], help="langue de l'interface simulée : celle dans laquelle l'IA rédige (défaut : fr)")
    p.add_argument("--only", help="identifiants séparés par des virgules")
    p.add_argument("--limit", type=int)
    p.add_argument("--score-only", action="store_true")
    p.add_argument("--baseline", help="label d'un résultat précédent à comparer")
    p.add_argument("--check", action="store_true", help="vérifie les questions et s'arrête")
    args = p.parse_args()
    questions = load_questions()
    if args.check:
        print(f"{len(questions)} questions valides.", Counter(q["kind"] for q in questions))
        return 0
    folder = RESULTS / args.label
    folder.mkdir(parents=True, exist_ok=True)
    if args.baseline and not (RESULTS / args.baseline / "summary.json").is_file():
        raise SystemExit(f"Base « {args.baseline} » introuvable dans {RESULTS}. Lancer d'abord cette série ou récupérer son dossier.")
    if not args.score_only:
        run_pipeline(args, folder / "raw.jsonl")
    s = score(args.label, args.baseline)
    print(json.dumps({k: v for k, v in s.items() if k not in {"groups", "setup"}}, ensure_ascii=False, indent=2))
    print(f"Rapport : {(folder / 'report.md').relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
