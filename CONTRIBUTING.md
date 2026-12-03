# Contributing to Ka

Thanks for taking the time. Ka is maintained by one person, so small, focused pull requests get reviewed fastest.

## Before you start

- **Bugs:** open an issue with your OS, Ka version, what you did, what you expected and what happened. Never attach real personal files: reproduce with made-up data.
- **Features:** open an issue first so we can agree on the shape before you write code. Ka's rules are strict on purpose: no cloud AI, no telemetry, no network calls beyond the ones listed in Settings → Network, and no answer sentence without a verified source.
- **Security issues:** don't open a public issue, see [SECURITY.md](SECURITY.md).

## Development setup

Follow [BUILDING.md](BUILDING.md). For most interface and Rust work, `npm ci` then `npm run desktop` is enough.

Checks that CI runs on every pull request:

```sh
npm run build                                   # vue-tsc + vite
node --test tools/*.test.mjs commerce/*.test.mjs
cargo test --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path ka-export/Cargo.toml
```

If you change retrieval, answer writing or answer checking, run the benchmark in [`eval/`](eval/README.md) before and after, and paste both summaries in the pull request.

## Code and text

- Rust: `cargo fmt`. TypeScript/Vue: follow the style of the surrounding code.
- User-facing strings go through `src/i18n.ts` and have both an English and a French version in `src/locales/`.
- Test data must be invented. Use `.example` / `.invalid` domains and the fictional phone ranges (for France, `01 99 00 xx xx`, `06 39 98 xx xx`).
- Comments and docs can be in English or French.

## Licence of contributions

Ka is licensed under the AGPL-3.0-or-later; `ka-export/` is Apache-2.0. By submitting a pull request you agree that your contribution is licensed under the licence of the files you change (inbound = outbound).

Please sign off your commits to certify the [Developer Certificate of Origin](https://developercertificate.org/):

```sh
git commit -s -m "Fix the date picker in French"
```

## Code of conduct

Be kind, assume good faith, keep discussions about the work. Harassment of any kind gets you removed from the project.
