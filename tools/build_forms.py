"""从 ECDICT 的 exchange 字段生成词形还原表 src-tauri/data/dict-forms.tsv。

用法:
    python -X utf8 tools/build_forms.py <ecdict.csv 路径>

只收录满足下面条件的词形，让体积保持很小:
  * 词形还原后的原形在内置词典 dict-en-zh.tsv 里
  * 词形本身不在内置词典里（否则直接查词典就行）
  * 运行时按后缀还原得不到这个原形（dictionary.rs 取第一个在词典里的候选，
    例如 trading 会先命中 trad 而不是 trade，所以要写进表里）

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


def suffix_stem_candidates(word: str) -> list[str]:
    """与 dictionary.rs 的 stem_candidates 保持一致（含尝试顺序）。"""
    candidates: list[str] = []

    def push(stem: str) -> None:
        if len(stem) >= 3 and stem not in candidates:
            candidates.append(stem)

    for suffix in ("ies", "ing", "ed", "es", "er", "or", "ly", "ness", "ment", "s"):
        if not word.endswith(suffix):
            continue
        stem = word[: -len(suffix)]
        push(stem)
        if len(stem) >= 2 and stem[-1] == stem[-2] and stem[-1].isalpha():
            push(stem[:-1])
        push(stem + "e")
    if word.endswith("ies"):
        push(word[:-3] + "y")
    return candidates


def runtime_stem(word: str, known: set[str]) -> str | None:
    """运行时按后缀还原会命中的原形：第一个在词典里的候选。"""
    return next((candidate for candidate in suffix_stem_candidates(word) if candidate in known), None)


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
                if runtime_stem(form, known) == lemma:
                    continue
                stored_lemma, stored_labels = labels.setdefault(form, (lemma, []))
                if stored_lemma == lemma and FORM_LABELS[kind] not in stored_labels:
                    stored_labels.append(FORM_LABELS[kind])

    lines = [
        f"{form}\t{lemma}\t{'/'.join(form_labels)}\n"
        for form, (lemma, form_labels) in sorted(labels.items())
    ]
    target = DATA / "dict-forms.tsv"
    target.write_text("".join(lines), encoding="utf-8", newline="\n")
    print(f"写入 {len(lines)} 个词形，{target.stat().st_size / 1024:.0f} KiB -> {target}")


if __name__ == "__main__":
    main()
