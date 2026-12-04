"""Compare the language codes in local Whisper and M2M100 builds."""
import argparse
import ctypes
import json
from pathlib import Path
import re


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--whisper-library", type=Path, required=True)
    parser.add_argument("--vocabulary", type=Path, required=True)
    args = parser.parse_args()

    whisper = ctypes.CDLL(str(args.whisper_library.resolve()))
    whisper.whisper_lang_max_id.argtypes = []
    whisper.whisper_lang_max_id.restype = ctypes.c_int
    whisper.whisper_lang_str.argtypes = [ctypes.c_int]
    whisper.whisper_lang_str.restype = ctypes.c_char_p
    speech_codes = {
        whisper.whisper_lang_str(index).decode("ascii")
        for index in range(whisper.whisper_lang_max_id() + 1)
    }

    tokens = json.loads(args.vocabulary.read_text(encoding="utf-8"))
    text_codes = {
        match.group(1)
        for token in tokens
        if (match := re.fullmatch(r"__([a-z]{2,3})__", token))
    }
    # The two engines use different codes for Javanese.
    aliases = {"jw": "jv"}
    source_map = {
        code: aliases.get(code, code)
        for code in sorted(speech_codes)
        if aliases.get(code, code) in text_codes
    }

    print(json.dumps({
        "speech_to_translation_source": source_map,
        "subtitle_targets": sorted(text_codes),
        "speech_codes_without_mapping": sorted(speech_codes - source_map.keys()),
    }, indent=2))


if __name__ == "__main__":
    main()
