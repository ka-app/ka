"""Prepare pinned offline runtimes and the model catalogue. Only run at build time."""

import hashlib
import json
import pathlib
import sys
import tarfile
import tempfile
import shutil
import zipfile
import io
import os
import requests

ROOT = pathlib.Path(__file__).resolve().parents[1]
RES = ROOT / "src-tauri/resources"
RES.mkdir(exist_ok=True)
CAT = ROOT / "src-tauri/model-catalogue.json"
specs = {
    "search": (
        "Recherche sémantique",
        "onnx-community/harrier-oss-v1-270m-ONNX",
        [
            "tokenizer.json",
            "onnx/model_quantized.onnx",
            "onnx/model_quantized.onnx_data",
        ],
    ),
    "rank": (
        "Classement des sources",
        "onnx-community/bge-reranker-v2-m3-ONNX",
        ["tokenizer.json", "onnx/model_quantized.onnx"],
    ),
    "verify": (
        "Vérification des phrases",
        "MoritzLaurer/mDeBERTa-v3-base-mnli-xnli",
        ["tokenizer.json", "config.json", "onnx/model_quantized.onnx"],
    ),
    "gemma": ("Réponse locale · Gemma 4 E2B", "unsloth/gemma-4-E2B-it-GGUF", ["gemma-4-E2B-it-Q4_K_M.gguf"]),
    "writer_large": ("Réponse locale · Qwen3.5 4B (16 Go+)", "unsloth/Qwen3.5-4B-GGUF", ["Qwen3.5-4B-Q4_K_M.gguf"]),
    "writer": (
        "Réponse locale · Qwen3.5 2B",
        "unsloth/Qwen3.5-2B-GGUF",
        ["Qwen3.5-2B-Q4_K_M.gguf"],
    ),
    "parakeet": ("Transcription · Parakeet Ultra", "handy-computer/parakeet-ultra-gguf", ["parakeet-ultra-Q8_0.gguf"]),
    "entities": (
        "Personnes, lieux et organisations",
        "Xenova/bert-base-multilingual-cased-ner-hrl",
        ["config.json", "tokenizer.json", "onnx/model_quantized.onnx"],
    ),
}


def get(url):
    # En CI, l'API GitHub anonyme est vite limitée : le jeton du workflow est utilisé s'il existe.
    token = os.environ.get("GITHUB_TOKEN")
    headers = {"Authorization": f"Bearer {token}"} if token and url.startswith("https://api.github.com/") else {}
    r = requests.get(url, timeout=180, headers=headers)
    r.raise_for_status()
    return r


def catalogue():
    out = {}
    for key, (title, repo, names) in specs.items():
        data = get(f"https://huggingface.co/api/models/{repo}?blobs=true").json()
        files = []
        for name in names:
            entry = next(x for x in data["siblings"] if x["rfilename"] == name)
            url = f"https://huggingface.co/{repo}/resolve/{data['sha']}/{name}"
            sha = (
                entry.get("lfs", {}).get("sha256")
                or hashlib.sha256(get(url).content).hexdigest()
            )
            files.append(dict(name=name, url=url, size=entry["size"], sha256=sha))
        out[key] = dict(
            title=title,
            repo=repo,
            revision=data["sha"],
            license=data.get("cardData", {}).get("license", "voir fiche"),
            files=files,
        )
    CAT.write_text(json.dumps(out, ensure_ascii=False, indent=2), encoding="utf8")


def runtime():
    target = RES / "llama"
    target.mkdir(exist_ok=True)
    release = get(
        "https://api.github.com/repos/ggml-org/llama.cpp/releases/tags/b12359"
    ).json()
    mac = sys.platform == "darwin"
    filename = (
        "llama-b12359-bin-macos-arm64.tar.gz"
        if mac
        else "llama-b12359-bin-win-cpu-x64.zip"
    )
    asset = next(a for a in release["assets"] if a["name"] == filename)
    data = get(asset["browser_download_url"]).content
    if "sha256:" + hashlib.sha256(data).hexdigest() != asset["digest"]:
        raise ValueError("Empreinte llama.cpp incorrecte")
    if mac:
        with (
            tempfile.TemporaryDirectory() as tmp,
            tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive,
        ):
            archive.extractall(tmp, filter="data")
            for path in pathlib.Path(tmp).rglob("*"):
                if path.is_file() and (
                    ".dylib" in path.name or path.name == "llama-server"
                ):
                    shutil.copy2(path, target / path.name)
    else:
        with zipfile.ZipFile(io.BytesIO(data)) as z:
            for name in z.namelist():
                leaf = pathlib.Path(name).name
                if leaf.lower().endswith(".dll") or leaf.lower() in (
                    "llama-server.exe",
                    "license",
                    "license.txt",
                ):
                    (target / leaf).write_bytes(z.read(name))
    tess = RES / "tessdata"
    tess.mkdir(exist_ok=True)
    rev = "87416418657359cb625c412a48b6e1d6d41c29bd"
    for name in ["fra.traineddata", "eng.traineddata", "LICENSE"]:
        (tess / name).write_bytes(
            get(
                f"https://raw.githubusercontent.com/tesseract-ocr/tessdata_fast/{rev}/{name}"
            ).content
        )


def gpu_runtime():
    """Moteur NVIDIA facultatif (environ 1,4 Go) : l'app utilise le processeur s'il est absent."""
    target = RES / "llama-gpu"
    target.mkdir(exist_ok=True)
    release = get("https://api.github.com/repos/ggml-org/llama.cpp/releases/tags/b12816").json()
    for filename in ["llama-b12816-bin-win-cuda-12.4-x64.zip", "cudart-llama-bin-win-cuda-12.4-x64.zip"]:
        asset = next(a for a in release["assets"] if a["name"] == filename)
        data = get(asset["browser_download_url"]).content
        if "sha256:" + hashlib.sha256(data).hexdigest() != asset["digest"]:
            raise ValueError(f"Empreinte incorrecte : {filename}")
        with zipfile.ZipFile(io.BytesIO(data)) as z:
            for name in z.namelist():
                leaf = pathlib.Path(name).name
                if leaf.lower().endswith(".dll") or leaf.lower() == "llama-server.exe" or leaf.upper().startswith("LICENSE"):
                    (target / leaf).write_bytes(z.read(name))


def vulkan_runtime():
    """Moteur Vulkan pour Windows (cartes AMD, Intel Arc et NVIDIA sans CUDA), choisi par le profil de la machine."""
    target = RES / "llama-vulkan"
    target.mkdir(exist_ok=True)
    tag = "b12816"
    release = get(f"https://api.github.com/repos/ggml-org/llama.cpp/releases/tags/{tag}").json()
    names = [a["name"] for a in release["assets"]]
    asset = next((a for a in release["assets"] if a["name"] == f"llama-{tag}-bin-win-vulkan-x64.zip"), None)
    if asset is None:
        raise ValueError("Archive Vulkan introuvable parmi : " + ", ".join(names))
    data = get(asset["browser_download_url"]).content
    if "sha256:" + hashlib.sha256(data).hexdigest() != asset["digest"]:
        raise ValueError("Empreinte llama.cpp Vulkan incorrecte")
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        for name in z.namelist():
            leaf = pathlib.Path(name).name
            if leaf.lower().endswith(".dll") or leaf.lower() == "llama-server.exe" or leaf.upper().startswith("LICENSE"):
                (target / leaf).write_bytes(z.read(name))


if __name__ == "__main__":
    if "--gpu" in sys.argv:
        gpu_runtime()
    if "--vulkan" in sys.argv:
        vulkan_runtime()
    if not CAT.exists() or "--refresh-catalogue" in sys.argv:
        catalogue()
    runtime()
