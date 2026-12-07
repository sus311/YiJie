"""Bundled local translation worker. Each line on stdin is a JSON request."""

import json
import os
import sys
from pathlib import Path

import ctranslate2
import sentencepiece

INPUT_TOKENS = 140
ROUTES = {"en": ("en-zh",), "zh": ("zh-en",)}
MODELS = Path(sys.argv[1])
engines = {}
compute_type = (
    "int8" if "int8" in ctranslate2.get_supported_compute_types("cpu") else "default"
)


def translate(rows, pair):
    if pair not in engines:
        directory = MODELS / pair
        # Win32 extended paths work in Python but can fail in the native model loader.
        previous_directory = Path.cwd()
        try:
            os.chdir(directory / "model")
            translator = ctranslate2.Translator(
                ".", device="cpu", compute_type=compute_type, intra_threads=4
            )
        finally:
            os.chdir(previous_directory)
        tokenizer = sentencepiece.SentencePieceProcessor(
            model_proto=(directory / "sentencepiece.model").read_bytes()
        )
        engines[pair] = translator, tokenizer
    translator, tokenizer = engines[pair]
    batch = []
    row_sizes = []
    separator = "" if pair == "en-zh" else " "
    for row in rows:
        start = len(batch)
        for sentence in row:
            tokens = tokenizer.encode(sentence, out_type=str)
            batch.extend(tokens[i : i + INPUT_TOKENS] for i in range(0, len(tokens), INPUT_TOKENS))
        row_sizes.append(len(batch) - start)
    results = translator.translate_batch(
        batch, beam_size=4, max_batch_size=4, max_input_length=INPUT_TOKENS
    ) if batch else []
    pieces = iter(results)
    output = []
    for count in row_sizes:
        translations = [
            tokenizer.decode(next(pieces).hypotheses[0]).replace("▁", " ").strip()
            for _ in range(count)
        ]
        if any(not item for item in translations):
            raise ValueError("离线翻译未产生结果")
        output.append(separator.join(translations))
    return output


for line in sys.stdin:
    try:
        request = json.loads(line)
        rows = request["rows"]
        route = ROUTES[request["source"]]
        for pair in list(engines):
            if pair not in route:
                del engines[pair]
        for pair in route:
            translation = translate(rows, pair)
            rows = [[line] if line else [] for line in translation]
        response = {"translation": "\n".join(translation)}
    except Exception as error:
        response = {"error": str(error)}
    print(json.dumps(response, ensure_ascii=False), flush=True)
