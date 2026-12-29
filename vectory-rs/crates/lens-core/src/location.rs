//! Locations: where a diagnostic applies.
//!
//! `type` says which coordinates are meaningful; a coordinate that is
//! not known is omitted from the wire form, never replaced by a
//! placeholder. `xml` carries `line` (>= 1), `column` (>= 1) and `path`;
//! `binary` carries `byte_offset` (>= 0), `byte_length` (>= 0),
//! `record_index` (>= 0) and `record_type`.

use serde::{Deserialize, Serialize};

use crate::error::{schema, Error};

/// Coordinates of a finding in an XML (or XML-derived) document.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct XmlLocation {
    /// One-based line number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    /// One-based column number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<u32>,
    /// An element path, e.g. `/root/item[2]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl XmlLocation {
    /// A location with no coordinates yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn line(mut self, line: u32) -> Self {
        self.line = Some(line);
        self
    }

    #[must_use]
    pub fn column(mut self, column: u32) -> Self {
        self.column = Some(column);
        self
    }

    #[must_use]
    pub fn path(mut self, path: impl Into<String>) -> Self {
        self.path = Some(path.into());
        self
    }
}

impl From<XmlLocation> for Location {
    fn from(xml: XmlLocation) -> Self {
        Self::Xml(xml)
    }
}

/// Coordinates of a finding in a binary document.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BinaryLocation {
    /// Zero-based byte offset of the finding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub byte_offset: Option<u64>,
    /// Length in bytes of the offending span.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub byte_length: Option<u64>,
    /// Zero-based index of the offending record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record_index: Option<u64>,
    /// The record type of the offending record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record_type: Option<String>,
}

impl BinaryLocation {
    /// A location with no coordinates yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn byte_offset(mut self, byte_offset: u64) -> Self {
        self.byte_offset = Some(byte_offset);
        self
    }

    #[must_use]
    pub fn byte_length(mut self, byte_length: u64) -> Self {
        self.byte_length = Some(byte_length);
        self
    }

    #[must_use]
    pub fn record_index(mut self, record_index: u64) -> Self {
        self.record_index = Some(record_index);
        self
    }

    #[must_use]
    pub fn record_type(mut self, record_type: impl Into<String>) -> Self {
        self.record_type = Some(record_type.into());
        self
    }
}

impl From<BinaryLocation> for Location {
    fn from(binary: BinaryLocation) -> Self {
        Self::Binary(binary)
    }
}

/// Where a diagnostic applies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Location {
    /// An XML location.
    Xml(XmlLocation),
    /// A binary location.
    Binary(BinaryLocation),
}

impl Location {
    /// An XML location with no coordinates yet.
    #[must_use]
    pub fn xml() -> Self {
        Self::Xml(XmlLocation::default())
    }

    /// A binary location at `byte_offset`.
    #[must_use]
    pub fn binary(byte_offset: u64) -> Self {
        Self::Binary(BinaryLocation {
            byte_offset: Some(byte_offset),
            ..BinaryLocation::default()
        })
    }

    pub(crate) fn validate(&self) -> Result<(), Error> {
        match self {
            Self::Xml(xml) => {
                if xml.line == Some(0) {
                    return Err(schema("line", "must be >= 1"));
                }
                if xml.column == Some(0) {
                    return Err(schema("column", "must be >= 1"));
                }
                if xml.path.as_deref() == Some("") {
                    return Err(schema("path", "must not be empty"));
                }
                Ok(())
            }
            Self::Binary(binary) => {
                if binary.record_type.as_deref() == Some("") {
                    return Err(schema("record_type", "must not be empty"));
                }
                Ok(())
            }
        }
    }
}
