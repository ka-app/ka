#!/usr/bin/env bash
# Prépare une machine Linux (Ubuntu 24.04) pour lancer le banc d'évaluation sans l'installeur Windows.
# Sous Windows, les ressources du build habituel (tools/build_worker.ps1, prepare_resources.py) suffisent.
#
#   bash eval/setup_linux.sh /chemin/vers/Modeles     # dossier contenant search/, rank/, verify/, writer/...
#
# Les modèles viennent de la release privée v0.1.1 (assets Modele-*.zip) ou d'un dossier « Modeles » existant.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
RES="$ROOT/src-tauri/resources"
MODELS_SRC="${1:-}"

sudo apt-get install -y -qq libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev \
  libssl-dev libsoup-3.0-dev pkg-config build-essential perl tesseract-ocr tesseract-ocr-fra tesseract-ocr-eng \
  libtesseract-dev libleptonica-dev fonts-dejavu-core

# Worker Python (mêmes paquets que tools/requirements.txt pour le texte, les PDF, l'OCR et les modèles ONNX).
uv venv -q "$ROOT/.build/eval-venv" -p 3.13
VIRTUAL_ENV="$ROOT/.build/eval-venv" uv pip install -q numpy onnxruntime==1.32.0 tokenizers==0.23.3 \
  pypdfium2==5.15.2 pillow tesserocr==2.13.0 openpyxl==3.1.5 fpdf2

mkdir -p "$RES/ka-worker"
cat > "$RES/ka-worker/ka-worker" <<'EOF'
#!/bin/sh
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
exec "${COFFRE_EVAL_PYTHON:-$ROOT/.build/eval-venv/bin/python}" "$ROOT/tools/worker.py" "$@"
EOF
chmod +x "$RES/ka-worker/ka-worker"
ln -sfn /usr/share/tesseract-ocr/5/tessdata "$RES/tessdata"

# llama.cpp, même révision que tools/prepare_resources.py (b12359).
if [ ! -x "$RES/llama/llama-server" ]; then
  tmp="$(mktemp -d)"
  curl -sSL -o "$tmp/llama.tar.gz" https://github.com/ggml-org/llama.cpp/releases/download/b12359/llama-b12359-bin-ubuntu-x64.tar.gz
  tar xzf "$tmp/llama.tar.gz" -C "$tmp"
  rm -rf "$RES/llama" && mv "$tmp/llama-b12359" "$RES/llama"
fi

# Tauri exige un dossier dist pour compiler, même pour les tests.
[ -f "$ROOT/dist/index.html" ] || { mkdir -p "$ROOT/dist"; echo '<!doctype html><title>Ka</title>' > "$ROOT/dist/index.html"; }

cargo test --release --manifest-path "$ROOT/src-tauri/Cargo.toml" --no-run
if [ -n "$MODELS_SRC" ]; then
  echo "Ensuite : python3 eval/run_eval.py --label base --writer writer --import-models '$MODELS_SRC'"
fi
