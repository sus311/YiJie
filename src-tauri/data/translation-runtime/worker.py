"""Bundled local translation worker. Each line on stdin is a JSON request."""

import json
import os
import sys
from pathlib import Path

import ctranslate2
import sentencepiece

INPUT_TOKENS = 140
MAX_OUTPUT_TOKENS = 256
# 输出长度上限随输入变化，防止模型失控时重复输出几百个字。
OUTPUT_TOKENS_PER_INPUT_TOKEN = 3
OUTPUT_TOKENS_MARGIN = 20
REPETITION_PENALTY = 1.15
ROUTES = {"en": ("en-zh",), "zh": ("zh-en",)}
MODELS = Path(sys.argv[1])
engines = {}
compute_type = (
    "int8" if "int8" in ctranslate2.get_supported_compute_types("cpu") else "default"
)


def prepare_sentence(sentence, pair):
    """英文里的直引号撇号（It's）会让模型输出乱码，改成训练语料里的弯引号（It’s）。"""
    return sentence.replace("'", "\u2019") if pair == "en-zh" else sentence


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
            tokens = tokenizer.encode(prepare_sentence(sentence, pair), out_type=str)
            batch.extend(tokens[i : i + INPUT_TOKENS] for i in range(0, len(tokens), INPUT_TOKENS))
        row_sizes.append(len(batch) - start)
    longest_input = max((len(tokens) for tokens in batch), default=0)
    max_output = min(
        MAX_OUTPUT_TOKENS, OUTPUT_TOKENS_PER_INPUT_TOKEN * longest_input + OUTPUT_TOKENS_MARGIN
    )
    results = translator.translate_batch(
        batch,
        beam_size=4,
        max_batch_size=4,
        max_input_length=INPUT_TOKENS,
        repetition_penalty=REPETITION_PENALTY,
        max_decoding_length=max_output,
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
