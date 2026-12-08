"""从 ECDICT 的 ecdict.csv 生成内嵌词典 src-tauri/data/dict-en-zh.tsv。

用法:
    python -X utf8 tools/build_dictionary.py <ecdict.csv 路径>

筛选规则（兼顾体积与覆盖率）:
  * 词频排名 frq/bnc 任一在 1..=60000 之间
  * 或柯林斯星级 >= 1、牛津 3000 标记、带考试标签（zk/gk/cet4/cet6/ky/toefl/ielts/gre）
  * 只收单词（字母/撇号/连字符，与前端 classify 的单词判定一致）
  * 释义取中文字段，去掉 [网络] 释义行，最多保留 3 个义项（过多会冗余）

输出行格式（按词排序，供 Rust 二分查找）:
    word \\t phonetic \\t pos \\t sense1 \\x1f sense2 \\x1f sense3
"""

import csv
import re
import sys
from pathlib import Path

MAX_FREQ_RANK = 60_000
MAX_SENSES = 3

WORD_RE = re.compile(r"^[a-z][a-z'\-]*[a-z]$|^[a-z]$")
PREFIX_RE = re.compile(r"^(\[[^\]]*\]|[a-z]+\.)\s*")
PUNCT_RE = re.compile(r"[\s,，;；.。:：]")


def gloss_key(sense: str) -> str:
    """去掉词性/领域前缀和标点，用于判断义项是否被前面的义项覆盖。"""
    text = sense
    while True:
        stripped = PREFIX_RE.sub("", text, count=1)
        if stripped == text:
            break
        text = stripped
    return PUNCT_RE.sub("", text)

# ECDICT 老式词性标注 -> 现代标注
POS_MAP = {
    "a.": "adj.",
    "ad.": "adv.",
    "art.": "art.",
    "abbr.": "abbr.",
    "conj.": "conj.",
    "int.": "int.",
    "n.": "n.",
    "num.": "num.",
    "prep.": "prep.",
    "pron.": "pron.",
    "v.": "v.",
    "vi.": "vi.",
    "vt.": "vt.",
    "suf.": "后缀",
    "pref.": "前缀",
    "comb.": "词缀",
    "s.": "n.",
    "suf": "后缀",
}


def parse_rank(value: str) -> int:
    value = value.strip()
    return int(value) if value.isdigit() else 0


def clean_senses(translation: str) -> list[str]:
    senses: list[str] = []
    seen: list[str] = []
    # ECDICT 的字段里换行写作字面 \n 两个字符，先还原再按行拆分。
    for line in translation.replace("\\r", "").replace("\\n", "\n").split("\n"):
        line = line.strip()
        if not line or line.startswith("[网络]"):
            continue
        # 义项内的老式词性标注统一为现代标注（a. -> adj.）
        head, sep, rest = line.partition(" ")
        if sep and head.endswith(".") and len(head) <= 5:
            line = f"{POS_MAP.get(head.lower(), head)} {rest}"
        key = gloss_key(line)
        # 释义被前面的义项完全包含时跳过（如 apple 的 "[医] 苹果"）
        if key and any(key in earlier for earlier in seen):
            continue
        senses.append(line)
        seen.append(key)
    return senses[:MAX_SENSES]


def clean_phonetic(raw: str) -> str:
    """去掉 ECDICT 音标里的转义反斜杠和多余空白。"""
    return raw.replace("\\", "").strip()


def pos_tags(senses: list[str]) -> str:
    tags: list[str] = []
    for sense in senses:
        head = sense.split(" ", 1)[0]
        if head.endswith(".") and len(head) <= 5:
            mapped = POS_MAP.get(head.lower(), head)
            if mapped not in tags:
                tags.append(mapped)
    return "/".join(tags)


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit("用法: python -X utf8 tools/build_dictionary.py <ecdict.csv 路径>")
    source = Path(sys.argv[1])
    target = Path(__file__).resolve().parent.parent / "src-tauri" / "data" / "dict-en-zh.tsv"

    best: dict[str, tuple[int, str, str, str]] = {}
    with source.open("r", encoding="utf-8", newline="") as handle:
        for row in csv.reader(handle):
            if len(row) < 11 or row[0] == "word":
                continue
            word = row[0].strip().lower()
            if not WORD_RE.match(word):
                continue
            senses = clean_senses(row[3])
            if not senses:
                continue
            frq, bnc = parse_rank(row[9]), parse_rank(row[8])
            collins = parse_rank(row[5])
            tagged = bool(row[7].strip())
            oxford = row[6].strip() == "1"
            in_range = (0 < frq <= MAX_FREQ_RANK) or (0 < bnc <= MAX_FREQ_RANK)
            if not (in_range or collins >= 1 or oxford or tagged):
                continue
            rank = min((r for r in (frq, bnc) if r > 0), default=9_999_999)
            record = (rank, clean_phonetic(row[1]), pos_tags(senses), "\x1f".join(senses))
            if word not in best or rank < best[word][0]:
                best[word] = record

    lines = [
        f"{word}\t{phonetic}\t{pos}\t{senses}\n"
        for word, (_rank, phonetic, pos, senses) in sorted(best.items())
    ]
    target.write_text("".join(lines), encoding="utf-8")
    size = target.stat().st_size
    print(f"写入 {len(lines)} 个词条，{size / 1024 / 1024:.1f} MiB -> {target}")


if __name__ == "__main__":
    main()
