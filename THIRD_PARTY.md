# Third-party components

Ka's own code is AGPL-3.0-or-later (`ka-export/` is Apache-2.0). It builds on the work below. The full licence texts are bundled with the app by `tools/notices.py` (in the app's `resources/licences` folder).

## Bundled with the installers

| Component | Use | Licence |
| --- | --- | --- |
| llama.cpp (`llama-server`) | Runs the writing model | MIT |
| SQLCipher | Encrypted database | BSD-3-Clause |
| PDFium (via pypdfium2) | PDF text and rendering | Apache-2.0 / BSD-3-Clause |
| Tesseract and `tessdata_fast` (fra, eng) | OCR | Apache-2.0 |
| RapidOCR, ONNX Runtime, OpenCV | OCR, model inference | Apache-2.0, MIT, Apache-2.0 |
| transcribe-cpp, faster-whisper, CTranslate2 | Speech recognition runtime | MIT |
| Silero VAD (via faster-whisper) | Voice activity detection | MIT |
| Tauri, Vue, Reka UI, Lucide, d3-force | App shell and interface | MIT / Apache-2.0 / ISC |
| Inter | Interface font | OFL-1.1 |
| Rust crates (about 600) | Core | MIT, Apache-2.0, BSD, ISC, Zlib, MPL-2.0, Unicode-3.0, CDLA-Permissive-2.0 |
| CUDA runtime (optional GPU build only) | GPU inference | NVIDIA CUDA EULA (redistributable) |

All of these licences allow distribution in an AGPL-3.0 program. MPL-2.0 files stay under MPL-2.0.

## Downloaded at first launch (not in this repository or the installers)

The models are fetched from Hugging Face at pinned revisions listed in [`src-tauri/model-catalogue.json`](src-tauri/model-catalogue.json). They are separate works with their own licences, which you accept when you download them.

| Model | Use | Licence |
| --- | --- | --- |
| Harrier OSS v1 270M (Microsoft, ONNX) | Semantic search | MIT |
| BGE-reranker-v2-m3 (ONNX) | Ranking sources | Apache-2.0 |
| mDeBERTa-v3-base MNLI/XNLI | Checking each sentence | MIT |
| Qwen3.5-2B / 4B (GGUF) | Writing answers | Apache-2.0 |
| Gemma 4 E2B (GGUF, optional) | Writing answers | Apache-2.0 |
| bert-base-multilingual-cased-ner-hrl | Names of people, places, organisations | AFL-3.0 |
| Parakeet Ultra (GGUF) | Speech recognition | CC-BY-4.0 |

CC-BY-4.0 requires attribution: speech recognition in Ka uses Parakeet Ultra ([moondream/parakeet-ultra](https://huggingface.co/moondream/parakeet-ultra)), converted to GGUF by handy-computer, under CC-BY-4.0. The original model for each entry is listed in `tools/notices.py`.
