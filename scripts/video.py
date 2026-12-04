"""Process a complete local video into timed captions for the desktop player."""
import json
from pathlib import Path
import re
import subprocess
import sys
from contextlib import nullcontext
import tempfile

ROOT = Path(__file__).resolve().parents[1]
RUNTIME = ROOT / ".local-demo"
LANGUAGES = json.loads((ROOT / "ui/languages.json").read_text(encoding="utf-8"))


def run(args, **kwargs):
    result = subprocess.run(args, stderr=subprocess.PIPE, text=True, **kwargs)
    if result.returncode:
        errors = result.stderr.strip().splitlines()
        raise RuntimeError(errors[-1] if errors else f"{Path(args[0]).name} failed")
    return result.stdout


def generate(extractor, video, pair, workspace=None, stage=lambda _: None):
    source, _, target = pair.partition("-")
    translation_source = LANGUAGES["speech_to_translation_source"].get(source)
    if not translation_source or target not in LANGUAGES["subtitle_targets"]:
        raise ValueError("Choose a supported spoken and subtitle language.")
    direct = pair == "es-en"
    directory = nullcontext(workspace) if workspace else tempfile.TemporaryDirectory(
        prefix="captionfloat-video-"
    )
    with directory as temporary:
        work = Path(temporary)
        audio = work / "audio.m4a"
        wav = work / "audio.wav"
        output = work / "captions"
        stage("Extracting audio…")
        run([extractor, video, str(audio)])
        run(["/usr/bin/afconvert", "-f", "WAVE", "-d", "LEI16@16000", "-c", "1",
             str(audio), str(wav)])
        stage("Finding speech…")
        vad_model = RUNTIME / "ggml-silero-v6.2.0.bin"
        speech = run([
            "/opt/homebrew/bin/whisper-vad-speech-segments", "-np", "-vsd", "500",
            "-vm", str(vad_model), "-f", str(wav),
        ], stdout=subprocess.PIPE)
        regions = [(round(float(start) * 10), round(float(end) * 10))
                   for start, end in re.findall(r"start = ([0-9.]+), end = ([0-9.]+)", speech)]
        if not regions:
            raise RuntimeError("No speech was found in the video.")
        stage("Translating speech…" if direct else "Transcribing speech…")
        run([
            "/opt/homebrew/bin/whisper-cli", "--vad", "-vsd", "500", "-vm", str(vad_model),
            "-m", str(RUNTIME / "ggml-small-q5_1.bin"),
            "-l", source, "-t", "4", "-f", str(wav), "-oj", "-of", str(output),
            *(["-tr"] if direct else []),
        ], stdout=subprocess.DEVNULL)
        transcript = json.loads(output.with_suffix(".json").read_text())["transcription"]

    segments = []
    region = 0
    for row in transcript:
        text = " ".join(row["text"].split())
        start, end = row["offsets"]["from"], row["offsets"]["to"]
        while region < len(regions) and regions[region][1] <= start:
            region += 1
        if region == len(regions):
            break
        speech_start, speech_end = regions[region]
        # Whisper can hold a cue until the next detected speech starts.
        # Cap it at the current speech region so captions clear during silence.
        if text and speech_start - 250 <= start < min(end, speech_end):
            segments.append(({"from": max(start, speech_start), "to": min(end, speech_end)}, text))
    if not segments:
        raise RuntimeError("No speech was found in the video.")
    texts = [text for _, text in segments]
    if not direct and translation_source != target:
        stage("Translating captions…")
        texts = run([
            sys.executable, str(ROOT / "scripts/translate.py"),
            "--model", str(RUNTIME / "model"), "--source", translation_source, "--target", target,
        ], input="\n".join(texts), stdout=subprocess.PIPE).splitlines()
    stage("Preparing captions for playback…")
    cues = [
        {"start": timing["from"] / 1000, "end": timing["to"] / 1000, "text": text}
        for (timing, _), text in zip(segments, texts, strict=True) if text.strip()
    ]
    if not cues:
        raise RuntimeError("The models did not produce any captions.")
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
