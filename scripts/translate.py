"""Run CaptionFloat's local M2M100 translation prototype."""
import argparse
import json
from pathlib import Path
import sys

import ctranslate2
import sentencepiece


def translate_lines(model, source, target, lines):
    vocabulary = set(json.loads(
        (model / "shared_vocabulary.json").read_text(encoding="utf-8")
    ))
    source = f"__{source}__"
    target = f"__{target}__"
    if not {source, target} <= vocabulary:
        raise ValueError("Source or target language is unsupported by this model.")
    tokenizer = sentencepiece.SentencePieceProcessor(
        model_file=str(model / "sentencepiece.bpe.model")
    )
    translator = ctranslate2.Translator(
        str(model), device="cpu", compute_type="int8", intra_threads=4
    )
    for text in lines:
        tokens = [source, *tokenizer.encode(text, out_type=str), "</s>"]
        result = translator.translate_batch(
            [tokens], target_prefix=[[target]], beam_size=4
        )[0].hypotheses[0]
        if result and result[0] == target:
            result = result[1:]
        yield tokenizer.decode(result)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", type=Path, required=True)
    parser.add_argument("--source", required=True)
    parser.add_argument("--target", required=True)
    args = parser.parse_args()
    lines = (text.strip() for text in sys.stdin if text.strip())
    for result in translate_lines(args.model, args.source, args.target, lines):
        print(result, flush=True)


if __name__ == "__main__":
    main()
