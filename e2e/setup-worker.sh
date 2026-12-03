#!/usr/bin/env bash
# Prépare un worker Python léger pour les tests de bout en bout (Linux/macOS).
# Il lit les PDF à couche texte, les courriels et les tableaux ; pas d'OCR, pas de vocal, pas de modèle.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
venv="$root/.build/e2e-venv"
python="${PYTHON:-python3}"
if [ ! -x "$venv/bin/python" ]; then
  "$python" -m venv "$venv"
fi
"$venv/bin/python" -m pip install --quiet --disable-pip-version-check \
  pypdfium2==5.15.2 pillow==13.0.0 openpyxl==3.1.5
dest="$root/src-tauri/resources/ka-worker"
mkdir -p "$dest"
cat > "$dest/ka-worker" <<EOF
#!/bin/sh
exec "$venv/bin/python" "$root/tools/worker.py" "\$@"
EOF
chmod +x "$dest/ka-worker"
echo "Worker de test prêt : $dest/ka-worker"
