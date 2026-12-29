//! Diagnostics: one finding, its severity, code, requirement and place.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::citation::Citation;
use crate::error::{schema, Error};
use crate::location::Location;

/// How serious a diagnostic is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    /// The wire name (`error`, `warning`, `info`).
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        }
    }
}

impl std::fmt::Display for Severity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What happened to a reported feature during a conversion (the
/// `disposition` member of a loss-ledger diagnostic).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Disposition {
    Dropped,
    Approximated,
    Substituted,
    Preserved,
}

/// Supporting values attached to a diagnostic, sorted by key on the wire.
pub type Context = BTreeMap<String, serde_json::Value>;

/// One finding.
///
/// The open-vocabulary finding code is the wire member `kind`; the Rust
/// field is `code`, the name the format crates use.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub severity: Severity,
    #[serde(rename = "kind")]
    pub code: String,
    pub requirement_id: String,
    pub message: String,
    #[serde(default)]
    pub citations: Vec<Citation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remediation: Option<String>,
    #[serde(default)]
    pub context: Context,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<Location>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disposition: Option<Disposition>,
}

impl Diagnostic {
    /// A diagnostic with only its required members.
    #[must_use]
    pub fn new(
        severity: Severity,
        code: impl Into<String>,
        requirement_id: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            severity,
            code: code.into(),
            requirement_id: requirement_id.into(),
            message: message.into(),
            citations: Vec::new(),
            remediation: None,
            context: Context::new(),
            location: None,
            disposition: None,
        }
    }

    /// An error-severity diagnostic.
    #[must_use]
    pub fn error(
        code: impl Into<String>,
        requirement_id: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self::new(Severity::Error, code, requirement_id, message)
    }

    /// A warning-severity diagnostic.
    #[must_use]
    pub fn warning(
        code: impl Into<String>,
        requirement_id: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self::new(Severity::Warning, code, requirement_id, message)
    }

    /// An info-severity diagnostic.
    #[must_use]
    pub fn info(
        code: impl Into<String>,
        requirement_id: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self::new(Severity::Info, code, requirement_id, message)
    }

    /// Attaches the citation list (cloned for each diagnostic, as the
    /// Ruby lens adapters do with the profile's citations).
    #[must_use]
    pub fn with_citations(mut self, citations: &[Citation]) -> Self {
        self.citations = citations.to_vec();
        self
    }

    /// Attaches one supporting value.
    #[must_use]
    pub fn with_context(
        mut self,
        key: impl Into<String>,
        value: impl Into<serde_json::Value>,
    ) -> Self {
        self.context.insert(key.into(), value.into());
        self
    }

    /// Attaches a remediation.
    #[must_use]
    pub fn with_remediation(mut self, remediation: impl Into<String>) -> Self {
        self.remediation = Some(remediation.into());
        self
    }

    /// Attaches the location of the finding.
    #[must_use]
    pub fn with_location(mut self, location: Location) -> Self {
        self.location = Some(location);
        self
    }

    /// Attaches a conversion disposition.
    #[must_use]
    pub fn with_disposition(mut self, disposition: Disposition) -> Self {
        self.disposition = Some(disposition);
        self
    }

    /// Whether this diagnostic is an error.
    #[must_use]
    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }

    pub(crate) fn validate(&self, index: usize) -> Result<(), Error> {
        let at = |member: &str| format!("diagnostics[{index}].{member}");
        if self.code.is_empty() {
            return Err(Error::Schema(format!("`{}` must not be empty", at("kind"))));
        }
        if self.requirement_id.is_empty() {
            return Err(Error::Schema(format!(
                "`{}` must not be empty",
                at("requirement_id")
            )));
        }
        if self.message.is_empty() {
            return Err(Error::Schema(format!(
                "`{}` must not be empty",
                at("message")
            )));
        }
        if self.remediation.as_deref() == Some("") {
            return Err(schema(&at("remediation"), "must not be empty"));
        }
        for citation in &self.citations {
            citation.validate()?;
        }
        if let Some(location) = &self.location {
            location.validate()?;
        }
        Ok(())
    }
}
