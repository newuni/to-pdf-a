use std::{fs, path::Path};

use base64::{Engine, engine::general_purpose::STANDARD};

use crate::error::AppError;

const SRGB_PROFILE: &str = include_str!("../assets/srgb.icc.b64");

const PDFA_DEFINITION: &str = r#"%!
% Output intent used by pdf2pdfa. The profile is materialized beside this file.
/ICCProfile (srgb.icc) def

[/_objdef {icc_PDFA} /type /stream /OBJ pdfmark
[{icc_PDFA} << /N 3 >> /PUT pdfmark
[{icc_PDFA} ICCProfile (r) file /PUT pdfmark

[/_objdef {OutputIntent_PDFA} /type /dict /OBJ pdfmark
[{OutputIntent_PDFA} <<
  /Type /OutputIntent
  /S /GTS_PDFA1
  /DestOutputProfile {icc_PDFA}
  /OutputConditionIdentifier (sRGB IEC61966-2.1)
  /Info (sRGB IEC61966-2.1)
>> /PUT pdfmark
[{Catalog} << /OutputIntents [ {OutputIntent_PDFA} ] >> /PUT pdfmark
"#;

pub fn materialize_assets(directory: &Path) -> Result<(), AppError> {
    let profile = STANDARD
        .decode(SRGB_PROFILE.trim())
        .map_err(|error| AppError::Profile(error.to_string()))?;

    fs::write(directory.join("srgb.icc"), profile).map_err(|source| AppError::Io {
        path: directory.join("srgb.icc"),
        source,
    })?;
    fs::write(directory.join("PDFA_def.ps"), PDFA_DEFINITION).map_err(|source| AppError::Io {
        path: directory.join("PDFA_def.ps"),
        source,
    })?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_profile_has_an_icc_header() {
        let bytes = STANDARD
            .decode(SRGB_PROFILE.trim())
            .expect("embedded profile should decode");

        assert!(bytes.len() >= 128);
        assert_eq!(&bytes[36..40], b"acsp");
    }
}
