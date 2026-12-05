#!/bin/bash
# Build a local Apple Silicon Mac beta. Run with Xcode Command Line Tools, Cargo, CMake and uv.
set -euo pipefail
cd "$(dirname "$0")/.."
root="$PWD"
app_name="CaptionFloat"
if [[ $# -ne 0 ]]; then
  printf 'Usage: %s\n' "$0" >&2
  exit 2
fi
stage="${CAPTIONFLOAT_BUILD_DIR:-$(mktemp -d "${TMPDIR:-/tmp}/captionfloat-package.XXXXXX")}"
version=$(awk -F '"' '/^version = / {print $2; exit}' src-tauri/Cargo.toml)
export MACOSX_DEPLOYMENT_TARGET=15.0
mkdir -p "$stage"
bash scripts/setup-downloader.sh
if [[ ! -x "$stage/env/bin/pyinstaller" ]]; then
  uv venv --python 3.12 "$stage/env"
  uv pip install --python "$stage/env/bin/python" \
    ctranslate2==4.8.3 sentencepiece==0.2.3 pyinstaller==6.22.3
fi
uv pip install --python "$stage/env/bin/python" imageio-ffmpeg==0.8.2
ffmpeg=$("$stage/env/bin/python" -c 'import imageio_ffmpeg; print(imageio_ffmpeg.get_ffmpeg_exe())')
if [[ ! -d "$stage/whisper.cpp-1.9.6" ]]; then
  curl -fLsS --retry 2 https://codeload.github.com/ggml-org/whisper.cpp/tar.gz/refs/tags/v1.9.6 \
    -o "$stage/whisper.tar.gz"
  tar -xzf "$stage/whisper.tar.gz" -C "$stage"
fi
cmake -S "$stage/whisper.cpp-1.9.6" -B "$stage/whisper-build" \
  -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=OFF -DGGML_BACKEND_DL=OFF \
  -DGGML_NATIVE=OFF -DGGML_OPENMP=OFF -DGGML_METAL_EMBED_LIBRARY=ON \
  -DWHISPER_BUILD_TESTS=OFF -DWHISPER_BUILD_SERVER=OFF -DCMAKE_OSX_DEPLOYMENT_TARGET=15.0
cmake --build "$stage/whisper-build" --target whisper-cli whisper-vad-speech-segments -j 8
"$stage/env/bin/pyinstaller" --noconfirm --onedir --name captionfloat-worker \
  --workpath "$stage/py-build" --distpath "$stage/py-dist" --specpath "$stage" \
  --add-data "$root/ui/languages.json:ui" --collect-all ctranslate2 \
  "$root/scripts/video.py"
cargo build --release --locked --manifest-path src-tauri/Cargo.toml

package=$(mktemp -d "$stage/app.XXXXXX")
app="$package/$app_name.app"
contents="$app/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources/tools"
cp src-tauri/target/release/captionfloat "$contents/MacOS/CaptionFloat"
xcrun swiftc -O -parse-as-library -target arm64-apple-macos15.0 \
  native/macos/ExtractAudio.swift -o "$contents/Resources/tools/captionfloat-extract"
for binary in whisper-cli whisper-vad-speech-segments; do
  cp "$stage/whisper-build/bin/$binary" "$contents/Resources/tools/$binary"
  if otool -L "$contents/Resources/tools/$binary" | grep -E '/opt/homebrew|/usr/local'; then
    echo "Unexpected external library in $binary" >&2
    exit 1
  fi
done
cp .local-demo/tools/{yt-dlp,node} "$contents/Resources/tools/"
cp "$ffmpeg" "$contents/Resources/tools/ffmpeg"
chmod 755 "$contents/Resources/tools/ffmpeg"
ditto "$stage/py-dist/captionfloat-worker" "$contents/Resources/worker"
"$stage/env/bin/python" scripts/model_assets.py \
  "${CAPTIONFLOAT_MODEL_DIR:-$root/.local-demo}" "$contents/Resources/models"
cp "$stage/whisper.cpp-1.9.6/LICENSE" "$contents/Resources/Whisper-LICENSE.txt"
cp src-tauri/icons/icon.icns "$contents/Resources/AppIcon.icns"
cat > "$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>app.captionfloat.desktop</string>
  <key>CFBundleName</key><string>$app_name</string>
  <key>CFBundleExecutable</key><string>CaptionFloat</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>15.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
plutil -lint "$contents/Info.plist"
codesign --force --deep --sign - "$app"
codesign --verify --deep --strict "$app"
ln -s /Applications "$package/Applications"
mkdir -p dist
image="$root/dist/CaptionFloat-$version-macos-arm64.dmg"
hdiutil create -ov -volname "$app_name" -srcfolder "$package" -format UDZO "$image"
hdiutil verify "$image"
(cd dist && shasum -a 256 "${image##*/}" > "${image##*/}.sha256")
printf 'App: %s\nInstaller: %s\n' "$app" "$image"
