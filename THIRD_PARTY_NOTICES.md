# Third-party notices / 第三方许可

译界 itself is released under the MIT License (see `LICENSE`). It bundles or downloads the following components. Full license texts for the bundled data ship in `src-tauri/data/*NOTICE*.txt` and `src-tauri/data/CT2-NOTICES.txt`.

| Component | Used for | License |
| --- | --- | --- |
| ECDICT | English-Chinese dictionary entries (58k words) | MIT |
| ipa-dict (en_US) and CMU Pronouncing Dictionary | Phonetic fallback | MIT / BSD-style |
| Tatoeba (via OPUS) | Bilingual example sentences | CC-BY 2.0 FR |
| Argos Translate OPUS-MT en-zh / zh-en (v1.9) | Sentence translation models | CC-BY 4.0 |
| CTranslate2 | Inference engine | MIT |
| SentencePiece | Tokenizer | Apache-2.0 |
| Python embeddable distribution | Runs the translation worker | PSF License |
| Tesseract traineddata (eng, chi_sim, fast) and tesseract.js | OCR for screenshot translation | Apache-2.0 |
| Tauri, Vue, Naive UI, Vite | Application framework and UI | MIT / Apache-2.0 |
| Rust crates (uiautomation, xcap, image, tokio, serde and others) | System integration | MIT / Apache-2.0 |

The translation models and the Python runtime are not stored in this repository. `scripts/fetch_assets.py` downloads them at build time.
