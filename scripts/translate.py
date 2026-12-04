"""Run CaptionFloat's local M2M100 translation prototype."""
import argparse
import json
from pathlib import Path
import sys
from time import perf_counter

import ctranslate2
import sentencepiece


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", type=Path, required=True)
    parser.add_argument("--source", required=True)
    parser.add_argument("--target", required=True)
    args = parser.parse_args()

    vocabulary = set(json.loads(
        (args.model / "shared_vocabulary.json").read_text(encoding="utf-8")
    ))
    source = f"__{args.source}__"
    target = f"__{args.target}__"
    if not {source, target} <= vocabulary:
        parser.error("source or target language is unsupported by this model")

    start = perf_counter()
    tokenizer = sentencepiece.SentencePieceProcessor(
        model_file=str(args.model / "sentencepiece.bpe.model")
    )
    translator = ctranslate2.Translator(
        str(args.model), device="cpu", compute_type="int8", intra_threads=4
    )
    print(f"Model setup: {(perf_counter() - start) * 1000:.0f} ms", file=sys.stderr)
    for text in sys.stdin:
        text = text.strip()
        if not text:
            continue
        start = perf_counter()
        tokens = [source, *tokenizer.encode(text, out_type=str), "</s>"]
        result = translator.translate_batch(
            [tokens], target_prefix=[[target]], beam_size=4
        )[0].hypotheses[0]
        if result and result[0] == target:
            result = result[1:]
        print(tokenizer.decode(result), flush=True)
        print(f"Translation: {(perf_counter() - start) * 1000:.0f} ms", file=sys.stderr)


if __name__ == "__main__":
    main()
