# Third-party notices

## Ghostscript

Standalone builds embed Ghostscript, Copyright Artifex Software, Inc. and its
contributors, licensed under AGPL-3.0-or-later. The corresponding unmodified
source archive and release checksums are published by Artifex Software at:

<https://github.com/ArtifexSoftware/ghostpdl-downloads/releases>

The embedded sRGB ICC v2.1 profile in `assets/srgb.icc.b64` is copied from
Ghostscript 10.07.1 (`iccprofiles/srgb.icc`), identifies itself as Copyright
Artifex Software 2011, and has SHA-256:

`eddaf344b5edea13269e0d20055f335610e5e0b6e33e6e536f2701bc18c5f7d5`

Build scripts pin the exact Ghostscript release and verify upstream checksums.

## veraPDF

veraPDF is used only as an optional external validator and in integration tests;
it is not embedded in release executables. veraPDF is available under GPLv3+
and MPLv2+ from <https://verapdf.org/>.

