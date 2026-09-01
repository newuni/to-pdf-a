use std::{fs, path::Path, process::Command as ProcessCommand};

use assert_cmd::cargo::cargo_bin_cmd;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use predicates::str::contains;

#[test]
fn command_converts_to_the_default_output_and_refuses_to_clobber_it() {
    if !ghostscript_is_available() {
        eprintln!("skipping CLI conversion test: Ghostscript is unavailable");
        return;
    }

    let directory = tempfile::tempdir().expect("temporary directory");
    let input = directory.path().join("source.pdf");
    materialize_fixture(&input);

    cargo_bin_cmd!("pdf2pdfa")
        .arg(&input)
        .arg("--ghostscript")
        .arg("gs")
        .assert()
        .success()
        .stdout(contains("PDF/A-2b"));

    let output = directory.path().join("source.pdfa.pdf");
    assert!(output.is_file());

    cargo_bin_cmd!("pdf2pdfa")
        .arg(&input)
        .arg("--ghostscript")
        .arg("gs")
        .assert()
        .code(2)
        .stderr(contains("output already exists"));
}

#[test]
fn command_reports_a_missing_input_with_the_usage_exit_code() {
    cargo_bin_cmd!("pdf2pdfa")
        .arg("definitely-missing.pdf")
        .assert()
        .code(2)
        .stderr(contains("input does not exist"));
}

fn ghostscript_is_available() -> bool {
    ProcessCommand::new("gs")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
}

fn materialize_fixture(path: &Path) {
    let encoded = include_str!("fixtures/vector.pdf.b64");
    let pdf = STANDARD
        .decode(encoded.trim())
        .expect("fixture must be valid base64");
    fs::write(path, pdf).expect("write fixture");
}
