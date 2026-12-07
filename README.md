<div align="center">

<img src="docs/images/icon.png" width="132" alt="YiJie" />

# YiJie · 译界

**One door between two languages.**

An offline selection translator and vocabulary notebook for Windows. It translates between English and Chinese in both directions, and supports only these two languages. No network, no account, no API.

English · [简体中文](README.zh-CN.md) · [Website](https://sus311.github.io/yijie/)

</div>

<p align="center">
  <img src="docs/images/hero.png" width="860" alt="YiJie main window" />
</p>

## About the name

**译** (yì) means to translate, to carry a phrase from one tongue into another. **界** (jiè) means a boundary, and also a world.

Each language is a world of its own. A translation does not tear one down and rebuild it in the other's image. It opens a door on the boundary, so a reader can walk through and come back. The icon follows that idea. An arch splits down the middle. The left half is deep indigo, carved with runes generated for this project, the unfamiliar text that has to be read. The right half is silver, drawn with quill strokes that run in one breath, the sentence you write once you have understood. A thin seam of light sits between them, and a soft haze glows behind the door.

## Why YiJie

- **Light, fast, at hand.** Select text in any app and press one hotkey. The result appears next to the cursor, with no window switching. Save a word with one click and review it later, in order or at random. It waits in the tray and uses almost no resources.
- **Fully offline.** The dictionary, example sentences, OCR and translation models all live on your machine. Nothing is requested at runtime, and there is no account, key or quota.
- **Light when idle.** The resident process uses about 12 MB. The translation model loads only when a sentence needs it, takes about 70 MB, and unloads after 20 seconds of inactivity.
- **Instant word lookup.** Single words come straight from a local dictionary of 58,000 entries without loading any model. Each word shows at most three senses, so the result stays readable.
- **Fast sentences.** With the model warm, a typical sentence takes between 40 and 430 ms.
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
| Vocabulary | One word per line with search, 25 words per page and a detail view. |
| Learning | Step through saved words in order or in random order, or shrink the window to show only the current word. |
| Always-on-top popups | Result popups can be pinned. A pinned popup stays above other windows and does not close when it loses focus. Multiple pinned windows can coexist, limited to 1 to 10 (default 5), and the oldest is closed when the limit is exceeded. Each pinned window can be minimized to the taskbar on its own. |
| Tray | Closing the window leaves the app waiting in the tray. Right-click to open or quit. |
| Hotkey recorder | Press the combination you want in settings, no typing required. |
| Window scale | A percentage relative to the default size, from 85% up to what the screen can hold. A reset button restores defaults and leaves the vocabulary untouched. |

<p align="center">
  <img src="docs/images/popup.png" width="32%" alt="Selection popup" />
  <img src="docs/images/vocabulary.png" width="32%" alt="Vocabulary" />
  <img src="docs/images/learn.png" width="32%" alt="Learning" />
</p>

## Install and use

### Installer

Download the latest `YiJie_x.y.z_x64-setup.exe` from the [Releases](../../releases) page and run it. It installs for the current user without administrator rights and is about 166 MB. Windows 10 or later with WebView2 is required, and Windows 11 includes it.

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
  E --> G[CTranslate2 + OPUS-MT]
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
| Translation models | Argos Translate OPUS-MT English-Chinese and Chinese-English, int8 |
| Inference | CTranslate2 and SentencePiece, run by a bundled Python runtime as a child process |
| Dictionary | ECDICT |
| Phonetics | ECDICT and ipa-dict, normalized to British IPA |
| Examples | Tatoeba |

The model runs in its own child process that starts on demand and exits when idle, which keeps the resident app small.

## Build from source

You need Windows, Rust with the MSVC toolchain, Node.js 20 or newer, and Python 3.9 or newer.

```powershell
git clone https://github.com/sus311/yijie.git
cd yijie

# download the translation models and the Python runtime into src-tauri/data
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
1. git clone https://github.com/sus311/yijie.git and enter the folder.
2. Read AGENTS.md and follow it.
3. If I only want to use the app, skip the build. Download the latest setup.exe from the repository's Releases page and install it silently.
4. When finished, tell me where it was installed and how to translate a selection with Ctrl+Alt+D.
```

## FAQ

**Does it need the internet?** Not after installation. Building from source downloads the models and runtime once through `fetch_assets.py`.

**Are other languages supported?** Only English and Chinese for now. That keeps the models small and fast.

**Why is the installer large?** It contains two translation models, a Python runtime and the dictionary. The app takes about 271 MB once installed. This is the cost of working offline, and the running footprint stays small.

**How accurate are translations?** Sentences use compact OPUS-MT models, so long or technical text can drift. Single words come from the dictionary and are more reliable.

## License

The code is released under the [MIT License](LICENSE). The dictionary, example sentences and models carry their own licenses, listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
