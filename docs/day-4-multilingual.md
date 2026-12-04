# Day 4: Multilingual offline checks

Used multilingual Whisper Base Q5_1 and M2M100 418M INT8 on the Mac CPU. Each fixture was first transcribed locally and then translated. The reference text was translated separately to isolate errors from speech recognition.

| Pair | Whisper time | Translation time from speech | Translation process peak RSS |
| --- | ---: | ---: | ---: |
| Hindi to Bengali | 1.25 s | 0.87 s | 836 MiB |
| English to Arabic | 0.79 s | 0.45 s | 855 MiB |

Times are single runs on short synthetic clips. Peak RSS is for the Python translation process only. Whisper ran separately, so these are not peak memory figures for the combined desktop app.

- **English to Arabic:** Whisper preserved the opening time, the blue book, and Friday. The Arabic output retained those details, though the opening verb has incorrect grammatical agreement. Sample: يفتح المكتبة في الساعة 10: يرجى إرجاع الكتاب الأزرق في يوم الجمعة.
- **Hindi to Bengali:** Base produced a noisy transcript in Urdu script, and its translation repeated phrases and lost the meaning. The clean Hindi reference translated into Bengali but changed evening to morning and umbrella to shade. Small returned Devanagari on the same audio, with recognition errors, and used 3.32 s. Two simpler Hindi text checks translated as expected: “आज बारिश होगी।” → “আজ বৃষ্টি হবে।” and “मेरी किताब कहाँ है?” → “আমার বই কোথায়?”
- **Model choice:** Keep Base for integration and retain Small as a comparison. Hindi to Bengali runs end to end but is not ready to list as quality-verified. Native-speaker clips and longer samples are needed before deciding which models to ship.

## Language codes

The local builds have 83 exact code matches. Mapping Whisper's Javanese code `jw` to the translator's `jv` gives **84 possible source codes and 100 target codes**. These are model capabilities, not tested quality claims. Do not expose an unsupported source in the translated-caption picker.

```sh
python3 scripts/audit_languages.py \
  --whisper-library /opt/homebrew/lib/libwhisper.dylib \
  --vocabulary /path/to/model/shared_vocabulary.json
```
