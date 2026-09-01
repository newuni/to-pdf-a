use std::{path::Path, process::Command};

use lopdf::{Dictionary, Document, Object};

use crate::{cli::PdfaPart, error::AppError};

const PDFA_ID_NAMESPACE: &str = "http://www.aiim.org/pdfa/ns/id/";

pub fn validate_structure(path: &Path, expected: PdfaPart) -> Result<usize, AppError> {
    let document = Document::load(path)
        .map_err(|error| AppError::PdfaValidation(format!("cannot parse output: {error}")))?;
    let pages = document.get_pages().len();
    if pages == 0 {
        return Err(AppError::PdfaValidation(
            "output contains no pages".to_owned(),
        ));
    }

    let catalog = document
        .catalog()
        .map_err(|error| AppError::PdfaValidation(format!("catalog is missing: {error}")))?;
    validate_output_intent(&document, catalog)?;
    validate_xmp(&document, catalog, expected)?;

    Ok(pages)
}

fn validate_output_intent(document: &Document, catalog: &Dictionary) -> Result<(), AppError> {
    let intents = catalog
        .get(b"OutputIntents")
        .map_err(|_| AppError::PdfaValidation("catalog has no OutputIntents".to_owned()))?;
    let intents = dereference(document, intents)?
        .as_array()
        .map_err(|_| AppError::PdfaValidation("OutputIntents is not an array".to_owned()))?;
    let first = intents
        .first()
        .ok_or_else(|| AppError::PdfaValidation("OutputIntents is empty".to_owned()))?;
    let intent = dereference(document, first)?
        .as_dict()
        .map_err(|_| AppError::PdfaValidation("output intent is not a dictionary".to_owned()))?;

    let subtype = intent
        .get(b"S")
        .map_err(|_| AppError::PdfaValidation("output intent has no S entry".to_owned()))?;
    if subtype.as_name().ok() != Some(b"GTS_PDFA1".as_slice()) {
        return Err(AppError::PdfaValidation(
            "output intent is not marked GTS_PDFA1".to_owned(),
        ));
    }

    let profile = intent.get(b"DestOutputProfile").map_err(|_| {
        AppError::PdfaValidation("output intent has no embedded ICC profile".to_owned())
    })?;
    dereference(document, profile)?
        .as_stream()
        .map_err(|_| AppError::PdfaValidation("ICC profile is not a stream".to_owned()))?;

    Ok(())
}

fn validate_xmp(
    document: &Document,
    catalog: &Dictionary,
    expected: PdfaPart,
) -> Result<(), AppError> {
    let metadata = catalog
        .get(b"Metadata")
        .map_err(|_| AppError::PdfaValidation("catalog has no XMP metadata".to_owned()))?;
    let stream = dereference(document, metadata)?
        .as_stream()
        .map_err(|_| AppError::PdfaValidation("XMP metadata is not a stream".to_owned()))?;
    let bytes = stream
        .decompressed_content()
        .map_err(|error| AppError::PdfaValidation(format!("cannot decode XMP: {error}")))?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|error| AppError::PdfaValidation(format!("XMP is not UTF-8: {error}")))?;
    let xml = roxmltree::Document::parse(text)
        .map_err(|error| AppError::PdfaValidation(format!("XMP is invalid XML: {error}")))?;

    let part = xmp_pdfa_id(&xml, "part");
    let conformance = xmp_pdfa_id(&xml, "conformance");

    if part != Some(expected.number().to_string().as_str()) {
        return Err(AppError::PdfaValidation(format!(
            "XMP identifies PDF/A part {:?}, expected {}",
            part,
            expected.number()
        )));
    }
    if conformance.map(str::to_ascii_uppercase).as_deref() != Some("B") {
        return Err(AppError::PdfaValidation(format!(
            "XMP identifies conformance {:?}, expected B",
            conformance
        )));
    }

    Ok(())
}

fn xmp_pdfa_id<'a>(xml: &'a roxmltree::Document<'a>, name: &str) -> Option<&'a str> {
    xml.descendants().find_map(|node| {
        if !node.is_element() {
            return None;
        }

        if node.tag_name().name() == name && node.tag_name().namespace() == Some(PDFA_ID_NAMESPACE)
        {
            return node.text().map(str::trim);
        }

        node.attributes()
            .find(|attribute| {
                attribute.name() == name && attribute.namespace() == Some(PDFA_ID_NAMESPACE)
            })
            .map(|attribute| attribute.value().trim())
    })
}

fn dereference<'a>(document: &'a Document, object: &'a Object) -> Result<&'a Object, AppError> {
    match object {
        Object::Reference(id) => document.get_object(*id).map_err(|error| {
            AppError::PdfaValidation(format!("broken indirect reference: {error}"))
        }),
        other => Ok(other),
    }
}

pub fn validate_with_verapdf(
    program: &Path,
    path: &Path,
    expected: PdfaPart,
) -> Result<(), AppError> {
    let result = Command::new(program)
        .arg("--format")
        .arg("text")
        .arg("--verbose")
        .arg("--maxfailuresdisplayed")
        .arg("20")
        .arg("--flavour")
        .arg(expected.flavour())
        .arg(path)
        .output()
        .map_err(AppError::VeraPdfLaunch)?;

    let stdout = String::from_utf8_lossy(&result.stdout);
    let stderr = String::from_utf8_lossy(&result.stderr);
    let passed = result.status.success()
        && stdout.lines().any(|line| {
            let upper = line.trim().to_ascii_uppercase();
            upper == "PASS" || upper.starts_with("PASS ")
        });

    if !passed {
        let details = [stderr.trim(), stdout.trim()]
            .into_iter()
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join(" | ");
        return Err(AppError::VeraPdfFailed(if details.is_empty() {
            "no diagnostics were emitted".to_owned()
        } else {
            details
        }));
    }

    Ok(())
}
