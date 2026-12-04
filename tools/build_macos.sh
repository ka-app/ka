#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
test "$(uname -sm)" = "Darwin arm64"
npm ci
uv venv --allow-existing --python 3.12 .build/venv
python_bin=.build/venv/bin/python
# Native wheels differ between Windows and Apple Silicon.
awk '/^(pyinstaller|onnxruntime|tokenizers|numpy|faster-whisper|pypdfium2|pillow|av|tesserocr|requests|transcribe-cpp|transcribe-cpp-native|openpyxl|et-xmlfile|rapidocr|opencv-python-headless|shapely|pyclipper|omegaconf|six|colorlog|espeakng-loader)==/' tools/requirements.txt > .build/macos-requirements.txt
uv pip install --python "$python_bin" -r .build/macos-requirements.txt
"$python_bin" tools/prepare_resources.py
"$python_bin" tools/notices.py
"$python_bin" -m PyInstaller --noconfirm --onedir --console --name ka-worker --distpath src-tauri/resources --workpath .build/freeze --specpath .build --collect-all tesserocr --collect-all pypdfium2_raw --collect-all ctranslate2 --collect-all onnxruntime --collect-all transcribe_cpp_native --copy-metadata transcribe-cpp-native --collect-data faster_whisper --collect-all rapidocr --collect-all espeakng_loader --collect-submodules openpyxl --copy-metadata faster_whisper tools/worker.py
if [[ "${COFFRE_COMMERCIAL:-}" == 1 ]]; then
  [[ -z "${COFFRE_TEST_LICENSE:-}" && -z "${COFFRE_LOCAL_UPDATE_CA:-}" ]] || { echo "Identité de test présente" >&2; exit 1; }
  : "${APPLE_SIGNING_IDENTITY:?Developer ID Application requis}"
  : "${TAURI_SIGNING_PRIVATE_KEY:?Clé de signature des mises à jour requise}"
  : "${COFFRE_UPDATE_PUBKEY:?Clé publique des mises à jour requise}"
  : "${COFFRE_UPDATE_URL:?URL du manifeste de distribution requise}"
  node -e 'require("node:fs").writeFileSync(".build/mac-distribution.json", JSON.stringify({bundle:{createUpdaterArtifacts:true},plugins:{updater:{pubkey:process.env.COFFRE_UPDATE_PUBKEY,endpoints:[process.env.COFFRE_UPDATE_URL]}}}))'
  npm run release -- --config .build/mac-distribution.json
  app="src-tauri/target/release/bundle/macos/Ka.app"
  lipo -verify_arch arm64 "$app/Contents/MacOS/ka"
  codesign --verify --deep --strict "$app"
  spctl --assess --type execute --verbose "$app"
  xcrun stapler validate "$app"
elif [[ -n "${COFFRE_EXTRA_CONFIG:-}" ]]; then
  # Bêta (CI) : signature ad hoc et canal de mise à jour facultatif, voir tools/beta_config.mjs.
  npm run release -- --config "$COFFRE_EXTRA_CONFIG"
else
  npm run release
fi

