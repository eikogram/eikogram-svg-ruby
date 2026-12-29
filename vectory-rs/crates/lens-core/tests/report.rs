//! The diagnostics-v1 wire form: the Ruby lens_core golden reports
//! (claricle/lens_core spec/fixtures/v1/golden/examples) must serialize
//! byte for byte, parse back, and the schema invariants must reject
//! inconsistent documents.

use lens_core::{
    BinaryLocation, Citation, Conversion, Coverage, CoverageCounters, Diagnostic, Disposition,
    Error, Location, Producer, Profile, Report, Severity, Summary, XmlLocation,
};
use std::collections::BTreeMap;

const XML_LOCATION_GOLDEN: &str = include_str!("golden/xml-location.json");
const BINARY_LOCATION_GOLDEN: &str = include_str!("golden/binary-location.json");
const COVERAGE_GOLDEN: &str = include_str!("golden/coverage.json");

fn xml_location_report() -> Report {
    let citation = Citation::new("https://example.org/specs/xml-profile/1.0")
        .with_label("Example XML Profile 1.0");
    let diagnostic = Diagnostic::new(
        Severity::Error,
        "missing_attribute",
        "XML-ATTR-001",
        "Element is missing the required attribute.",
    )
    .with_citations(&[Citation::new(
        "https://example.org/specs/xml-profile/1.0#attributes",
    )])
    .with_remediation("Add the required attribute.")
    .with_context("attribute", "id")
    .with_context("element", "item")
    .with_location(Location::from(
        XmlLocation::new().line(12).column(4).path("/root/item[2]"),
    ));
    Report::new(
        Producer::new("example-xml-lens", "1.0.0"),
        Profile::new("example-xml-profile", vec![citation]),
        vec![diagnostic],
    )
}

fn binary_location_report() -> Report {
    let profile = Profile::new(
        "example-binary-profile",
        vec![Citation::new("https://example.org/specs/binary-format/3")],
    );
    let checksum = Diagnostic::new(
        Severity::Error,
        "bad_checksum",
        "BIN-CRC-001",
        "Record checksum does not match.",
    )
    .with_context("actual", "0x0BADF00D")
    .with_context("expected", "0xDEADBEEF")
    .with_location(Location::from(
        BinaryLocation::new()
            .byte_offset(64)
            .byte_length(4)
            .record_index(2)
            .record_type("HDR"),
    ));
    let padding = Diagnostic::new(
        Severity::Info,
        "padding_note",
        "BIN-PAD-003",
        "Trailing padding was ignored.",
    )
    .with_location(Location::binary(128));
    Report::new(
        Producer::new("example-binary-lens", "1.0.0"),
        profile,
        vec![checksum, padding],
    )
}

fn coverage_report() -> Report {
    let mut counts = BTreeMap::new();
    counts.insert(
        "DATA".to_string(),
        CoverageCounters {
            checked: 2,
            errors: 1,
            infos: 1,
            seen: 3,
            warnings: 1,
        },
    );
    counts.insert(
        "HEADER".to_string(),
        CoverageCounters {
            checked: 1,
            errors: 0,
            infos: 0,
            seen: 1,
            warnings: 0,
        },
    );
    Report::new(
        Producer::new("example-coverage-lens", "1.0.0"),
        Profile::new("example-chunk-profile", Vec::new()),
        Vec::new(),
    )
    .with_coverage(Coverage {
        counts,
        unit: "chunk".to_string(),
    })
}

#[test]
fn xml_location_report_matches_the_lens_core_golden() {
    assert_eq!(xml_location_report().to_json(), XML_LOCATION_GOLDEN);
}

#[test]
fn binary_location_report_matches_the_lens_core_golden() {
    assert_eq!(binary_location_report().to_json(), BINARY_LOCATION_GOLDEN);
}

#[test]
fn coverage_report_matches_the_lens_core_golden() {
    assert_eq!(coverage_report().to_json(), COVERAGE_GOLDEN);
}

#[test]
fn golden_reports_round_trip_through_the_schema() {
    for golden in [XML_LOCATION_GOLDEN, BINARY_LOCATION_GOLDEN, COVERAGE_GOLDEN] {
        let report = Report::from_json(golden).expect("golden parses");
        assert_eq!(report.to_json(), golden);
        let via_serde: Report = serde_json::from_str(golden).expect("serde parse validates");
        assert_eq!(via_serde, report);
    }
}

#[test]
fn report_new_derives_summary_and_validity() {
    let report = xml_location_report();
    assert_eq!(
        report.summary,
        Summary {
            errors: 1,
            warnings: 0,
            infos: 0
        }
    );
    assert!(!report.is_valid());
    assert_eq!(report.diagnostics().len(), 1);
    assert_eq!(report.schema_version, 1);

    let clean = Report::new(
        Producer::new("lens", "0.1.0"),
        Profile::new("p", Vec::new()),
        vec![Diagnostic::warning("w", "req.w", "a warning")],
    );
    assert!(clean.is_valid());
    assert_eq!(clean.summary.warnings, 1);
}

#[test]
fn severity_only_errors_fail_validity() {
    let report = Report::new(
        Producer::new("lens", "0.1.0"),
        Profile::new("p", Vec::new()),
        vec![
            Diagnostic::warning("w", "req.w", "a warning"),
            Diagnostic::info("i", "req.i", "an info"),
        ],
    );
    assert!(report.is_valid());
    assert_eq!(report.summary().infos, 1);
}

#[test]
fn diagnostic_serializes_the_code_as_kind() {
    let diagnostic = Diagnostic::error("PDFA4-001", "pdf.PDFA4-001", "header shall be 2.0");
    let json = serde_json::to_value(&diagnostic).expect("serializes");
    assert_eq!(json["kind"], "PDFA4-001");
    assert_eq!(json["requirement_id"], "pdf.PDFA4-001");
    assert!(json.get("code").is_none());
    assert_eq!(json["citations"], serde_json::json!([]));
    assert_eq!(json["context"], serde_json::json!({}));
    assert!(json.get("location").is_none());

    let parsed: Diagnostic = serde_json::from_value(json).expect("parses");
    assert_eq!(parsed, diagnostic);
}

#[test]
fn disposition_and_location_coordinates_round_trip() {
    let diagnostic = Diagnostic::info("kept", "req.k", "preserved")
        .with_disposition(Disposition::Preserved)
        .with_location(Location::from(
            BinaryLocation::new().byte_offset(0).record_type("BEGIN"),
        ));
    let json = serde_json::to_value(&diagnostic).expect("serializes");
    assert_eq!(json["disposition"], "preserved");
    assert_eq!(json["location"]["type"], "binary");
    assert_eq!(json["location"]["byte_offset"], 0);
    let parsed: Diagnostic = serde_json::from_value(json).expect("parses");
    assert_eq!(parsed, diagnostic);
}

#[test]
fn unsupported_schema_version_is_rejected() {
    let json = XML_LOCATION_GOLDEN.replace("\"schema_version\": 1", "\"schema_version\": 2");
    let error = Report::from_json(&json).expect_err("version 2 is refused");
    assert!(matches!(error, Error::UnsupportedVersion(2)), "{error}");
}

#[test]
fn summary_disagreeing_with_diagnostics_is_rejected() {
    let json = XML_LOCATION_GOLDEN.replace("\"errors\": 1", "\"errors\": 2");
    let error = Report::from_json(&json).expect_err("summary mismatch is refused");
    assert!(matches!(error, Error::Schema(_)), "{error}");
}

#[test]
fn valid_true_with_an_error_diagnostic_is_rejected() {
    let json = XML_LOCATION_GOLDEN.replace("\"valid\": false", "\"valid\": true");
    let error = Report::from_json(&json).expect_err("valid true with errors is refused");
    assert!(matches!(error, Error::Schema(_)), "{error}");

    let mut report = xml_location_report();
    report.valid = true;
    assert!(matches!(report.validate(), Err(Error::Schema(_))));
}

#[test]
fn an_empty_required_member_is_rejected() {
    let mut report = xml_location_report();
    report.diagnostics[0].message.clear();
    assert!(matches!(report.validate(), Err(Error::Schema(_))));

    let mut report = xml_location_report();
    report.profile.id.clear();
    assert!(matches!(report.validate(), Err(Error::Schema(_))));
}

#[test]
fn malformed_json_is_a_json_error() {
    let error = Report::from_json("{ not json").expect_err("malformed JSON is refused");
    assert!(matches!(error, Error::Json(_)), "{error}");
}

#[test]
fn timestamps_must_be_rfc3339_with_an_offset() {
    let report = xml_location_report().with_timestamp("2026-12-29T12:00:00Z");
    assert!(report.validate().is_ok());
    let report = xml_location_report().with_timestamp("2026-12-29T12:00:00.125+08:00");
    assert!(report.validate().is_ok());
    for bad in [
        "2026-12-29T12:00:00",
        "yesterday",
        "2026-13-01T00:00:00Z",
        "2026-12-29T25:00:00Z",
    ] {
        let report = xml_location_report().with_timestamp(bad);
        assert!(report.validate().is_err(), "{bad} should be rejected");
    }
}

#[test]
fn conversion_requires_both_format_names() {
    let report = xml_location_report().with_conversion(Conversion {
        source_format: "emf".to_string(),
        target_format: "svg".to_string(),
    });
    assert!(report.validate().is_ok());
    let report = xml_location_report().with_conversion(Conversion {
        source_format: String::new(),
        target_format: "svg".to_string(),
    });
    assert!(matches!(report.validate(), Err(Error::Schema(_))));
}

#[test]
fn coverage_checked_must_not_exceed_seen() {
    let report = coverage_report();
    assert!(report.validate().is_ok());
    let mut counts = report.coverage.clone().expect("coverage").counts;
    counts.get_mut("DATA").expect("DATA").checked = 4;
    let broken = coverage_report().with_coverage(Coverage {
        counts,
        unit: "chunk".to_string(),
    });
    assert!(matches!(broken.validate(), Err(Error::Schema(_))));
}
