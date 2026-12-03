"""Collect redistribution notices in the application resources."""

from pathlib import Path
import json
import shutil
import requests

root = Path(__file__).resolve().parents[1]
dest = root / "src-tauri/resources/licences"
dest.mkdir(exist_ok=True, parents=True)
catalog = json.loads(
    (root / "src-tauri/model-catalogue.json").read_text(encoding="utf8")
)
repos = {
    "search": "microsoft/harrier-oss-v1-270m",
    "rank": "BAAI/bge-reranker-v2-m3",
    "verify": "MoritzLaurer/mDeBERTa-v3-base-mnli-xnli",
    "entities": "Davlan/bert-base-multilingual-cased-ner-hrl",
    "parakeet": "moondream/parakeet-ultra",
    "gemma": "google/gemma-4-E2B-it",
    "writer_large": "Qwen/Qwen3.5-4B",
    "writer": "Qwen/Qwen3.5-2B",
}
lines = []
for key, v in catalog.items():
    lines.extend(
        [
            v["title"],
            "Poids : https://huggingface.co/" + v["repo"] + "/tree/" + v["revision"],
            "Modèle original : https://huggingface.co/" + repos[key],
            "Licence : "
            + {"rank": "Apache-2.0", "entities": "AFL-3.0"}.get(key, v["license"]),
            "",
        ]
    )
(dest / "MODELES.txt").write_text("\n".join(lines), encoding="utf8")
sources = {
    "CC-BY-4.0.txt": "https://creativecommons.org/licenses/by/4.0/legalcode.txt",
    "SQLCipher.txt": "https://raw.githubusercontent.com/sqlcipher/sqlcipher/v4.20.0/LICENSE.md",
    "llama.cpp.txt": "https://raw.githubusercontent.com/ggml-org/llama.cpp/b12359/LICENSE",
    "Apache-2.0.txt": "https://www.apache.org/licenses/LICENSE-2.0.txt",
    "AFL-3.0.txt": "https://raw.githubusercontent.com/spdx/license-list-data/main/text/AFL-3.0.txt",
    "Whisper.txt": "https://raw.githubusercontent.com/openai/whisper/main/LICENSE",
}
for name, url in sources.items():
    data = requests.get(url, timeout=40)
    data.raise_for_status()
    (dest / name).write_bytes(data.content)
shutil.copyfile(
    root / "node_modules/@fontsource-variable/inter/LICENSE", dest / "Inter.txt"
)
shutil.copyfile(dest / "Apache-2.0.txt", root / "ka-export/LICENSE")

for package in ("reka-ui", "@lucide/vue", "d3-force", "d3-quadtree", "d3-timer", "d3-dispatch"):
    name = package.replace("@", "").replace("/", "-") + ".txt"
    shutil.copyfile(root / "node_modules" / package / "LICENSE", dest / name)
