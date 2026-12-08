"""从 ECDICT 的 ecdict.csv 生成内嵌短语表 src-tauri/data/dict-phrases.tsv。

用法:
    python -X utf8 tools/build_phrases.py <ecdict.csv 路径>

ECDICT 的多词条目没有词频，所以按组成词筛选常用短语:
  * 全小写，只含字母、撇号、连字符，2 到 5 个词
  * 每个组成词的词频排名（frq/bnc 取较小者）都在 COMMON_WORD_RANK 以内
  * 释义沿用 build_dictionary.clean_senses 的清理规则，最多 3 个义项

输出行格式（按短语排序，供 Rust 二分查找）:
    phrase \\t sense1 \\x1f sense2 \\x1f sense3
"""

import csv
import re
import sys
from pathlib import Path

from build_dictionary import clean_senses, parse_rank

COMMON_WORD_RANK = 3000
MIN_WORDS, MAX_WORDS = 2, 5
MAX_SENSES = 2
MAX_MEANINGS_PER_SENSE = 4
PHRASE_RE = re.compile(r"^[a-z][a-z' -]*[a-z]$")
MEANING_SEPARATORS = re.compile(r"\s*[,，;；]\s*")
TAG_PREFIX = re.compile(r"^(\[[^\]]*\]\s*)")


def shorten_sense(sense: str) -> str:
    """只留前几个意思，并去掉被 ECDICT 截断的单字碎片（如 "期望, 盼望; 瞩望; 属望; 企" 末尾的 "企"）。"""
    tag = TAG_PREFIX.match(sense)
    prefix = tag.group(1) if tag else ""
    meanings = [item for item in MEANING_SEPARATORS.split(sense[len(prefix):]) if item]
    complete = [item for item in meanings if len(item) > 1]
    return prefix + ", ".join((complete or meanings)[:MAX_MEANINGS_PER_SENSE])


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit("用法: python -X utf8 tools/build_phrases.py <ecdict.csv 路径>")
    csv.field_size_limit(10_000_000)
    target = Path(__file__).resolve().parent.parent / "src-tauri" / "data" / "dict-phrases.tsv"

    word_rank: dict[str, int] = {}
    candidates: list[tuple[str, str]] = []
    with Path(sys.argv[1]).open(encoding="utf-8", newline="") as handle:
        reader = csv.reader(handle)
        next(reader)
        for row in reader:
            entry = row[0].strip()
            if " " not in entry:
                ranks = [r for r in (parse_rank(row[9]), parse_rank(row[8])) if r > 0]
                if ranks:
                    word_rank[entry.lower()] = min(ranks)
            elif PHRASE_RE.match(entry) and MIN_WORDS <= len(entry.split(" ")) <= MAX_WORDS:
                candidates.append((entry, row[3]))

    kept: dict[str, str] = {}
    for phrase, translation in candidates:
        if not all(word_rank.get(part, 10**9) <= COMMON_WORD_RANK for part in phrase.split(" ")):
            continue
        senses = [shorten_sense(sense) for sense in clean_senses(translation)][:MAX_SENSES]
        if senses:
            kept[phrase] = "\x1f".join(senses)

    lines = [f"{phrase}\t{senses}\n" for phrase, senses in sorted(kept.items(), key=lambda item: item[0].encode())]
    target.write_text("".join(lines), encoding="utf-8")
    print(f"写入 {len(lines)} 条短语，{target.stat().st_size / 1024:.0f} KiB -> {target}")


if __name__ == "__main__":
    main()
