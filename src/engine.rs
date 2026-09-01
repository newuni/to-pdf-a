use std::{
    env,
    ffi::{OsStr, OsString},
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::runtime::{self, EmbeddedRuntime};
use crate::{cli::PdfaPart, error::AppError};

#[derive(Debug)]
pub struct Ghostscript {
    program: PathBuf,
    version: String,
    environment: Vec<(OsString, OsString)>,
    _runtime: Option<EmbeddedRuntime>,
}

impl Ghostscript {
    pub fn resolve(explicit: Option<PathBuf>) -> Result<Self, AppError> {
        if let Some(program) = explicit {
            return Self::probe(program, Vec::new(), None);
        }

        if let Some(runtime) = runtime::resolve()? {
            let program = runtime.program.clone();
            let environment = runtime.environment.clone();
            return Self::probe(program, environment, Some(runtime));
        }

        let candidates: &[&str] = if cfg!(windows) {
            &["gswin64c.exe", "gswin32c.exe", "gs.exe"]
        } else {
            &["gs"]
        };

        for candidate in candidates {
            if let Ok(engine) = Self::probe(PathBuf::from(candidate), Vec::new(), None) {
                return Ok(engine);
            }
        }

        Err(AppError::GhostscriptNotFound)
    }

    fn probe(
        program: PathBuf,
        environment: Vec<(OsString, OsString)>,
        runtime: Option<EmbeddedRuntime>,
    ) -> Result<Self, AppError> {
        let result = Command::new(&program)
            .envs(environment.iter().cloned())
            .arg("--version")
            .output()
            .map_err(|source| AppError::GhostscriptLaunch {
                program: program.clone(),
                source,
            })?;

        if !result.status.success() {
            return Err(AppError::GhostscriptFailed {
                status: result.status,
                details: process_details(&result.stdout, &result.stderr),
            });
        }

        let version = String::from_utf8_lossy(&result.stdout).trim().to_owned();
        Ok(Self {
            program,
            version,
            environment,
            _runtime: runtime,
        })
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn program(&self) -> &Path {
        &self.program
    }

    pub fn convert(
        &self,
        input: &Path,
        output: &Path,
        assets_dir: &Path,
        part: PdfaPart,
    ) -> Result<(), AppError> {
        let mut command = Command::new(&self.program);
        command
            .envs(self.environment.iter().cloned())
            .current_dir(assets_dir)
            .arg("-dSAFER")
            .arg("-dBATCH")
            .arg("-dNOPAUSE")
            .arg("-dQUIET")
            .arg("-sDEVICE=pdfwrite")
            .arg(format!("-dPDFA={}", part.number()))
            .arg("-dPDFACompatibilityPolicy=1")
            .arg(format!(
                "-dCompatibilityLevel={}",
                part.compatibility_level()
            ))
            .arg("-sColorConversionStrategy=RGB")
            .arg("-dEmbedAllFonts=true")
            .arg("-dSubsetFonts=true")
            .arg("-dCompressFonts=true")
            .arg("--permit-file-read=srgb.icc")
            .arg(prefixed_os("-sOutputFile=", output.as_os_str()));

        if part != PdfaPart::One {
            command.arg("-sBlendConversionStrategy=Simple");
        }

        command.arg("-f").arg("PDFA_def.ps").arg("-f").arg(input);

        let result = command
            .output()
            .map_err(|source| AppError::GhostscriptLaunch {
                program: self.program.clone(),
                source,
            })?;

        if !result.status.success() {
            return Err(AppError::GhostscriptFailed {
                status: result.status,
                details: process_details(&result.stdout, &result.stderr),
            });
        }

        let metadata = fs::metadata(output).map_err(|source| AppError::Io {
            path: output.to_path_buf(),
            source,
        })?;
        if metadata.len() == 0 {
            return Err(AppError::EmptyOutput);
        }

        Ok(())
    }
}

fn prefixed_os(prefix: &str, value: &OsStr) -> OsString {
    let mut result = OsString::from(prefix);
    result.push(value);
    result
}

fn process_details(stdout: &[u8], stderr: &[u8]) -> String {
    let mut details = String::new();
    for bytes in [stderr, stdout] {
        let text = String::from_utf8_lossy(bytes);
        let text = text.trim();
        if !text.is_empty() {
            if !details.is_empty() {
                details.push_str(" | ");
            }
            details.push_str(text);
        }
    }

    if details.is_empty() {
        details.push_str("no diagnostics were emitted");
    }
    details
}

pub fn resolve_verapdf(explicit: Option<PathBuf>) -> PathBuf {
    explicit
        .or_else(|| env::var_os("PDF2PDFA_VERAPDF").map(PathBuf::from))
        .unwrap_or_else(|| {
            PathBuf::from(if cfg!(windows) {
                "verapdf.bat"
            } else {
                "verapdf"
            })
        })
}
