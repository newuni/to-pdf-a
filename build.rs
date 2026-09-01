use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=PDF2PDFA_GS_BUNDLE");

    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo must set OUT_DIR"))
        .join("bundled_ghostscript.rs");
    let generated = match env::var_os("PDF2PDFA_GS_BUNDLE") {
        Some(bundle) => {
            let bundle = fs::canonicalize(&bundle).unwrap_or_else(|error| {
                panic!(
                    "PDF2PDFA_GS_BUNDLE does not point to a readable file ({}): {error}",
                    PathBuf::from(bundle).display()
                )
            });
            if !bundle.is_file() {
                panic!("PDF2PDFA_GS_BUNDLE is not a file: {}", bundle.display());
            }
            println!("cargo:rerun-if-changed={}", bundle.display());
            format!(
                "pub(crate) static BUNDLED_GHOSTSCRIPT: Option<&'static [u8]> = \
                 Some(include_bytes!({:?}));\n",
                bundle.to_string_lossy()
            )
        }
        None => "pub(crate) static BUNDLED_GHOSTSCRIPT: Option<&'static [u8]> = None;\n".to_owned(),
    };

    fs::write(output, generated).expect("write bundled Ghostscript module");
}
