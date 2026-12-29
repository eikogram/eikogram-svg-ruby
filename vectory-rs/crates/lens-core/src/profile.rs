//! Producers and profiles: who made a report and what rule set ran.

use serde::{Deserialize, Serialize};

use crate::citation::Citation;
use crate::error::{schema, Error};

/// The tool that made a report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Producer {
    /// Non-empty tool name.
    pub name: String,
    /// Non-empty tool version.
    pub version: String,
}

impl Producer {
    /// A producer named `name` at `version`.
    #[must_use]
    pub fn new(name: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            version: version.into(),
        }
    }

    pub(crate) fn validate(&self) -> Result<(), Error> {
        if self.name.is_empty() {
            return Err(schema("producer.name", "must not be empty"));
        }
        if self.version.is_empty() {
            return Err(schema("producer.version", "must not be empty"));
        }
        Ok(())
    }
}

/// The profile (rule set) a document was checked against.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    /// Non-empty profile identifier.
    pub id: String,
    /// The specification citations the profile rests on (may be empty).
    #[serde(default)]
    pub citations: Vec<Citation>,
}

impl Profile {
    /// A profile with the given id and citations.
    #[must_use]
    pub fn new(id: impl Into<String>, citations: Vec<Citation>) -> Self {
        Self {
            id: id.into(),
            citations,
        }
    }

    pub(crate) fn validate(&self) -> Result<(), Error> {
        if self.id.is_empty() {
            return Err(schema("profile.id", "must not be empty"));
        }
        for citation in &self.citations {
            citation.validate()?;
        }
        Ok(())
    }
}
