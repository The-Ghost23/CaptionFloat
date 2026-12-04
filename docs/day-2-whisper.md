# Day 2: Local Spanish transcription

Benchmarked Homebrew whisper.cpp 1.9.6 on the development Apple Silicon Mac. Input was the 5.55-second synthetic Spanish fixture, converted to mono 16 kHz signed 16-bit WAV. Both models were multilingual Q5_1, with explicit Spanish and transcription mode.

| Model | Median Whisper total, CPU | Median model load | Median peak process memory |
| --- | ---: | ---: | ---: |
| Base Q5_1 | 1.19 s | 30 ms | 301 MiB |
| Small Q5_1 | 2.69 s | 57 ms | 582 MiB |

Each CPU result is the median of three runs with four threads. A separate Metal smoke test outside the sandbox reported 0.89 s for Base and 0.61 s for Small. This was a single run per model. These are offline batch timings, without segmentation, translation, or rendering.

Expected: El tren sale a las nueve y cuarto. Lleva tu billete y espera en el andén tres.

- Base: El tren sale o la esnuve vaycuato, viva a Belito vayas para el nl andante en tres.
- Small: L Trend Sale o LAS Nouveau, Fuato, Liva to Belit, Y Esparer, NL, Andeint, Trez.

Neither model preserved the departure time or ticket instruction. A slower synthetic rendition also produced errors. Use Base as the lower-memory development baseline. Keep the shipping model open until testing with clear native-speaker recordings and longer inputs. Use the reference transcript separately to isolate translation quality during the next milestone.

## Reproduce

From the repository root, with whisper-cli available and the multilingual Q5_1 model files downloaded from the [whisper.cpp model repository](https://huggingface.co/ggerganov/whisper.cpp/tree/main), run:

```sh
afconvert -f WAVE -d LEI16@16000 -c 1 fixtures/spanish.aiff /tmp/captionfloat-spanish.wav
/usr/bin/time -l whisper-cli -ng -t 4 -l es -m /path/to/ggml-base-q5_1.bin -f /tmp/captionfloat-spanish.wav
```

Repeat with ggml-small-q5_1.bin. Run from a normal macOS shell to obtain the peak resident set size.
