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

## Downloading and playback shortcuts

Open **Downloads**, paste a public link for a video you have permission to
download, choose **Check available qualities**, then select a quality and download. The menu shows an exact or estimated size when the source provides enough information. CaptionFloat saves compatible MP4s
in `~/Downloads/CaptionFloat`. The **Downloaded videos** list lets you use a
download in Studio or delete the file after confirmation. Studio also has a
picker for those files. Higher resolutions may arrive as separate audio and
video streams, which CaptionFloat merges locally using FFmpeg. Resolution
options depend on the source and the 1 GB final file limit.

With the player open, press **Left** or **Right** to seek five seconds.
Double-click the video to enter or exit fullscreen. **Escape** exits fullscreen.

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

For the Downloads panel in a development build, install Node.js and run
`bash scripts/setup-downloader.sh`. The packaged app includes the downloader
and its JavaScript runtime.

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

## Build the Mac disk image

On an Apple Silicon Mac with Command Line Tools, Cargo, CMake, Node.js, and uv, run:

```sh
bash scripts/package-macos.sh
```

The script builds the `-macos-arm64.dmg`, its SHA-256 file, and the matching
FFmpeg source ZIP in `dist/ffmpeg-release/`. It compiles a pinned FFmpeg 8.1.4
build from verified source and bundles its GPL notices in the app.
First set up the models documented above. Packaging verifies their checksums
and puts Whisper Small, M2M100, and Silero inside `CaptionFloat.app`. The app also includes
its audio extractor and inference runtime. Testers don't need a separate
installation of Homebrew, Python, or Whisper, and can generate captions
offline on first launch. This local build uses ad-hoc signing and is not
notarized.

To uninstall, move `CaptionFloat.app` to the Trash and empty it to reclaim the
space used by the bundled models. Saved captions remain in Application
Support. If you used an older build that downloaded models, its separate cache
may still be at `~/Library/Application Support/app.captionfloat.desktop/models`.
Removing that cache keeps saved captions and original videos.

### Mac beta verification

CaptionFloat has one offline Mac edition. The rebuilt Apple Silicon disk image was copied
into a fresh test folder on a Mac running macOS 26.5.1. The bundled engine
generated Spanish → English, Bangla → English, and English → Arabic captions
with network and Homebrew access blocked. The saved-library tests verified
reopening, relinking, and deletion separately. Moving the copied app also
moved its bundled models.

Installation and Gatekeeper behavior on a second Mac remain unverified.

### Publish a GitHub prerelease

1. Commit the source changes, then run `git push origin main`.
2. From that same commit, run `bash scripts/package-macos.sh`. Verify the
   installer with `(cd dist/ffmpeg-release && shasum -a 256 -c CaptionFloat-0.1.0-macos-arm64.dmg.sha256)`.
   Install from the image and test offline caption generation and playback.
3. Before distributing the installer publicly, complete the third-party
   notices and verify redistribution terms for the bundled models and tools.
   The packaging script supplies the FFmpeg notices and corresponding source.
   See [FFmpeg's licensing guidance](https://ffmpeg.org/legal.html).
   For standard Gatekeeper installation, sign with Developer ID and notarize
   the installer. See [Apple's notarization guide](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution).
4. On GitHub, open **Releases → Draft a new release**. Create a tag such as
   `v0.1.0-beta.1` targeting the commit you built. Title it **CaptionFloat
   0.1.0 Beta** and select **This is a pre-release**. In the notes, list the
   changes and specify Apple Silicon and macOS 15 or newer.
5. Attach the DMG, its `.sha256` file, and the matching `-ffmpeg-source.zip`
   from `dist/ffmpeg-release/`. Identify the source ZIP in the release notes.
   If signing or notarization changes the DMG, regenerate the checksum file
   for both release assets. Review the draft and choose **Publish release** when ready.
   See [GitHub's release guide](https://docs.github.com/en/repositories/releasing-projects-on-github/managing-releases-in-a-repository).
