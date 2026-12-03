# Building Ka

Ka is a Tauri 2 app: a Rust core (`src-tauri/`), a Vue 3 interface (`src/`) and a Python worker frozen with PyInstaller (`tools/worker.py`) for PDF, OCR, office files, email and speech. Answers are written by `llama-server` from llama.cpp, shipped next to the app.

## Requirements

- Node.js 24 and npm
- Rust stable (edition 2024)
- [uv](https://docs.astral.sh/uv/) and Python 3.12 (for the worker)
- **Windows:** Visual Studio 2022 C++ build tools (x64), WebView2, and a native Perl on the `PATH` (to compile OpenSSL for SQLCipher)
- **macOS:** Apple Silicon, Xcode command line tools
- **Linux:** the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/). The Rust core and its tests build on Linux; packaging is not done yet.

## Development build

```sh
npm ci
npm run desktop
```

This opens Ka with hot reload. Without the native resources, notes, import of plain text and full-text search work; answers, OCR and voice need the steps below.

## Full build

### Windows (PowerShell)

```powershell
npm ci
.\tools\build_worker.ps1                                  # Python worker -> src-tauri/resources/ka-worker
.build\venv\Scripts\python.exe tools/prepare_resources.py # llama.cpp (pinned, checksum verified), Tesseract data
.build\venv\Scripts\python.exe tools/notices.py           # third-party licences shipped with the app
npm run release                                           # NSIS installer in src-tauri/target/release/bundle/nsis
```

Add `--vulkan` to `prepare_resources.py` to ship the Vulkan build of llama.cpp for GPUs.

### macOS (Apple Silicon)

```sh
tools/build_macos.sh    # worker, resources, notices, then the .app and DMG
```

Without signing identities this produces an ad hoc signed app.

## Models

Ka downloads its models on first launch from the pinned Hugging Face revisions in [`src-tauri/model-catalogue.json`](src-tauri/model-catalogue.json), and checks each file's SHA-256. To work offline, download the same files into a folder and use **Settings → Local models → Install from a local folder**.

## Tests

```sh
npm run build                                          # type check and bundle
node --test tools/*.test.mjs commerce/*.test.mjs
cargo test --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path ka-export/Cargo.toml
```

Tests that need the real models are marked `#[ignore]`. Put the models under `.build/models` (see `model-catalogue.json`), then run `cargo test --release --manifest-path src-tauri/Cargo.toml -- --include-ignored`.

End-to-end tests drive the real app: see [`e2e/README.md`](e2e/README.md). The answer benchmark is in [`eval/README.md`](eval/README.md).

## Release builds

`.github/workflows/beta.yml` builds the Windows and macOS installers on GitHub runners. On a `beta-*` tag it publishes them, with SHA-256 checksums and a VirusTotal report, as a release in [ka-app/downloads](https://github.com/ka-app/downloads). Packaging details (machine profiles, update channel, signing) are in [docs/Packaging-beta.md](docs/Packaging-beta.md).

Official builds are signed and published by the maintainer. A build you make yourself is complete: no feature is held back.
