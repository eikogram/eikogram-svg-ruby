# lens-core — the diagnostics-v1 report model (Rust)

The Rust model of the [claricle/lens_core](https://github.com/claricle/lens_core)
diagnostics wire format, schema version 1: a `Report` carrying a `Producer`,
the `Profile` checked, the verdict, the derived `Summary` and the ordered
`Diagnostic` list. The JSON form is the canonical JSON of the Ruby model:
two-space indent, schema member order, one trailing newline.

```rust
use lens_core::{Citation, Diagnostic, Producer, Profile, Report};

let report = Report::new(
    Producer::new("eikogram-cgm-conform", "0.1.0"),
    Profile::new("webcgm-2.1", vec![Citation::new("https://www.w3.org/TR/WebCGM21/")]),
    vec![Diagnostic::error(
        "missing_profile_id",
        "webcgm.missing_profile_id",
        "METAFILE DESCRIPTION lacks the ProfileId:WebCGM keyword",
    )],
);
assert!(!report.is_valid());
```

The wire member naming follows the schema: the finding code is the `kind`
member on the wire, exposed as `Diagnostic::code` in Rust, the name the
format crates use. Unknown object members are permitted by the schema for
additive evolution and are ignored on deserialization.

`Report::from_json` (and serde's `Deserialize`) enforce the schema
invariants the Ruby model enforces: `schema_version` 1, non-empty required
strings, the summary derived from the diagnostics, and `valid` never true
alongside an error diagnostic.

## Position in the family

The Rust conformance lenses (`eikogram-pdf-conform`,
`eikogram-cgm-conform`) return `lens_core::Report`, as the Ruby lens gems
return `LensCore::Report`. The crate lives in the vectory-rs workspace of
`eikogram/eikogram-svg-ruby` next to the `claricle` hub, whose
`claricle::conform` composes the lenses (claricle/claricle#172).

## Development

```sh
cargo test -p lens-core
cargo clippy -p lens-core --all-targets -- -D warnings
```
