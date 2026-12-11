# Third-party notices / 第三方许可

译界 itself is released under the MIT License (see `LICENSE`). It bundles or downloads the following components. Full license texts for the bundled data ship in `src-tauri/data/*NOTICE*.txt`.

| Component | Used for | License |
| --- | --- | --- |
| ECDICT | English-Chinese dictionary entries (58k words) | MIT |
| ipa-dict (en_US) and CMU Pronouncing Dictionary | Phonetic fallback | MIT / BSD-style |
| Tatoeba (via OPUS) | Bilingual example sentences | CC-BY 2.0 FR |
| Mozilla Firefox Translations en-zh / zh-en (base-memory, int8) | Sentence translation models | MPL-2.0 (repository level, no per-model license published) |
| bergamot-translator | Inference engine | MPL-2.0 |
| Marian, intgemm, yaml-cpp | Engine components | MIT |
| SentencePiece, ruy, ssplit | Engine components | Apache-2.0 (ssplit data files LGPL-2.1) |
| PCRE2 | Engine component | BSD-3-Clause |
| Tesseract traineddata (eng, chi_sim, fast) and tesseract.js | OCR for screenshot translation | Apache-2.0 |
| Tauri, Vue, Naive UI, Vite | Application framework and UI | MIT / Apache-2.0 |
| Rust crates (uiautomation, xcap, image, tokio, serde and others) | System integration | MIT / Apache-2.0 |

The translation models are not stored in this repository. `scripts/fetch_assets.py` downloads them at build time. The engine binary is committed, and the patches that were applied to bergamot-translator are in `tools/bergamot`.
