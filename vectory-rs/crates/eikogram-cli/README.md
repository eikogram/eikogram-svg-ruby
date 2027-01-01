# eikogram-cli — the `eikogram` command (Rust)

The Rust half of the `eikogram` CLI (eikogram/eikogram-svg-ruby#177): one
binary, `eikogram`, that validates graphics files by format.

```sh
eikogram validate FILE... [--profile NAME] [--json]
eikogram formats [--json]
eikogram profiles [--json]
eikogram --version
```

## `validate`

`validate` detects each file's format from its bytes — SVG, PDF, CGM
(binary or clear text), EMF, PostScript/EPS, PNG — and runs the format's
Rust conformance lens through `claricle::conform`, consuming its
diagnostics-v1 report (claricle/claricle#172):

| Format | Rust lens (via `claricle::conform`) | Profiles |
|---|---|---|
| SVG | `eikogram-svg::conform` | `svg_2_secure_static` (default), `svg-secure-static` |
| PDF | `eikogram-pdf::conform` | `pdfa4`, `pdfua2`, `wtpdf`; default `structural` |
| CGM | `eikogram-cgm::conform` | `webcgm21` (default) |
| EMF | `claricle::emf_conform` | `emf` (default), `emf-strict`, `emf-tolerant` |
| PostScript/EPS | `eikogram-ps::conform` | `postscript-level-1`, `postscript-level-2`, `postscript-level-3`; default resolves the document's `%%LanguageLevel` (Level 3 when absent) |
| PNG | `claricle::png_conform` | `png` (default), `png-1.2`, `png1` |

The hub's `Error` mapping keeps the command's exit-code contract:

* `Error::Decode` is a nonconformant report carrying a `<format>.parse`
  diagnostic (`pdf.parse`, `svg.parse`, `postscript.parse`, ...), exiting 1.
* `Error::UnknownProfile` is a could-not-validate report naming the format's
  known profiles, exiting 2.
* `Error::NoConformLens` reports `no_validator` for that format and exits 2.
  Every format the CLI detects now has a hub conform lens, so this is a
  defensive path; the Ruby gem named by the report supplies the validation
  lens.
* Report findings decide the verdict: an error diagnostic makes the file
  nonconformant (exit 1); warnings do not fail a file (exit 0).

CGM diagnostic codes are the snake-case codes of the lens
(`missing_profile_id`, `webcgm.missing_profile_id`), matching the Ruby
`eikogram-cgm-conform` gem.

WMF has no Rust conform lens in the hub and is not detected; WMF bytes
answer `format not detected` and exit 2.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | every file validated conformant (warnings do not fail a file) |
| 1 | at least one file is nonconformant (the validator reported an error) |
| 2 | the command could not validate: usage error, unreadable file, undetected format, unknown profile, or no Rust validator for the format |

## Build and test

```sh
cargo test -p eikogram-cli
cargo clippy -p eikogram-cli --all-targets -- -D warnings
cargo fmt --all -- --check
```
