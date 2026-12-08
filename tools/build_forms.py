"""从 ECDICT 的 exchange 字段生成词形还原表 src-tauri/data/dict-forms.tsv。

用法:
    python -X utf8 tools/build_forms.py <ecdict.csv 路径>

只收录满足下面条件的词形，让体积保持很小:
  * 词形还原后的原形在内置词典 dict-en-zh.tsv 里
  * 词形本身不在内置词典里（否则直接查词典就行）

输出行格式（按词形排序，供 Rust 二分查找）:
    form \\t lemma \\t 词形说明
"""

import csv
import sys
from pathlib import Path

FORM_LABELS = {
    "p": "过去式",
    "d": "过去分词",
    "i": "现在分词",
    "3": "第三人称单数",
    "r": "比较级",
    "t": "最高级",
    "s": "复数",
}

DATA = Path(__file__).resolve().parent.parent / "src-tauri" / "data"


def suffix_stem_candidates(word: str) -> set[str]:
    """与 dictionary.rs 的 stem_candidates 保持一致：这些词形运行时已经能还原，不必入表。"""
    candidates: set[str] = set()
    for suffix in ("ies", "ing", "ed", "es", "er", "or", "ly", "ness", "ment", "s"):
        if not word.endswith(suffix):
            continue
        stem = word[: -len(suffix)]
        candidates.add(stem)
        if len(stem) >= 2 and stem[-1] == stem[-2] and stem[-1].isalpha():
            candidates.add(stem[:-1])
        candidates.add(stem + "e")
    if word.endswith("ies"):
        candidates.add(word[:-3] + "y")
    return {candidate for candidate in candidates if len(candidate) >= 3}


def dictionary_words() -> set[str]:
    with (DATA / "dict-en-zh.tsv").open(encoding="utf-8") as handle:
        return {line.split("\t", 1)[0] for line in handle}


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit("用法: python -X utf8 tools/build_forms.py <ecdict.csv 路径>")
    csv.field_size_limit(10_000_000)
    known = dictionary_words()

    labels: dict[str, tuple[str, list[str]]] = {}
    with Path(sys.argv[1]).open(encoding="utf-8", newline="") as handle:
        reader = csv.reader(handle)
        next(reader)
        for row in reader:
            lemma = row[0].strip().lower()
            if lemma not in known or not row[10]:
                continue
            for item in row[10].split("/"):
                kind, _, form = item.partition(":")
                form = form.strip().lower()
                if kind not in FORM_LABELS or not form or form == lemma or form in known:
                    continue
                if not all(c.isascii() and (c.isalpha() or c in "'-") for c in form):
                    continue
                if lemma in suffix_stem_candidates(form):
                    continue
                stored_lemma, stored_labels = labels.setdefault(form, (lemma, []))
                if stored_lemma == lemma and FORM_LABELS[kind] not in stored_labels:
                    stored_labels.append(FORM_LABELS[kind])

    lines = [
        f"{form}\t{lemma}\t{'/'.join(form_labels)}\n"
        for form, (lemma, form_labels) in sorted(labels.items())
    ]
    target = DATA / "dict-forms.tsv"
    target.write_text("".join(lines), encoding="utf-8")
    print(f"写入 {len(lines)} 个词形，{target.stat().st_size / 1024:.0f} KiB -> {target}")


if __name__ == "__main__":
    main()
