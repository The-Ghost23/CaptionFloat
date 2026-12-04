# Language coverage audit

CaptionFloat's registry exposes 84 spoken-language options and 100 subtitle
options. The audit enumerated all 8,400 unique combinations.

| Route | Combinations | Check |
| --- | ---: | --- |
| M2M100 text translation | 8,314 | 8,307 returned text containing letters or digits. Seven did not. |
| Same-language transcription | 84 | Routing checked for all 84. English → English also ran from an MP4. |
| Direct speech translation | 2 | Spanish → English and Bangla → English produced timed cues from MP4s. |

The full matrix uses one short generated phrase per source language, greedy
decoding, and a 24-token cap. It tests whether the text translation engine
produces text, with audio checks run separately. It cannot confirm the meaning
of every translation, speech recognition for every language, or quality on
arbitrary videos. The app's text translation normally uses beam size four.

## Follow-up on failures

The broad probe returned no readable text for Bashkir → Vietnamese,
Kannada → Japanese, Kannada → Korean, Kannada → Thai, Kannada → Vietnamese,
Lingala → Korean, and Somali → Chinese. With the app's beam size, the same probe
still gave unreadable text for Kannada → Korean and Kannada → Vietnamese.
A separate Kannada greeting also produced unreadable Vietnamese output.

Separate meaning checks caught errors the matrix considers readable.
Hindi → English changed evening to morning and umbrella to shadow.
Spanish → Bengali lost the train and platform meaning in one sample.
Japanese → Spanish preserved the opening time, the blue book, and Friday,
with awkward deadline wording. Output quality varies across samples and pairs.

## Reproduce

After the README model setup, run this from the repository root:

```sh
PYTHONPATH="$PWD/.local-demo/site-packages" "$(cat .local-demo/python-path)" \
  scripts/check_translation_matrix.py --output /tmp/captionfloat-language-matrix.jsonl
```

The script reports unreadable output as a failed audit and still writes the
results for every pair.
