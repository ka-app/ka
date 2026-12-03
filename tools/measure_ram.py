"""Mesure la mémoire des moteurs locaux livrés (worker ONNX et llama-server) et, si fourni, de l'app au repos.

Utilisé par la CI de bêta sur Windows x64 et macOS Apple Silicon. Les modèles sont téléchargés
depuis les URL épinglées du catalogue et vérifiés par SHA-256 avant toute mesure.

    python tools/measure_ram.py --resources src-tauri/resources --models .build/models \
        --writers writer,gemma --out .build/ram.json [--app chemin/vers/coffre]
"""

import argparse
import hashlib
import json
import os
import pathlib
import platform
import socket
import subprocess
import sys
import threading
import time
import urllib.request

import psutil

ROOT = pathlib.Path(__file__).resolve().parents[1]
CATALOGUE = json.loads((ROOT / "src-tauri/model-catalogue.json").read_text(encoding="utf8"))
MIB = 1024 * 1024
EXE = ".exe" if os.name == "nt" else ""


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def install(models, key):
    pack = CATALOGUE[key]
    folder = models / key
    marker = folder / ".installed"
    if marker.exists() and marker.read_text() == pack["revision"]:
        return
    for f in pack["files"]:
        dest = folder / f["name"]
        dest.parent.mkdir(parents=True, exist_ok=True)
        if not (dest.exists() and dest.stat().st_size == f["size"] and sha256(dest) == f["sha256"]):
            print(f"téléchargement {key}/{f['name']} ({f['size'] // MIB} Mio)", flush=True)
            urllib.request.urlretrieve(f["url"], dest)
            if sha256(dest) != f["sha256"]:
                raise SystemExit(f"Empreinte incorrecte : {key}/{f['name']}")
    marker.write_text(pack["revision"])


class Peak:
    """Échantillonne toutes les 100 ms la mémoire d'un arbre de processus et la mémoire utilisée du système."""

    def __init__(self, pid):
        self.proc = psutil.Process(pid)
        self.rss = 0
        self.system = 0
        self.base = psutil.virtual_memory().used
        self.stop = threading.Event()
        self.thread = threading.Thread(target=self.run, daemon=True)
        self.thread.start()

    def tree_rss(self):
        total = 0
        try:
            for p in [self.proc, *self.proc.children(recursive=True)]:
                try:
                    total += p.memory_info().rss
                except psutil.Error:
                    pass
        except psutil.Error:
            pass
        return total

    def run(self):
        while not self.stop.is_set():
            self.rss = max(self.rss, self.tree_rss())
            self.system = max(self.system, psutil.virtual_memory().used - self.base)
            time.sleep(0.1)

    def done(self):
        self.stop.set()
        self.thread.join()
        return {"peakRssMib": round(self.rss / MIB), "systemDeltaMib": round(max(self.system, 0) / MIB)}


def measure_worker(resources, models):
    exe = resources / "ka-worker" / f"ka-worker{EXE}"
    proc = subprocess.Popen([str(exe), "--serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    peak = Peak(proc.pid)
    passages = [
        "Le contrat de maintenance prévoit une intervention sous 48 heures ouvrées.",
        "Marie Dupont dirige l'agence de Lyon depuis 2021 pour la société Atlas.",
        "La livraison du matériel est prévue le 12 mars à Bordeaux.",
    ] * 4
    requests = [
        {"op": "search", "query": True, "texts": ["Quel est le délai d'intervention ?"]},
        {"op": "search", "texts": passages},
        {"op": "rank", "question": "Quel est le délai d'intervention ?", "texts": passages},
        {"op": "verify", "texts": [[p, "L'intervention a lieu sous 48 heures."] for p in passages]},
        {"op": "entities", "texts": passages},
    ]
    timings = {}
    for req in requests:
        req.update(resources=str(resources), models=str(models))
        start = time.perf_counter()
        proc.stdin.write(json.dumps(req).encode() + b"\n")
        proc.stdin.flush()
        reply = json.loads(proc.stdout.readline())
        if "error" in reply:
            raise SystemExit(f"Worker {req['op']} : {reply['error']}")
        timings[req["op"]] = round(time.perf_counter() - start, 2)
    result = peak.done()
    proc.kill()
    result["seconds"] = timings
    return result


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def post(url, body, timeout=600):
    req = urllib.request.Request(url, json.dumps(body).encode(), {"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return json.loads(r.read())


def measure_llama(resources, models, key, runtime="llama", extra=()):
    port = free_port()
    model = models / key / CATALOGUE[key]["files"][0]["name"]
    bin_dir = resources / runtime
    args = [str(bin_dir / f"llama-server{EXE}"), *extra, "--host", "127.0.0.1", "--port", str(port),
            "--ctx-size", "8192", "--parallel", "1", "--reasoning", "off", "--no-webui", "--offline", "-m", str(model)]
    start = time.perf_counter()
    log = open(ROOT / ".build" / f"llama-{key}.log", "wb")
    proc = subprocess.Popen(args, cwd=bin_dir, stdout=log, stderr=subprocess.STDOUT)
    peak = Peak(proc.pid)
    base = f"http://127.0.0.1:{port}"
    try:
        while True:
            if proc.poll() is not None:
                log.flush()
                tail = (ROOT / ".build" / f"llama-{key}.log").read_text(errors="replace")[-3000:]
                raise RuntimeError(f"llama-server {key} s'est arrêté (code {proc.returncode}) :\n{tail}")
            try:
                with urllib.request.urlopen(base + "/health", timeout=2) as r:
                    if r.status == 200:
                        break
            except OSError:
                pass
            if time.perf_counter() - start > 300:
                raise RuntimeError("llama-server ne répond pas")
            time.sleep(0.5)
        loaded = round(time.perf_counter() - start, 1)
        # Environ 3 000 jetons d'extraits : proche d'une vraie question avec ses sources.
        context = " ".join(f"[{i}] Le contrat {i} prévoit une intervention sous {i % 7 + 1} jours ouvrés à Lyon." for i in range(220))
        t = time.perf_counter()
        reply = post(base + "/v1/chat/completions", {
            "model": "local", "temperature": 0, "max_tokens": 64,
            "messages": [{"role": "system", "content": "Réponds en français en citant les extraits."},
                         {"role": "user", "content": context + "\nQuestion : quel délai prévoit le contrat 12 ?"}],
        })
        timings = reply.get("timings", {})
        return {**peak.done(), "loadSeconds": loaded, "answerSeconds": round(time.perf_counter() - t, 1),
                "promptTokens": reply.get("usage", {}).get("prompt_tokens"),
                "promptPerSecond": round(timings.get("prompt_per_second", 0), 1),
                "tokensPerSecond": round(timings.get("predicted_per_second", 0), 1),
                "modelMib": round(model.stat().st_size / MIB)}
    finally:
        proc.kill()
        proc.wait()
        log.close()


def measure_app(app, seconds=25):
    env = dict(os.environ, COFFRE_DATA_DIR=str(ROOT / ".build/ram-profile"))
    proc = subprocess.Popen([app], env=env)
    peak = Peak(proc.pid)
    time.sleep(seconds)
    # Au repos : mémoire de l'arbre (WebView2 compris sur Windows) après le démarrage.
    idle = peak.tree_rss()
    result = peak.done()
    result["idleRssMib"] = round(idle / MIB)
    for p in [proc, *psutil.Process(proc.pid).children(recursive=True)]:
        try:
            p.kill()
        except psutil.Error:
            pass
    return result


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--resources", type=pathlib.Path, required=True)
    ap.add_argument("--models", type=pathlib.Path, required=True)
    ap.add_argument("--writers", default="writer,gemma")
    ap.add_argument("--app")
    ap.add_argument("--out", type=pathlib.Path, required=True)
    a = ap.parse_args()
    # llama-server démarre dans son propre dossier : les chemins doivent être absolus.
    a.resources, a.models = a.resources.resolve(), a.models.resolve()
    a.models.mkdir(parents=True, exist_ok=True)
    writers = [w for w in a.writers.split(",") if w]
    for key in ["search", "rank", "verify", "entities", *writers]:
        install(a.models, key)
    vm = psutil.virtual_memory()
    report = {
        "machine": {"os": platform.platform(), "machine": platform.machine(), "cpus": os.cpu_count(),
                    "ramMib": round(vm.total / MIB)},
        "worker": measure_worker(a.resources, a.models),
        "llama": {},
    }
    runs = [(key, ()) for key in writers]
    if sys.platform == "darwin":
        runs += [(key + " (processeur)", ("--n-gpu-layers", "0")) for key in writers]
    errors = {}
    for name, extra in runs:
        try:
            report["llama"][name] = measure_llama(a.resources, a.models, name.split(" ")[0], extra=extra)
        except Exception as e:  # une mesure ratée ne doit pas effacer les autres
            print(e, flush=True)
            errors[name] = str(e)[-1500:]
    if a.app:
        try:
            report["app"] = measure_app(a.app)
        except Exception as e:
            errors["app"] = str(e)
    if errors:
        report["errors"] = errors
    a.out.parent.mkdir(parents=True, exist_ok=True)
    a.out.write_text(json.dumps(report, indent=2, ensure_ascii=False), encoding="utf8")
    print(json.dumps(report, indent=2, ensure_ascii=False))
    if errors:
        sys.exit(1)


if __name__ == "__main__":
    main()
