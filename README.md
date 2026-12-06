<p align="center">
  <img src="ui/logo.svg" width="88" height="88" alt="CaptionFloat logo">
</p>

# CaptionFloat

CaptionFloat translates the speech in a video into subtitles you can watch in
its built-in player. Pick a video and a subtitle language, let CaptionFloat
process the full file, then watch it with synchronized captions. CaptionFloat
saves the captions on your Mac so you can reopen the video without processing
it again.

The current beta targets **Apple Silicon Macs with macOS 15 or newer**. Windows
11 x64 is planned. Captioning works offline with the bundled models and needs no
account or API key. Downloading a video from a link requires internet access.

[Install](#install-on-mac) · [Use the app](#use-captionfloat) ·
[Tech stack](#tech-stack) · [Build from source](#run-from-source) ·
[Publish a release](#publish-a-github-prerelease)

## Install on Mac

1. Open [GitHub Releases](https://github.com/The-Ghost23/CaptionFloat/releases)
   and choose a published Mac beta if one is available.
2. Under **Assets**, download the file ending in `-macos-arm64.dmg`.
3. Open the DMG and drag **CaptionFloat** into **Applications**.
4. Open **CaptionFloat** from **Applications**.

The local beta uses ad-hoc signing. When opening a trusted beta build for the
first time, follow [Apple’s instructions for opening an app from an unidentified
developer](https://support.apple.com/en-us/102445) if macOS asks for approval.
The models and runtime are bundled, so captioning can start without a separate
model download.

## Use CaptionFloat

### Generate subtitles for a local video

1. Open **Studio & Library** and click **Browse File**. An MP4 with H.264 video
   and AAC audio is the recommended format. If you downloaded a video in the
   app, select it from **Or choose a downloaded video**.
2. Pick the language spoken in the video and the language you want subtitles
   in. Choose the same language in both menus for transcription.
3. Click **Generate Subtitles**. Open **Processing** to follow the job or click
   **Cancel Processing** to stop it. Temporary audio is removed after normal
   completion or cancellation.
4. When processing finishes, press **Play** in the built-in player. Your
   captions are saved automatically.

### Download a video from a link

1. Open **Downloads** and paste a public link to a video you have permission
   to download. Sources can include YouTube, Instagram, and direct MP4 links.
2. Click **Check available qualities**. Each available quality shows an exact
   or estimated size when the source provides enough information.
3. Pick a resolution and click **Download video**. Use **Cancel Download** to
   stop an active download and remove its partial files.
4. Find the completed video under **Downloaded videos**. Open it in Studio
   from that list or select it in Studio’s downloaded-video picker.

CaptionFloat saves compatible MP4s in `~/Downloads/CaptionFloat`. It uses FFmpeg
to join separate video and audio tracks when a higher resolution is delivered
that way. Available resolutions depend on the source. The finished file limit
is **1 GB**. Deleting a video from **Downloaded videos** removes the downloaded
file after confirmation.

### Watch and manage saved videos

| Action | Where to find it |
| --- | --- |
| Reopen a video with its captions | **Studio & Library → Saved Videos** |
| Reconnect a video you moved | **Locate video** on a missing library entry |
| Remove one set of captions | **Delete** in **Saved Videos**. The video file stays on disk. |
| Unload the player | **Clear Video**. The video and saved captions stay on disk. |
| Seek five seconds | Press **Left** or **Right** while the player is open. |
| Toggle fullscreen | Double-click the video. Press **Escape** to exit. |
| Adjust caption appearance | **Subtitle Styles** lets you change size and background. |

## Languages and caption quality

CaptionFloat offers **84 spoken-language options** and **100 subtitle-language
options**. The [language audit](docs/language-audit.md) explains what was tested
and which routes need more validation. Caption quality depends on the language
pair, background noise, and speech clarity. When a segment fails to translate,
the app can show the original transcript and report that fallback.

CaptionFloat processes the whole video before playback. The first beta focuses
on saved video files. Live screen captioning was an earlier experiment.

## Tech stack

| Language or tool | Role |
| --- | --- |
| **Rust and Tauri** | Desktop app, file operations, download and caption jobs, and the saved library |
| **HTML, CSS, and JavaScript** | Translation Studio, video player, download controls, and subtitle styles |
| **Python 3.12** | Offline caption worker and model orchestration |
| **Swift and AVFoundation** | Extracts audio from local video files on macOS |
| **Bash** | Development setup and macOS release packaging |
| **whisper.cpp (C/C++)** | Runs the quantized Whisper Small model locally |
| **CTranslate2 and SentencePiece** | Run and tokenize text for the M2M100 translation model |
| **yt-dlp, Node.js, and FFmpeg** | Find downloadable formats, fetch media, and merge separate tracks |

1. AVFoundation extracts the video’s audio.
2. **Silero** detects speech and helps align captions around silence.
3. **Whisper Small** transcribes speech. Spanish → English and Bangla → English
   use Whisper’s direct translation mode.
4. **M2M100 418M INT8** translates the transcript for the other supported
   translation routes. Same-language transcription uses the original transcript.
5. CaptionFloat saves the timed subtitles and a reference to the original video
   in its local library, then displays the captions during playback.

## Storage and uninstalling

The packaged app stores its models inside `CaptionFloat.app`. Move the app to
the Trash and empty it to reclaim that space. Saved captions remain in
Application Support, and downloaded videos remain in `~/Downloads/CaptionFloat`.
If you used an older build that downloaded models at runtime, it may have left
a separate cache at `~/Library/Application Support/app.captionfloat.desktop/models`.
Removing that cache keeps saved captions and videos.

## Run from source

### 1. Install development tools

Use an Apple Silicon Mac with macOS 15 or newer. Install Apple Command Line
Tools, Rust and Cargo, and [Homebrew](https://brew.sh/) at its standard Apple
Silicon path, `/opt/homebrew`. The setup below uses Python 3.12 through
[uv](https://docs.astral.sh/uv/). Install CMake if you plan to package the app.

### 2. Clone and set up the models

```sh
git clone https://github.com/The-Ghost23/CaptionFloat.git
cd CaptionFloat
```

From the repository root, run the setup block. It verifies the downloaded
model weights before you use them.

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

### 3. Set up Downloads and run the app

Install Node.js and run the downloader setup. To enable split-track merging in
the development build, install FFmpeg before running the setup script. The
packaged app uses its own pinned FFmpeg build.

```sh
brew install node ffmpeg
bash scripts/setup-downloader.sh
cargo run --manifest-path src-tauri/Cargo.toml
```

Run the test suite with:

```sh
cargo test --locked --manifest-path src-tauri/Cargo.toml
```

Use your own video or generate test audio from the [fixture scripts](fixtures/references.md).
Models, generated audio, and build artifacts stay outside Git.

## Project layout

| Path | Contents |
| --- | --- |
| `ui/` | App interface, player, language registry, and subtitle styling |
| `src-tauri/` | Rust desktop backend, downloader, processing jobs, and saved library |
| `native/macos/` | Swift audio extractor and earlier capture experiments |
| `scripts/` | Python caption worker, model setup, and macOS packaging |
| `docs/` and `fixtures/` | Language audits, development notes, and test fixtures |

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

### Mac beta verification

CaptionFloat has one offline Mac edition. The rebuilt Apple Silicon disk image was copied
into a fresh test folder on a Mac running macOS 26.5.1. The bundled engine
generated Spanish → English, Bangla → English, and English → Arabic captions
with network and Homebrew access blocked. The saved-library tests verified
reopening, relinking, and deletion separately. Moving the copied app also
moved its bundled models.

Installation and Gatekeeper behavior on a second Mac remain unverified.

## Publish a GitHub prerelease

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
