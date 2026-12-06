<p align="center"><strong>OFFLINE VIDEO SUBTITLE STUDIO</strong></p>

<h1 align="center">
  <img src="ui/logo.svg" width="48" height="48" alt="">
  CaptionFloat
</h1>

<p align="center"><strong>Transcribe, translate, and watch videos with subtitles on your Mac.</strong></p>

<p align="center">
  <img src="https://img.shields.io/badge/macOS-15%2B%20%7C%20Apple%20Silicon-2563eb?style=for-the-badge" alt="macOS 15 or newer on Apple Silicon">
  <img src="https://img.shields.io/badge/Rust-Tauri%202-b45309?style=for-the-badge" alt="Rust and Tauri 2">
  <img src="https://img.shields.io/badge/Python-3.12-2563eb?style=for-the-badge" alt="Python 3.12">
  <br>
  <img src="https://img.shields.io/badge/Swift-AVFoundation-c2410c?style=for-the-badge" alt="Swift and AVFoundation">
  <img src="https://img.shields.io/badge/UI-HTML%20%2F%20CSS%20%2F%20JS-4338ca?style=for-the-badge" alt="HTML, CSS, and JavaScript">
  <img src="https://img.shields.io/badge/FFmpeg-8.1.4-15803d?style=for-the-badge" alt="FFmpeg 8.1.4">
</p>

<p align="center">
  <a href="#install-on-mac">Install</a> ·
  <a href="#use-captionfloat">Use the app</a> ·
  <a href="#tech-stack">Tech stack</a> ·
  <a href="#run-from-source">Run from source</a>
</p>

CaptionFloat processes the full video before playback and saves synchronized
captions to your local library so you can reopen it later. Captioning works
offline with the bundled models and needs no account or API key. Downloading a
video from a link requires internet access. Windows 11 x64 has an experimental local-video development path.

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

## Windows 11 x64 development preview

1. Install Visual Studio Build Tools with **Desktop development with C++**,
   Rust with the MSVC toolchain, WebView2, Python 3.12 x64 with the Python
   launcher, and FFmpeg. Confirm FFmpeg is on PATH in a new PowerShell window.
2. Build or obtain the Windows x64 whisper.cpp 1.9.6 binaries.
   Keep whisper-cli.exe, whisper-vad-speech-segments.exe, and their DLLs together.
3. In the CaptionFloat repository, run the setup with that directory, then
   launch CaptionFloat.

   ~~~powershell
   .\scripts\setup-windows.ps1 -WhisperBin 'C:\path\to\whisper-bin'
   cargo run --locked --manifest-path src-tauri/Cargo.toml
   ~~~

   Setup installs the Python worker dependencies and verifies the model files.
4. Open a local H.264/AAC MP4 with clear Bangla speech in **Studio & Library**.
   Pick **Bengali (Bangla) → English**, generate subtitles, and play the video.
   Restart the app and reopen it from **Saved Videos**. Start a second job and
   cancel it to check cleanup and retry.

This development workflow still needs a native Windows test. Windows installer
packaging and the Downloads panel are planned for a later milestone.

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
