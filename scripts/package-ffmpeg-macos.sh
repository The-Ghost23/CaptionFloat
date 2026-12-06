#!/bin/bash
set -euo pipefail

stage=$1
tools=$2
resources=$3
source_zip=$4
script_dir=$(cd "$(dirname "$0")" && pwd)
archive="$stage/FFmpeg-n8.1.4.tar.gz"
digest=accaca88bdcfa2ee534ab8fbd49c8d6ec204067f203e4113e02dc9c8cb8446b0

verify() {
  printf '%s  %s\n' "$digest" "$1" | shasum -a 256 -c
}
if [[ ! -f "$archive" ]]; then
  curl -fLsS --retry 2 --max-time 600 \
    https://codeload.github.com/FFmpeg/FFmpeg/tar.gz/refs/tags/n8.1.4 \
    -o "$archive.part"
  verify "$archive.part"
  mv "$archive.part" "$archive"
fi
verify "$archive"
build=$(mktemp -d "$stage/ffmpeg.XXXXXX")
tar -xzf "$archive" --strip-components=1 -C "$build"
(cd "$build" && bash "$script_dir/build-ffmpeg-macos.sh")
install -m 755 "$build/ffmpeg" "$tools/ffmpeg"

notices="$resources/licenses/ffmpeg"
mkdir -p "$notices"
cp "$build/"{COPYING.GPLv2,LICENSE.md,CREDITS} "$notices/"
cat > "$notices/NOTICE.txt" <<NOTICE
CaptionFloat includes FFmpeg 8.1.4 as a command-line program for merging
downloaded audio and video. FFmpeg is copyright the FFmpeg developers.
This binary is licensed under the GNU General Public License, version 2 or
later. See COPYING.GPLv2, LICENSE.md, and CREDITS.

The complete corresponding source and build script are in
${source_zip##*/} alongside the installer on the same release page:
https://github.com/The-Ghost23/CaptionFloat/releases
NOTICE

materials="$build/release-materials"
mkdir "$materials"
cp "$archive" "$script_dir/build-ffmpeg-macos.sh" "$notices/"* "$materials/"
printf '%s  %s\n' "$digest" "${archive##*/}" > "$materials/SOURCE.sha256"
cat > "$materials/BUILD.txt" <<'BUILD'
Source: https://github.com/FFmpeg/FFmpeg/tree/n8.1.4
The upstream files were used without patches.

On Apple Silicon with Xcode Command Line Tools:
  shasum -a 256 -c SOURCE.sha256
  mkdir ffmpeg-source
  tar -xzf FFmpeg-n8.1.4.tar.gz --strip-components=1 -C ffmpeg-source
  cd ffmpeg-source
  bash ../build-ffmpeg-macos.sh

The output executable is ./ffmpeg.
BUILD
ditto -c -k "$materials" "$source_zip.part"
mv -f "$source_zip.part" "$source_zip"
