$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
uv venv --allow-existing --python 3.12 .build/venv
uv pip install --no-deps --python .build/venv/Scripts/python.exe -r tools/requirements.txt # liste complète : évite le second paquet OpenCV réclamé par rapidocr
& .build/venv/Scripts/python.exe -m PyInstaller --noconfirm --clean --onedir --console --name ka-worker --distpath src-tauri/resources --workpath .build/freeze --specpath .build --collect-all tesserocr --collect-all pypdfium2_raw --collect-all ctranslate2 --collect-all onnxruntime --collect-all transcribe_cpp_native --copy-metadata transcribe-cpp-native --collect-data faster_whisper --collect-all rapidocr --collect-all espeakng_loader --collect-submodules openpyxl --copy-metadata faster_whisper --exclude-module torch --exclude-module matplotlib tools/worker.py
if ($LASTEXITCODE -ne 0) { throw 'Échec de construction du moteur local' }

