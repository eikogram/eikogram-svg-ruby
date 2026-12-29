//! The report: a producer, a profile, a verdict, the derived summary and
//! the ordered diagnostics.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

use crate::diagnostic::{Diagnostic, Severity};
use crate::error::{schema, Error};
use crate::profile::{Producer, Profile};
use crate::SCHEMA_VERSION;

/// Severity counts derived from a report's diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Summary {
    pub errors: usize,
    pub warnings: usize,
    pub infos: usize,
}

impl Summary {
    /// Counts the severities of `diagnostics`.
    #[must_use]
    pub fn of(diagnostics: &[Diagnostic]) -> Self {
        let mut summary = Self::default();
        for diagnostic in diagnostics {
            match diagnostic.severity {
                Severity::Error => summary.errors += 1,
                Severity::Warning => summary.warnings += 1,
                Severity::Info => summary.infos += 1,
            }
        }
        summary
    }
}

/// Source and target formats of a conversion (a loss-ledger report).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conversion {
    /// Non-empty source format name.
    pub source_format: String,
    /// Non-empty target format name.
    pub target_format: String,
}

/// Coverage tallies for one producer-defined name.
///
/// Members follow the canonical (lexical) member order of the wire
/// format: `checked`, `errors`, `infos`, `seen`, `warnings`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverageCounters {
    /// Units checked against the report's profile.
    pub checked: usize,
    /// Error findings those checks produced.
    pub errors: usize,
    /// Informational findings those checks produced.
    pub infos: usize,
    /// Units encountered for this name.
    pub seen: usize,
    /// Warning findings those checks produced.
    pub warnings: usize,
}

/// Named coverage counters for a report's profile (the optional
/// `coverage` member).
///
/// Members follow the canonical (lexical) member order of the wire
/// format: `counts`, `unit`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Coverage {
    /// Counter records keyed by producer-defined name.
    pub counts: BTreeMap<String, CoverageCounters>,
    /// Non-empty name of the unit counted.
    pub unit: String,
}

/// A diagnostics-v1 report.
///
/// `valid` is stated by the producer, not derived from the diagnostics
/// alone; [`Report::new`] sets it to whether the diagnostics hold an
/// error. `summary` is always derived from the diagnostics, and a
/// document is rejected when its wire summary disagrees.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    pub schema_version: u32,
    pub producer: Producer,
    pub profile: Profile,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,
    pub valid: bool,
    pub summary: Summary,
    pub diagnostics: Vec<Diagnostic>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversion: Option<Conversion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coverage: Option<Coverage>,
}

/// The deserialization form of [`Report`], validated by
/// [`Report::try_from`] before a report is handed out.
#[derive(Deserialize)]
struct ReportFields {
    schema_version: u32,
    producer: Producer,
    profile: Profile,
    #[serde(default)]
    timestamp: Option<String>,
    valid: bool,
    summary: Summary,
    diagnostics: Vec<Diagnostic>,
    #[serde(default)]
    conversion: Option<Conversion>,
    #[serde(default)]
    coverage: Option<Coverage>,
}

impl TryFrom<ReportFields> for Report {
    type Error = Error;

    fn try_from(fields: ReportFields) -> Result<Self, Self::Error> {
        let report = Self {
            schema_version: fields.schema_version,
            producer: fields.producer,
            profile: fields.profile,
            timestamp: fields.timestamp,
            valid: fields.valid,
            summary: fields.summary,
            diagnostics: fields.diagnostics,
            conversion: fields.conversion,
            coverage: fields.coverage,
        };
        report.validate()?;
        Ok(report)
    }
}

impl<'de> Deserialize<'de> for Report {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let fields = ReportFields::deserialize(deserializer)?;
        Self::try_from(fields).map_err(serde::de::Error::custom)
    }
}

impl Report {
    /// Build a lens report from its producer, profile and diagnostics:
    /// schema version 1, `summary` counted from the diagnostics, and
    /// `valid` true when no diagnostic is an error.
    #[must_use]
    pub fn new(producer: Producer, profile: Profile, diagnostics: Vec<Diagnostic>) -> Self {
        let summary = Summary::of(&diagnostics);
        Self {
            schema_version: SCHEMA_VERSION,
            producer,
            profile,
            timestamp: None,
            valid: summary.errors == 0,
            summary,
            diagnostics,
            conversion: None,
            coverage: None,
        }
    }

    /// Attaches the caller-supplied timestamp (never defaulted).
    #[must_use]
    pub fn with_timestamp(mut self, timestamp: impl Into<String>) -> Self {
        self.timestamp = Some(timestamp.into());
        self
    }

    /// Attaches the conversion ledger.
    #[must_use]
    pub fn with_conversion(mut self, conversion: Conversion) -> Self {
        self.conversion = Some(conversion);
        self
    }

    /// Attaches coverage counters.
    #[must_use]
    pub fn with_coverage(mut self, coverage: Coverage) -> Self {
        self.coverage = Some(coverage);
        self
    }

    /// Whether the report states the document conforms.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.valid
    }

    /// The diagnostics, in the producer's order.
    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// The severity counts derived from the diagnostics.
    #[must_use]
    pub fn summary(&self) -> Summary {
        Summary::of(&self.diagnostics)
    }

    /// Parse a diagnostics-v1 JSON document.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Json`] for malformed JSON, [`Error::UnsupportedVersion`]
    /// for a `schema_version` other than 1, and [`Error::Schema`] for a
    /// document that violates a diagnostics-v1 invariant.
    pub fn from_json(json: &str) -> Result<Self, Error> {
        let fields: ReportFields = serde_json::from_str(json)?;
        Self::try_from(fields)
    }

    /// Render the canonical diagnostics-v1 JSON: two-space indent,
    /// schema member order, and one trailing newline.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut json = serde_json::to_string_pretty(self)
            .expect("a diagnostics report always serializes to JSON");
        json.push('\n');
        json
    }

    /// Check the diagnostics-v1 invariants: the schema version, non-empty
    /// required members, the summary derived from the diagnostics, and
    /// `valid` never true alongside an error diagnostic.
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnsupportedVersion`] or [`Error::Schema`].
    pub fn validate(&self) -> Result<(), Error> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(Error::UnsupportedVersion(self.schema_version));
        }
        self.producer.validate()?;
        self.profile.validate()?;
        if let Some(timestamp) = &self.timestamp {
            validate_timestamp(timestamp)?;
        }
        for (index, diagnostic) in self.diagnostics.iter().enumerate() {
            diagnostic.validate(index)?;
        }
        let expected = self.summary();
        if self.summary != expected {
            return Err(schema(
                "summary",
                format!(
                    "is {} errors, {} warnings, {} infos but the diagnostics contain \
                     {} errors, {} warnings, {} infos",
                    self.summary.errors,
                    self.summary.warnings,
                    self.summary.infos,
                    expected.errors,
                    expected.warnings,
                    expected.infos
                ),
            ));
        }
        if self.valid && expected.errors > 0 {
            return Err(schema("valid", "cannot be true when the report has errors"));
        }
        if let Some(conversion) = &self.conversion {
            if conversion.source_format.is_empty() {
                return Err(schema("conversion.source_format", "must not be empty"));
            }
            if conversion.target_format.is_empty() {
                return Err(schema("conversion.target_format", "must not be empty"));
            }
        }
        if let Some(coverage) = &self.coverage {
            if coverage.unit.is_empty() {
                return Err(schema("coverage.unit", "must not be empty"));
            }
            for (name, counters) in &coverage.counts {
                if counters.checked > counters.seen {
                    return Err(schema(
                        &format!("coverage.counts.{name}.checked"),
                        "must be <= seen",
                    ));
                }
            }
        }
        Ok(())
    }
}

/// Whether `timestamp` is an RFC 3339 date-time with an explicit offset,
/// within clock limits.
fn validate_timestamp(timestamp: &str) -> Result<(), Error> {
    let invalid = || {
        schema(
            "timestamp",
            "must be an RFC 3339 timestamp with an explicit offset",
        )
    };
    let (date, time) = timestamp.split_once('T').ok_or_else(invalid)?;
    let date_parts: Vec<&str> = date.split('-').collect();
    if date_parts.len() != 3
        || date_parts[0].len() != 4
        || date_parts[1].len() != 2
        || date_parts[2].len() != 2
    {
        return Err(invalid());
    }
    let number = |text: &str| text.parse::<u32>().map_err(|_| invalid());
    let year = number(date_parts[0])?;
    let month = number(date_parts[1])?;
    let day = number(date_parts[2])?;
    if year == 0 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return Err(invalid());
    }
    let (clock, offset) = match time.find(['Z', '+', '-']) {
        Some(index) => (&time[..index], &time[index..]),
        None => return Err(invalid()),
    };
    let (clock, _) = clock.split_once('.').unwrap_or((clock, ""));
    let clock_parts: Vec<&str> = clock.split(':').collect();
    if clock_parts.len() != 3
        || clock_parts.iter().any(|part| part.len() != 2)
        || number(clock_parts[0])? > 23
        || number(clock_parts[1])? > 59
        || number(clock_parts[2])? > 59
    {
        return Err(invalid());
    }
    if offset != "Z" {
        let Some(sign_offset) = offset.strip_prefix(['+', '-']) else {
            return Err(invalid());
        };
        let offset_parts: Vec<&str> = sign_offset.split(':').collect();
        if offset_parts.len() != 2
            || offset_parts.iter().any(|part| part.len() != 2)
            || number(offset_parts[0])? > 23
            || number(offset_parts[1])? > 59
        {
            return Err(invalid());
        }
    }
    Ok(())
}
