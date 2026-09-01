use std::path::PathBuf;

use clap::{ArgAction, Parser, ValueEnum};

/// Convert a PDF document to PDF/A-1b, PDF/A-2b, or PDF/A-3b.
#[derive(Debug, Parser)]
#[command(
    name = "pdf2pdfa",
    version,
    about,
    long_about = None,
    after_help = "The built-in check verifies PDF/A identification and output intent. \
Use --validate to additionally require a successful veraPDF validation."
)]
pub struct Cli {
    /// Source PDF document.
    #[arg(value_name = "INPUT")]
    pub input: PathBuf,

    /// Destination PDF. Defaults to <input>.pdfa.pdf.
    #[arg(value_name = "OUTPUT")]
    pub output: Option<PathBuf>,

    /// PDF/A standard part. Ghostscript produces conformance level B.
    #[arg(
        short = 'p',
        long = "part",
        visible_alias = "flavor",
        default_value = "2",
        value_name = "1|2|3"
    )]
    pub part: PdfaPart,

    /// Replace OUTPUT if it already exists.
    #[arg(short, long)]
    pub overwrite: bool,

    /// Ghostscript executable to use instead of the bundled runtime.
    #[arg(
        long,
        env = "PDF2PDFA_GHOSTSCRIPT",
        value_name = "PATH",
        hide_env_values = true
    )]
    pub ghostscript: Option<PathBuf>,

    /// Require full conformance validation with veraPDF.
    #[arg(long)]
    pub validate: bool,

    /// veraPDF executable to use with --validate.
    #[arg(
        long = "verapdf",
        env = "PDF2PDFA_VERAPDF",
        value_name = "PATH",
        requires = "validate",
        hide_env_values = true
    )]
    pub verapdf: Option<PathBuf>,

    /// Show engine and validation details.
    #[arg(short, long, action = ArgAction::Count)]
    pub verbose: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
pub enum PdfaPart {
    #[value(name = "1", alias = "1b")]
    One,
    #[value(name = "2", alias = "2b")]
    Two,
    #[value(name = "3", alias = "3b")]
    Three,
}

impl PdfaPart {
    pub const fn number(self) -> u8 {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Three => 3,
        }
    }

    pub const fn compatibility_level(self) -> &'static str {
        match self {
            Self::One => "1.4",
            Self::Two | Self::Three => "1.7",
        }
    }

    pub fn flavour(self) -> String {
        format!("{}b", self.number())
    }
}

impl std::fmt::Display for PdfaPart {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.number().fmt(formatter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn accepts_numeric_and_conformance_aliases() {
        let numeric = Cli::try_parse_from(["pdf2pdfa", "in.pdf", "--part", "3"])
            .expect("numeric part should parse");
        let alias = Cli::try_parse_from(["pdf2pdfa", "in.pdf", "--part", "1b"])
            .expect("conformance alias should parse");

        assert_eq!(numeric.part, PdfaPart::Three);
        assert_eq!(alias.part, PdfaPart::One);
    }

    #[test]
    fn rejects_unsupported_conformance_levels() {
        let error = Cli::try_parse_from(["pdf2pdfa", "in.pdf", "--part", "2u"])
            .expect_err("level U must not be advertised");

        assert!(error.to_string().contains("invalid value '2u'"));
    }
}
