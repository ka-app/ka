# Ka

**A second brain that lives on your computer.** Drop in notes, voice memos, PDFs, photos and emails. Ask a question. Every sentence of the answer points to the file it came from, and when nothing in your files supports an answer, Ka says so instead of guessing.

Ka runs entirely on your machine: its own small language model, its own speech recognition, its own search index. No cloud AI, no account, no telemetry. Unplug the router and it works the same.

[Website](https://ka-app.github.io) · [Download](https://ka-app.github.io/download.html) · [How it works](docs/Architecture.md) · [Vault format](ka-export/FORMAT.md)

> **Status: beta.** Ka works, but expect rough edges. The interface is available in English and French. Installers are published for Windows x64 and macOS (Apple Silicon). Linux is not packaged yet: the Rust core builds and its tests run on Linux in CI, and help with a Linux package is welcome.

## Why open source

Ka asks you to trust it with your notes, your health papers, your bank statements. You shouldn't have to take that on faith. The code that reads your files, the code that encrypts them and the code that decides when to refuse an answer are all here, under the AGPL.

## What it does

- **Answers with sources, or not at all.** A local model drafts the answer; a second model checks every sentence against the cited passages. Sentences that can't be verified are dropped. If nothing is left, you get "no source for this".
- **Takes anything.** Plain text, Markdown, PDF (with OCR for scans), photos, `.docx`, `.odt`, `.xlsx`, `.eml` and `.mbox` with attachments, and voice memos transcribed on-device in 25 European languages.
- **Files itself.** People, places, organisations, dates and amounts are extracted and linked into a graph. Each entity gets a page with sourced facts and a timeline. You never make a folder or a tag.
- **Stays yours.** The vault is a SQLCipher database (Argon2id + XChaCha20-Poly1305 for files) with a recovery phrase. Export everything to plain Markdown and JSON at any time; the format is documented and has a standalone exporter (`ka-export/`, Apache-2.0) that works without Ka.
- **Shows its network log.** Ka connects to the internet once, to download its models from Hugging Face at pinned revisions with SHA-256 checks. Every connection is listed in Settings → Network. You can also install models from a folder and never connect at all.

## How it works

| Step | Implementation |
| --- | --- |
| Search | SQLite FTS5 with French stemming, Harrier 270M embeddings in sqlite-vec (int8), reciprocal rank fusion |
| Ranking | BGE-reranker-v2-m3 |
| Writing | Qwen3.5-2B (Q4_K_M) in a local `llama-server` (llama.cpp); 4B profile for 16 GB machines |
| Checking | mDeBERTa-v3 MNLI/XNLI, sentence by sentence |
| Documents | PDFium, Tesseract (French/English), RapidOCR |
| Voice | Silero VAD, then Parakeet Ultra (Q8_0) with timestamps |
| Entities | Multilingual NER, normalised and merged by type |
| Storage | SQLCipher 4.20, Argon2id, XChaCha20-Poly1305, encrypted blobs |
| App | Tauri 2 (Rust) with a Vue 3 front end; a Python worker for extraction and speech |

The full tour, with diagrams, is in [docs/Architecture.md](docs/Architecture.md) (in French for now). The answer pipeline is measured on a fictional 53-file personal dossier with 186 questions, including questions that must be refused: see [`eval/`](eval/).

## Install

Download the installer for your system from the [download page](https://ka-app.github.io/download.html). Each file comes with its SHA-256 checksum and a VirusTotal report. Beta builds are not code-signed yet, so Windows and macOS will warn you the first time; [this page](https://ka-app.github.io/first-launch.html) shows how to open them.

On first launch Ka checks your memory and graphics card, suggests a model profile and downloads the models (about 3.5 GB, or 5 GB with the larger writing model). Answers run on the CPU by default and use the GPU through Vulkan (Windows) or Metal (Mac) when one is available.

## Build from source

See [BUILDING.md](BUILDING.md). Short version, for a development build:

```sh
npm ci
npm run desktop        # tauri dev
cargo test --manifest-path src-tauri/Cargo.toml
```

Answers and transcription need the native resources (llama.cpp, the Python worker, Tesseract data) and the models; BUILDING.md explains how to prepare them.

## Repository layout

| Path | What's there |
| --- | --- |
| `src/` | Vue 3 interface |
| `src-tauri/` | Rust core: vault, ingestion, retrieval, answer checking, entity graph |
| `tools/worker.py` | Python worker: PDF, OCR, office files, email, speech |
| `ka-export/` | Standalone exporter and the vault format spec (Apache-2.0) |
| `eval/` | Answer benchmark on a fictional dossier |
| `e2e/` | End-to-end tests driving the real app |
| `commerce/` | Licence-key webhook used for optional supporter purchases |

## Contributing

Bug reports, translations and pull requests are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) first. To report a security issue privately, see [SECURITY.md](SECURITY.md).

## Supporting Ka

Ka is free: the code, the builds, every feature. It's built by one independent developer. If it's useful to you, you can buy a supporter licence on the website: it pays for code-signing certificates and development time.

## Licence

Ka is free software: you can redistribute it and/or modify it under the terms of the **GNU Affero General Public License v3.0 or later** ([LICENSE](LICENSE)). If you distribute a modified version, or run one as a network service, you must publish your source under the same licence.

`ka-export/` is licensed under Apache-2.0, so the vault format can be read by any program. Models are downloaded at runtime and keep their own licences (MIT, Apache-2.0, CC-BY-4.0, AFL-3.0): see [THIRD_PARTY.md](THIRD_PARTY.md).

The name "Ka" and the Ka logo are not covered by the code licence. Forks are welcome under a different name.

*In ancient Egypt, the ka was your double, the part of you that remembers. Yours lives on your machine, and nowhere else.*
