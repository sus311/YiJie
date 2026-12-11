# AGENTS.md

Instructions for AI coding assistants that clone this repository for a user. 面向替用户部署本项目的 AI 助手。

## What this is

译界 (YiJie) is an offline English-Chinese selection translator for Windows, built with Tauri 2 (Rust), Vue 3 and TypeScript. Translation uses Mozilla's Bergamot engine with two int8 models, run as a child process (`bergamot-worker.exe`, committed in this repository). The models are not in git and are fetched by a script.

## Goal A. The user only wants to use it

1. Open the repository's Releases page and download the newest `*_x64-setup.exe`. A direct API call also works: `GET https://api.github.com/repos/sus311/yijie/releases/latest`, then read `assets[].browser_download_url`.
2. Install silently for the current user: `<setup>.exe /S`. Add `/D=<target folder>` as the last argument to choose a location. The path must not contain quotes.
3. Start `light-translate.exe` from the install folder. It runs in the system tray.
4. Tell the user the hotkeys: `Ctrl+Alt+D` translates the selection, `Ctrl+Alt+E` translates a screenshot region, `Ctrl+Alt+F` opens the main window.

## Goal B. Build from source

Prerequisites on Windows: Rust (MSVC toolchain), Node.js 20 or newer, Python 3.9 or newer (only for `fetch_assets.py`), WebView2 runtime. Check each with `rustc --version`, `node --version`, `python --version`. Install any that are missing before continuing.

```powershell
python scripts/fetch_assets.py   # two translation models into src-tauri/data/models (about 100 MB, retries and checks hashes)
npm ci
npx tauri build                  # installer at src-tauri/target/release/bundle/nsis/
```

Notes:

- `fetch_assets.py` needs only the Python standard library. Re-run it with `--force` if a download is corrupt.
- `tauri.conf.json` lists `data/translation-runtime` and `data/models/*` as bundle resources. The build fails if `fetch_assets.py` has not run.
- `src-tauri/data/translation-runtime/bergamot-worker.exe` is a prebuilt binary. Its source changes and build steps are in `tools/bergamot`. It needs a CPU with SSSE3.
- Some security suites that watch program behavior (for example 360 Safe Guard) block the resource copy step in the Tauri build script with "access denied". Pause the suite for the build, or exclude the target folder.
- Use `npx tauri dev` for a development run.

## Verify

```powershell
npm run typecheck
cd src-tauri
cargo test
cargo run --release --example offline_smoke   # needs the models from fetch_assets.py
```

A working build translates `hello world` to Chinese and a Chinese sentence to English without network access.

## Layout

| Path | Content |
| --- | --- |
| `src/` | Vue UI. `windows/` holds the main, popup, OCR windows. `pages/` holds vocabulary, translate, learn, settings. |
| `src-tauri/src/` | Rust backend. `offline_mt.rs` drives the translation child process. `dictionary.rs` handles ECDICT and phonetics. `selection.rs` reads selected text. `store.rs` and `vocabulary.rs` handle storage. |
| `src-tauri/data/` | Dictionary, phonetic and example tables, license notices, and `translation-runtime/bergamot-worker.exe`. |
| `scripts/fetch_assets.py` | Downloads the two translation models. |
| `tools/bergamot/` | Patches, worker source and build notes for `bergamot-worker.exe`. |
| `tools/` | Scripts that rebuild the dictionary and example tables from their public sources. |
| `public/ocr/` | OCR language data. |

## Conventions

- Keep the app offline. Do not add runtime network calls or paid APIs.
- Keep the resident footprint small. Heavy work belongs in the on-demand translation process.
- User data lives in `config.json` and `vocabulary.json`. Writes are atomic with rolling backups. Do not change their formats without a migration.
- The app identifier `com.lighttranslate.app` is kept so existing user data stays readable. Do not rename it.
