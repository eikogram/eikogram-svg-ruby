//! The hub's conformance entry point: claricle::conform composes the
//! standalone Rust conformance lenses (eikogram-pdf-conform,
//! eikogram-cgm-conform) and returns diagnostics-v1 lens_core reports.

use claricle::{conform, Error, Format};
use eikogram_pdf::model::{Document, Object, Value};
use eikogram_pdf::writer::{self, Conformance, PdfA4Level};
use lens_core::Report;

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

// ---- CGM fixtures ------------------------------------------------------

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
    let mut out = Vec::new();
    for part in parts {
        out.extend_from_slice(part);
    }
    out
}

fn i16s(values: &[i64]) -> Vec<u8> {
    let mut out = Vec::new();
    for value in values {
        out.extend_from_slice(&(*value as i16).to_be_bytes());
    }
    out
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

fn webcgm_missing_profile_id() -> Vec<u8> {
    cat(&[
        webcgm_prefix("ProfileEd:2.1 ColourClass:colour"),
        short(2, 2, &i16s(&[1])),
        short(5, 4, &[255, 0, 0]),
        short(4, 1, &i16s(&[1, 1, 10, 10])),
        webcgm_suffix(),
    ])
}

// ---- PDF ---------------------------------------------------------------

#[test]
fn pdf_conform_returns_a_diagnostics_v1_report() {
    let report = conform(&plain_pdf(), Format::Pdf, Some("pdfa4")).expect("lens runs");
    assert!(!report.is_valid());
    assert_eq!(report.producer.name, "eikogram-pdf-conform");
    assert_eq!(report.profile.id, "pdf-a-4");
    let kinds: Vec<&str> = report
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.code.as_str())
        .collect();
    assert!(kinds.contains(&"PDFA4-001"), "{kinds:?}");
    assert!(kinds.contains(&"PDFA4-004"), "{kinds:?}");
    assert_eq!(report.summary.errors, report.diagnostics().len());
    let metadata = report
        .diagnostics()
        .iter()
        .find(|diagnostic| diagnostic.code == "PDFA4-004")
        .expect("missing metadata diagnostic");
    assert_eq!(metadata.requirement_id, "pdf.PDFA4-004");
    assert_eq!(
        metadata.citations[0].uri,
        "https://www.iso.org/obp/ui/#iso:std:iso:19005"
    );

    let parsed = Report::from_json(&report.to_json()).expect("report round-trips");
    assert_eq!(parsed, report);
}

#[test]
fn pdf_conform_validates_a_conforming_pdfa4() {
    let bytes = conforming_pdfa4();
    let report = conform(&bytes, Format::Pdf, Some("pdfa4")).expect("lens runs");
    assert!(report.is_valid(), "{report:?}");
    assert!(report.diagnostics().is_empty());

    let ua2 = conform(&bytes, Format::Pdf, Some("pdfua2")).expect("lens runs");
    assert!(!ua2.is_valid());
    assert_eq!(ua2.profile.id, "pdf-ua-2");
    assert!(ua2
        .diagnostics()
        .iter()
        .any(|diagnostic| diagnostic.code == "PDFUA2-002"));
}

#[test]
fn pdf_conform_without_a_profile_runs_the_structural_lens() {
    let report = conform(&plain_pdf(), Format::Pdf, None).expect("structural lens runs");
    assert!(report.is_valid());
    assert_eq!(report.profile.id, "structural");
    assert!(report.diagnostics().is_empty());
}

#[test]
fn pdf_profiles_accept_the_report_id_alias() {
    let bytes = plain_pdf();
    let by_name = conform(&bytes, Format::Pdf, Some("pdfa4")).expect("name resolves");
    let by_id = conform(&bytes, Format::Pdf, Some("pdf-a-4")).expect("id resolves");
    assert_eq!(by_name, by_id);
}

// ---- CGM ---------------------------------------------------------------

#[test]
fn cgm_conform_returns_a_webcgm_21_diagnostics_v1_report() {
    let report = conform(&valid_webcgm(), Format::Cgm, None).expect("lens runs");
    assert!(report.is_valid(), "{report:?}");
    assert_eq!(report.producer.name, "eikogram-cgm-conform");
    assert_eq!(report.profile.id, "webcgm-2.1");
    assert!(report.diagnostics().is_empty());

    let failing = conform(&webcgm_missing_profile_id(), Format::Cgm, None).expect("lens runs");
    assert!(!failing.is_valid());
    let diagnostic = failing
        .diagnostics()
        .iter()
        .find(|diagnostic| diagnostic.code == "missing_profile_id")
        .expect("missing_profile_id diagnostic");
    assert_eq!(diagnostic.requirement_id, "webcgm.missing_profile_id");
    let Some(lens_core::Location::Binary(location)) = &diagnostic.location else {
        panic!("missing binary location: {diagnostic:?}");
    };
    assert!(location.byte_offset.is_some());
    assert_eq!(
        Report::from_json(&failing.to_json()).expect("report round-trips"),
        failing
    );
}

#[test]
fn cgm_profile_accepts_the_name_and_the_report_id() {
    let bytes = valid_webcgm();
    let default = conform(&bytes, Format::Cgm, None).expect("default runs");
    assert_eq!(
        default,
        conform(&bytes, Format::Cgm, Some("webcgm21")).expect("name runs")
    );
    assert_eq!(
        default,
        conform(&bytes, Format::Cgm, Some("webcgm-2.1")).expect("id runs")
    );
}

// ---- composition errors ------------------------------------------------

#[test]
fn formats_without_a_rust_lens_answer_no_conform_lens() {
    for format in [
        Format::Svg,
        Format::Emf,
        Format::Ps,
        Format::Png,
        Format::Dib,
        Format::Qr,
    ] {
        assert!(!format.has_conform_lens(), "{format}");
        let error = conform(b"anything", format, None).expect_err("no lens, no fake pass");
        assert_eq!(error, Error::NoConformLens { format });
        assert_eq!(
            error.to_string(),
            format!("no Rust conform lens for {format}")
        );
    }
    assert!(Format::Pdf.has_conform_lens());
    assert!(Format::Cgm.has_conform_lens());
}

#[test]
fn unknown_profiles_name_the_known_profiles() {
    let error = conform(&plain_pdf(), Format::Pdf, Some("pdfx")).expect_err("pdfx is not defined");
    assert_eq!(
        error,
        Error::UnknownProfile {
            format: Format::Pdf,
            profile: "pdfx".to_string()
        }
    );
    let message = error.to_string();
    assert!(
        message.contains("unknown profile `pdfx` for pdf"),
        "{message}"
    );
    assert!(
        message.contains("known profiles: pdfa4, pdfua2, wtpdf"),
        "{message}"
    );

    let error = conform(&valid_webcgm(), Format::Cgm, Some("webcgm20"))
        .expect_err("webcgm20 is not defined");
    assert_eq!(
        error,
        Error::UnknownProfile {
            format: Format::Cgm,
            profile: "webcgm20".to_string()
        }
    );
    let message = error.to_string();
    assert!(
        message.contains("unknown profile `webcgm20` for cgm"),
        "{message}"
    );
    assert!(message.contains("known profiles: webcgm21"), "{message}");
}

#[test]
fn unparseable_input_is_a_decode_error() {
    let error = conform(b"%PDF-2.0\nnot an object at all", Format::Pdf, None)
        .expect_err("malformed PDF cannot be validated");
    assert!(matches!(
        error,
        Error::Decode {
            format: Format::Pdf,
            ..
        }
    ));
    assert!(error.to_string().starts_with("cannot decode pdf input:"));

    let error =
        conform(b"BEGMF", Format::Cgm, None).expect_err("truncated CGM cannot be validated");
    assert!(matches!(
        error,
        Error::Decode {
            format: Format::Cgm,
            ..
        }
    ));
    assert!(error.to_string().starts_with("cannot decode cgm input:"));
}
