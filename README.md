# CaptionFloat

CaptionFloat generates translated subtitles for local videos. Choose a video
and two languages, let it process the full file offline, and watch it with
captions in the built-in player. CaptionFloat saves the captions locally so
you can reopen the video without running the models again.

The current version is an **Apple Silicon Mac development prototype**. The
first packaged Mac beta is planned, with Windows 11 x64 to follow.

## What works today

- Open a local video. H.264 video with AAC audio in an MP4 is the recommended format.
- Choose from 84 spoken-language and 100 subtitle-language options supported by
  the current models. Select the same language in both menus for transcription.
- Follow processing stages or cancel a job. Temporary audio is removed when
  the job ends normally or is canceled.
- Play, seek, and view captions in fullscreen. Open processed videos from
  **Saved videos**, or use **Locate video** if the original file moved.
  **Delete** removes the selected saved captions while keeping the original video.

The app keeps the original video in place. The saved library contains subtitle
text and a reference to the video. Model quality varies by language, speech,
and audio quality. Live capture is an earlier experiment deferred from the
first release.

## Run from source

This setup targets an Apple Silicon Mac with macOS 15 or later. Install the
Apple Command Line Tools, Rust and Cargo, and [Homebrew](https://brew.sh/).
The prototype currently expects the standard Apple Silicon Homebrew path
`/opt/homebrew`. It uses Python 3.12 and
[uv](https://docs.astral.sh/uv/) for its isolated translation runtime.

From the repository root:

```sh
brew install whisper.cpp uv
(
  set -e
  mkdir -p .local-demo/model
  uv venv --python 3.12 .local-demo/venv
  uv pip install --python .local-demo/venv/bin/python \
    --target .local-demo/site-packages ctranslate2==4.8.3 sentencepiece==0.2.3
  printf '%s\n' "$PWD/.local-demo/venv/bin/python" > .local-demo/python-path

  whisper=https://huggingface.co/ggerganov/whisper.cpp/resolve/main
  vad=https://huggingface.co/ggml-org/whisper-vad/resolve/main
  translation=https://huggingface.co/mydubber-org/m2m100-418M-ct2-int8/resolve/main

  curl -fL "$whisper/ggml-small-q5_1.bin" -o .local-demo/ggml-small-q5_1.bin
  curl -fL "$vad/ggml-silero-v6.2.0.bin" -o .local-demo/ggml-silero-v6.2.0.bin
  for file in config.json model.bin sentencepiece.bpe.model shared_vocabulary.json; do
    curl -fL "$translation/$file" -o ".local-demo/model/$file"
  done

  shasum -a 256 -c <<'CHECKSUMS'
ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb  .local-demo/ggml-small-q5_1.bin
2aa269b785eeb53a82983a20501ddf7c1d9c48e33ab63a41391ac6c9f7fb6987  .local-demo/ggml-silero-v6.2.0.bin
590e9c7e229e84de8affe7b15487660a286d3d76e44a4ca10e33099b198d9a76  .local-demo/model/model.bin
CHECKSUMS
)
```

After setup:

```sh
cargo run --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
```

The initial setup downloads dependencies and models. Once installed, video
processing runs locally and requires no API keys or network connection.
Spanish and Bangla to English use Whisper's direct translation mode. Other
translated pairs use Whisper Small and M2M100. Silero speech detection keeps
caption timings aligned around silence.

For Spanish → English and Bangla → English, place the optional 514 MiB
[Whisper Medium model](https://huggingface.co/ggerganov/whisper.cpp/blob/main/ggml-medium-q5_0.bin)
at `.local-demo/ggml-medium-q5_0.bin`. Its SHA-256 is
`19fea4b380c3a618ec4723c3eef2eb785ffba0d0538cf43f8f235e7b3b34220f`.
The app uses Small for direct translation if Medium is absent.

## Project layout

| Path | Contents |
| --- | --- |
| `ui/` | Video player, language pickers, and saved-video interface |
| `src-tauri/` | Desktop app, job lifecycle, and saved library |
| `native/macos/` | macOS audio extraction and earlier capture experiments |
| `scripts/` | Offline caption engine and development utilities |
| `docs/` and `fixtures/` | Benchmark notes and [test scripts](fixtures/references.md) |

Model files, generated speech audio, and build artifacts stay outside Git.
Use your own video or generate local test audio from the fixture scripts.
