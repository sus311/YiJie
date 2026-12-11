"""Download the offline translation models that are too large to keep in git.
下载体积较大、不放进 git 仓库的离线翻译模型。

    python scripts/fetch_assets.py            # fills src-tauri/data/models
    python scripts/fetch_assets.py --force    # download again

Result / 结果:
    src-tauri/data/models/en-zh/   Mozilla Firefox Translations, English -> Chinese (base-memory, int8)
    src-tauri/data/models/zh-en/   Mozilla Firefox Translations, Chinese -> English (base-memory, int8)

The engine src-tauri/data/translation-runtime/bergamot-worker.exe is a program, not a download.
It is built from tools/bergamot (see the README there). 引擎 bergamot-worker.exe 需按 tools/bergamot 的说明编译。

Only the Python standard library is needed. 只需要标准库。
"""
import argparse
import gzip
import hashlib
import http.client
import json
import time
import urllib.request
from pathlib import Path

REGISTRY_URL = "https://storage.googleapis.com/moz-fx-translations-data--303e-prod-translations-data/db/models.json"
ARCHITECTURE = "base-memory"
DOWNLOAD_ATTEMPTS = 6

# Marian decoder settings used by bergamot-worker. relative-paths makes the file names below relative to this file.
CONFIG_TEMPLATE = """relative-paths: true
models:
  - model.intgemm.alphas.bin
vocabs:
  - {source_vocab}
  - {target_vocab}
shortlist:
    - lex.s2t.bin
    - false
beam-size: 1
normalize: 1.0
word-penalty: 0
mini-batch: 16
maxi-batch: 1000
maxi-batch-sort: src
workspace: 128
max-length-factor: 2.5
gemm-precision: int8shiftAlphaAll
max-length-break: 128
mini-batch-words: 512
"""


def download(url: str) -> bytes:
    """Download with automatic retry. An interrupted transfer resumes from where it stopped."""
    print(f"  downloading {url.rsplit('/', 1)[-1]} ...", flush=True)
    received = bytearray()
    for attempt in range(1, DOWNLOAD_ATTEMPTS + 1):
        headers = {"User-Agent": "Mozilla/5.0"}
        if received:
            headers["Range"] = f"bytes={len(received)}-"
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=headers), timeout=60) as response:
                if received and response.status != 206:
                    received.clear()  # the server ignored the range request, start over
                received.extend(response.read())
            return bytes(received)
        except http.client.IncompleteRead as error:
            received.extend(error.partial)
        except OSError:
            pass
        print(f"  interrupted, retry {attempt}/{DOWNLOAD_ATTEMPTS} ({len(received) // 1048576} MB received)", flush=True)
        time.sleep(2)
    raise SystemExit(f"Download failed: {url}")


def find_model(registry: dict, pair: str) -> dict:
    for entry in registry["models"][pair]:
        if entry["architecture"] == ARCHITECTURE:
            return entry
    raise SystemExit(f"No {ARCHITECTURE} model for {pair} in the registry")


def fetch_model(data_dir: Path, registry: dict, pair: str, force: bool) -> None:
    target = data_dir / "models" / pair
    if (target / "config.intgemm8bitalpha.yml").is_file() and not force:
        print(f"models/{pair}: already present, skipped")
        return
    print(f"models/{pair}:")
    files = find_model(registry, pair)["files"]
    target.mkdir(parents=True, exist_ok=True)

    # registry key -> file name written to disk
    names = {"model": "model.intgemm.alphas.bin", "lexicalShortlist": "lex.s2t.bin"}
    if "vocab" in files:
        names["vocab"] = "vocab.spm"
        source_vocab = target_vocab = "vocab.spm"
    else:
        names["srcVocab"] = "srcvocab.spm"
        names["trgVocab"] = "trgvocab.spm"
        source_vocab, target_vocab = "srcvocab.spm", "trgvocab.spm"

    for key, file_name in names.items():
        content = gzip.decompress(download(f"{registry['baseUrl']}/{files[key]['path']}"))
        expected = files[key].get("uncompressedHash")
        if expected and hashlib.sha256(content).hexdigest() != expected:
            raise SystemExit(f"Checksum mismatch: {pair}/{file_name}")
        (target / file_name).write_bytes(content)

    config = CONFIG_TEMPLATE.format(source_vocab=source_vocab, target_vocab=target_vocab)
    (target / "config.intgemm8bitalpha.yml").write_bytes(config.encode("ascii"))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dest", type=Path, default=Path(__file__).resolve().parent.parent / "src-tauri" / "data",
                        help="data directory (default: src-tauri/data)")
    parser.add_argument("--force", action="store_true", help="download again even if the files exist")
    args = parser.parse_args()

    registry = json.loads(download(REGISTRY_URL))
    for pair in ("en-zh", "zh-en"):
        fetch_model(args.dest, registry, pair, args.force)
    print("done")


if __name__ == "__main__":
    main()
