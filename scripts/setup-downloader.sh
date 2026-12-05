#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
tools=.local-demo/tools
mkdir -p "$tools"
node=$(command -v node) || { echo 'Install Node.js to build the YouTube downloader.' >&2; exit 1; }
if [[ ! -x "$tools/yt-dlp" ]]; then
  temporary=$(mktemp "$tools/yt-dlp.XXXXXX")
  trap 'rm -f "$temporary"' EXIT
  curl -fLsS --retry 2 --max-time 180 \
    https://github.com/yt-dlp/yt-dlp/releases/download/2026.11.23/yt-dlp_macos -o "$temporary"
  printf '57654854886d0398a798895aadf5173e2749fbb5e249b9f3728022ab376e11fb  %s\n' "$temporary" | shasum -a 256 -c
  chmod +x "$temporary"
  mv "$temporary" "$tools/yt-dlp"
fi
chmod 755 "$tools/yt-dlp"
cp -L "$node" "$tools/node"
if [[ ! -x "$tools/ffmpeg" ]] && ffmpeg=$(command -v ffmpeg); then
  cp -L "$ffmpeg" "$tools/ffmpeg"
fi
