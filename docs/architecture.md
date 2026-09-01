# Architecture

## Initial audit

The repository started with one POSIX shell script and one PowerShell script.
Both called a Ghostscript executable from `PATH` with `-dPDFA`, but neither
provided the output intent required by Ghostscript's PDF/A documentation nor
validated the generated file. Users also had to install Ghostscript first.

## Conversion boundary

`pdf2pdfa` uses Ghostscript as the conversion engine. A general PDF-to-PDF/A
converter must interpret and rewrite page content, embed or substitute fonts,
normalise colour spaces, and apply restrictions that vary by PDF/A part. Rust
PDF libraries can inspect or assemble PDFs, but do not currently provide that
complete normalisation pipeline for arbitrary input documents.

The Rust layer owns the behaviour that should be consistent across platforms:

- PDF/A-1b, PDF/A-2b, and PDF/A-3b are the only advertised targets because
  those are the conformance levels Ghostscript produces.
- An sRGB ICC profile and PDF/A output intent are supplied on every conversion.
- `PDFACompatibilityPolicy=1` makes incompatibilities fail instead of silently
  producing a questionable output.
- The destination is written through a temporary file and moved into place
  only after validation succeeds.
- A built-in structural check verifies the PDF/A XMP identification, output
  intent, embedded ICC stream, and page count. veraPDF remains the authoritative
  full conformance validator and can be required with `--validate`.

## Standalone releases

Development builds can use `--ghostscript PATH` or a Ghostscript executable on
`PATH`. Release builds embed a platform-specific Ghostscript runtime in the Rust
executable. On first use it is unpacked to a content-addressed user cache and is
then reused. This keeps distribution to one executable without requiring an
installer or a network connection at conversion time.

The release matrix targets Linux x86-64, Windows x86-64, macOS arm64, and macOS
x86-64. Each binary must be built and tested on its target operating system;
Ghostscript's build system does not fully support cross-compilation.

## Licensing boundary

Ghostscript is available under AGPL-3.0-or-later or under a commercial Artifex
license. A standalone binary that embeds the AGPL Ghostscript runtime is
therefore distributed as AGPL-3.0-or-later with corresponding source. An owner
who cannot meet those terms must build against a commercially licensed runtime
or distribute the unbundled CLI and require a separately installed Ghostscript.

