"""Generate translated cues from a bundled CaptionFloat clip."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
RUNTIME = ROOT / ".local-demo"
CLIPS = {"english": ("en", "ar"), "spanish": ("es", "en")}


def main():
    clip = sys.argv[1]
    source, target = CLIPS[clip]
    direct = source == "es" and target == "en"
    model = "ggml-small-q5_1.bin" if direct else "ggml-base-q5_1.bin"
    with tempfile.TemporaryDirectory() as directory:
        output = Path(directory) / "transcript"
        subprocess.run([
            "/opt/homebrew/bin/whisper-cli", "-ng", "-t", "4",
            "-l", source, "-m", str(RUNTIME / model),
            "-f", str(ROOT / "ui" / "demo" / f"{clip}.wav"),
            "-oj", "-of", str(output),
            *(["-tr"] if direct else []),
        ], check=True, stdout=subprocess.DEVNULL)
        segments = json.loads(output.with_suffix(".json").read_text())["transcription"]

    segments = [
        (segment["offsets"], " ".join(segment["text"].split()))
        for segment in segments if segment["text"].strip()
    ]
    if not segments:
        raise RuntimeError("Whisper found no speech in the demo clip.")
    if direct:
        translations = [text for _, text in segments]
    else:
        translations = subprocess.run([
            sys.executable, str(ROOT / "scripts" / "translate.py"),
            "--model", str(RUNTIME / "model"), "--source", source, "--target", target,
        ], input="\n".join(text for _, text in segments), text=True, encoding="utf-8",
            stdout=subprocess.PIPE, check=True).stdout.splitlines()
    cues = []
    for (offsets, _), text in zip(segments, translations, strict=True):
        if not text.strip():
            raise RuntimeError("The translation model returned an empty cue.")
        cues.append({"start": offsets["from"] / 1000, "end": offsets["to"] / 1000, "text": text})
    print(json.dumps(cues, ensure_ascii=False))


if __name__ == "__main__":
    main()
