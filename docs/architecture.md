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
then reused. This keeps each program self-contained without requiring an
installer or a network connection at conversion time.

Windows also ships a native Win32 front end for users who should not need a
terminal. `PDF2PDFA.exe` provides file selection, drag and drop, profile
selection, overwrite confirmation, conversion status, and an open-folder
action. It calls the same `pdf2pdfa::run` library boundary as the CLI and does
the conversion on a worker thread so the window remains responsive. The
`pdf2pdfa-cli.exe` command remains available for automation and advanced use.

The bundle is a deterministic ZIP included at link time. Extraction rejects
absolute or parent-relative paths, symbolic links, and more than 512 MiB of
declared output. A hash marker makes cache reuse deterministic; a failed or
unwritable cache falls back to a process-lifetime temporary directory. Explicit
`--ghostscript` selection takes precedence over the bundle.

The release matrix targets Linux x86-64, Windows x86-64, macOS arm64, and macOS
x86-64. Each binary must be built and tested on its target operating system;
Ghostscript's build system does not fully support cross-compilation.

Linux is built against musl and both the Rust CLI and Ghostscript are statically
linked. Ghostscript initialization resources remain inside the embedded bundle
because its ROM-file generator is not portable to the release musl toolchain.
macOS compiles those resources into Ghostscript and links only Apple system
libraries with a macOS 11 deployment target. Windows builds the same pinned
source with MSVC, `MAKEDLL=0`, and the static C/C++ runtime; the build fails if
dependency inspection finds a Visual C++ redistributable DLL. Its ICC resources
remain in the embedded bundle. The final release archives also carry the project
license and third-party notice.

The workflow smoke-tests every executable with a restricted `PATH`, which proves
that a system Ghostscript is not being selected accidentally. The graphical
Windows binary exposes a non-interactive smoke mode solely for this native
release check; normal launches always use the window. The Linux result also goes
through veraPDF. Code signing and notarization are intentionally left for a
future release configuration because they require project-owned Apple and
Microsoft signing credentials.

## Licensing boundary

Ghostscript is available under AGPL-3.0-or-later or under a commercial Artifex
license. A standalone binary that embeds the AGPL Ghostscript runtime is
therefore distributed as AGPL-3.0-or-later with corresponding source. An owner
who cannot meet those terms must build against a commercially licensed runtime
or distribute the unbundled CLI and require a separately installed Ghostscript.
