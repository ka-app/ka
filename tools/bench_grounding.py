"""French public-data calibration. Run from the repository root with torch, transformers and pyarrow."""

import json
import random
import re
import subprocess
import sys
import time
from pathlib import Path

import pyarrow.parquet as pq
import requests
import torch
from transformers import PreTrainedTokenizerFast

ROOT = Path(__file__).resolve().parents[1]
CACHE = ROOT / ".build/bench-fr"
CACHE.mkdir(exist_ok=True, parents=True)
WORKER = ROOT / "src-tauri/resources/ka-worker/ka-worker.exe"
COMMON = dict(
    resources=str(ROOT / "src-tauri/resources"), models=str(ROOT / ".build/models")
)
SEED = 4107


def fetch(name, url):
    path = CACHE / name
    if not path.exists():
        response = requests.get(url, timeout=180)
        response.raise_for_status()
        path.parent.mkdir(exist_ok=True, parents=True)
        path.write_bytes(response.content)
    return path


def stats(rows, threshold):
    tp = sum(y and score >= threshold for y, score in rows)
    fp = sum(not y and score >= threshold for y, score in rows)
    fn = sum(y and score < threshold for y, score in rows)
    return dict(
        n=len(rows),
        tp=tp,
        fp=fp,
        fn=fn,
        tn=len(rows) - tp - fp - fn,
        f1=round(2 * tp / max(1, 2 * tp + fp + fn), 4),
    )


def calibrate(dev, test, baseline):
    # Prefer fewer unsupported answers: weight a false acceptance twice.
    threshold = min(
        [i / 100 for i in range(1, 100)],
        key=lambda t: (
            sum((2 if not y else 1) for y, s in dev if (s >= t) != y),
            abs(t - baseline),
        ),
    )
    return dict(
        threshold=threshold,
        calibration=stats(dev, threshold),
        held_out=stats(test, threshold),
        baseline=stats(test, baseline),
    )


def main():
    rng = random.Random(SEED)
    dataset = "https://huggingface.co/datasets/AgentPublic/piaf/resolve/bda8c063bc7297180796cd835d1974c0bc71c521"
    piaf = pq.read_table(
        fetch("piaf.parquet", dataset + "/plain_text/train-00000-of-00001.parquet")
    ).to_pylist()
    proc = subprocess.Popen(
        [WORKER, "--serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE
    )

    def infer(**kw):
        proc.stdin.write(json.dumps(dict(COMMON, **kw)).encode() + b"\n")
        proc.stdin.flush()
        result = json.loads(proc.stdout.readline())
        if "error" in result:
            raise ValueError(result["error"])
        return result["value"]

    try:
        titles = sorted(set(row["title"] for row in piaf))
        rng.shuffle(titles)
        parts = [set(titles[::2]), set(titles[1::2])]
        ranks = []
        nli = []
        pairs = []
        for split, title_set in zip(["validation", "test"], parts):
            group = [
                p for p in piaf if p["title"] in title_set and p["answers"]["text"]
            ]
            rows = []
            seen = set()
            rng.shuffle(group)
            for p in group:
                if p["context"] in seen:
                    continue
                seen.add(p["context"])
                terms = set(re.findall(r"\w{4,}", p["question"].lower()))
                candidates = [
                    x
                    for x in group
                    if x["context"] != p["context"]
                    and not any(
                        a.lower() in x["context"].lower()
                        for a in p["answers"]["text"]
                        if a
                    )
                ]
                if not candidates:
                    continue
                neg = max(
                    candidates,
                    key=lambda x: (
                        len(
                            terms.intersection(
                                re.findall(r"\w{4,}", x["context"].lower())
                            )
                        ),
                        x["title"] == p["title"],
                    ),
                )
                scores = infer(
                    op="rank",
                    question=p["question"],
                    texts=[p["context"], neg["context"]],
                )
                rows.extend(zip([True, False], scores))
                if len(rows) >= 160:
                    break
            ranks.append(rows)
            base = "https://huggingface.co/datasets/facebook/xnli/resolve/b8dd5d7af51114dbda02c0e3f6133f332186418e"
            data = pq.read_table(
                fetch(
                    f"xnli-{split}.parquet",
                    base + f"/fr/{split}-00000-of-00001.parquet",
                )
            ).to_pylist()
            samples = []
            for label in range(3):
                samples += rng.sample([x for x in data if x["label"] == label], 60)
            scores = infer(
                op="verify", texts=[[x["premise"], x["hypothesis"]] for x in samples]
            )
            nli.append(list(zip([s["label"] == 0 for s in samples], scores)))
            pairs.append(samples)
        report = dict(rank=calibrate(*ranks, 0.5), mdeberta=calibrate(*nli, 0.8))
        (CACHE / "scores.json").write_text(json.dumps(report, indent=2))
    finally:
        proc.stdin.close()
        proc.wait()
    repo = "https://huggingface.co/KRLabsOrg/lettucedect-210m-eurobert-fr-v1/resolve/1da5d06989c753f418cd048bb8ed501a0834c72b"
    for file in [
        "config.json",
        "tokenizer.json",
        "configuration_eurobert.py",
        "tokenizer_config.json",
        "special_tokens_map.json",
        "model.safetensors",
    ]:
        fetch("lettuce/" + file, repo + "/" + file)
    fetch(
        "lettuce/modeling_eurobert.py",
        "https://huggingface.co/EuroBERT/EuroBERT-210m/resolve/39b51e15dd1f1a06f58b5cbf6a8a188cec60bd0e/modeling_eurobert.py",
    )
    sys.path.insert(0, str(CACHE))
    from lettuce.modeling_eurobert import EuroBertForTokenClassification

    torch.set_num_threads(4)
    model = EuroBertForTokenClassification.from_pretrained(
        CACHE / "lettuce", attn_implementation="eager"
    ).eval()
    tok = PreTrainedTokenizerFast.from_pretrained(CACHE / "lettuce")
    outputs = []
    with torch.inference_mode():
        for samples in pairs:
            rows = []
            for s in samples:
                prompt = f"Réponds brièvement à la question suivante :\nQue dit le passage ?\nNote que ta réponse doit être basée uniquement sur le passage suivant :\n{s['premise']}\nSortie :"
                batch = tok(prompt, s["hypothesis"], return_tensors="pt")
                mask = [i for i, x in enumerate(batch.sequence_ids()) if x == 1]
                logits = model(
                    input_ids=batch.input_ids, attention_mask=batch.attention_mask
                ).logits[0, mask]
                rows.append((s["label"] == 0, float(logits.softmax(-1)[:, 0].min())))
            outputs.append(rows)
    report["lettuce_fr"] = calibrate(*outputs, 0.5)
    print(json.dumps(report, indent=2))
    (CACHE / "scores.json").write_text(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
