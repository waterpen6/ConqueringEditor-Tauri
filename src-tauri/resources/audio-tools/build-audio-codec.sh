#!/usr/bin/env bash
set -euo pipefail



codec_root=$(cd "${1:?Pass the directory containing the verified source archives}" && pwd)
codec_prefix="$codec_root/prefix"
codec_prefix_windows=$(cygpath -m "$codec_prefix")
codec_shell=$(cygpath -m "$(command -v sh)")
codec_make=$(cygpath -m "$(command -v make || command -v mingw32-make)")
printf '%s  %s\n' \
  05ee0b03119b45c0bdb4df654b96802e909e0a752f72e4fe3794f487229e5a41 "$codec_root/ffmpeg-8.0.1.tar.xz" \
  ddfe36cab873794038ae2c1210557ad34857a4b6bdc515785d1da9e175b1da1e "$codec_root/lame-3.100.tar.gz" | sha256sum --check

if [ "${2:-}" != --skip-lame ]; then
cd "$codec_root/lame-3.100"
MAKE="$codec_make" CFLAGS='-Os -std=gnu17' ./configure --prefix="$codec_prefix_windows" \
  --disable-shared --enable-static --disable-frontend --disable-decoder \
  --disable-analyzer-hooks --disable-nasm
"$codec_make" -j4 MAKE="$codec_make" SHELL="$codec_shell"
"$codec_make" install MAKE="$codec_make" SHELL="$codec_shell"
fi

cd "$codec_root/ffmpeg-8.0.1"
./configure --target-os=mingw32 --arch=x86_64 --cc=gcc --cxx=g++ \
  --disable-everything --disable-autodetect --disable-network \
  --disable-avdevice --disable-swscale --disable-doc --disable-ffplay --disable-ffprobe \
  --disable-debug --disable-x86asm --disable-pixelutils --disable-iamf \
  --enable-small --enable-static --disable-shared --enable-ffmpeg --enable-libmp3lame \
  --extra-cflags="-I$codec_prefix_windows/include" \
  --extra-ldflags="-L$codec_prefix_windows/lib -static -static-libgcc" \
  --enable-protocol=file \
  --enable-demuxer=wav,mp3,flac,ogg,mov,aac,asf,aiff,amr,ape,wv,tta,caf,ac3,au \
  --enable-parser=aac,aac_latm,ac3,flac,mpegaudio,opus,vorbis \
  --enable-decoder=pcm_s8,pcm_u8,pcm_s16le,pcm_s16be,pcm_u16le,pcm_u16be,pcm_s24le,pcm_s24be,pcm_s32le,pcm_s32be,pcm_f32le,pcm_f32be,pcm_f64le,pcm_f64be,pcm_alaw,pcm_mulaw,adpcm_ima_wav,adpcm_ms,mp1,mp1float,mp2,mp2float,mp3,mp3float,flac,vorbis,opus,aac,alac,wmav1,wmav2,wmapro,wmalossless,wmavoice,amrnb,amrwb,ape,wavpack,tta,ac3 \
  --enable-encoder=pcm_s16le,libmp3lame,flac \
  --enable-muxer=wav,mp3,flac \
  --enable-filter=abuffer,abuffersink,aformat,anull,aresample
"$codec_make" -j4 MAKE="$codec_make" SHELL="$codec_shell"
