use std::{path::Path, process::Command};

use lopdf::{Document, Object, Stream, dictionary};
use pdf2pdfa::cli::{Cli, PdfaPart};

#[test]
fn converts_all_supported_parts_and_passes_verapdf() {
    if !command_succeeds("gs", &["--version"]) || !command_succeeds("verapdf", &["--version"]) {
        eprintln!("skipping integration test: Ghostscript or veraPDF is unavailable");
        return;
    }

    let directory = tempfile::tempdir().expect("temporary directory");
    let input = directory.path().join("source.pdf");
    create_vector_pdf(&input);

    for part in [PdfaPart::One, PdfaPart::Two, PdfaPart::Three] {
        let output = directory
            .path()
            .join(format!("output-{}b.pdf", part.number()));
        let report = pdf2pdfa::run(Cli {
            input: input.clone(),
            output: Some(output.clone()),
            part,
            overwrite: false,
            ghostscript: Some("gs".into()),
            validate: true,
            verapdf: Some("verapdf".into()),
            verbose: 0,
        })
        .unwrap_or_else(|error| panic!("PDF/A-{}b conversion failed: {error}", part.number()));

        assert_eq!(report.pages, 1);
        assert!(report.vera_pdf);
        assert!(output.metadata().expect("output metadata").len() > 0);
    }
}

fn command_succeeds(program: &str, arguments: &[&str]) -> bool {
    Command::new(program)
        .args(arguments)
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn create_vector_pdf(path: &Path) {
    let mut document = Document::with_version("1.4");
    let pages_id = document.new_object_id();
    let content = Stream::new(
        dictionary! {},
        b"q 0.1 0.35 0.8 rg 72 700 180 72 re f Q\n".to_vec(),
    );
    let content_id = document.add_object(content);
    let page_id = document.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        "Resources" => dictionary! {},
        "Contents" => content_id,
    });
    document.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page_id.into()],
            "Count" => 1,
        }),
    );
    let catalog_id = document.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    document.trailer.set("Root", catalog_id);
    document.compress();
    document.save(path).expect("save source PDF");
}
