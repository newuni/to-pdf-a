use std::process::ExitCode;

use clap::Parser;
use pdf2pdfa::cli::Cli;

fn main() -> ExitCode {
    let cli = Cli::parse();
    let verbose = cli.verbose;

    match pdf2pdfa::run(cli) {
        Ok(report) => {
            let validation = if report.vera_pdf {
                "structure + veraPDF"
            } else {
                "structure"
            };
            println!(
                "OK: {} (PDF/A-{}b, {} page(s), validation: {})",
                report.output.display(),
                report.part,
                report.pages,
                validation
            );
            if verbose > 0 {
                eprintln!(
                    "Ghostscript {}: {}",
                    report.ghostscript_version,
                    report.ghostscript_program.display()
                );
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(error.exit_code())
        }
    }
}
