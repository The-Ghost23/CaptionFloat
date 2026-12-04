"""Translate short PCM batches from the local macOS capture helper."""
import base64
from pathlib import Path
from queue import Empty, Queue
import subprocess
import sys
from threading import Thread

import ctranslate2
import numpy as np
import sentencepiece

from local_whisper import LocalWhisper

ROOT = Path(__file__).resolve().parents[1]
RUNTIME = ROOT / ".local-demo"
PAIRS = {"english": ("en", "ar"), "spanish": ("es", "en")}


def send(kind, text):
    print(f"{kind}\t{' '.join(text.split())}", flush=True)


def offer_latest(chunks, item):
    try:
        chunks.get_nowait()
    except Empty:
        pass
    chunks.put_nowait(item)


def read_audio(stream, chunks, direct):
    # The capture helper sends 100 ms of mono PCM at a time.
    frames = []
    lead_in = b""
    voiced = 0
    quiet = 0
    idle = 0
    try:
        for line in stream:
            kind, _, payload = line.rstrip("\n").partition("\t")
            if kind == "ready":
                send("status", "Listening for speech…")
            elif kind == "end":
                send("ending", payload)
            elif kind == "audio":
                pcm = base64.b64decode(payload)
                samples = np.frombuffer(pcm, dtype="<i2").astype(np.float32)
                if not samples.size:
                    continue
                speaking = np.sqrt(np.mean(samples ** 2)) >= 80
                if speaking:
                    idle = 0
                    if not frames and lead_in:
                        frames.append(lead_in)
                    frames.append(pcm)
                    voiced += 1
                    quiet = 0
                else:
                    idle += 1
                    if frames:
                        frames.append(pcm)
                        quiet += 1
                    lead_in = pcm
                    if idle == 30:
                        offer_latest(chunks, b"")

                if len(frames) >= (40 if direct else 22) or quiet >= 2:
                    if voiced >= 3:
                        offer_latest(chunks, b"".join(frames))
                    frames.clear()
                    lead_in = b""
                    voiced = quiet = 0
    finally:
        offer_latest(chunks, None)


def main():
    source, target = PAIRS[sys.argv[2]]
    model = RUNTIME / "model"
    chunks = Queue(maxsize=1)
    send("status", "Loading offline models…")
    direct = source == "es" and target == "en"
    whisper_model = "ggml-small-q5_1.bin" if direct else "ggml-base-q5_1.bin"
    if not direct:
        tokenizer = sentencepiece.SentencePieceProcessor(
            model_file=str(model / "sentencepiece.bpe.model")
        )
        translator = ctranslate2.Translator(
            str(model), device="cpu", compute_type="int8", intra_threads=4
        )
    send("status", "Choose an app in the macOS picker.")
    with (
        LocalWhisper(sys.argv[3], RUNTIME / whisper_model) as whisper,
        subprocess.Popen([sys.argv[1], "--live"], stdout=subprocess.PIPE, text=True) as helper,
    ):
        reader = Thread(target=read_audio, args=(helper.stdout, chunks, direct), daemon=True)
        reader.start()
        try:
            while (pcm := chunks.get()) is not None:
                text = whisper.transcribe(pcm, source, translate=direct)
                if direct or not text:
                    send("caption", text)
                    continue
                tokens = [f"__{source}__", *tokenizer.encode(text, out_type=str), "</s>"]
                prefix = f"__{target}__"
                output = translator.translate_batch(
                    [tokens], target_prefix=[[prefix]], beam_size=4
                )[0].hypotheses[0]
                if output and output[0] == prefix:
                    output = output[1:]
                send("caption", tokenizer.decode(output))
        finally:
            if helper.poll() is None:
                helper.terminate()


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, ValueError, subprocess.SubprocessError) as error:
        send("error", f"The local caption engine stopped: {error}")
        sys.exit(1)
