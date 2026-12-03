#!/usr/bin/env bash
set -euo pipefail
set -euxo pipefail
command -v ffmpeg >/dev/null
command -v ffprobe >/dev/null
prefix="$RUNNER_TEMP/codec-prefix"
bash native/media/build-codecs.sh "$RUNNER_TEMP/codec-source" "$prefix"
cc -std=gnu11 -O2 -Wall -Wextra -Werror -I"$prefix/include" -I"$prefix/include/opus" \
  native/media/zfl_codecs.c native/media/test-codecs.c \
  "$prefix"/lib/libwebpdemux.a "$prefix"/lib/libwebp.a "$prefix"/lib/libsharpyuv.a \
  "$prefix"/lib/libopusfile.a "$prefix"/lib/libopus.a "$prefix"/lib/libogg.a \
  -lm -pthread -o "$RUNNER_TEMP/test-codecs"
cd "$RUNNER_TEMP"
ffmpeg -v error -f lavfi -i color=c=red:s=16x16:d=0.1 -frames:v 1 -c:v libwebp -lossless 1 fixture.webp
ffmpeg -v error -f lavfi -i sine=frequency=440:sample_rate=48000:duration=0.2 -c:a libopus fixture.ogg
ffmpeg -v error -f lavfi -i color=c=red:s=16x16:r=5:d=0.2 -f lavfi -i color=c=blue:s=16x16:r=5:d=0.2 -filter_complex '[0:v][1:v]concat=n=2:v=1:a=0[v]' -map '[v]' -c:v libwebp_anim -lossless 1 -loop 0 fixture-animated.webp
./test-codecs fixture.webp fixture.ogg fixture.wav fixture-animated.webp
ffprobe -v error -show_streams fixture.wav
