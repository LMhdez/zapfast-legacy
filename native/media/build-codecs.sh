#!/usr/bin/env bash
set -euo pipefail
# Usage: bash build-codecs.sh BUILD_DIR PREFIX [TOOLBIN SDKROOT]
mkdir -p "$1" "$2"
build="$(cd "$1" && pwd)"
prefix="$(cd "$2" && pwd)"
cd "$build"
export PKG_CONFIG_LIBDIR="$prefix/lib/pkgconfig"
export PKG_CONFIG_PATH="$PKG_CONFIG_LIBDIR"
args=(--prefix="$prefix" --disable-shared --enable-static)
if [[ $# == 4 ]]; then
    toolbin="$3"
    sdk="$4"
    export CC="$toolbin/clang -target armv7-apple-ios9.0 -isysroot $sdk"
    export AR="$toolbin/llvm-ar"
    export RANLIB="$toolbin/llvm-ranlib"
    # Legacy Darwin SDK cannot link the compiler-generated memset_pattern16.
    # Keep normal optimization, but disable implicit libc builtin lowering.
    export CFLAGS="-O2 -fPIC -fno-builtin -miphoneos-version-min=9.0"
    export LDFLAGS="-target armv7-apple-ios9.0 -isysroot $sdk -miphoneos-version-min=9.0"
    args+=(--host=arm-apple-darwin)
else
    export CFLAGS="-O2"
    export LDFLAGS=""
fi
fetch(){
    local name="$1" url="$2" digest="$3"
    curl -fsSL --retry 3 "$url" -o "$name.tar.gz"
    printf '%s  %s.tar.gz\n' "$digest" "$name" | sha256sum -c -
    tar -xzf "$name.tar.gz"
}
fetch libwebp-1.6.0 https://storage.googleapis.com/downloads.webmproject.org/releases/webp/libwebp-1.6.0.tar.gz e4ab7009bf0629fd11982d4c2aa83964cf244cffba7347ecd39019a9e38c4564
fetch libogg-1.3.6 https://downloads.xiph.org/releases/ogg/libogg-1.3.6.tar.gz 83e6704730683d004d20e21b8f7f55dcb3383cdf84c0daedf30bde175f774638
fetch opus-1.6.1 https://downloads.xiph.org/releases/opus/opus-1.6.1.tar.gz 6ffcb593207be92584df15b32466ed64bbec99109f007c82205f0194572411a1
fetch opusfile-0.12 https://downloads.xiph.org/releases/opus/opusfile-0.12.tar.gz 118d8601c12dd6a44f52423e68ca9083cc9f2bfe72da7a8c1acb22a80ae3550b
(cd libwebp-1.6.0; ./configure "${args[@]}" --disable-sdl --disable-gl --disable-png --disable-jpeg --disable-tiff --disable-gif --disable-wic --disable-libwebpmux --enable-libwebpdemux --disable-experimental; make -C sharpyuv -j2; make -C sharpyuv install; make -C src -j2; make -C src install)
(cd libogg-1.3.6; ./configure "${args[@]}"; make -j2; make install)
(cd opus-1.6.1; ./configure "${args[@]}" --disable-extra-programs --disable-doc --disable-deep-plc --disable-dred --disable-osce --disable-rtcd; make -j2; make install)
export CPPFLAGS="-I$prefix/include -I$prefix/include/opus"
export LDFLAGS="$LDFLAGS -L$prefix/lib"
(cd opusfile-0.12; ./configure "${args[@]}" --disable-http --disable-examples --disable-doc; make -j2; make install)
mkdir -p "$prefix/licenses"
for name in libwebp-1.6.0 libogg-1.3.6 opus-1.6.1 opusfile-0.12; do
    mkdir -p "$prefix/licenses/$name"
    for f in COPYING LICENSE PATENTS AUTHORS; do
        if [[ -f "$name/$f" ]]; then cp "$name/$f" "$prefix/licenses/$name/"; fi
    done
    test -f "$prefix/licenses/$name/COPYING" || test -f "$prefix/licenses/$name/LICENSE"
done
for lib in webpdemux webp sharpyuv opusfile opus ogg; do
    test -s "$prefix/lib/lib$lib.a"
done

# Fail at the codec boundary rather than at the final application link.
if [[ $# == 4 ]]; then
    llvm-nm --undefined-only "$prefix"/lib/*.a > "$build/codec-undefined-symbols.txt"
    if grep -E '[[:space:]]_memset_pattern16$' "$build/codec-undefined-symbols.txt"; then
        echo "Legacy iOS codec archive imports unsupported memset_pattern16" >&2
        exit 1
    fi
fi
