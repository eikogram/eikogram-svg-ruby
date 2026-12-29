//! Report errors: invalid documents and unsupported schema versions.

use std::fmt;

/// Why a diagnostics-v1 document could not be read as a
/// [`Report`](crate::Report).
#[derive(Debug)]
pub enum Error {
    /// The document is not the JSON of the report model.
    Json(serde_json::Error),
    /// `schema_version` names a version this crate does not implement.
    UnsupportedVersion(u32),
    /// The document violates a diagnostics-v1 invariant: a required
    /// member is empty, the summary disagrees with the diagnostics, or
    /// `valid` is true alongside an error diagnostic.
    Schema(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Json(error) => write!(f, "invalid diagnostics JSON: {error}"),
            Error::UnsupportedVersion(version) => write!(
                f,
                "schema_version {version} is not supported (this crate implements schema version {})",
                crate::SCHEMA_VERSION
            ),
            Error::Schema(detail) => write!(f, "invalid diagnostics report: {detail}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Json(error) => Some(error),
            Error::UnsupportedVersion(_) | Error::Schema(_) => None,
        }
    }
}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

/// A schema violation naming the member at fault.
pub(crate) fn schema(member: &str, detail: impl fmt::Display) -> Error {
    Error::Schema(format!("`{member}` {detail}"))
}
