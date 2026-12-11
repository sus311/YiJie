<div align="center">

<img src="docs/images/wordmark.png" width="435" alt="译界" />

**Open the gate. Hear two worlds.**

Translate it. Remember it. An offline selection translator and vocabulary notebook for Windows. It translates between English and Chinese in both directions, and supports only these two languages. No network, no account, no API.

English · [简体中文](README.zh-CN.md) · [Website](https://sus311.github.io/YiJie/)

</div>

<p align="center">
  <img src="docs/images/hero.png" width="860" alt="YiJie main window" />
</p>

## Why YiJie

- **Light, fast, at hand.** Select text in any app and press one hotkey. The result appears next to the cursor, with no window switching. Save a word with one click and let it become part of your memory, then review it in order or at random. It waits quietly in the tray.
- **Fully offline.** The dictionary, example sentences, OCR and translation models all live on your machine. Nothing is requested at runtime, and there is no account, key or quota.
- **Light when idle.** The main window idles at about 66 MB. Sentence translation runs in a separate engine (a small standalone program, about 9.9 MB) that starts on demand and exits after 20 seconds of inactivity, releasing its memory.
- **Instant word lookup.** Single words and phrases are answered by the local dictionary first — 58,000 entries, 2,820 irregular forms and 59,906 common phrases — without loading any model, in 0–50 ms. Each word shows at most three senses, so the result stays readable.
- **Fast sentences.** Sentences go to the offline neural engine: about 0.4 s from cold start to the first translation, and 24 sentences in 0.73 s (English→Chinese) once warm.
- **Readable phonetics.** British IPA in the style used by Cambridge and Oxford, for example /ˈlaɪtweɪt/ and /ˈmiːdiəm/.
- **The vocabulary is one file.** Atomic writes, ten rolling backups, and a 5,000-word list loads in 38 ms. Moving to another computer means copying that file.
- **Fits in one folder.** Create a `data` folder beside the executable and the settings, vocabulary and cache stay inside it.
- **Comfortable to use.** Global hotkeys, several pinnable always-on-top popups, a mini learning window that can shrink to a single word, and a main window scaled by percentage.

## Features

| Feature | Description |
| --- | --- |
| Selection translation | Select text in any application and press `Ctrl + Alt + D`. The result appears next to the cursor. |
| Screenshot translation | Press `Ctrl + Alt + E`, drag over a region, and the text is recognized locally and translated. |
| Two directions | English to Chinese and Chinese to English, detected automatically. |
| Word entries | Phonetics, up to three senses, example sentences, one-click copy and save. |
| Memory · Vocabulary | One word per line with search, 25 words per page and a detail view. What you look up slowly becomes yours to remember. |
| Review · Learning | Step through saved words in order or in random order, or shrink the window to show only the current word. Let memory settle into thought. |
| Always-on-top popups | Result popups can be pinned. A pinned popup stays above other windows and does not close when it loses focus. Multiple pinned windows can coexist, limited to 1 to 10 (default 5), and the oldest is closed when the limit is exceeded. Each pinned window can be minimized to the taskbar on its own. |
| Tray | Closing the window leaves the app waiting in the tray. Right-click to open or quit. |
| Hotkey recorder | Press the combination you want in settings, no typing required. |
| Window scale | A percentage relative to the default size, from 85% up to what the screen can hold. A reset button restores defaults and leaves the vocabulary untouched. |

<p align="center">
  <img src="docs/images/shot-selection.png" width="49%" alt="Selection popup" />
  <img src="docs/images/shot-ocr.png" width="49%" alt="Screenshot translation" />
</p>

<p align="center">
  <img src="docs/images/shot-pinned.png" width="49%" alt="Always-on-top popups" />
  <img src="docs/images/shot-vocabulary.png" width="49%" alt="Vocabulary" />
</p>

<p align="center">
  <img src="docs/images/shot-learn.png" width="49%" alt="Learning" />
  <img src="docs/images/shot-settings.png" width="49%" alt="Settings" />
</p>

## Install and use

### Installer

Download the latest `YiJie_x.y.z_x64-setup.exe` from the [Releases](../../releases) page and run it. It installs for the current user without administrator rights and is about 85 MB. Windows 10 or later with WebView2 is required (Windows 11 includes it), and the CPU must support SSSE3 — Intel after 2006 and AMD after 2011 basically all do.

### Default hotkeys

| Action | Hotkey |
| --- | --- |
| Translate selection | `Ctrl + Alt + D` |
| Translate screenshot | `Ctrl + Alt + E` |
| Open main window | `Ctrl + Alt + F` |

All three can be changed in settings by pressing the new combination.

### Where data is stored

By default, `config.json` and `vocabulary.json` live in the current user's application data folder. To keep everything beside the program, create a folder named `data` next to `light-translate.exe` and the app will use it. To move to another device, copy the vocabulary file.

## Components

```mermaid
flowchart LR
  A[Selected text / screenshot] --> B[Rust backend]
  B --> C{Word or sentence}
  C -- Word --> D[Local dictionary + phonetics + examples]
  C -- Sentence --> E[Translation process]
  B --> F[Tesseract OCR]
  F --> C
  E --> G[Bergamot engine + Mozilla models]
  D --> H[Vue UI / popups]
  G --> H
  H --> I[Vocabulary JSON]
```

| Part | Technology |
| --- | --- |
| App framework | Tauri 2, Rust |
| Interface | Vue 3, TypeScript, Naive UI |
| Reading selections | Windows UI Automation, with a copy-and-restore clipboard fallback |
| Screen capture | xcap |
| OCR | tesseract.js with the eng and chi_sim language data |
| Translation models | Mozilla Firefox Translations English⇄Chinese base-memory models, int8 quantized |
| Inference | bergamot-translator (Marian, intgemm, SentencePiece) as a standalone engine process |
| Dictionary | ECDICT |
| Phonetics | ECDICT and ipa-dict, normalized to British IPA |
| Examples | Tatoeba |

The engine runs in its own process that starts on demand and exits when idle, which keeps the resident app small.

## Build from source

You need Windows, Rust with the MSVC toolchain, Node.js 20 or newer, and Python 3 (standard library only, used once to fetch assets).

```powershell
git clone https://github.com/sus311/YiJie.git
cd yijie

# download the translation models into src-tauri/data
python scripts/fetch_assets.py

npm ci
npx tauri build
```

The installer is written to `src-tauri/target/release/bundle/nsis/`. Use `npx tauri dev` during development.

Tests:

```powershell
npm run typecheck
cd src-tauri
cargo test
cargo run --release --example offline_smoke
```

## Let an AI assistant set it up

Send the text below to any assistant that can run commands (Codex, Claude Code, Cursor and similar). It reads `AGENTS.md` in the repository and handles the download, build and install.

```text
Please set up the open-source project YiJie (译界) on this Windows machine.
1. git clone https://github.com/sus311/YiJie.git and enter the folder.
2. Read AGENTS.md and follow it.
3. If I only want to use the app, skip the build. Download the latest setup.exe from the repository's Releases page and install it silently.
4. When finished, tell me where it was installed and how to translate a selection with Ctrl+Alt+D.
```

## FAQ

**Does it need the internet?** Not after installation. Building from source downloads the models once through `fetch_assets.py`.

**Are other languages supported?** Only English and Chinese for now. That keeps the models small and fast.

**Why is the installer large?** It contains two translation models (99 MB), the engine (9.9 MB) and the dictionary. The installer is 84.7 MB and the app takes about 132 MB once installed. This is the cost of working offline, and the running footprint stays small.

**How accurate are translations?** Sentences use Mozilla's compact on-device models (COMET22 0.86 on the flores200-plus benchmark), which handle everyday text well but can drift on long or technical passages. Single words come from the dictionary and are more reliable.

## License

The code is released under the [MIT License](LICENSE). The dictionary, example sentences and models carry their own licenses, listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
