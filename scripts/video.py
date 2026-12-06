"""Process a complete local video into timed captions for the desktop player."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from contextlib import nullcontext
import tempfile

from translate import translate_lines

ROOT = Path(getattr(sys, "_MEIPASS", Path(__file__).resolve().parents[1]))
RUNTIME = Path(os.environ.get("CAPTIONFLOAT_MODELS", ROOT / ".local-demo"))
TOOLS = Path(os.environ.get("CAPTIONFLOAT_TOOLS", "/opt/homebrew/bin"))
LANGUAGES = json.loads((ROOT / "ui/languages.json").read_text(encoding="utf-8"))


def run(args, **kwargs):
    result = subprocess.run(args, stderr=subprocess.PIPE, text=True, encoding="utf-8", errors="replace", **kwargs)
    if result.returncode:
        errors = result.stderr.strip().splitlines()
        raise RuntimeError(errors[-1] if errors else f"{Path(args[0]).name} failed")
    return result.stdout


def is_usable(text):
    if not any(character.isalnum() for character in text):
        return False
    if any(token in text for token in ("⁇", "�", "<unk>")):
        return False
    if re.search(r"(?<!\S)(\S+(?:\s+\S+){0,3})(?:\s+\1){4,}(?!\S)", text):
        return False
    # Whisper can loop on a single syllable inside a word, with no spaces.
    return not any(
        any(character.isalpha() for character in match[1])
        for match in re.finditer(r"([^\s]{1,12})\1{9,}", text)
    )


def format_cues(segments, texts, translated):
    cues = []
    for (timing, original), text in zip(segments, texts, strict=True):
        readable = is_usable(text)
        if not readable and not translated:
            continue
        cue = {
            "start": timing["from"] / 1000,
            "end": timing["to"] / 1000,
            "text": text if readable else original,
        }
        if not readable:
            cue["sourceFallback"] = True
        cues.append(cue)
    return cues


def align_segments(transcript, regions):
    # A cue may span a short pause. Longer gaps stay outside the display interval.
    islands = []
    for start, end in regions:
        if islands and start - islands[-1][1] <= 1500:
            islands[-1] = (islands[-1][0], max(islands[-1][1], end))
        else:
            islands.append((start, end))

    segments = []
    index = 0
    for row in transcript:
        text = " ".join(row["text"].split())
        start, end = row["offsets"]["from"], row["offsets"]["to"]
        if not is_usable(text) or end <= start:
            continue
        while index < len(islands) and islands[index][1] <= start:
            index += 1
        best = None
        overlap = 0
        for position in range(index, len(islands)):
            speech_start, speech_end = islands[position]
            if speech_start >= end:
                break
            clipped_start, clipped_end = max(start, speech_start), min(end, speech_end)
            if clipped_end - clipped_start > overlap:
                best = {"from": clipped_start, "to": clipped_end}
                overlap = clipped_end - clipped_start
        if best:
            segments.append((best, text))
    return segments


def generate(extractor, video, pair, workspace=None, stage=lambda _: None):
    source, _, target = pair.partition("-")
    translation_source = LANGUAGES["speech_to_translation_source"].get(source)
    if not translation_source or target not in LANGUAGES["subtitle_targets"]:
        raise ValueError("Choose a supported spoken and subtitle language.")
    direct = pair in {"es-en", "bn-en"}
    model = RUNTIME / "ggml-small-q5_1.bin"
    translated = not direct and translation_source != target
    directory = nullcontext(workspace) if workspace else tempfile.TemporaryDirectory(
        prefix="captionfloat-video-"
    )
    with directory as temporary:
        work = Path(temporary)
        audio = work / "audio.m4a"
        wav = work / "audio.wav"
        output = work / "captions"
        stage("Extracting audio…")
        if sys.platform == "win32":
            run([extractor, "-nostdin", "-v", "error", "-i", video,
                 "-map", "0:a:0", "-vn", "-ac", "1", "-ar", "16000",
                 "-c:a", "pcm_s16le", str(wav)], stdout=subprocess.DEVNULL)
        else:
            run([extractor, video, str(audio)])
            run(["/usr/bin/afconvert", "-f", "WAVE", "-d", "LEI16@16000", "-c", "1",
                 str(audio), str(wav)])
        extension = ".exe" if sys.platform == "win32" else ""
        stage("Finding speech…")
        vad_model = RUNTIME / "ggml-silero-v6.2.0.bin"
        vad_options = ["-vsd", "500"]
        if source == "bn":
            vad_options.extend(["-vt", "0.35", "-vspd", "120", "-vp", "150"])
        speech = run([
            str(TOOLS / f"whisper-vad-speech-segments{extension}"), "-np", *vad_options,
            "-vm", str(vad_model), "-f", str(wav),
        ], stdout=subprocess.PIPE)
        regions = [(round(float(start) * 10), round(float(end) * 10))
                   for start, end in re.findall(r"start = ([0-9.]+), end = ([0-9.]+)", speech)]
        if not regions:
            raise RuntimeError("No speech was found in the video.")
        stage("Translating speech…" if direct else "Transcribing speech…")
        run([
            str(TOOLS / f"whisper-cli{extension}"), "--vad", *vad_options, "-vm", str(vad_model),
            "-m", str(model),
            "-l", source, "-t", "4", "-f", str(wav), "-oj", "-of", str(output),
            *(["-tr"] if direct else []),
            *(["-ml", "80", "-sow"] if direct else []),
        ], stdout=subprocess.DEVNULL)
        transcript = json.loads(output.with_suffix(".json").read_text(encoding="utf-8"))["transcription"]

    segments = align_segments(transcript, regions)
    if not segments:
        raise RuntimeError(
            "Speech was detected, but the model could not recognize it. "
            "Check the spoken language and try a clip with clearer audio."
        )
    texts = [text for _, text in segments]
    if translated:
        stage("Translating captions…")
        texts = translate_lines(RUNTIME / "model", translation_source, target, texts)
    stage("Preparing captions for playback…")
    cues = format_cues(segments, texts, translated)
    if not cues:
        raise RuntimeError("The model could not produce readable captions for this video.")
    return cues


if __name__ == "__main__":
    worker_mode = len(sys.argv) == 5
    try:
        if worker_mode:
            cues = generate(*sys.argv[1:], stage=lambda text: print(f"stage\t{text}", flush=True))
            print("ready\t" + json.dumps(cues, ensure_ascii=False), flush=True)
        else:
            print(json.dumps(generate(*sys.argv[1:]), ensure_ascii=False))
    except (OSError, RuntimeError, ValueError) as error:
        if worker_mode:
            print("error\t" + " ".join(str(error).split()), flush=True)
        else:
            print(error, file=sys.stderr)
        sys.exit(1)
