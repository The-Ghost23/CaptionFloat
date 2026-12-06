#!/bin/bash
# Run from the root of the extracted FFmpeg 8.1.4 source on Apple Silicon.
set -euo pipefail
export MACOSX_DEPLOYMENT_TARGET=15.0
./configure \
  --arch=arm64 --cc=/usr/bin/clang \
  --enable-gpl --disable-nonfree --disable-autodetect \
  --disable-shared --enable-static \
  --disable-doc --disable-ffplay --disable-ffprobe \
  --disable-network --disable-avdevice --disable-hwaccels \
  --disable-everything \
  --enable-protocol=file,pipe \
  --enable-demuxer=mov,mpegts,matroska,aac,concat \
  --enable-muxer=mp4,adts \
  --enable-parser=aac,h264,hevc,av1,vp9 \
  --enable-bsf=aac_adtstoasc,extract_extradata,h264_mp4toannexb,hevc_mp4toannexb,vp9_superframe
make -j "$(sysctl -n hw.logicalcpu)" ffmpeg
