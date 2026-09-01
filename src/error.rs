use std::{io, path::PathBuf, process::ExitStatus};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("input does not exist: {0}")]
    InputMissing(PathBuf),

    #[error("input is not a regular file: {0}")]
    InputNotFile(PathBuf),

    #[error("input does not have a PDF header: {0}")]
    InvalidPdfHeader(PathBuf),

    #[error("input and output resolve to the same file: {0}")]
    SameInputAndOutput(PathBuf),

    #[error("output already exists (use --overwrite to replace it): {0}")]
    OutputExists(PathBuf),

    #[error("output path has no file name: {0}")]
    InvalidOutput(PathBuf),

    #[error("Ghostscript was not found; use a standalone release or pass --ghostscript PATH")]
    GhostscriptNotFound,

    #[error("failed to run Ghostscript at {program}: {source}")]
    GhostscriptLaunch {
        program: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("Ghostscript failed with {status}: {details}")]
    GhostscriptFailed { status: ExitStatus, details: String },

    #[error("Ghostscript did not create a non-empty output document")]
    EmptyOutput,

    #[error("bundled Ghostscript runtime is invalid: {0}")]
    RuntimeArchive(String),

    #[error("could not prepare bundled Ghostscript at {path}: {source}")]
    RuntimeIo {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("built-in PDF/A check failed: {0}")]
    PdfaValidation(String),

    #[error("veraPDF was requested but could not be started: {0}")]
    VeraPdfLaunch(#[source] io::Error),

    #[error("veraPDF rejected the output: {0}")]
    VeraPdfFailed(String),

    #[error("could not write output {path}: {source}")]
    OutputWrite {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("I/O error while processing {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("internal profile error: {0}")]
    Profile(String),
}

impl AppError {
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::InputMissing(_)
            | Self::InputNotFile(_)
            | Self::InvalidPdfHeader(_)
            | Self::SameInputAndOutput(_)
            | Self::OutputExists(_)
            | Self::InvalidOutput(_) => 2,
            Self::GhostscriptNotFound
            | Self::GhostscriptLaunch { .. }
            | Self::RuntimeArchive(_)
            | Self::RuntimeIo { .. } => 3,
            Self::GhostscriptFailed { .. } | Self::EmptyOutput => 4,
            Self::PdfaValidation(_) | Self::VeraPdfLaunch(_) | Self::VeraPdfFailed(_) => 5,
            Self::OutputWrite { .. } | Self::Io { .. } | Self::Profile(_) => 1,
        }
    }
}
