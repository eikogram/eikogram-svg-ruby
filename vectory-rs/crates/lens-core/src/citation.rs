//! Citations: pointers to the text a requirement comes from.

use serde::{Deserialize, Serialize};

use crate::error::{schema, Error};

/// A pointer to the specification text a requirement comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Citation {
    /// An absolute URI (`https://...`, `urn:...`).
    pub uri: String,
    /// A non-empty human name for the cited text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

impl Citation {
    /// A citation of `uri` with no label.
    #[must_use]
    pub fn new(uri: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            label: None,
        }
    }

    /// Adds a human name for the cited text.
    #[must_use]
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Checks the schema's citation shape: an absolute URI
    /// (`scheme:non-whitespace`) and, when present, a non-empty label.
    pub(crate) fn validate(&self) -> Result<(), Error> {
        if !is_absolute_uri(&self.uri) {
            return Err(schema("uri", "must be an absolute URI"));
        }
        if self.label.as_deref() == Some("") {
            return Err(schema("label", "must not be empty"));
        }
        Ok(())
    }
}

/// Whether `uri` matches the schema's absolute URI pattern
/// `^[A-Za-z][A-Za-z0-9+.-]*:\S+$`.
fn is_absolute_uri(uri: &str) -> bool {
    let Some((scheme, rest)) = uri.split_once(':') else {
        return false;
    };
    let mut chars = scheme.chars();
    matches!(chars.next(), Some(first) if first.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        && !rest.is_empty()
        && rest.chars().all(|c| !c.is_whitespace())
}

#[cfg(test)]
mod tests {
    use super::is_absolute_uri;

    #[test]
    fn absolute_uris_follow_the_schema_pattern() {
        assert!(is_absolute_uri(
            "https://www.iso.org/obp/ui/#iso:std:iso:19005"
        ));
        assert!(is_absolute_uri("urn:example:spec"));
        assert!(!is_absolute_uri("www.iso.org"));
        assert!(!is_absolute_uri("1https://example.org"));
        assert!(!is_absolute_uri("https:"));
        assert!(!is_absolute_uri("https://example.org/has space"));
    }
}
