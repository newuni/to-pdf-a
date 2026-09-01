pub mod cli;
mod engine;
mod error;
mod pdfa;
mod runtime;
mod validation;

use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};

use cli::{Cli, PdfaPart};
use engine::{Ghostscript, resolve_verapdf};
pub use error::AppError;
use tempfile::{Builder, TempPath};
use validation::{validate_structure, validate_with_verapdf};

#[derive(Debug)]
pub struct ConversionReport {
    pub output: PathBuf,
    pub part: PdfaPart,
    pub pages: usize,
    pub ghostscript_version: String,
    pub ghostscript_program: PathBuf,
    pub vera_pdf: bool,
}

pub fn run(cli: Cli) -> Result<ConversionReport, AppError> {
    let input = prepare_input(&cli.input)?;
    let output = prepare_output(&input, cli.output.as_deref(), cli.overwrite)?;
    let engine = Ghostscript::resolve(cli.ghostscript)?;

    let assets = tempfile::tempdir().map_err(|source| AppError::Io {
        path: std::env::temp_dir(),
        source,
    })?;
    pdfa::materialize_assets(assets.path())?;

    let temporary = temporary_output(&output)?;
    engine.convert(&input, &temporary, assets.path(), cli.part)?;
    let pages = validate_structure(&temporary, cli.part)?;

    if cli.validate {
        let verapdf = resolve_verapdf(cli.verapdf);
        validate_with_verapdf(&verapdf, &temporary, cli.part)?;
    }

    persist_output(temporary, &output, cli.overwrite)?;

    Ok(ConversionReport {
        output,
        part: cli.part,
        pages,
        ghostscript_version: engine.version().to_owned(),
        ghostscript_program: engine.program().to_path_buf(),
        vera_pdf: cli.validate,
    })
}

fn prepare_input(path: &Path) -> Result<PathBuf, AppError> {
    if !path.exists() {
        return Err(AppError::InputMissing(path.to_path_buf()));
    }
    if !path.is_file() {
        return Err(AppError::InputNotFile(path.to_path_buf()));
    }

    let canonical = fs::canonicalize(path).map_err(|source| AppError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut file = File::open(&canonical).map_err(|source| AppError::Io {
        path: canonical.clone(),
        source,
    })?;
    let mut header = [0_u8; 1024];
    let read = file.read(&mut header).map_err(|source| AppError::Io {
        path: canonical.clone(),
        source,
    })?;
    if !header[..read].windows(5).any(|window| window == b"%PDF-") {
        return Err(AppError::InvalidPdfHeader(canonical));
    }

    Ok(canonical)
}

fn prepare_output(
    input: &Path,
    requested: Option<&Path>,
    overwrite: bool,
) -> Result<PathBuf, AppError> {
    let requested = requested
        .map(Path::to_path_buf)
        .unwrap_or_else(|| default_output_path(input));
    let file_name = requested
        .file_name()
        .ok_or_else(|| AppError::InvalidOutput(requested.clone()))?
        .to_owned();
    let parent = requested
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|source| AppError::OutputWrite {
        path: requested.clone(),
        source,
    })?;
    let parent = fs::canonicalize(parent).map_err(|source| AppError::OutputWrite {
        path: requested.clone(),
        source,
    })?;
    let output = parent.join(file_name);

    if output.exists() {
        let canonical_output = fs::canonicalize(&output).map_err(|source| AppError::Io {
            path: output.clone(),
            source,
        })?;
        if canonical_output == input {
            return Err(AppError::SameInputAndOutput(output));
        }
        if !overwrite {
            return Err(AppError::OutputExists(output));
        }
    } else if output == input {
        return Err(AppError::SameInputAndOutput(output));
    }

    Ok(output)
}

pub fn default_output_path(input: &Path) -> PathBuf {
    let parent = input.parent().unwrap_or_else(|| Path::new(""));
    let stem = input
        .file_stem()
        .or_else(|| input.file_name())
        .unwrap_or_else(|| std::ffi::OsStr::new("output"));
    let mut name = stem.to_os_string();
    name.push(".pdfa.pdf");
    parent.join(name)
}

fn temporary_output(output: &Path) -> Result<TempPath, AppError> {
    let parent = output.parent().unwrap_or_else(|| Path::new("."));
    Builder::new()
        .prefix(".pdf2pdfa-")
        .suffix(".pdf")
        .tempfile_in(parent)
        .map(|file| file.into_temp_path())
        .map_err(|source| AppError::OutputWrite {
            path: output.to_path_buf(),
            source,
        })
}

fn persist_output(temporary: TempPath, output: &Path, overwrite: bool) -> Result<(), AppError> {
    let result = if overwrite {
        temporary.persist(output)
    } else {
        temporary.persist_noclobber(output)
    };
    result.map_err(|error| AppError::OutputWrite {
        path: output.to_path_buf(),
        source: error.error,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_name_replaces_pdf_suffix_without_duplication() {
        assert_eq!(
            default_output_path(Path::new("reports/input.pdf")),
            PathBuf::from("reports/input.pdfa.pdf")
        );
    }

    #[test]
    fn default_name_handles_uppercase_suffix() {
        assert_eq!(
            default_output_path(Path::new("INPUT.PDF")),
            PathBuf::from("INPUT.pdfa.pdf")
        );
    }
}
