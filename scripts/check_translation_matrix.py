"""Exercise all app language pairs offline with a short generated text probe.

This checks decoding coverage and readable output, not semantic accuracy.
Audio recognition, direct speech translation, and playback are separate tests.
"""
import argparse
from collections import Counter
import json
from pathlib import Path

import ctranslate2
import sentencepiece

ROOT = Path(__file__).resolve().parents[1]
SEED = "Good morning."


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", type=Path, default=ROOT / ".local-demo/model")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    registry = json.loads((ROOT / "ui/languages.json").read_text(encoding="utf-8"))
    sources = registry["speech_to_translation_source"]
    targets = registry["subtitle_targets"]
    tokenizer = sentencepiece.SentencePieceProcessor(
        model_file=str(args.model / "sentencepiece.bpe.model")
    )
    translator = ctranslate2.Translator(
        str(args.model), device="cpu", compute_type="int8", intra_threads=4
    )

    def translate(source, text, codes):
        tokens = [f"__{source}__", *tokenizer.encode(text, out_type=str), "</s>"]
        prefixes = [[f"__{target}__"] for target in codes]
        results = translator.translate_batch(
            [tokens] * len(codes), target_prefix=prefixes, beam_size=1,
            max_batch_size=32, max_decoding_length=24,
        )
        for prefix, result in zip(prefixes, results, strict=True):
            output = result.hypotheses[0]
            if output and output[0] == prefix[0]:
                output = output[1:]
            yield tokenizer.decode(output)

    source_texts = dict(zip(sources, translate("en", SEED, list(sources.values())), strict=True))
    source_texts["en"] = SEED
    totals = Counter()
    with args.output.open("w", encoding="utf-8") as output:
        for index, (source, text_code) in enumerate(sources.items(), 1):
            text = source_texts[source]
            chosen = [target for target in targets if target != text_code
                      and (source, target) not in {("es", "en"), ("bn", "en")}]
            translated = dict(zip(chosen, translate(text_code, text, chosen), strict=True))
            for target in targets:
                if target == text_code:
                    route, result = "transcription", text
                elif (source, target) in {("es", "en"), ("bn", "en")}:
                    route, result = "direct_speech", None
                else:
                    route, result = "text_translation", translated[target]
                valid = result is None or any(char.isalnum() for char in result)
                totals[route if valid else "unreadable"] += 1
                output.write(json.dumps({
                    "source": source, "target": target, "route": route,
                    "probe": text, "result": result, "readable": valid if result is not None else None,
                }, ensure_ascii=False) + "\n")
            output.flush()
            print(f"{index}/{len(sources)} source languages checked", flush=True)
    print(dict(totals))
    if totals["unreadable"]:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
