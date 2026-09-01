# pdf2pdfa

`pdf2pdfa` converts existing PDF documents to PDF/A-1b, PDF/A-2b, or
PDF/A-3b on macOS, Linux, and Windows. The command-line interface is written in
Rust and uses Ghostscript as its document normalisation engine.

## Current development build

```console
cargo build --release
target/release/pdf2pdfa input.pdf
target/release/pdf2pdfa input.pdf output.pdf --part 1
target/release/pdf2pdfa input.pdf --part 3 --overwrite
```

Development builds discover `gs` on `PATH`. A specific executable can be set
with `--ghostscript PATH` or `PDF2PDFA_GHOSTSCRIPT`. Standalone release builds
embed the Ghostscript runtime so end users do not need to install it.

The default output name is `<input>.pdfa.pdf`. Existing output is never replaced
unless `--overwrite` is present, and conversion is committed atomically only
after the built-in PDF/A checks pass.

## Validation

Every conversion checks that the output can be parsed and contains:

- at least one page;
- PDF/A part and level B identification in XMP;
- a PDF/A output intent; and
- an embedded ICC profile stream.

These checks catch packaging and command-line regressions, but they are not a
complete ISO conformance implementation. Install veraPDF and add `--validate`
when a full validation gate is required:

```console
pdf2pdfa input.pdf --validate
```

## Scope

Ghostscript supports PDF/A parts 1 through 3 at conformance level B. This tool
does not claim level A or U output. Encrypted inputs and preservation of digital
signatures are outside the initial scope because conversion rewrites the PDF.

See [the architecture notes](docs/architecture.md) for the engine, packaging,
validation, and licensing decisions.

## License

The project is licensed under AGPL-3.0-or-later. Standalone releases contain an
AGPL Ghostscript runtime. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

