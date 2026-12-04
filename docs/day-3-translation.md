# Day 3: Offline Spanish-to-English translation

The Python prototype uses CTranslate2 4.8.3, SentencePiece 0.2.3, and M2M100 418M INT8 on the Mac CPU. It loads the local model once and translates each nonempty stdin line using explicit source and target language tags. Python is a development dependency for this prototype. The desktop app has yet to integrate it.

The converted weights came from [mydubber-org/m2m100-418M-ct2-int8](https://huggingface.co/mydubber-org/m2m100-418M-ct2-int8), derived from [Meta's original model](https://huggingface.co/facebook/m2m100_418M). The downloaded model.bin matched SHA-256 `590e9c7e229e84de8affe7b15487660a286d3d76e44a4ca10e33099b198d9a76`. Model files and the virtual environment are outside Git.

## Results

| Input | English output | Translation time |
| --- | --- | ---: |
| El tren llega a las nueve. | The train arrives at nine. | 204 ms |
| La biblioteca abre mañana. | The library opens tomorrow. | 170 ms |
| Verified Spanish fixture text | The train departs at nine and four. Take your ticket and wait on the hole three. | 416 ms |
| Fresh Base Whisper transcript from the fixture | The Trensail or Las Nuve Waikugato, Lever to believe and Wait NL Andain Three | 408 ms |

The verified fixture means “quarter past nine” and “platform three.” The translation model missed both details even when supplied with correct Spanish. The audio-to-English run also carried through transcription errors. These are single-run measurements, excluding Whisper. Model setup took 216 ms in the two-input run.

## Reproduce

Use an isolated Python 3.12 environment with `ctranslate2==4.8.3` and `sentencepiece==0.2.3`. Put `config.json`, `shared_vocabulary.json`, `sentencepiece.bpe.model`, and the verified `model.bin` together.

```sh
printf '%s\n' 'El tren llega a las nueve.' |
  python scripts/translate.py --model /path/to/model --source es --target en
```

Next, evaluate additional language directions and use native-speaker audio to separate transcription quality from translation quality. The current result proves the two stages can run locally, with translation quality still unverified for release.
