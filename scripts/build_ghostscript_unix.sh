#!/bin/sh
set -eu

GHOSTSCRIPT_VERSION=10.07.1
GHOSTSCRIPT_TAG=gs10071
GHOSTSCRIPT_SHA256=1cdb766de8db8f1e589c817f09c5855ea5f65dfc8540e465a69ac14c18416025

if [ "$#" -ne 2 ]; then
    echo "usage: $0 WORK_DIRECTORY OUTPUT_ZIP" >&2
    exit 2
fi

work_directory=$1
output_zip=$2
script_directory=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
archive="$work_directory/ghostscript-$GHOSTSCRIPT_VERSION.tar.xz"
source_directory="$work_directory/ghostscript-$GHOSTSCRIPT_VERSION"
compile_inits=--enable-compile-inits
platform=$(uname -s)

if [ "$platform" = Darwin ]; then
    : "${MACOSX_DEPLOYMENT_TARGET:=11.0}"
    export MACOSX_DEPLOYMENT_TARGET
fi

if [ "$platform" = Linux ] && [ "${PDF2PDFA_STATIC_LINUX:-0}" = 1 ]; then
    compile_inits=--disable-compile-inits
    LDFLAGS=-static
    export LDFLAGS
fi

mkdir -p "$work_directory"
staging=$(mktemp -d "$work_directory/runtime.XXXXXX")
trap 'rm -rf "$staging"' EXIT
if [ ! -f "$archive" ]; then
    curl --fail --location --silent --show-error \
        --output "$archive" \
        "https://github.com/ArtifexSoftware/ghostpdl-downloads/releases/download/$GHOSTSCRIPT_TAG/ghostscript-$GHOSTSCRIPT_VERSION.tar.xz"
fi

if command -v sha256sum >/dev/null 2>&1; then
    actual_sha256=$(sha256sum "$archive" | awk '{print $1}')
else
    actual_sha256=$(shasum -a 256 "$archive" | awk '{print $1}')
fi
if [ "$actual_sha256" != "$GHOSTSCRIPT_SHA256" ]; then
    echo "error: Ghostscript source checksum mismatch" >&2
    exit 1
fi

if [ ! -d "$source_directory" ]; then
    tar -xJf "$archive" -C "$work_directory"
fi

if [ ! -f "$source_directory/bin/gs" ]; then
    cd "$source_directory"
    ./configure \
        "$compile_inits" \
        --disable-contrib \
        --disable-fontconfig \
        --disable-dbus \
        --disable-cups \
        --disable-gtk \
        --without-x \
        --without-tesseract \
        --without-libidn \
        --with-libiconv=native \
        --without-libpaper \
        --without-pdftoraster \
        --without-ijs \
        --without-libtiff \
        --with-extract-dir=no \
        --with-drivers=pdfwrite

    jobs=$(getconf _NPROCESSORS_ONLN 2>/dev/null || true)
    if [ -z "$jobs" ]; then
        jobs=$(sysctl -n hw.ncpu 2>/dev/null || echo 2)
    fi
    make -j "$jobs"
fi

case "$platform" in
    Darwin)
        if otool -L "$source_directory/bin/gs" | grep -E '/(opt/homebrew|usr/local|Cellar)/' >/dev/null; then
            echo "error: Ghostscript links to a package-manager library" >&2
            otool -L "$source_directory/bin/gs" >&2
            exit 1
        fi
        actual_deployment_target=$(otool -l "$source_directory/bin/gs" | awk '$1 == "minos" { print $2; exit }')
        if [ "$actual_deployment_target" != "$MACOSX_DEPLOYMENT_TARGET" ]; then
            echo "error: Ghostscript targets macOS $actual_deployment_target, expected $MACOSX_DEPLOYMENT_TARGET" >&2
            exit 1
        fi
        strip -x "$source_directory/bin/gs"
        ;;
    Linux)
        if ldd "$source_directory/bin/gs" | grep -E 'not found|/(usr/local|home/linuxbrew)/' >/dev/null; then
            echo "error: Ghostscript has a non-system runtime dependency" >&2
            ldd "$source_directory/bin/gs" >&2
            exit 1
        fi
        strip "$source_directory/bin/gs"
        ;;
    *)
        echo "error: unsupported Unix platform: $platform" >&2
        exit 1
        ;;
esac

mkdir -p "$staging/bin"
cp "$source_directory/bin/gs" "$staging/bin/gs"
cp "$source_directory/LICENSE" "$staging/LICENSE.ghostscript"
cp "$source_directory/doc/COPYING" "$staging/COPYING.ghostscript"

if [ "$compile_inits" = --disable-compile-inits ]; then
    cp -R "$source_directory/Resource" "$staging/Resource"
    cp -R "$source_directory/lib" "$staging/lib"
    cp -R "$source_directory/iccprofiles" "$staging/iccprofiles"
fi

python3 "$script_directory/make_runtime_bundle.py" "$staging" "$output_zip"
