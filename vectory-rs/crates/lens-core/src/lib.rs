//! # lens-core — the diagnostics-v1 report model
//!
//! The Rust model of the claricle/lens_core diagnostics wire format,
//! schema version 1 (claricle/claricle#172): a [`Report`] carrying a
//! [`Producer`], the [`Profile`] checked, the verdict, the derived
//! [`Summary`] and the ordered [`Diagnostic`] list. The JSON form is the
//! canonical JSON of the Ruby model: two-space indent, schema member
//! order, one trailing newline.
//!
//! The wire member naming follows the schema (`kind`); the Rust field
//! names the finding code as the format crates do, [`Diagnostic::code`].
//!
//! Unknown object members are permitted by the schema for additive
//! evolution; they are ignored on deserialization.

pub mod citation;
pub mod diagnostic;
pub mod error;
pub mod location;
pub mod profile;
pub mod report;

pub use citation::Citation;
pub use diagnostic::{Context, Diagnostic, Disposition, Severity};
pub use error::Error;
pub use location::{BinaryLocation, Location, XmlLocation};
pub use profile::{Producer, Profile};
pub use report::{Conversion, Coverage, CoverageCounters, Report, Summary};

/// The diagnostics wire format major version this crate reads and writes
/// (the `schema_version` member). It is independent of the crate version.
pub const SCHEMA_VERSION: u32 = 1;
