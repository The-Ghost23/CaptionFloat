# Day 12: Real speech and caption accuracy

The Mac build processed public voice recordings through the same MP4 pipeline
used by the player. This was a spot check of meaning, names, cue coverage,
and obvious model failures. It did not use human-reviewed sentence-by-sentence
references, so the results do not establish accuracy for an entire language.

| Route | Recording | Result |
| --- | --- | --- |
| Spanish → English | Ana Partal, about 13 seconds | Both models retained the gist of the introduction. Both misspelled the surname. Medium gave two shorter cues. |
| Spanish → English | Gervasio Sánchez, about 25 seconds | Medium improved the speaker's name and rendered the time in Zaragoza as “for three decades.” Small said “three decades ago.” The rest of the caption still contains awkward phrasing. |
| Spanish → Arabic | Ana Partal, about 13 seconds | The Arabic captured the introduction and occupation, but inherited the surname error and used masculine wording for the speaker. |
| Bangla → English | Asif Mohiuddin, about 29 seconds | Five timed cues reached the end of the recording. The output retained the introduction and rights advocacy, but varied in its rendering of the details. |
| Kannada → Korean and Vietnamese | About 27 seconds from Kannada Pustaka Pradhikara | Small repeated fragments in the Kannada transcript, then produced repetitive Korean and Vietnamese. Medium also looped on this recording. Neither pair qualifies as verified. |

Spanish → English now prefers Medium when the optional weights are installed,
matching Bangla → English. The direct translation routes request shorter cues.
The worker also rejects obvious loops in a transcript or translation. An
unreadable translation can still show a labeled source transcript if the
transcript itself is usable. If recognition produced no usable transcript,
the app reports that explicitly.

The media files were transcoded for local testing and were not added to Git.
Source recordings:

- [Ana Partal voice recording](https://commons.wikimedia.org/wiki/File:Ana_Partal_-_2018-12-15_ES.ogg)
- [Gervasio Sánchez voice recording](https://commons.wikimedia.org/wiki/File:Gervasio_S%C3%A1nchez_-_voice.ogg)
- [Asif Mohiuddin Bengali voice recording](https://commons.wikimedia.org/wiki/File:Asif_Mohiuddin_-_160731_-_voice_Bengali.ogg)
- [Kannada Pustaka Pradhikara recording](https://commons.wikimedia.org/wiki/File:Kannada_pustaka_pradhikara.ogg)
