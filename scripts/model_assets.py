"""Copy the verified model files into the Mac app bundle."""
import argparse
import hashlib
from pathlib import Path
import shutil

ASSETS = {
    "ggml-small-q5_1.bin": "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb",
    "ggml-silero-v6.2.0.bin": "2aa269b785eeb53a82983a20501ddf7c1d9c48e33ab63a41391ac6c9f7fb6987",
    "model/model.bin": "590e9c7e229e84de8affe7b15487660a286d3d76e44a4ca10e33099b198d9a76",
    "model/config.json": "72901fbd8abd89fb5cf4a388f26fc681f5c4c58a1e1a88b30b879f107270e7ee",
    "model/sentencepiece.bpe.model": "d8f7c76ed2a5e0822be39f0a4f95a55eb19c78f4593ce609e2edbc2aea4d380a",
    "model/shared_vocabulary.json": "18916ac68f9ac8fbd5250ca603dcb3861aac8672924d93a8dadc82eb3147f941",
}


def bundle_models(source, destination):
    for relative, expected in ASSETS.items():
        model = source / relative
        if not model.is_file():
            raise ValueError(f"Missing model: {model}. Follow the model setup in the README.")
        with model.open("rb") as file:
            digest = hashlib.file_digest(file, "sha256").hexdigest()
        if digest != expected:
            raise ValueError(f"Checksum failed for {model}. Replace it before packaging.")
        target = destination / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(model, target)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("destination", type=Path)
    options = parser.parse_args()
    try:
        bundle_models(options.source, options.destination)
    except (OSError, ValueError) as error:
        parser.exit(1, f"{error}\n")
