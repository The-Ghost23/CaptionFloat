"""Download and verify the same model assets used by the Mac package."""
import hashlib
from pathlib import Path
from shutil import copyfileobj
from urllib.request import urlopen

from model_assets import ASSETS


def matches(path, expected):
    if not path.is_file():
        return False
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest() == expected


def main():
    for relative, checksum in ASSETS.items():
        target = Path(".local-demo") / relative
        if matches(target, checksum):
            continue
        if relative.startswith("model/"):
            repo = "mydubber-org/m2m100-418M-ct2-int8"
        elif "silero" in relative:
            repo = "ggml-org/whisper-vad"
        else:
            repo = "ggerganov/whisper.cpp"
        target.parent.mkdir(parents=True, exist_ok=True)
        temporary = target.with_suffix(target.suffix + ".part")
        print(f"Downloading {relative}", flush=True)
        try:
            url = f"https://huggingface.co/{repo}/resolve/main/{target.name}"
            with urlopen(url, timeout=60) as response, temporary.open("wb") as output:
                copyfileobj(response, output)
            if not matches(temporary, checksum):
                raise ValueError(f"Checksum mismatch for {relative}")
            temporary.replace(target)
        finally:
            temporary.unlink(missing_ok=True)


if __name__ == "__main__":
    main()
