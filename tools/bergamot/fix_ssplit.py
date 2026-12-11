# -*- coding: utf-8 -*-
# Rewrite the non-ASCII literals in ssplit.cpp as explicit UTF-8 byte escapes.
# The ssplit target compiles without /utf-8 and this host is code page 936, so
# MSVC mis-decodes the ideographic punctuation and emits C4819/C4129/C2001.
# Byte escapes keep the emitted string identical for PCRE2 while the file stays ASCII.
import io, sys

P = r"D:\bergamot-lab\srcwin\3rd_party\ssplit-cpp\src\ssplit\ssplit.cpp"

pairs = [
    # Armenian full stop, ideographic full stop/exclamation/question
    ("[.?!\u0589\u3002\uff01\uff1f]",
     "[.?!\\xD6\\x89\\xE3\\x80\\x82\\xEF\\xBC\\x81\\xEF\\xBC\\x9F]"),
    # right single quote, right double quote
    ("\u2019\u201d", "\\xE2\\x80\\x99\\xE2\\x80\\x9D"),
    # the ideographic-punctuation comparison in the whitespace test
    ('punct == "\u3002" || punct == "\uff01" || punct == "\uff1f"',
     'punct == "\\xE3\\x80\\x82" || punct == "\\xEF\\xBC\\x81" || punct == "\\xEF\\xBC\\x9F"'),
]

with io.open(P, "r", encoding="utf-8", newline="") as f:
    text = f.read()

ok = True
for old, new in pairs:
    n = text.count(old)
    print("replace %-28r hits=%d" % (old, n))
    if n == 0:
        ok = False
    text = text.replace(old, new)

if not ok:
    print("ABORT: pattern not found")
    sys.exit(1)

with io.open(P, "w", encoding="utf-8", newline="") as f:
    f.write(text)

with io.open(P, "rb") as f:
    raw = f.read()
bad = sum(1 for b in raw if b > 127)
print("non-ascii bytes remaining:", bad)
