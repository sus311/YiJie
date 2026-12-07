"""Download the offline-translation assets that are too large to keep in git.
下载体积较大、不放进 git 仓库的离线翻译资源。

    python scripts/fetch_assets.py            # fills src-tauri/data
    python scripts/fetch_assets.py --force    # re-download everything

Result / 结果:
    src-tauri/data/translation-runtime/   Python embeddable + CTranslate2 + SentencePiece
    src-tauri/data/models/en-zh/          OPUS-MT English -> Chinese (Argos package 1.9)
    src-tauri/data/models/zh-en/          OPUS-MT Chinese -> English (Argos package 1.9)

Only the Python standard library is needed. The two runtime wheels are taken straight from PyPI
and unpacked, so pip is not required. 只需要标准库；两个 wheel 直接从 PyPI 取得并解压，不依赖 pip。
"""
import argparse
import http.client
import io
import json
import shutil
import time
import urllib.request
import zipfile
from pathlib import Path

PYTHON_VERSION = "3.13.13"
PYTHON_EMBED_URL = f"https://www.python.org/ftp/python/{PYTHON_VERSION}/python-{PYTHON_VERSION}-embed-amd64.zip"
RUNTIME_PACKAGES = [("ctranslate2", "4.9.1"), ("sentencepiece", "0.2.3")]
MODEL_PACKAGES = {
    "en-zh": "https://argos-net.com/v1/translate-en_zh-1_9.argosmodel",
    "zh-en": "https://argos-net.com/v1/translate-zh_en-1_9.argosmodel",
}
MODEL_ENTRIES = ("model", "sentencepiece.model", "metadata.json", "README.md")
DOWNLOAD_ATTEMPTS = 6


def download(url: str) -> bytes:
    """Download with automatic retry; an interrupted transfer resumes from where it stopped."""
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


def windows_wheel_url(package: str, version: str) -> str:
    """Find the CPython 3.13 / win_amd64 wheel of a release on PyPI."""
    release = json.loads(download(f"https://pypi.org/pypi/{package}/{version}/json"))
    for file in release["urls"]:
        name = file["filename"]
        if name.endswith(".whl") and "cp313-cp313-win_amd64" in name:
            return file["url"]
    raise SystemExit(f"No cp313 win_amd64 wheel found for {package}=={version}")


def fetch_runtime(data_dir: Path, force: bool) -> None:
    runtime = data_dir / "translation-runtime"
    if (runtime / "python.exe").is_file() and not force:
        print("translation-runtime: already present, skipped")
        return
    print("translation-runtime:")
    runtime.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(io.BytesIO(download(PYTHON_EMBED_URL))) as archive:
        archive.extractall(runtime)

    # The embeddable distribution ignores PYTHONPATH, so site-packages is listed here.
    (runtime / "python313._pth").write_text("python313.zip\n.\nLib\\site-packages\n", encoding="ascii")

    site_packages = runtime / "Lib" / "site-packages"
    site_packages.mkdir(parents=True, exist_ok=True)
    for package, version in RUNTIME_PACKAGES:
        with zipfile.ZipFile(io.BytesIO(download(windows_wheel_url(package, version)))) as wheel:
            wheel.extractall(site_packages)
    for cache in runtime.rglob("__pycache__"):
        shutil.rmtree(cache)


def fetch_model(data_dir: Path, name: str, url: str, force: bool) -> None:
    target = data_dir / "models" / name
    if (target / "model" / "model.bin").is_file() and not force:
        print(f"models/{name}: already present, skipped")
        return
    print(f"models/{name}:")
    with zipfile.ZipFile(io.BytesIO(download(url))) as archive:
        root = archive.namelist()[0].split("/", 1)[0]
        if target.exists():
            shutil.rmtree(target)
        target.mkdir(parents=True)
        for entry in archive.namelist():
            relative = entry[len(root) + 1:]
            if not relative or entry.endswith("/") or relative.split("/", 1)[0] not in MODEL_ENTRIES:
                continue
            destination = target / relative
            destination.parent.mkdir(parents=True, exist_ok=True)
            destination.write_bytes(archive.read(entry))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dest", type=Path, default=Path(__file__).resolve().parent.parent / "src-tauri" / "data",
                        help="data directory (default: src-tauri/data)")
    parser.add_argument("--force", action="store_true", help="download again even if the files exist")
    args = parser.parse_args()

    fetch_runtime(args.dest, args.force)
    for name, url in MODEL_PACKAGES.items():
        fetch_model(args.dest, name, url, args.force)
    print("done")


if __name__ == "__main__":
    main()
