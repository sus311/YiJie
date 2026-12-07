"""从 OPUS Tatoeba 英中对照语料生成内嵌例句库 src-tauri/data/examples-en-zh.tsv。

用法:
    python -X utf8 tools/build_examples.py <ecdict.csv> <opus-cmn-en.txt.zip> [opus-en-mono.gz]

数据来源:
    https://object.pouta.csc.fi/OPUS-Tatoeba/v2023-04-12/moses/cmn-en.txt.zip
    zip 内 Tatoeba.cmn-en.en 与 Tatoeba.cmn-en.cmn 按行对齐（Moses 格式）。
    中文为繁简混合，用 opencc-python-reimplemented 统一转简体。
    可选的 mono/en.txt.gz 是全量英文语料，用于给没有中文对照的词补纯英文例句。

思路:
  1. 按 ECDICT 词频取前 8000 个单词作为目标词
  2. 扫描英文句子，收集每个目标词的短句候选（4-14 个词），每句自带中文
  3. 每词按句长择优保留 1-2 句（去重）
  4. 仍没有例句的词，从全量英文语料补 1 条纯英文短句

输出行格式（按词排序，供 Rust 二分查找）:
    word \t english \x1f chinese [\x1e english \x1f chinese]
"""

import csv
import gzip
import re
import sys
import zipfile
from collections import defaultdict
from pathlib import Path

TARGET_WORDS = 8_000
MIN_WORDS, MAX_WORDS = 4, 14
CANDIDATE_CAP = 40
KEEP_EXAMPLES = 2

TOKEN_RE = re.compile(r"[a-z]+(?:'[a-z]+)?")

# t2s 转换后「著」统一保留，但简体中作助词/部分动词应为「着」。
# 只有读 zhù 的少量词保留「著」，先保护这些词再整体替换。
ZHU_KEEP = (
    "显著", "著名", "著作", "著称", "原著", "名著", "专著",
    "编著", "译著", "卓著", "土著", "巨著", "著述", "著者", "著录",
)


def fix_zhuo(text: str) -> str:
    for i, keep in enumerate(ZHU_KEEP):
        text = text.replace(keep, f"\x00{i}\x00")
    text = text.replace("著", "着")
    for i, keep in enumerate(ZHU_KEEP):
        text = text.replace(f"\x00{i}\x00", keep)
    return text


def load_target_words(ecdict_csv: Path) -> set[str]:
    ranks: dict[str, int] = {}
    with ecdict_csv.open("r", encoding="utf-8", newline="") as handle:
        for row in csv.reader(handle):
            if len(row) < 10 or row[0] == "word":
                continue
            word = row[0].strip().lower()
            if not word.isalpha():
                continue
            try:
                frq, bnc = int(row[9] or 0), int(row[8] or 0)
            except ValueError:
                continue
            rank = min((r for r in (frq, bnc) if r > 0), default=0)
            if rank:
                ranks[word] = rank
    ordered = sorted(ranks, key=lambda w: ranks[w])[:TARGET_WORDS]
    return set(ordered)


def load_pairs(zip_path: Path) -> list[tuple[str, str]]:
    from opencc import OpenCC

    t2s = OpenCC("t2s").convert
    with zipfile.ZipFile(zip_path) as archive:
        names = archive.namelist()
        en_name = next(n for n in names if n.endswith(".en"))
        zh_name = next(n for n in names if n.endswith(".cmn"))
        en_lines = archive.read(en_name).decode("utf-8").splitlines()
        zh_lines = archive.read(zh_name).decode("utf-8").splitlines()
    pairs = []
    for en, zh in zip(en_lines, zh_lines):
        en, zh = en.strip(), fix_zhuo(t2s(zh.strip()))
        if en and zh:
            pairs.append((en, zh))
    return pairs


def usable_en(en: str) -> bool:
    wc = en.count(" ") + 1
    return (
        MIN_WORDS <= wc <= MAX_WORDS
        and "<" not in en
        and "\t" not in en
        and "\x1e" not in en
        and "\x1f" not in en
    )


def main() -> None:
    if len(sys.argv) not in (3, 4):
        sys.exit("用法: build_examples.py <ecdict.csv> <opus-cmn-en.zip> [opus-en-mono.gz]")
    ecdict_csv, zip_path = map(Path, sys.argv[1:3])
    mono_path = Path(sys.argv[3]) if len(sys.argv) == 4 else None
    target = Path(__file__).resolve().parent.parent / "src-tauri" / "data" / "examples-en-zh.tsv"
    words = load_target_words(ecdict_csv)
    print(f"目标词 {len(words)} 个")

    pairs = load_pairs(zip_path)
    print(f"英中句对 {len(pairs)} 条")

    pool: dict[str, list[tuple[int, str, str]]] = defaultdict(list)
    for en, zh in pairs:
        if not usable_en(en):
            continue
        wc = en.count(" ") + 1
        hits = {t for t in TOKEN_RE.findall(en.lower()) if t in words}
        for hit in hits:
            bucket = pool[hit]
            if len(bucket) < CANDIDATE_CAP:
                bucket.append((wc, en, zh))
    print(f"{len(pool)} 个词有候选例句")

    rows: dict[str, str] = {}
    for word in words:
        candidates = pool.get(word)
        if not candidates:
            continue
        picked: list[tuple[str, str]] = []
        seen_en: set[str] = set()
        for _wc, en, zh in sorted(candidates):
            if en in seen_en:
                continue
            seen_en.add(en)
            picked.append((en, zh))
            if len(picked) >= KEEP_EXAMPLES:
                break
        if picked:
            rows[word] = "\x1e".join(f"{en}\x1f{zh}" for en, zh in picked)

    # 第二轮：没有中文对照例句的词，从全量英文语料补一条纯英文短句
    if mono_path is not None:
        missing = {w for w in words if w not in rows}
        filled: dict[str, tuple[int, str]] = {}
        with gzip.open(mono_path, "rt", encoding="utf-8", errors="replace") as handle:
            for line in handle:
                if not missing:
                    break
                en = line.strip()
                if not usable_en(en):
                    continue
                wc = en.count(" ") + 1
                for hit in {t for t in TOKEN_RE.findall(en.lower()) if t in missing}:
                    if hit not in filled or wc < filled[hit][0]:
                        filled[hit] = (wc, en)
        for word, (_wc, en) in filled.items():
            rows[word] = f"{en}\x1f"
        print(f"纯英文例句补齐 {len(filled)} 个词")

    out = "".join(f"{word}\t{rows[word]}\n" for word in sorted(rows))
    target.write_text(out, encoding="utf-8")
    size = target.stat().st_size
    print(f"写入 {len(rows)} 个词的例句，{size / 1024 / 1024:.1f} MiB -> {target}")


if __name__ == "__main__":
    main()
