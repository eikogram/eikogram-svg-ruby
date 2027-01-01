//! End-to-end tests of the `eikogram` binary: argument handling, format
//! detection from content, per-format validation through `claricle::conform`,
//! JSON output, and the documented exit codes (0 conformant, 1
//! nonconformant, 2 error).

use std::path::PathBuf;
use std::process::{Command, Output};

use eikogram_pdf::model::{Document, Object, Value};
use eikogram_pdf::writer::{self, Conformance, PdfA4Level};

const BIN: &str = env!("CARGO_BIN_EXE_eikogram");

// Real repository fixtures, shared with the Ruby gem's conformance specs.
const CONFORMING_SVG: &[u8] = include_bytes!(
    "../../../../spec/fixtures/conform/profiles/svg_2_secure_static/valid/same-document-fragment.svg"
);
const NONCONFORMING_SVG: &[u8] = include_bytes!(
    "../../../../spec/fixtures/conform/profiles/svg_2_secure_static/invalid/https.svg"
);
const CONFORMING_PNG: &[u8] = include_bytes!("../../../../spec/examples/png/rice_image1.png");
const CONFORMING_EPS: &[u8] = include_bytes!("../../../../spec/examples/eps2ps/img.eps");
const CONFORMING_PS: &[u8] = include_bytes!("../../../../spec/examples/ps2eps/img.ps");
const EMF_FIXTURE: &[u8] = include_bytes!("../../../../spec/examples/emfsvg/img.emf");

/// A temp file fixture removed when the test ends.
struct Fixture {
    path: PathBuf,
}

impl Fixture {
    fn new(name: &str, bytes: &[u8]) -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static SEQUENCE: AtomicUsize = AtomicUsize::new(0);
        let unique = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("eikogram-cli-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir is writable");
        let path = dir.join(format!("{unique}-{name}"));
        std::fs::write(&path, bytes).expect("fixture is writable");
        Self { path }
    }

    fn arg(&self) -> String {
        self.path.to_string_lossy().into_owned()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn run(args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .output()
        .expect("eikogram runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

// ---- SVG ---------------------------------------------------------------

#[test]
fn conforming_svg_validates_through_the_hub_and_exits_0() {
    let file = Fixture::new("conforming.svg", CONFORMING_SVG);
    let output = run(&["validate", &file.arg()]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(
        text.contains("svg [svg_2_secure_static]: conformant"),
        "{text}"
    );
}

#[test]
fn svg_profile_alias_is_accepted() {
    let file = Fixture::new("aliased.svg", CONFORMING_SVG);
    let output = run(&["validate", "--profile", "svg-secure-static", &file.arg()]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(
        text.contains("svg [svg-secure-static]: conformant"),
        "{text}"
    );
}

#[test]
fn nonconforming_svg_exits_1_with_diagnostic() {
    let file = Fixture::new("external-reference.svg", NONCONFORMING_SVG);
    let output = run(&["validate", &file.arg()]);
    assert_eq!(output.status.code(), Some(1));
    let text = stdout(&output);
    assert!(
        text.contains("svg [svg_2_secure_static]: nonconformant"),
        "{text}"
    );
    assert!(text.contains("reference_violation"), "{text}");
    assert!(text.contains("https://example.com/a.png"), "{text}");
}

#[test]
fn malformed_svg_is_nonconformant_with_a_parse_diagnostic() {
    let file = Fixture::new(
        "broken.svg",
        b"<svg xmlns=\"http://www.w3.org/2000/svg\"><g></svg>",
    );
    let output = run(&["validate", &file.arg()]);
    assert_eq!(output.status.code(), Some(1));
    let text = stdout(&output);
    assert!(
        text.contains("svg [svg_2_secure_static]: nonconformant"),
        "{text}"
    );
    assert!(text.contains("svg.parse"), "{text}");
}

#[test]
fn unknown_svg_profile_exits_2_and_lists_the_live_profiles() {
    let file = Fixture::new("profiled.svg", CONFORMING_SVG);
    let output = run(&["validate", "--profile", "base", &file.arg()]);
    assert_eq!(output.status.code(), Some(2));
    let text = stdout(&output);
    assert!(text.contains("unknown profile `base` for svg"), "{text}");
    assert!(
        text.contains("known profiles: svg_2_secure_static, svg-secure-static"),
        "{text}"
    );
}

#[test]
fn validate_json_reports_svg_fields() {
    let file = Fixture::new("conforming.json.svg", CONFORMING_SVG);
    let output = run(&["validate", "--json", &file.arg()]);
    assert_eq!(output.status.code(), Some(0));
    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("valid json");
    assert_eq!(value["tool"], "eikogram");
    assert_eq!(value["exit_code"], 0);
    let report = &value["files"][0];
    assert_eq!(report["format"], "svg");
    assert_eq!(report["profile"], "svg_2_secure_static");
    assert_eq!(report["status"], "conformant");
    assert_eq!(report["errors"], 0);
    assert_eq!(
        report["diagnostics"].as_array().expect("diagnostics").len(),
        0
    );
}

// ---- CGM ---------------------------------------------------------------

fn short(class: u8, id: u8, params: &[u8]) -> Vec<u8> {
    if params.len() > 30 {
        let header = ((u16::from(class)) << 12) | ((u16::from(id) & 0x7F) << 5) | 31u16;
        let mut out = header.to_be_bytes().to_vec();
        let chunks: Vec<&[u8]> = params.chunks(0x7FFF).collect();
        for (index, chunk) in chunks.iter().enumerate() {
            let mut word = chunk.len() as u16 & 0x7FFF;
            if index + 1 < chunks.len() {
                word |= 0x8000;
            }
            out.extend_from_slice(&word.to_be_bytes());
            out.extend_from_slice(chunk);
            if chunk.len() % 2 == 1 {
                out.push(0);
            }
        }
        return out;
    }
    let header = ((u16::from(class)) << 12) | ((u16::from(id) & 0x7F) << 5) | params.len() as u16;
    let mut out = header.to_be_bytes().to_vec();
    out.extend_from_slice(params);
    if params.len() % 2 == 1 {
        out.push(0);
    }
    out
}

fn cat(parts: &[Vec<u8>]) -> Vec<u8> {
    parts.iter().flatten().copied().collect()
}

fn i16s(values: &[i64]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| (*value as i16).to_be_bytes())
        .collect()
}

fn string(value: &str) -> Vec<u8> {
    let mut out = vec![value.len() as u8];
    out.extend_from_slice(value.as_bytes());
    out
}

fn fixed16_16(value: f64) -> Vec<u8> {
    ((value * 65536.0).round() as i32).to_be_bytes().to_vec()
}

fn webcgm_prefix(description: &str) -> Vec<u8> {
    cat(&[
        short(0, 1, &string("webcgm")),
        short(1, 1, &i16s(&[1])),
        short(1, 2, &string(description)),
        short(1, 15, &string("DRAWINGPLUS")),
        short(1, 12, &i16s(&[1])),
        short(0, 3, &string("P")),
        short(2, 1, &cat(&[i16s(&[1]), fixed16_16(1.0)])),
        short(2, 6, &i16s(&[0, 0, 100, 100])),
        short(0, 4, &[]),
    ])
}

fn webcgm_suffix() -> Vec<u8> {
    cat(&[short(0, 5, &[]), short(0, 2, &[])])
}

fn valid_webcgm() -> Vec<u8> {
    cat(&[
        webcgm_prefix("ProfileId:WebCGM ProfileEd:2.1 ColourClass:colour"),
        short(2, 2, &i16s(&[1])),
        short(5, 4, &[255, 0, 0]),
        short(4, 1, &i16s(&[1, 1, 10, 10])),
        webcgm_suffix(),
    ])
}

#[test]
fn conforming_webcgm_exits_0() {
    let file = Fixture::new("valid.cgm", &valid_webcgm());
    let output = run(&["validate", &file.arg()]);
    assert_eq!(output.status.code(), Some(0));
    let text = stdout(&output);
    assert!(text.contains("cgm [webcgm21]: conformant"), "{text}");
}

#[test]
fn nonconforming_webcgm_exits_1_with_diagnostic() {
    let bytes = cat(&[
        webcgm_prefix("ProfileEd:2.1 ColourClass:colour"),
        short(2, 2, &i16s(&[1])),
        short(5, 4, &[255, 0, 0]),
        short(4, 1, &i16s(&[1, 1, 10, 10])),
        webcgm_suffix(),
    ]);
    let file = Fixture::new("no-profile-id.cgm", &bytes);
    let output = run(&["validate", &file.arg()]);
    assert_eq!(output.status.code(), Some(1));
    let text = stdout(&output);
    assert!(text.contains("nonconformant"), "{text}");
    assert!(text.contains("missing_profile_id"), "{text}");
}

#[test]
fn unknown_cgm_profile_exits_2() {
    let file = Fixture::new("profiled.cgm", &valid_webcgm());
    let output = run(&["validate", "--profile", "webcgm20", &file.arg()]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stdout(&output).contains("unknown profile `webcgm20` for cgm"));
}

// ---- PDF ---------------------------------------------------------------

fn minimal_pdf_document() -> Document {
    let mut document = Document {
        version: Some("1.7".to_string()),
        ..Document::default()
    };
    document.insert(Object::indirect(
        Value::Dictionary(vec![
            (Value::name(b"Type"), Value::name(b"Catalog")),
            (Value::name(b"Pages"), Value::Reference { oid: 2, gen: 0 }),
        ]),
        1,
        0,
    ));
    document.insert(Object::indirect(
        Value::Dictionary(vec![
            (Value::name(b"Type"), Value::name(b"Pages")),
            (
                Value::name(b"Kids"),
                Value::Array(vec![Value::Reference { oid: 3, gen: 0 }]),
            ),
            (Value::name(b"Count"), Value::Integer(1)),
        ]),
        2,
        0,
    ));
    document.insert(Object::indirect(
        Value::Dictionary(vec![
            (Value::name(b"Type"), Value::name(b"Page")),
            (Value::name(b"Parent"), Value::Reference { oid: 2, gen: 0 }),
            (
                Value::name(b"MediaBox"),
                Value::Array(vec![
                    Value::Integer(0),
                    Value::Integer(0),
                    Value::Integer(612),
                    Value::Integer(792),
                ]),
            ),
            (Value::name(b"Resources"), Value::Dictionary(vec![])),
        ]),
        3,
        0,
    ));
    document.trailer = Some(Value::Dictionary(vec![(
        Value::name(b"Root"),
        Value::Reference { oid: 1, gen: 0 },
    )]));
    document
}

fn plain_pdf() -> Vec<u8> {
    eikogram_pdf::to_bytes(&minimal_pdf_document())
}

fn conforming_pdfa4() -> Vec<u8> {
    writer::write_conforming(
        &minimal_pdf_document(),
        Conformance {
            pdfa4: Some(PdfA4Level::Basic),
            ..Conformance::default()
        },
    )
    .expect("write_conforming succeeds")
}

#[test]
fn pdf_structural_check_is_the_default_lens_and_exits_0() {
    let file = Fixture::new("plain.pdf", &plain_pdf());
    let output = run(&["validate", &file.arg()]);
    assert_eq!(output.status.code(), Some(0));
    assert!(stdout(&output).contains("pdf [structural]: conformant"));
}

#[test]
fn pdf_conformance_profile_reports_diagnostics_and_exits_1() {
    let file = Fixture::new("plain.pdf", &plain_pdf());
    let output = run(&["validate", "--profile", "pdfa4", &file.arg()]);
    assert_eq!(output.status.code(), Some(1));
    let text = stdout(&output);
    assert!(text.contains("pdf [pdfa4]: nonconformant"), "{text}");
    assert!(text.contains("PDFA4-001"), "{text}");
}

#[test]
fn conforming_pdfa4_passes_pdfa4_and_fails_another_profile() {
    let file = Fixture::new("conforming-a4.pdf", &conforming_pdfa4());
    let ok = run(&["validate", "--profile", "pdfa4", &file.arg()]);
    assert_eq!(ok.status.code(), Some(0), "{}", stdout(&ok));
    let other = run(&["validate", "--profile", "pdfua2", &file.arg()]);
    assert_eq!(other.status.code(), Some(1), "{}", stdout(&other));
    assert!(stdout(&other).contains("PDFUA2-002"));
}

#[test]
fn pdf_diagnostics_and_exit_code_render_as_json() {
    let file = Fixture::new("plain.json.pdf", &plain_pdf());
    let output = run(&["validate", "--profile", "pdfa4", "--json", &file.arg()]);
    assert_eq!(output.status.code(), Some(1));
    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("valid json");
    assert_eq!(value["tool"], "eikogram");
    assert_eq!(value["exit_code"], 1);
    let report = &value["files"][0];
    assert_eq!(report["format"], "pdf");
    assert_eq!(report["profile"], "pdfa4");
    assert_eq!(report["status"], "nonconformant");
    let codes: Vec<&str> = report["diagnostics"]
        .as_array()
        .expect("diagnostics array")
        .iter()
        .filter_map(|diagnostic| diagnostic["code"].as_str())
        .collect();
    assert!(codes.contains(&"PDFA4-001"), "{codes:?}");
}

#[test]
fn unknown_pdf_profile_exits_2() {
    let file = Fixture::new("unknown-profile.pdf", &plain_pdf());
    let output = run(&["validate", "--profile", "pdfx", &file.arg()]);
    assert_eq!(output.status.code(), Some(2));
    let text = stdout(&output);
    assert!(text.contains("unknown profile `pdfx` for pdf"), "{text}");
    assert!(text.contains("pdfa4, pdfua2, wtpdf"), "{text}");
}

#[test]
fn broken_pdf_is_nonconformant_with_a_parse_diagnostic() {
    let file = Fixture::new("broken.pdf", b"%PDF-2.0\nnot an object at all");
    let output = run(&["validate", &file.arg()]);
    assert_eq!(output.status.code(), Some(1));
    let text = stdout(&output);
    assert!(text.contains("nonconformant"), "{text}");
    assert!(text.contains("pdf.parse"), "{text}");
}

// ---- EMF ---------------------------------------------------------------

const EMF_MAGIC: u32 = 0x464D_4520;

/// An 88-byte EMR_HEADER record with valid fields and the given header
/// counters.
fn emf_header(n_size: u32, n_bytes: u32, n_records: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let word = |out: &mut Vec<u8>, value: u32| out.extend_from_slice(&value.to_le_bytes());
    word(&mut out, 1); // EMR_HEADER
    word(&mut out, n_size);
    for value in [0i32, 0, 10, 10] {
        word(&mut out, value as u32);
    }
    for value in [0i32, 0, 100, 100] {
        word(&mut out, value as u32);
    }
    word(&mut out, EMF_MAGIC);
    word(&mut out, 0x0001_0000);
    word(&mut out, n_bytes);
    word(&mut out, n_records);
    out.extend_from_slice(&1u16.to_le_bytes()); // nHandles
    out.extend_from_slice(&0u16.to_le_bytes()); // Reserved
    word(&mut out, 0); // nDescription
    word(&mut out, 0); // offDescription
    word(&mut out, 0); // nPalEntries
    for value in [10i32, 10] {
        word(&mut out, value as u32);
    }
    for value in [3i32, 3] {
        word(&mut out, value as u32);
    }
    assert_eq!(out.len(), 88);
    out
}

/// The 20-byte EMR_EOF record (SizeLast equals Size).
fn emf_eof() -> Vec<u8> {
    let mut out = Vec::new();
    for value in [14u32, 20, 0, 0, 20] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out
}

/// A minimal valid EMF: an 88-byte EMR_HEADER and a 20-byte EMR_EOF.
fn minimal_emf() -> Vec<u8> {
    let mut bytes = emf_header(88, 108, 2);
    bytes.extend_from_slice(&emf_eof());
    bytes
}

/// A truncated EMF (header alone): its missing EMR_EOF is an error under
/// the structural and strict profiles and a warning under `emf-tolerant`.
fn emf_without_eof() -> Vec<u8> {
    emf_header(88, 88, 1)
}

#[test]
fn conforming_emf_validates_and_exits_0() {
    let file = Fixture::new("minimal.emf", &minimal_emf());
    let output = run(&["validate", &file.arg()]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("emf [emf]: conformant"), "{text}");
}

#[test]
fn emf_profiles_are_accepted_and_unknown_emf_profile_exits_2() {
    let file = Fixture::new("profiled.emf", &minimal_emf());
    for name in ["emf", "emf-strict", "emf-tolerant"] {
        let output = run(&["validate", "--profile", name, &file.arg()]);
        assert_eq!(output.status.code(), Some(0), "{name}: {}", stdout(&output));
        assert!(stdout(&output).contains(&format!("emf [{name}]: conformant")));
    }
    let output = run(&["validate", "--profile", "emf-loose", &file.arg()]);
    assert_eq!(output.status.code(), Some(2));
    let text = stdout(&output);
    assert!(
        text.contains("unknown profile `emf-loose` for emf"),
        "{text}"
    );
    assert!(
        text.contains("known profiles: emf, emf-strict, emf-tolerant"),
        "{text}"
    );
}

#[test]
fn nonconforming_emf_exits_1_with_a_header_diagnostic() {
    let mut bytes = minimal_emf();
    // Patch the header version to an unsupported value (offset 0x2C).
    bytes[0x2C..0x30].copy_from_slice(&0x0002_0000u32.to_le_bytes());
    let file = Fixture::new("bad-version.emf", &bytes);
    let output = run(&["validate", &file.arg()]);
    assert_eq!(output.status.code(), Some(1));
    let text = stdout(&output);
    assert!(text.contains("emf [emf]: nonconformant"), "{text}");
    assert!(text.contains("header_version"), "{text}");
}

#[test]
fn warnings_do_not_fail_a_file() {
    let file = Fixture::new("no-eof.emf", &emf_without_eof());
    let structural = run(&["validate", &file.arg()]);
    assert_eq!(structural.status.code(), Some(1), "{}", stdout(&structural));
    assert!(
        stdout(&structural).contains("eof_missing"),
        "{}",
        stdout(&structural)
    );

    let tolerant = run(&["validate", "--profile", "emf-tolerant", &file.arg()]);
    assert_eq!(tolerant.status.code(), Some(0), "{}", stdout(&tolerant));
    let text = stdout(&tolerant);
    assert!(
        text.contains("emf [emf-tolerant]: conformant (0 errors, 1 warnings)"),
        "{text}"
    );
    assert!(text.contains("warning"), "{text}");
    assert!(text.contains("eof_missing"), "{text}");
}

#[test]
fn real_emf_fixture_is_nonconformant_and_tolerant_downgrades_the_finding() {
    let file = Fixture::new("image.emf", EMF_FIXTURE);
    let structural = run(&["validate", &file.arg()]);
    assert_eq!(structural.status.code(), Some(1), "{}", stdout(&structural));
    let text = stdout(&structural);
    assert!(text.contains("emf [emf]: nonconformant"), "{text}");
    assert!(text.contains("eof_size_last"), "{text}");

    let tolerant = run(&["validate", "--profile", "emf-tolerant", &file.arg()]);
    assert_eq!(tolerant.status.code(), Some(0), "{}", stdout(&tolerant));
    let text = stdout(&tolerant);
    assert!(
        text.contains("emf [emf-tolerant]: conformant (0 errors,"),
        "{text}"
    );
    assert!(text.contains("warning [eof_size_last]"), "{text}");
}

// ---- PostScript / EPS --------------------------------------------------

const SIMPLE_PS: &[u8] = b"%!PS-Adobe-3.0\n\
%%BoundingBox: 0 0 100 100\n\
0.8 0 0 setrgbcolor\n\
newpath 10 20 moveto 40 20 lineto 40 50 lineto 10 50 lineto closepath fill\n\
showpage\n";

/// A PostScript program using the Level 3 `shfill` operator.
const LEVEL3_PS: &[u8] = b"%!PS-Adobe-3.0\n0 0 moveto shfill\n";

/// A DOS/Windows binary-preview EPS container carrying `program`.
fn binary_eps(program: &[u8]) -> Vec<u8> {
    let mut eps = vec![0; 30];
    eps[..4].copy_from_slice(b"\xC5\xD0\xD3\xC6");
    eps[4..8].copy_from_slice(&30u32.to_le_bytes());
    eps[8..12].copy_from_slice(&(program.len() as u32).to_le_bytes());
    eps.extend_from_slice(program);
    eps
}

#[test]
fn conforming_postscript_validates_and_exits_0() {
    let file = Fixture::new("simple.ps", SIMPLE_PS);
    let output = run(&["validate", &file.arg()]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(
        text.contains("postscript [postscript-level-3]: conformant"),
        "{text}"
    );
}

#[test]
fn postscript_default_profile_resolves_the_language_level_header() {
    let source = b"%!PS-Adobe-3.0\n%%LanguageLevel: 2\n0 0 moveto shfill\n";
    let file = Fixture::new("level2.ps", source);
    let output = run(&["validate", &file.arg()]);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(
        text.contains("postscript [postscript-level-2]: nonconformant"),
        "{text}"
    );
    assert!(
        text.contains("shfill is Level 3; this program targets Level 2"),
        "{text}"
    );

    let level3 = run(&["validate", "--profile", "postscript-level-3", &file.arg()]);
    assert_eq!(level3.status.code(), Some(0), "{}", stdout(&level3));
    assert!(stdout(&level3).contains("postscript [postscript-level-3]: conformant"));
}

#[test]
fn postscript_profile_selects_the_language_level() {
    let file = Fixture::new("level3.ps", LEVEL3_PS);
    let level1 = run(&["validate", "--profile", "postscript-level-1", &file.arg()]);
    assert_eq!(level1.status.code(), Some(1));
    let text = stdout(&level1);
    assert!(
        text.contains("postscript [postscript-level-1]: nonconformant"),
        "{text}"
    );
    assert!(
        text.contains("shfill is Level 3; this program targets Level 1"),
        "{text}"
    );

    let level3 = run(&["validate", "--profile", "postscript-level-3", &file.arg()]);
    assert_eq!(level3.status.code(), Some(0), "{}", stdout(&level3));
}

#[test]
fn eps_text_and_binary_eps_are_detected_and_validated() {
    let text_eps = Fixture::new(
        "simple.eps",
        b"%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 100 100\nnewpath 10 20 moveto 40 50 lineto stroke\nshowpage\n",
    );
    let output = run(&["validate", &text_eps.arg()]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    assert!(stdout(&output).contains("postscript [postscript-level-3]: conformant"));

    let wrapped = Fixture::new("binary.eps", &binary_eps(SIMPLE_PS));
    let output = run(&["validate", &wrapped.arg()]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    assert!(stdout(&output).contains("postscript [postscript-level-3]: conformant"));
}

#[test]
fn real_eps_and_ps_fixtures_validate_with_warnings_only() {
    let eps = Fixture::new("image.eps", CONFORMING_EPS);
    let output = run(&["validate", &eps.arg()]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(
        text.contains("postscript [postscript-level-1]: conformant (0 errors,"),
        "{text}"
    );
    assert!(text.contains("warning [unknown-name]"), "{text}");

    let ps = Fixture::new("image.ps", CONFORMING_PS);
    let output = run(&["validate", &ps.arg()]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(
        text.contains("postscript [postscript-level-2]: conformant (0 errors,"),
        "{text}"
    );

    // The same Level 2 fixture fails when validated against Level 1.
    let level1 = run(&["validate", "--profile", "postscript-level-1", &ps.arg()]);
    assert_eq!(level1.status.code(), Some(1), "{}", stdout(&level1));
    assert!(stdout(&level1).contains("languagelevel is Level 2; this program targets Level 1"));
}

#[test]
fn malformed_binary_eps_is_nonconformant_with_a_parse_diagnostic() {
    let file = Fixture::new(
        "truncated-wrapper.eps",
        &[0xC5, 0xD0, 0xD3, 0xC6, 0, 0, 0, 0],
    );
    let output = run(&["validate", &file.arg()]);
    assert_eq!(output.status.code(), Some(1));
    let text = stdout(&output);
    assert!(
        text.contains("postscript [postscript-level-3]: nonconformant"),
        "{text}"
    );
    assert!(text.contains("postscript.parse"), "{text}");
}

#[test]
fn postscript_grammar_failure_is_a_nonconformant_diagnostic() {
    let file = Fixture::new("grammar.ps", b"%!PS-Adobe-3.0\n)\n");
    let output = run(&["validate", &file.arg()]);
    assert_eq!(output.status.code(), Some(1));
    let text = stdout(&output);
    assert!(text.contains("nonconformant"), "{text}");
    assert!(text.contains("[grammar]"), "{text}");
}

#[test]
fn unknown_postscript_profile_exits_2() {
    let file = Fixture::new("unknown-profile.ps", SIMPLE_PS);
    let output = run(&["validate", "--profile", "postscript-level-4", &file.arg()]);
    assert_eq!(output.status.code(), Some(2));
    let text = stdout(&output);
    assert!(
        text.contains("unknown profile `postscript-level-4` for postscript"),
        "{text}"
    );
    assert!(
        text.contains("known profiles: postscript-level-1, postscript-level-2, postscript-level-3"),
        "{text}"
    );
}

// ---- PNG ---------------------------------------------------------------

#[test]
fn conforming_png_validates_and_exits_0() {
    let file = Fixture::new("rice.png", CONFORMING_PNG);
    let output = run(&["validate", &file.arg()]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("png [png]: conformant"), "{text}");
}

#[test]
fn png_profile_aliases_are_accepted() {
    let file = Fixture::new("aliased.png", CONFORMING_PNG);
    for name in ["png", "png-1.2", "png1"] {
        let output = run(&["validate", "--profile", name, &file.arg()]);
        assert_eq!(output.status.code(), Some(0), "{name}: {}", stdout(&output));
        assert!(stdout(&output).contains(&format!("png [{name}]: conformant")));
    }
}

#[test]
fn nonconforming_png_exits_1_with_a_crc_diagnostic() {
    let mut bytes = CONFORMING_PNG.to_vec();
    // The IHDR chunk starts at byte 8; its CRC ends at byte 33.
    bytes[29] ^= 0xff;
    let file = Fixture::new("bad-crc.png", &bytes);
    let output = run(&["validate", &file.arg()]);
    assert_eq!(output.status.code(), Some(1));
    let text = stdout(&output);
    assert!(text.contains("png [png]: nonconformant"), "{text}");
    assert!(text.contains("CRC error in IHDR chunk"), "{text}");
    assert!(text.contains("[integrity]"), "{text}");
}

#[test]
fn unknown_png_profile_exits_2() {
    let file = Fixture::new("unknown-profile.png", CONFORMING_PNG);
    let output = run(&["validate", "--profile", "pngcheck", &file.arg()]);
    assert_eq!(output.status.code(), Some(2));
    let text = stdout(&output);
    assert!(
        text.contains("unknown profile `pngcheck` for png"),
        "{text}"
    );
    assert!(
        text.contains("known profiles: png, png-1.2, png1"),
        "{text}"
    );
}

// ---- errors, info verbs ------------------------------------------------

#[test]
fn unknown_format_and_missing_files_exit_2() {
    let unknown = Fixture::new("blob.bin", b"GIF89a\x01\x00\x01\x00rest");
    let output = run(&["validate", &unknown.arg()]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stdout(&output).contains("format not detected"));

    let missing = run(&["validate", "/nonexistent/eikogram-cli-absent.file"]);
    assert_eq!(missing.status.code(), Some(2));
    assert!(stdout(&missing).contains("cannot read file"));
}

#[test]
fn wmf_is_not_validated_and_exits_2() {
    // Aldus placeable metafile header; the hub has no WMF conform lens.
    let wmf = Fixture::new("image.wmf", &[0xD7, 0xCD, 0xC6, 0x9A, 0, 0, 0, 0, 0, 0]);
    let output = run(&["validate", &wmf.arg()]);
    assert_eq!(output.status.code(), Some(2));
    let text = stdout(&output);
    assert!(text.contains("format not detected"), "{text}");
    assert!(!text.contains("no_validator"), "{text}");
}

#[test]
fn usage_errors_exit_2() {
    assert_eq!(run(&[]).status.code(), Some(2));
    assert_eq!(run(&["validate"]).status.code(), Some(2));
    assert_eq!(run(&["frobnicate"]).status.code(), Some(2));
    assert_eq!(run(&["validate", "--bogus"]).status.code(), Some(2));
}

#[test]
fn multiple_files_use_the_worst_exit_code() {
    let ok = Fixture::new("multi-ok.cgm", &valid_webcgm());
    let bad = Fixture::new("multi-bad.svg", NONCONFORMING_SVG);
    let output = run(&["validate", &ok.arg(), &bad.arg()]);
    assert_eq!(output.status.code(), Some(1));
    let text = stdout(&output);
    assert!(text.contains("cgm [webcgm21]: conformant"), "{text}");
    assert!(
        text.contains("svg [svg_2_secure_static]: nonconformant"),
        "{text}"
    );
}

#[test]
fn version_prints_the_crate_version() {
    let output = run(&["--version"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(stdout(&output).starts_with("eikogram 0.1.0"));
}

#[test]
fn formats_lists_every_format_with_its_validator_and_profiles() {
    let output = run(&["formats"]);
    assert_eq!(output.status.code(), Some(0));
    let text = stdout(&output);
    for needle in [
        "svg",
        "pdf",
        "cgm",
        "emf",
        "postscript",
        "png",
        "eikogram-svg::conform",
        "eikogram-pdf::conform",
        "eikogram-cgm::conform",
        "claricle::emf_conform",
        "eikogram-ps::conform",
        "claricle::png_conform",
        "svg_2_secure_static, svg-secure-static",
        "pdfa4, pdfua2, wtpdf",
        "webcgm21",
        "emf, emf-strict, emf-tolerant",
        "postscript-level-1, postscript-level-2, postscript-level-3",
        "png, png-1.2, png1",
        "eikogram-svg-conform",
        "claricle",
    ] {
        assert!(text.contains(needle), "missing {needle} in:\n{text}");
    }

    let json = run(&["formats", "--json"]);
    let value: serde_json::Value = serde_json::from_str(&stdout(&json)).expect("json");
    let formats = value["formats"].as_array().expect("formats array");
    assert_eq!(formats.len(), 6);
    let png = formats
        .iter()
        .find(|format| format["format"] == "png")
        .expect("png format entry");
    assert_eq!(png["extensions"], serde_json::json!(["png"]));
    assert_eq!(png["rust_validator"], "claricle::png_conform");
    assert_eq!(
        png["profiles"],
        serde_json::json!(["png", "png-1.2", "png1"])
    );
    assert_eq!(png["ruby_validator"], "claricle");
}

#[test]
fn profiles_lists_the_rust_profiles() {
    let output = run(&["profiles"]);
    assert_eq!(output.status.code(), Some(0));
    let text = stdout(&output);
    for needle in [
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
        assert!(text.contains(needle), "{text}");
    }

    let json = run(&["profiles", "--json"]);
    let value: serde_json::Value = serde_json::from_str(&stdout(&json)).expect("json");
    let profiles = value["profiles"].as_array().expect("profiles array");
    assert_eq!(profiles.len(), 15);
    let png1 = profiles
        .iter()
        .find(|profile| profile["name"] == "png1")
        .expect("png1 profile entry");
    assert_eq!(png1["format"], "png");
    assert!(png1["description"]
        .as_str()
        .is_some_and(|description| !description.is_empty()));
}

#[test]
fn help_prints_usage_and_exit_codes() {
    let output = run(&["--help"]);
    assert_eq!(output.status.code(), Some(0));
    let text = stdout(&output);
    assert!(text.contains("eikogram validate FILE..."), "{text}");
    assert!(text.contains("EXIT CODES"), "{text}");
    assert!(stderr(&output).is_empty());
}
