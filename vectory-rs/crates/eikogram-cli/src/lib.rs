//! # eikogram-cli — the `eikogram` command
//!
//! The eikogram command-line tool (eikogram/eikogram-svg-ruby#177).
//! `eikogram validate FILE...` detects a file's format from its bytes
//! (SVG, PDF, CGM, EMF, PostScript/EPS, PNG) and runs the format's Rust
//! conformance lens through `claricle::conform`:
//!
//! | format | Rust lens (via `claricle::conform`) | profiles |
//! |---|---|---|
//! | `svg` | `eikogram-svg::conform` | `svg_2_secure_static` (default), `svg-secure-static` |
//! | `pdf` | `eikogram-pdf::conform` | `pdfa4`, `pdfua2`, `wtpdf`; default `structural` |
//! | `cgm` | `eikogram-cgm::conform` | `webcgm21` (default) |
//! | `emf` | `claricle::emf_conform` | `emf` (default), `emf-strict`, `emf-tolerant` |
//! | `postscript` | `eikogram-ps::conform` | `postscript-level-1`, `postscript-level-2`, `postscript-level-3`; default resolves the document's `%%LanguageLevel` |
//! | `png` | `claricle::png_conform` | `png` (default), `png-1.2`, `png1` |
//!
//! WMF has no Rust conform lens in the hub and is not detected; WMF bytes
//! answer `format not detected` and exit 2.
//!
//! The hub's error variants map to the CLI's report model: `Decode` is a
//! nonconformant report carrying a `<format>.parse` diagnostic,
//! `UnknownProfile` and `NoConformLens` are could-not-validate reports
//! (exit 2). A diagnostics-v1 report's errors decide conformant (0) or
//! nonconformant (1); warnings do not fail a file.
//!
//! ## Exit codes
//!
//! * `0` — every file validated conformant (warnings do not fail a file)
//! * `1` — at least one file is nonconformant
//! * `2` — the command could not validate: usage error, unreadable file,
//!   undetected format, unknown profile, or no Rust validator for the format

use std::fmt::Write as _;

/// The formats the CLI detects from content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Svg,
    Pdf,
    Cgm,
    Emf,
    PostScript,
    Png,
}

impl Format {
    /// Every format, in the order `eikogram formats` prints them.
    pub const ALL: [Format; 6] = [
        Format::Svg,
        Format::Pdf,
        Format::Cgm,
        Format::Emf,
        Format::PostScript,
        Format::Png,
    ];

    /// The format's report name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Format::Svg => "svg",
            Format::Pdf => "pdf",
            Format::Cgm => "cgm",
            Format::Emf => "emf",
            Format::PostScript => "postscript",
            Format::Png => "png",
        }
    }

    /// The file extensions the format commonly carries.
    #[must_use]
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Format::Svg => &["svg"],
            Format::Pdf => &["pdf"],
            Format::Cgm => &["cgm"],
            Format::Emf => &["emf"],
            Format::PostScript => &["ps", "eps"],
            Format::Png => &["png"],
        }
    }

    /// The Rust conformance lens the hub composes for this format, when the
    /// hub has one.
    #[must_use]
    pub fn rust_validator(self) -> Option<&'static str> {
        match self {
            Format::Svg => Some("eikogram-svg::conform"),
            Format::Pdf => Some("eikogram-pdf::conform"),
            Format::Cgm => Some("eikogram-cgm::conform"),
            Format::Emf => Some("claricle::emf_conform"),
            Format::PostScript => Some("eikogram-ps::conform"),
            Format::Png => Some("claricle::png_conform"),
        }
    }

    /// The Rust crate that carries this format's conformance lens.
    #[must_use]
    pub fn rust_crate(self) -> &'static str {
        match self {
            Format::Svg => "eikogram-svg",
            Format::Pdf => "eikogram-pdf",
            Format::Cgm => "eikogram-cgm",
            Format::Emf => "claricle",
            Format::PostScript => "eikogram-ps",
            Format::Png => "claricle",
        }
    }

    /// The Ruby gem that carries this format's validator.
    #[must_use]
    pub fn ruby_validator(self) -> &'static str {
        match self {
            Format::Svg => "eikogram-svg-conform",
            Format::Pdf => "eikogram-pdf",
            Format::Cgm => "eikogram-cgm",
            Format::Emf => "eikogram-emf",
            Format::PostScript => "eikogram-ps",
            Format::Png => "claricle",
        }
    }

    /// The format's counterpart on the hub boundary, the input to
    /// `claricle::conform`.
    #[must_use]
    pub fn hub_format(self) -> claricle::Format {
        match self {
            Format::Svg => claricle::Format::Svg,
            Format::Pdf => claricle::Format::Pdf,
            Format::Cgm => claricle::Format::Cgm,
            Format::Emf => claricle::Format::Emf,
            Format::PostScript => claricle::Format::Ps,
            Format::Png => claricle::Format::Png,
        }
    }

    /// The report name of the hub's default profile when `--profile` is
    /// omitted. PostScript's default is resolved from the document's
    /// `%%LanguageLevel` header and reported from the hub's report.
    fn default_profile(self) -> &'static str {
        match self {
            Format::Svg => "svg_2_secure_static",
            Format::Pdf => "structural",
            Format::Cgm => "webcgm21",
            Format::Emf => "emf",
            Format::PostScript => "postscript-level-3",
            Format::Png => "png",
        }
    }
}

/// One named conformance profile a Rust validator accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Profile {
    pub format: Format,
    pub name: &'static str,
    pub description: &'static str,
}

/// Every profile the Rust conformance lenses accept, mirroring the hub's
/// `conform_profiles` list per format.
pub const PROFILES: [Profile; 15] = [
    Profile {
        format: Format::Svg,
        name: "svg_2_secure_static",
        description: "SVG 2 secure static mode (default)",
    },
    Profile {
        format: Format::Svg,
        name: "svg-secure-static",
        description: "Alias of svg_2_secure_static",
    },
    Profile {
        format: Format::Pdf,
        name: "pdfa4",
        description: "PDF/A-4 (ISO 19005-4:2020)",
    },
    Profile {
        format: Format::Pdf,
        name: "pdfua2",
        description: "PDF/UA-2 (ISO 14289-2:2024)",
    },
    Profile {
        format: Format::Pdf,
        name: "wtpdf",
        description: "WTPDF 1.0 (Well-Tagged PDF)",
    },
    Profile {
        format: Format::Cgm,
        name: "webcgm21",
        description: "WebCGM 2.1 profile of ISO/IEC 8632 (default)",
    },
    Profile {
        format: Format::Emf,
        name: "emf",
        description: "EMF structural profile (MS-EMF, default)",
    },
    Profile {
        format: Format::Emf,
        name: "emf-strict",
        description: "EMF strict profile (MS-EMF)",
    },
    Profile {
        format: Format::Emf,
        name: "emf-tolerant",
        description: "EMF tolerant profile (MS-EMF)",
    },
    Profile {
        format: Format::PostScript,
        name: "postscript-level-1",
        description: "PostScript Language Level 1",
    },
    Profile {
        format: Format::PostScript,
        name: "postscript-level-2",
        description: "PostScript Language Level 2",
    },
    Profile {
        format: Format::PostScript,
        name: "postscript-level-3",
        description: "PostScript Language Level 3",
    },
    Profile {
        format: Format::Png,
        name: "png",
        description: "PNG 1.2 profile (ISO/IEC 15948:2004, default)",
    },
    Profile {
        format: Format::Png,
        name: "png-1.2",
        description: "Alias of png",
    },
    Profile {
        format: Format::Png,
        name: "png1",
        description: "Alias of png",
    },
];

/// The profile `name` for `format`, if the Rust validators define it.
#[must_use]
pub fn profile_for(format: Format, name: &str) -> Option<&'static Profile> {
    PROFILES
        .iter()
        .find(|profile| profile.format == format && profile.name == name)
}

/// How serious one diagnostic is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        }
    }
}

/// One validator (or parse) diagnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: String,
    pub severity: Severity,
    pub message: String,
    /// Byte offset of the finding, when the validator reports one.
    pub offset: Option<usize>,
}

/// The verdict for one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The validator ran and reported no errors.
    Conformant,
    /// The validator ran and reported at least one error.
    Nonconformant,
    /// The format was detected but Rust has no validator for it.
    NoValidator,
    /// The file could not be validated at all (I/O, undetected format,
    /// unknown profile).
    Error,
}

impl Status {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Status::Conformant => "conformant",
            Status::Nonconformant => "nonconformant",
            Status::NoValidator => "no_validator",
            Status::Error => "error",
        }
    }

    #[must_use]
    pub fn exit_code(self) -> u8 {
        match self {
            Status::Conformant => 0,
            Status::Nonconformant => 1,
            Status::NoValidator | Status::Error => 2,
        }
    }
}

/// The report for one validated file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileReport {
    pub path: String,
    pub format: Option<Format>,
    pub profile: Option<String>,
    pub status: Status,
    pub diagnostics: Vec<Diagnostic>,
    /// Why the report says what it says (error cause, no-validator note).
    pub note: Option<String>,
}

impl FileReport {
    /// A report for a file whose validation could not run.
    #[must_use]
    pub fn error(
        path: &str,
        format: Option<Format>,
        profile: Option<String>,
        note: String,
    ) -> Self {
        Self {
            path: path.to_string(),
            format,
            profile,
            status: Status::Error,
            diagnostics: Vec::new(),
            note: Some(note),
        }
    }

    #[must_use]
    pub fn count(&self, severity: Severity) -> usize {
        self.diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == severity)
            .count()
    }
}

/// The process exit code for a batch of reports: 2 if any validation
/// could not run, else 1 if any file is nonconformant, else 0.
#[must_use]
pub fn exit_code(reports: &[FileReport]) -> u8 {
    reports
        .iter()
        .map(|report| report.status.exit_code())
        .max()
        .unwrap_or(0)
}

/// The most bytes the SVG probe reads looking for the root element.
const SVG_PROLOG_BYTES: usize = 8192;

/// The PNG file signature (8 bytes).
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

/// The DOS EPS binary-wrapper signature.
const DOS_EPS_SIGNATURE: [u8; 4] = [0xC5, 0xD0, 0xD3, 0xC6];

/// Detect a format from the leading bytes. `None` means no supported
/// format matched. WMF is not detected: the hub has no WMF conform lens.
#[must_use]
pub fn detect(bytes: &[u8]) -> Option<Format> {
    if bytes.starts_with(&PNG_SIGNATURE) {
        return Some(Format::Png);
    }
    if bytes.starts_with(b"%PDF-") {
        return Some(Format::Pdf);
    }
    if bytes.starts_with(b"%!PS") || bytes.starts_with(&DOS_EPS_SIGNATURE) {
        return Some(Format::PostScript);
    }
    if matches!(
        eikogram_emf::detect_format(bytes),
        Ok(eikogram_emf::Format::Emf)
    ) {
        return Some(Format::Emf);
    }
    if looks_like_svg(bytes) {
        return Some(Format::Svg);
    }
    if looks_like_cgm(bytes) {
        return Some(Format::Cgm);
    }
    None
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Whether the bounded prolog holds an `<svg` root element (or a
/// prefixed `svg:svg` root) whose start tag declares the SVG namespace.
fn looks_like_svg(bytes: &[u8]) -> bool {
    let end = bytes.len().min(SVG_PROLOG_BYTES);
    let mut prefix = &bytes[..end];
    if let Some(stripped) = prefix.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        prefix = stripped;
    }
    if !matches!(
        prefix.iter().find(|byte| !byte.is_ascii_whitespace()),
        Some(b'<')
    ) {
        return false;
    }

    let mut offset = 0;
    while let Some(position) = find(&prefix[offset..], b"<svg") {
        let start = offset + position;
        let name_end = if prefix.get(start + 4..start + 8) == Some(b":svg") {
            start + 8
        } else {
            start + 4
        };
        let boundary = matches!(
            prefix.get(name_end),
            Some(b' ' | b'\t' | b'\r' | b'\n' | b'>' | b'/')
        );
        if boundary {
            if let Some(close) = prefix[name_end..].iter().position(|byte| *byte == b'>') {
                let tag = &prefix[start..name_end + close];
                if find(tag, b"http://www.w3.org/2000/svg").is_some() {
                    return true;
                }
            }
        }
        offset = start + 4;
    }
    false
}

/// Whether the bytes start with the clear-text CGM `BEGMF` element.
fn cgm_cleartext(bytes: &[u8]) -> bool {
    bytes
        .iter()
        .position(|byte| !byte.is_ascii_whitespace())
        .is_some_and(|start| bytes[start..].starts_with(b"BEGMF"))
}

/// Whether the leading word is the binary `BEGIN METAFILE` element
/// (class 0, identifier 1).
fn cgm_binary(bytes: &[u8]) -> bool {
    if bytes.len() < 2 {
        return false;
    }
    let word = u16::from_be_bytes([bytes[0], bytes[1]]);
    (word >> 12) == 0 && ((word >> 5) & 0x7F) == 1
}

fn looks_like_cgm(bytes: &[u8]) -> bool {
    cgm_cleartext(bytes) || cgm_binary(bytes)
}

/// Validate one file's bytes, detecting its format from content and
/// running the Rust conformance lens through `claricle::conform`.
#[must_use]
pub fn validate_bytes(path: &str, bytes: &[u8], profile: Option<&str>) -> FileReport {
    let Some(format) = detect(bytes) else {
        return FileReport::error(
            path,
            None,
            profile.map(str::to_string),
            "format not detected (expected SVG, PDF, CGM, EMF, PostScript/EPS or PNG bytes)"
                .to_string(),
        );
    };
    validate_format(path, format, bytes, profile)
}

/// Run the format's Rust conformance lens through `claricle::conform` and
/// adapt its diagnostics-v1 report to the CLI's report model.
fn validate_format(path: &str, format: Format, bytes: &[u8], profile: Option<&str>) -> FileReport {
    match claricle::conform(bytes, format.hub_format(), profile) {
        Ok(report) => {
            let profile_name = match (profile, format) {
                (Some(name), _) => name.to_string(),
                (None, Format::PostScript) => report.profile.id.clone(),
                (None, _) => format.default_profile().to_string(),
            };
            FileReport {
                path: path.to_string(),
                format: Some(format),
                profile: Some(profile_name),
                status: if report.is_valid() {
                    Status::Conformant
                } else {
                    Status::Nonconformant
                },
                diagnostics: report.diagnostics().iter().map(lens_diagnostic).collect(),
                note: None,
            }
        }
        Err(claricle::Error::UnknownProfile {
            profile: unknown, ..
        }) => profile_error(path, format, &unknown),
        Err(claricle::Error::Decode { detail, .. }) => FileReport {
            path: path.to_string(),
            format: Some(format),
            profile: Some(
                profile
                    .map(str::to_string)
                    .unwrap_or_else(|| format.default_profile().to_string()),
            ),
            status: Status::Nonconformant,
            diagnostics: vec![Diagnostic {
                code: format!("{}.parse", format.name()),
                severity: Severity::Error,
                message: detail,
                offset: None,
            }],
            note: None,
        },
        Err(claricle::Error::NoConformLens { .. }) => no_validator_report(path, format, profile),
        Err(error) => FileReport::error(
            path,
            Some(format),
            profile.map(str::to_string),
            error.to_string(),
        ),
    }
}

/// Adapt one diagnostics-v1 diagnostic to the CLI's report model.
fn lens_diagnostic(diagnostic: &claricle::lens_core::Diagnostic) -> Diagnostic {
    Diagnostic {
        code: diagnostic.code.clone(),
        severity: match diagnostic.severity {
            claricle::lens_core::Severity::Error => Severity::Error,
            claricle::lens_core::Severity::Warning => Severity::Warning,
            claricle::lens_core::Severity::Info => Severity::Info,
        },
        message: diagnostic.message.clone(),
        offset: diagnostic.location.as_ref().and_then(lens_offset),
    }
}

fn lens_offset(location: &claricle::lens_core::Location) -> Option<usize> {
    match location {
        claricle::lens_core::Location::Binary(binary) => {
            binary.byte_offset.map(|offset| offset as usize)
        }
        claricle::lens_core::Location::Xml(_) => None,
    }
}

fn no_validator_report(path: &str, format: Format, profile: Option<&str>) -> FileReport {
    if let Some(name) = profile {
        return profile_error(path, format, name);
    }
    FileReport {
        path: path.to_string(),
        format: Some(format),
        profile: None,
        status: Status::NoValidator,
        diagnostics: Vec::new(),
        note: Some(format!(
            "no Rust conformance validator for {}; the Ruby gem {} supplies the validation lens",
            format.name(),
            format.ruby_validator()
        )),
    }
}

fn profile_error(path: &str, format: Format, name: &str) -> FileReport {
    let known = known_profiles(format);
    let known = if known.is_empty() {
        format!(
            "the Rust {} crate has no conformance validator for {} and therefore no profiles \
             (the Ruby gem {} supplies the validation lens)",
            format.rust_crate(),
            format.name(),
            format.ruby_validator()
        )
    } else {
        format!("known profiles: {known}")
    };
    FileReport::error(
        path,
        Some(format),
        Some(name.to_string()),
        format!("unknown profile `{name}` for {}: {known}", format.name()),
    )
}

fn known_profiles(format: Format) -> String {
    let names: Vec<&str> = PROFILES
        .iter()
        .filter(|profile| profile.format == format)
        .map(|profile| profile.name)
        .collect();
    names.join(", ")
}

/// Render the human-readable report for `eikogram validate`.
#[must_use]
pub fn render_validate_text(reports: &[FileReport]) -> String {
    let mut out = String::new();
    for report in reports {
        let format = report.format.map(Format::name).unwrap_or("unknown");
        let profile = report
            .profile
            .as_deref()
            .map(|name| format!(" [{name}]"))
            .unwrap_or_default();
        let errors = report.count(Severity::Error);
        let warnings = report.count(Severity::Warning);
        let verdict = match report.status {
            Status::Conformant => format!("conformant ({errors} errors, {warnings} warnings)"),
            Status::Nonconformant => {
                format!("nonconformant ({errors} errors, {warnings} warnings)")
            }
            Status::NoValidator => "no_validator".to_string(),
            Status::Error => "error".to_string(),
        };
        let _ = writeln!(out, "{}: {format}{profile}: {verdict}", report.path);
        if let Some(note) = &report.note {
            let _ = writeln!(out, "  note: {note}");
        }
        for diagnostic in &report.diagnostics {
            match diagnostic.offset {
                Some(offset) => {
                    let _ = writeln!(
                        out,
                        "  {} [{}] at byte {offset}: {}",
                        diagnostic.severity.name(),
                        diagnostic.code,
                        diagnostic.message
                    );
                }
                None => {
                    let _ = writeln!(
                        out,
                        "  {} [{}]: {}",
                        diagnostic.severity.name(),
                        diagnostic.code,
                        diagnostic.message
                    );
                }
            }
        }
    }
    out
}

/// Render the `--json` report for `eikogram validate`.
#[must_use]
pub fn render_validate_json(reports: &[FileReport]) -> String {
    let files: Vec<serde_json::Value> = reports
        .iter()
        .map(|report| {
            let diagnostics: Vec<serde_json::Value> = report
                .diagnostics
                .iter()
                .map(|diagnostic| {
                    serde_json::json!({
                        "severity": diagnostic.severity.name(),
                        "code": diagnostic.code,
                        "message": diagnostic.message,
                        "offset": diagnostic.offset,
                    })
                })
                .collect();
            serde_json::json!({
                "path": report.path,
                "format": report.format.map(Format::name),
                "profile": report.profile,
                "status": report.status.name(),
                "errors": report.count(Severity::Error),
                "warnings": report.count(Severity::Warning),
                "note": report.note,
                "diagnostics": diagnostics,
            })
        })
        .collect();
    let payload = serde_json::json!({
        "tool": "eikogram",
        "version": env!("CARGO_PKG_VERSION"),
        "files": files,
        "exit_code": exit_code(reports),
    });
    serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
}

/// Render the human-readable `eikogram formats` table.
#[must_use]
pub fn render_formats_text() -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{:<12}{:<14}{:<28}{:<60}RUBY VALIDATOR",
        "FORMAT", "EXTENSIONS", "RUST VALIDATOR", "PROFILES"
    );
    for format in Format::ALL {
        let extensions = format.extensions().join(", ");
        let validator = format.rust_validator().unwrap_or("-");
        let profiles = known_profiles(format);
        let profiles = if profiles.is_empty() {
            "-".to_string()
        } else {
            profiles
        };
        let _ = writeln!(
            out,
            "{:<12}{:<14}{:<28}{:<60}{}",
            format.name(),
            extensions,
            validator,
            profiles,
            format.ruby_validator()
        );
    }
    out
}

/// Render the `--json` `eikogram formats` payload.
#[must_use]
pub fn render_formats_json() -> String {
    let formats: Vec<serde_json::Value> = Format::ALL
        .iter()
        .map(|format| {
            let profiles: Vec<&str> = PROFILES
                .iter()
                .filter(|profile| profile.format == *format)
                .map(|profile| profile.name)
                .collect();
            serde_json::json!({
                "format": format.name(),
                "extensions": format.extensions(),
                "rust_validator": format.rust_validator(),
                "profiles": profiles,
                "ruby_validator": format.ruby_validator(),
            })
        })
        .collect();
    serde_json::to_string_pretty(&serde_json::json!({
        "tool": "eikogram",
        "version": env!("CARGO_PKG_VERSION"),
        "formats": formats,
    }))
    .unwrap_or_else(|_| "{}".to_string())
}

/// Render the human-readable `eikogram profiles` table.
#[must_use]
pub fn render_profiles_text() -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{:<12}{:<22}DESCRIPTION", "FORMAT", "PROFILE");
    for profile in PROFILES {
        let _ = writeln!(
            out,
            "{:<12}{:<22}{}",
            profile.format.name(),
            profile.name,
            profile.description
        );
    }
    out
}

/// Render the `--json` `eikogram profiles` payload.
#[must_use]
pub fn render_profiles_json() -> String {
    let profiles: Vec<serde_json::Value> = PROFILES
        .iter()
        .map(|profile| {
            serde_json::json!({
                "format": profile.format.name(),
                "name": profile.name,
                "description": profile.description,
            })
        })
        .collect();
    serde_json::to_string_pretty(&serde_json::json!({
        "tool": "eikogram",
        "version": env!("CARGO_PKG_VERSION"),
        "profiles": profiles,
    }))
    .unwrap_or_else(|_| "{}".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_pdf_from_its_signature() {
        assert_eq!(detect(b"%PDF-2.0\n"), Some(Format::Pdf));
    }

    #[test]
    fn detects_postscript_and_dos_eps() {
        assert_eq!(detect(b"%!PS-Adobe-3.0\n"), Some(Format::PostScript));
        assert_eq!(
            detect(&[0xC5, 0xD0, 0xD3, 0xC6, 0, 0, 0, 0]),
            Some(Format::PostScript)
        );
    }

    #[test]
    fn detects_emf_from_record_type_and_magic() {
        let mut bytes = vec![0u8; 48];
        bytes[..4].copy_from_slice(&1u32.to_le_bytes());
        bytes[0x28..0x2C].copy_from_slice(&0x464D_4520u32.to_le_bytes());
        assert_eq!(detect(&bytes), Some(Format::Emf));
    }

    #[test]
    fn detects_svg_by_root_and_namespace() {
        assert_eq!(
            detect(b"<?xml version=\"1.0\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\"/>"),
            Some(Format::Svg)
        );
        assert_eq!(
            detect(b"<svg:svg xmlns:svg=\"http://www.w3.org/2000/svg\"></svg:svg>"),
            Some(Format::Svg)
        );
        assert_eq!(detect(b"<svg xmlns=\"http://example.com/other\"/>"), None);
        assert_eq!(detect(b"not markup at all"), None);
    }

    #[test]
    fn detects_cgm_binary_and_clear_text() {
        // BEGIN METAFILE short form: class 0, identifier 1, length 11.
        let mut binary = vec![0x00, 0x2B];
        binary.extend_from_slice(b"\x0bwebcgm");
        binary.push(0);
        assert_eq!(detect(&binary), Some(Format::Cgm));
        assert_eq!(detect(b"BEGMF 'p'; ENDMF;"), Some(Format::Cgm));
        assert_eq!(detect(b"  \nBEGMF 'p';"), Some(Format::Cgm));
    }

    #[test]
    fn detects_png_from_its_signature() {
        assert_eq!(detect(&PNG_SIGNATURE), Some(Format::Png));
        let mut png = PNG_SIGNATURE.to_vec();
        png.extend_from_slice(&[0, 0, 0, 0]);
        assert_eq!(detect(&png), Some(Format::Png));
    }

    #[test]
    fn unknown_bytes_are_not_detected() {
        assert_eq!(detect(b""), None);
        assert_eq!(detect(b"GIF89a\x01\x00\x01\x00"), None);
        assert_eq!(detect(b"not markup at all"), None);
    }

    #[test]
    fn wmf_is_not_detected_because_the_hub_has_no_conform_lens() {
        // Aldus placeable metafile magic.
        assert_eq!(detect(&[0xD7, 0xCD, 0xC6, 0x9A, 0, 0, 0, 0]), None);
        // Standard WMF metaheader: type 1, header size 9 words.
        assert_eq!(detect(&[1, 0, 9, 0, 0, 0, 0, 0]), None);
    }

    #[test]
    fn exit_code_is_the_worst_status() {
        let ok = FileReport {
            path: "a".into(),
            format: Some(Format::Pdf),
            profile: Some("structural".into()),
            status: Status::Conformant,
            diagnostics: Vec::new(),
            note: None,
        };
        let bad = FileReport {
            status: Status::Nonconformant,
            ..ok.clone()
        };
        let broken = FileReport {
            status: Status::Error,
            ..ok.clone()
        };
        assert_eq!(exit_code(std::slice::from_ref(&ok)), 0);
        assert_eq!(exit_code(&[ok, bad.clone()]), 1);
        assert_eq!(exit_code(&[bad, broken]), 2);
    }

    #[test]
    fn profile_lookup_is_scoped_to_the_format() {
        assert!(profile_for(Format::Pdf, "pdfa4").is_some());
        assert!(profile_for(Format::Pdf, "webcgm21").is_none());
        assert!(profile_for(Format::Cgm, "webcgm21").is_some());
        assert!(profile_for(Format::Svg, "svg_2_secure_static").is_some());
        assert!(profile_for(Format::Svg, "base").is_none());
        assert!(profile_for(Format::Png, "png1").is_some());
        assert!(profile_for(Format::Png, "svg-secure-static").is_none());
    }

    #[test]
    fn formats_and_profiles_render_their_known_names() {
        let formats = render_formats_text();
        for name in ["svg", "pdf", "cgm", "emf", "postscript", "png"] {
            assert!(formats.contains(name), "{formats}");
        }
        let profiles = render_profiles_text();
        for name in [
            "svg_2_secure_static",
            "svg-secure-static",
            "pdfa4",
            "pdfua2",
            "wtpdf",
            "webcgm21",
            "emf",
            "emf-strict",
            "emf-tolerant",
            "postscript-level-1",
            "postscript-level-2",
            "postscript-level-3",
            "png",
            "png-1.2",
            "png1",
        ] {
            assert!(profiles.contains(name), "{profiles}");
        }
    }

    #[test]
    fn profile_table_mirrors_the_hub_conform_profiles() {
        for format in Format::ALL {
            assert!(format.hub_format().has_conform_lens(), "{}", format.name());
            assert!(format.rust_validator().is_some(), "{}", format.name());
            // The hub's `UnknownProfile` display names the lens's whole
            // profile list (`conform_profiles` is private to the hub), so
            // probing a bogus profile compares the CLI table with the live
            // list.
            let error = claricle::conform(b"", format.hub_format(), Some("__probe__"))
                .expect_err("a bogus profile is rejected before the bytes are read");
            assert!(
                matches!(error, claricle::Error::UnknownProfile { .. }),
                "{}: {error}",
                format.name()
            );
            let expected = format!("known profiles: {}", known_profiles(format));
            assert!(
                error.to_string().contains(&expected),
                "{}: {error}",
                format.name()
            );
            for profile in PROFILES.iter().filter(|profile| profile.format == format) {
                if let Err(claricle::Error::UnknownProfile { .. }) =
                    claricle::conform(b"", format.hub_format(), Some(profile.name))
                {
                    panic!(
                        "{} profile `{}` is not accepted by the hub",
                        format.name(),
                        profile.name
                    );
                }
            }
        }
        assert_eq!(
            known_profiles(Format::Emf),
            claricle::emf_conform::known_profiles().join(", ")
        );
        assert_eq!(
            known_profiles(Format::Png),
            claricle::png_conform::known_profiles().join(", ")
        );
    }
}
