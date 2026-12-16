# pdf2pdfa

`pdf2pdfa` converts existing PDF documents to PDF/A-1b, PDF/A-2b, or
PDF/A-3b on macOS, Linux, and Windows. The standalone executables include
Ghostscript, so there is no installer, package manager, Java runtime, or
network access required for conversion.

## What is PDF/A, and why is it important?

PDF/A is the ISO-standardized archival subset of PDF (ISO 19005). It is
designed so a document can still be opened and rendered consistently years or
decades after the software and systems that created it have disappeared. A
conforming PDF/A file carries the resources needed for reliable reproduction,
such as embedded fonts, device-independent color information, and standardized
metadata, while restricting features that depend on external or changing
state.

That makes PDF/A particularly useful for documents that must remain readable,
portable, and self-contained over the long term, including:

- public-sector and regulated records;
- contracts, invoices, and compliance evidence;
- institutional archives, libraries, and research material.

This tool produces B-level conformance, which focuses on preserving the visual
appearance of a document. PDF/A-1b is the most conservative option, PDF/A-2b
supports newer PDF features and is the default, and PDF/A-3b additionally
allows arbitrary files to be embedded. PDF/A improves long-term preservation,
but it does not by itself prove authenticity, provide accessibility semantics,
or replace authoritative validation with a tool such as veraPDF.

## Download and run

Download the archive for the computer and `SHA256SUMS` from the latest GitHub
release:

| System | Release archive |
| --- | --- |
| Linux x86-64 | `pdf2pdfa-linux-x86_64.tar.gz` |
| macOS 11+ Apple silicon | `pdf2pdfa-macos-aarch64.tar.gz` |
| macOS 11+ Intel | `pdf2pdfa-macos-x86_64.tar.gz` |
| Windows x86-64 | `pdf2pdfa-windows-x86_64.zip` |

Verify the downloaded archive against `SHA256SUMS` before extracting or running
it.

On Linux x86-64:

```console
sha256sum -c --ignore-missing SHA256SUMS
tar -xzf pdf2pdfa-linux-x86_64.tar.gz
./pdf2pdfa input.pdf
```

On macOS 11+ Apple silicon:

```console
shasum -a 256 -c --ignore-missing SHA256SUMS
tar -xzf pdf2pdfa-macos-aarch64.tar.gz
./pdf2pdfa input.pdf
```

On macOS 11+ Intel:

```console
shasum -a 256 -c --ignore-missing SHA256SUMS
tar -xzf pdf2pdfa-macos-x86_64.tar.gz
./pdf2pdfa input.pdf
```

On Windows, verify the ZIP and extract it:

```powershell
$expected = ((Get-Content .\SHA256SUMS | Where-Object { $_ -like '*pdf2pdfa-windows-x86_64.zip' }) -split '\s+')[0]
if ((Get-FileHash .\pdf2pdfa-windows-x86_64.zip -Algorithm SHA256).Hash -ne $expected.ToUpper()) { throw 'SHA-256 mismatch' }
Expand-Archive pdf2pdfa-windows-x86_64.zip -DestinationPath pdf2pdfa
```

Then double-click `pdf2pdfa\PDF2PDFA.exe`. Select a PDF or drag it onto the
window, keep the recommended PDF/A-2b profile unless another part is required,
and choose **Convertir**. The output is written beside the original document as
`<name>.pdfa.pdf`.

Advanced users can keep using PowerShell with the included CLI:

```powershell
.\pdf2pdfa\pdf2pdfa-cli.exe input.pdf
```

Release binaries are not code-signed yet. Verify `SHA256SUMS` before running a
download; macOS Gatekeeper or Windows SmartScreen may therefore ask for an
extra confirmation.

## Usage

```console
pdf2pdfa input.pdf
pdf2pdfa input.pdf archive.pdf --part 1
pdf2pdfa input.pdf --part 3 --overwrite
pdf2pdfa input.pdf --validate
```

The default is PDF/A-2b and an output named `<input>.pdfa.pdf`. The command does
not replace an existing file unless `--overwrite` is present. It writes through
a temporary file and moves the result into place only after its checks pass.

Run `pdf2pdfa --help` for all options. `--ghostscript PATH` overrides the
included engine, and `--verapdf PATH` selects the validator used by
`--validate`.

## Validation

Every conversion checks that the result parses and contains at least one page,
the requested PDF/A part and B conformance in XMP, a PDF/A output intent, and an
embedded ICC profile. These checks catch conversion and packaging failures;
they are deliberately not presented as a full ISO conformance implementation.

For an authoritative gate, install veraPDF separately and use `--validate`.
veraPDF is optional and is not included because that would add a Java runtime
and substantially increase the standalone download.

## First-run cache

The executable extracts its included Ghostscript runtime once into a
content-addressed user cache and reuses it on later runs:

- macOS: `~/Library/Caches/pdf2pdfa/ghostscript/`
- Linux: `${XDG_CACHE_HOME:-~/.cache}/pdf2pdfa/ghostscript/`
- Windows: `%LOCALAPPDATA%\pdf2pdfa\ghostscript\`

Set `PDF2PDFA_CACHE_DIR` to choose another location. The cache is safe to remove;
the next conversion recreates it.

## Development

Rust 1.88 or newer is required. A normal development build uses `gs` from
`PATH`:

```console
cargo build
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
```

The conversion integration test requires `gs` and `verapdf`, converts the
synthetic fixture to PDF/A-1b, PDF/A-2b, and PDF/A-3b, checks a negative
control, and writes `target/tmp/pdfa-validation-report.txt` (or the path in
`PDF2PDFA_VALIDATION_REPORT`). Set `PDF2PDFA_SKIP_MISSING_TOOLS=1` only for
optional local runs without those tools. CI always runs the mandatory gate with
the pinned veraPDF container referenced by `scripts/verapdf-image`.

The release workflow builds a pinned platform runtime, embeds it through
`PDF2PDFA_GS_BUNDLE`, tests that every packaged executable works with a
restricted `PATH`, and publishes checksums plus the corresponding Ghostscript
source. The Windows archive contains the native `PDF2PDFA.exe` interface and
the `pdf2pdfa-cli.exe` command. Linux uses static musl binaries so it does not
inherit the build runner's glibc version; both macOS architectures set a macOS
11 deployment target.

## Scope and license

Only PDF/A-1b, PDF/A-2b, and PDF/A-3b are advertised. Level A/U, encrypted
inputs, and preservation of digital signatures are outside the current scope;
conversion necessarily rewrites the PDF.

The project is AGPL-3.0-or-later because standalone releases contain AGPL
Ghostscript. A commercial Artifex license is the alternative for distributors
who cannot comply with the AGPL. See [the architecture notes](docs/architecture.md)
and [third-party notices](THIRD_PARTY_NOTICES.md).
