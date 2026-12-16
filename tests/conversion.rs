use std::{
    env,
    fs::{self, File},
    io::Write as _,
    path::{Path, PathBuf},
    process::Command,
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use pdf2pdfa::cli::{Cli, PdfaPart};

const PROFILES: [(&str, PdfaPart); 3] = [
    ("1b", PdfaPart::One),
    ("2b", PdfaPart::Two),
    ("3b", PdfaPart::Three),
];

#[test]
fn converts_all_supported_parts_and_passes_verapdf() {
    let mut report = ValidationReport::new();
    let directory = tempfile::tempdir().expect("temporary directory");
    let input = directory.path().join("source.pdf");
    materialize_fixture(&input);

    let ghostscript = PathBuf::from("gs");
    let verifier = env::var_os("PDF2PDFA_VERAPDF")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(if cfg!(windows) {
                "verapdf.bat"
            } else {
                "verapdf"
            })
        });

    report.line("PDF/A validation report");
    report.line("=======================");
    report.line("Fixture: tests/fixtures/vector.pdf.b64 (synthetic 1-page vector PDF)");
    report.line(&format!("Ghostscript command: {}", ghostscript.display()));
    report.line(&format!("veraPDF command: {}", verifier.display()));
    if let Ok(image) =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/verapdf-image"))
    {
        report.line(&format!(
            "Shared CI/release validator reference: {}",
            image.trim()
        ));
    }
    report.blank();

    let ghostscript_available = command_succeeds(&ghostscript, &["--version"]);
    let verifier_version = Command::new(&verifier).arg("--version").output();
    let verifier_available = verifier_version
        .as_ref()
        .is_ok_and(|output| output.status.success());
    let allow_local_skip = env::var_os("PDF2PDFA_SKIP_MISSING_TOOLS").is_some();

    if !ghostscript_available || !verifier_available {
        let mut missing = Vec::new();
        if !ghostscript_available {
            missing.push("Ghostscript (`gs --version`)");
        }
        if !verifier_available {
            missing.push("veraPDF (`--version`)");
        }
        let message = format!(
            "missing required validation tool: {}",
            missing.join(" and ")
        );

        if allow_local_skip {
            report.line(&format!(
                "SKIPPED: {message} (PDF2PDFA_SKIP_MISSING_TOOLS is set for local optional execution)"
            ));
            eprintln!("skipping conversion validation test: {message}");
            return;
        }

        report.line(&format!("[FAIL] {message}"));
        panic!(
            "{message}; install the tools or set PDF2PDFA_SKIP_MISSING_TOOLS=1 only for optional local runs"
        );
    }

    let version_output = verifier_version.expect("veraPDF version output");
    let version_text = combined_output(&version_output);
    report.line("veraPDF version:");
    for line in version_text.lines() {
        report.line(&format!("  {line}"));
    }
    report.blank();

    for (flavour, part) in PROFILES {
        let output = directory.path().join(format!("output-{flavour}.pdf"));
        let conversion = pdf2pdfa::run(Cli {
            input: input.clone(),
            output: Some(output.clone()),
            part,
            overwrite: false,
            ghostscript: Some(ghostscript.clone()),
            validate: true,
            verapdf: Some(verifier.clone()),
            verbose: 0,
        });

        let conversion = match conversion {
            Ok(conversion) => conversion,
            Err(error) => {
                report.line(&format!(
                    "[FAIL] PDF/A-{flavour}: conversion or --validate failed: {error}"
                ));
                panic!("PDF/A-{flavour} conversion failed: {error}");
            }
        };
        let canonical_output = fs::canonicalize(&output).expect("canonical output path");
        if conversion.pages != 1 || !conversion.vera_pdf || conversion.output != canonical_output {
            report.line(&format!(
                "[FAIL] PDF/A-{flavour}: unexpected conversion report: pages={}, veraPDF={}, output={}",
                conversion.pages,
                conversion.vera_pdf,
                conversion.output.display()
            ));
            panic!("PDF/A-{flavour} conversion produced an unexpected report");
        }
        if !output.is_file() || fs::metadata(&output).expect("output metadata").len() == 0 {
            report.line(&format!(
                "[FAIL] PDF/A-{flavour}: output is missing or empty: {}",
                output.display()
            ));
            panic!("PDF/A-{flavour} output is missing or empty");
        }

        let verdict = run_verifier(&verifier, &output, flavour);
        if !verdict.passed {
            report.line(&format!(
                "[FAIL] PDF/A-{flavour}: veraPDF --flavour {flavour} rejected the output (status {})",
                verdict.status
            ));
            for line in verdict.output.lines() {
                report.line(&format!("  {line}"));
            }
            panic!("PDF/A-{flavour} output did not pass veraPDF validation");
        }

        report.line(&format!(
            "[PASS] PDF/A-{flavour}: conversion, --validate, and veraPDF --flavour {flavour} succeeded"
        ));
        report.line(&format!("  Output: {}", output.display()));
        for line in verdict.output.lines() {
            report.line(&format!("  {line}"));
        }
        report.blank();
    }

    let negative_control = run_verifier(&verifier, &input, "1b");
    if negative_control.passed {
        report.line(
            "[FAIL] Negative control: unmodified valid PDF unexpectedly passed veraPDF as PDF/A-1b",
        );
        panic!("negative control should fail validation");
    }
    report.line(
        "[PASS] Negative control: unmodified valid PDF rejected by veraPDF --flavour 1b as expected",
    );
    report.line(&format!("  Exit status: {}", negative_control.status));
    for line in negative_control.output.lines() {
        report.line(&format!("  {line}"));
    }
    report.blank();
    report.line("SUMMARY: 3/3 advertised PDF/A profiles passed; 1/1 non-archival negative control rejected.");
}

struct ValidationReport {
    file: File,
}

impl ValidationReport {
    fn new() -> Self {
        let path = env::var_os("PDF2PDFA_VALIDATION_REPORT")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                option_env!("CARGO_TARGET_TMPDIR")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| {
                        Path::new(env!("CARGO_MANIFEST_DIR"))
                            .join("target")
                            .join("tmp")
                    })
                    .join("pdfa-validation-report.txt")
            });
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create validation report directory");
        }
        let file = File::create(&path).expect("create validation report");
        eprintln!("validation report: {}", path.display());
        Self { file }
    }

    fn line(&mut self, text: &str) {
        writeln!(self.file, "{text}").expect("write validation report");
        self.file.flush().expect("flush validation report");
    }

    fn blank(&mut self) {
        self.line("");
    }
}

struct VerifierVerdict {
    passed: bool,
    status: String,
    output: String,
}

fn run_verifier(program: &Path, path: &Path, flavour: &str) -> VerifierVerdict {
    let result = Command::new(program)
        .arg("--format")
        .arg("text")
        .arg("--verbose")
        .arg("--maxfailuresdisplayed")
        .arg("20")
        .arg("--flavour")
        .arg(flavour)
        .arg(path)
        .output()
        .unwrap_or_else(|error| panic!("cannot launch veraPDF ({}): {error}", program.display()));

    let stdout = String::from_utf8_lossy(&result.stdout);
    let stderr = String::from_utf8_lossy(&result.stderr);
    let passed = result.status.success()
        && stdout.lines().any(|line| {
            let upper = line.trim().to_ascii_uppercase();
            upper == "PASS" || upper.starts_with("PASS ")
        });

    let status = result.status.code().map_or_else(
        || result.status.to_string(),
        |code| format!("exit code {code}"),
    );

    VerifierVerdict {
        passed,
        status,
        output: [stdout.trim(), stderr.trim()]
            .into_iter()
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

fn combined_output(output: &std::process::Output) -> String {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    [stdout.trim(), stderr.trim()]
        .into_iter()
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn command_succeeds(program: &Path, arguments: &[&str]) -> bool {
    Command::new(program)
        .args(arguments)
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn materialize_fixture(path: &Path) {
    let encoded = include_str!("fixtures/vector.pdf.b64");
    let pdf = STANDARD
        .decode(encoded.trim())
        .expect("fixture must be valid base64");
    fs::write(path, pdf).expect("write fixture");
}
