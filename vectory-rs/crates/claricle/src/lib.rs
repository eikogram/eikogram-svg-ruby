//! # claricle — the claricle hub
//!
//! The single conversion entry point over the format models and the
//! Eikogram Drawing Model (EKM): conversion is always composition through
//! the super-models (claricle/claricle#125):
//!
//! ```text
//! eikogram-svg -> eikogram -> eikogram-emf     (SVG -> EMF)
//! eikogram-emf -> eikogram -> eikogram-svg     (EMF -> SVG)
//! eikogram-cgm -> eikogram                     (CGM projection)
//! eikogram-pdf -> eikogram                     (PDF projection)
//! eikogram-postscript -> eikogram              (PostScript projection)
//! eikogram -> eikogram::raster -> eikopixel    (vector -> PNG/DIB rasterization)
//! eikopixel-png <-> eikopixel <-> eikopixel-dib (PNG <-> DIB raster lane)
//! eikomatrix-qr -> eikomatrix -> eikogram / eikopixel (QR lane)
//! ```
//!
//! [`convert`] takes the bytes, the source [`Format`], and the target
//! [`Format`], and answers the converted bytes plus a
//! [`LossReport`] (faithful or loud).
//!
//! [`conform`] takes the bytes, the source [`Format`], and an optional
//! profile, and runs the format's Rust conformance lens
//! (`eikogram_pdf::conform`, `eikogram_cgm::conform`) returning a
//! diagnostics-v1 [`lens_core::Report`]. A format with no Rust lens
//! answers [`Error::NoConformLens`], never a fake pass.
//!
//! ## Format coverage
//!
//! The vector lane composes every implemented pair through the Eikogram
//! Drawing Model ([`ToDrawing`] / [`FromDrawing`]); the raster lane composes
//! through the `eikopixel` pixel surface (`ToSurface` / `FromSurface`); the
//! matrix lane composes through the `eikomatrix` matrix-symbol super-model
//! (`ToMatrix` / `FromMatrix`) and the QR projections onto the drawing and
//! surface super-models.
//!
//! | from \ to | `svg` | `emf` | `cgm` | `pdf` | `ps` | `png` | `dib` | `qr` |
//! |-----------|-------|-------|-------|-------|------|-------|-------|------|
//! | `svg`     | —     | YES   | YES   | YES   | YES  | YES   | YES   | YES  |
//! | `emf`     | YES   | —     | YES   | YES   | YES  | YES   | YES   | YES  |
//! | `cgm`     | YES   | YES   | —     | YES   | YES  | YES   | YES   | YES  |
//! | `pdf`     | YES   | YES   | YES   | —     | YES  | YES   | YES   | YES  |
//! | `ps`      | YES   | YES   | YES   | YES   | —    | YES   | YES   | YES  |
//! | `png`     | —     | —     | —     | —     | —    | —     | YES   | YES  |
//! | `dib`     | —     | —     | —     | —     | —    | YES   | —     | YES  |
//! | `qr`      | YES   | YES   | YES   | YES   | YES  | YES   | YES   | —    |
//!
//! * **Vector (`Svg`, `Emf`, `Cgm`, `Pdf`, `Ps`)** — every ordered pair
//!   composes `source -> Drawing -> target`: SVG through the `eikogram-svg`
//!   projection, EMF through `eikogram-emf` 0.1.0, CGM through
//!   `eikogram-cgm` 0.1.2, PDF through `eikogram-pdf` 0.1.2 (first page),
//!   and PostScript (PS and EPS source) through `eikogram-postscript` 0.1.3
//!   (first page). CGM input accepts both the binary and the clear-text
//!   encodings.
//! * **Raster (`Png`, `Dib`)** — `Png <-> Dib` composes through the
//!   `eikopixel` [`Surface`](eikopixel::Surface) with the projections of the
//!   published `eikopixel-png` 0.2.0 and `eikopixel-dib` 0.1.0 crates.
//!   Vector -> raster composes `source -> Drawing -> Surface -> target`
//!   through the `eikogram` rasterization lane (`eikogram::raster::rasterize`,
//!   the `raster` feature) at scale 1.0 with a transparent background; it is
//!   faithful or loud like every other pair. The reverse, raster -> vector
//!   tracing, has no projection yet and answers [`Error::Unsupported`].
//! * **Matrix (`Qr`)** — the QR lane composes through the `eikomatrix`
//!   matrix-symbol super-model: `eikomatrix-qr` 0.1.1 projects a `QrMatrix`
//!   to and from `eikomatrix::Matrix` (`ToMatrix` / `FromMatrix`), to and
//!   from the Eikogram Drawing Model (`ToDrawing` / `FromDrawing`,
//!   module-unit shapes), and to and from the `eikopixel` pixel surface
//!   (`ToSurface` / `FromSurface`). `Qr` therefore converts to and from
//!   every vector and raster format the hub wires, `Qr <-> Svg` and
//!   `Qr <-> Png` rounding through the symbol itself.
//!
//!   **The `Qr` byte representation.** A QR symbol is a module matrix, not
//!   a file format, so its bytes are ambiguous; the hub fixes one canonical
//!   form: [`Format::Qr`] bytes are the standalone PNG rendering of the
//!   symbol — `eikomatrix_qr::to_png` with default options (4 pixels per
//!   module, the symbol's quiet zone, opaque black on white). That form
//!   round-trips: the PNG is decoded through the `eikopixel` surface and
//!   `eikomatrix_qr::from_surface` samples the module grid back. SVG input
//!   reaches the symbol the other way, through the drawing model:
//!   `svg -> qr` runs `SvgSource::to_drawing` and then
//!   `QrMatrix::from_drawing` (the drawing must hold one filled shape per
//!   dark module on a uniform quiet zone, as `qr -> svg` emits it). The
//!   standalone SVG text of `eikomatrix_qr::to_svg` is an output rendering
//!   only and is not a hub input; `qr -> svg` emits the hub's standard SVG
//!   through the drawing model.
//!
//! PS/EPS input and PDF output carry recoverable losses in the [`LossReport`]
//! alongside the converted bytes. Failed projections answer [`Error::Projection`].
//! Same-format pairs answer
//! [`Error::Unsupported`].
//!
//! The table marks the pairs wired in the hub; each pair is faithful when
//! the source drawing carries only what the target can express. With the
//! published projections some pairs report losses for ordinary content:
//!
//! * `svg -> cgm` refuses device-space fields (`cgm-lower-draw-field`).
//!   `svg -> pdf` reports omitted device paint (`run-device-paint`);
//! * `emf -> cgm` — the EMF projection carries stroke line style
//!   (`cgm-lower-line-style`), as does a PDF page with stroke state
//!   (`pdf -> cgm` for stroked content);
//! * `cgm -> pdf` — circles and ellipses lower as cubic Béziers
//!   (`shape-approximated`);
//! * `emf -> qr` — the EMF projection lowers the drawing to path bodies the
//!   matrix projection does not recover as module shapes (`empty-matrix`);
//!   `qr -> ps` lowers the symbol's rectangles as paths
//!   (`shape-approximated`); every other `qr` pair is faithful for a
//!   matrix-symbol source;
//! * `svg -> ps` — the SVG ingest carries device-space paint and shape
//!   provenance the PostScript lowering refuses (`run-device-paint`,
//!   `shape-approximated`, `empty-paint`); `emf -> ps` splits a combined
//!   fill/stroke run (`paint-split`); `ps` sources report losses for content
//!   the drawing does not model (`operator-unsupported`,
//!   `color-space-cmyk`, `fill-rule`, `page-multiple`);
//! * every vector -> raster pair — content the rasterizer does not model
//!   (text runs, embedded images, pattern and hatch fills, `clip-from-path`)
//!   answers the rasterizer's loss code (`text`, `image`, `pattern-fill`,
//!   `hatch-fill`, `clip-from-path`).

use std::borrow::Cow;
use std::fmt;

use eikomatrix_qr::QrMatrix;
use eikopixel::{FromSurface, ToSurface};

/// The diagnostics-v1 report model [`conform`] returns
/// (`eikogram::diagnostics`; formerly the standalone lens-core crate).
pub use eikogram::diagnostics as lens_core;
pub use eikogram::{Drawing, FromDrawing, LossEntry, LossReport, ToDrawing};
pub use eikogram_svg::eikogram::SvgSource;
pub use eikogram_svg::{Document as SvgDocument, Error as SvgError, Profile as SvgProfile};

/// A supported vector/raster/matrix format on the hub's boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Format {
    Svg,
    Emf,
    Cgm,
    Pdf,
    Ps,
    Png,
    Dib,
    /// A QR symbol; the bytes are the standalone PNG rendering of the
    /// symbol (`eikomatrix_qr::to_png` with default options).
    Qr,
}

impl Format {
    /// The format's lower-case name (`svg`, `emf`, `cgm`, `pdf`, `ps`, `png`,
    /// `dib`, `qr`).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Format::Svg => "svg",
            Format::Emf => "emf",
            Format::Cgm => "cgm",
            Format::Pdf => "pdf",
            Format::Ps => "ps",
            Format::Png => "png",
            Format::Dib => "dib",
            Format::Qr => "qr",
        }
    }

    /// Whether this format is a vector format (it projects to the Eikogram
    /// Drawing Model).
    #[must_use]
    pub fn is_vector(self) -> bool {
        matches!(
            self,
            Format::Svg | Format::Emf | Format::Cgm | Format::Pdf | Format::Ps
        )
    }

    /// Whether this format is a raster format (it projects to the `eikopixel`
    /// pixel surface).
    #[must_use]
    pub fn is_raster(self) -> bool {
        matches!(self, Format::Png | Format::Dib)
    }

    /// Whether this format is a matrix format (it projects to the
    /// `eikomatrix` matrix-symbol super-model).
    #[must_use]
    pub fn is_matrix(self) -> bool {
        matches!(self, Format::Qr)
    }

    /// Whether the hub wires an eikogram drawing projection for this format.
    #[must_use]
    pub fn has_drawing_projection(self) -> bool {
        matches!(
            self,
            Format::Svg | Format::Emf | Format::Cgm | Format::Pdf | Format::Ps
        )
    }

    /// Whether the hub wires an `eikopixel` pixel-surface projection for this
    /// format.
    #[must_use]
    pub fn has_surface_projection(self) -> bool {
        matches!(self, Format::Png | Format::Dib)
    }

    /// Whether the hub wires an `eikomatrix` matrix-symbol projection for
    /// this format.
    #[must_use]
    pub fn has_matrix_projection(self) -> bool {
        matches!(self, Format::Qr)
    }

    /// Whether the hub has a Rust conformance lens for this format
    /// (composed by [`conform`]).
    #[must_use]
    pub fn has_conform_lens(self) -> bool {
        matches!(self, Format::Pdf | Format::Cgm)
    }
}

impl fmt::Display for Format {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The hub's conversion and conformance failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// No conversion is implemented for this pair yet.
    Unsupported { from: Format, to: Format },
    /// The input bytes could not be decoded as the source format.
    Decode { format: Format, detail: String },
    /// A super-model projection failed (the report says why).
    Projection { loss: LossReport },
    /// The target format serializer refused the projected drawing.
    Serialize { format: Format, detail: String },
    /// The format has no Rust conformance lens in the hub.
    NoConformLens { format: Format },
    /// The named profile is not defined by the format's conformance lens.
    UnknownProfile { format: Format, profile: String },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unsupported { from, to } => {
                let reason = if from == to {
                    "source and target are the same format"
                } else if from.has_surface_projection() && to.has_drawing_projection() {
                    "raster -> vector tracing has no projection yet (the raster lane \
                     covers vector -> png/dib through the eikogram rasterizer and \
                     png <-> dib through eikopixel, and the matrix lane covers qr \
                     through eikomatrix)"
                } else {
                    "no projection connects this pair yet"
                };
                write!(
                    f,
                    "conversion {from} -> {to} is not implemented in the claricle hub ({reason})"
                )
            }
            Error::Decode { format, detail } => {
                write!(f, "cannot decode {format} input: {detail}")
            }
            Error::Projection { loss } => write!(f, "projection failed: {loss}"),
            Error::Serialize { format, detail } => {
                write!(f, "cannot serialize {format} output: {detail}")
            }
            Error::NoConformLens { format } => {
                write!(f, "no Rust conform lens for {format}")
            }
            Error::UnknownProfile { format, profile } => {
                let known = conform_profiles(*format);
                if known.is_empty() {
                    write!(f, "unknown profile `{profile}` for {format}")
                } else {
                    write!(
                        f,
                        "unknown profile `{profile}` for {format}: known profiles: {}",
                        known.join(", ")
                    )
                }
            }
        }
    }
}

impl std::error::Error for Error {}

/// Converts `bytes` from `from` to `to` through the super-models.
///
/// Returns the converted bytes and the projection's [`LossReport`]
/// (faithful when nothing was lost). [`Format::Qr`] bytes are the
/// standalone PNG rendering of the symbol (`eikomatrix_qr::to_png` with
/// default options).
///
/// # Errors
///
/// Returns [`Error::Unsupported`] for a pair the hub does not implement
/// yet, [`Error::Decode`] when the source bytes are not valid input for
/// the source format, [`Error::Projection`] when a projection fails, and
/// [`Error::Serialize`] when the target serializer refuses the drawing.
pub fn convert(bytes: &[u8], from: Format, to: Format) -> Result<(Vec<u8>, LossReport), Error> {
    if from == to {
        return Err(Error::Unsupported { from, to });
    }
    if from.has_drawing_projection() && (to.has_drawing_projection() || to.has_surface_projection())
    {
        let mut loss = LossReport::faithful();
        let drawing = drawing_from(bytes, from, &mut loss)?;
        let (output, target_loss) = if to.has_surface_projection() {
            vector_to_raster(&drawing, to)?
        } else {
            drawing_to(&drawing, to)?
        };
        loss.merge(target_loss);
        return Ok((output, loss));
    }
    if from.has_surface_projection() && to.has_surface_projection() {
        let surface = surface_from(bytes, from)?;
        return surface_to(&surface, to);
    }
    if from.has_matrix_projection() || to.has_matrix_projection() {
        return matrix_convert(bytes, from, to);
    }
    Err(Error::Unsupported { from, to })
}

/// Whether [`convert`] implements the `from -> to` pair.
///
/// Mirrors [`convert`]'s own dispatch: the same-format pair is never a
/// conversion, every drawing -> drawing, surface -> surface and
/// drawing -> surface pair composes, and every pair with one matrix side
/// goes through the matrix lane when both sides have a projection. The
/// capability query lets a caller (the FFI's matrix listing) advertise
/// exactly the pairs `convert` will run.
#[must_use]
pub fn supports(from: Format, to: Format) -> bool {
    if from == to {
        return false;
    }
    if from.has_drawing_projection() && to.has_drawing_projection() {
        return true;
    }
    if from.has_surface_projection() && to.has_surface_projection() {
        return true;
    }
    if from.has_drawing_projection() && to.has_surface_projection() {
        return true;
    }
    if from.has_matrix_projection() || to.has_matrix_projection() {
        return has_any_projection(from) && has_any_projection(to);
    }
    false
}

/// Checks `bytes` as `from` against the format's Rust conformance lens and
/// returns a diagnostics-v1 [`lens_core::Report`].
///
/// `profile` names the profile to check; `None` runs the lens's default
/// profile. The lenses composed are `eikogram_pdf::conform` (profiles
/// `pdfa4`, `pdfua2`, `wtpdf`; default `structural`) and
/// `eikogram_cgm::conform` (profile `webcgm21`; default).
///
/// # Errors
///
/// Returns [`Error::NoConformLens`] for a format with no Rust conformance
/// lens (never a fake pass), [`Error::UnknownProfile`] when `profile` is
/// not defined by the format's lens, and [`Error::Decode`] when the bytes
/// cannot be parsed as `from`.
pub fn conform(
    bytes: &[u8],
    from: Format,
    profile: Option<&str>,
) -> Result<lens_core::Report, Error> {
    match from {
        Format::Pdf => {
            eikogram_pdf::conform::validate(bytes, profile).map_err(|error| match error {
                eikogram_pdf::conform::Error::Decode(detail) => Error::Decode {
                    format: from,
                    detail,
                },
                eikogram_pdf::conform::Error::UnknownProfile { name } => Error::UnknownProfile {
                    format: from,
                    profile: name,
                },
            })
        }
        Format::Cgm => {
            eikogram_cgm::conform::validate(bytes, profile).map_err(|error| match error {
                eikogram_cgm::conform::Error::Decode(detail) => Error::Decode {
                    format: from,
                    detail,
                },
                eikogram_cgm::conform::Error::UnknownProfile { name } => Error::UnknownProfile {
                    format: from,
                    profile: name,
                },
            })
        }
        Format::Svg | Format::Emf | Format::Ps | Format::Png | Format::Dib | Format::Qr => {
            Err(Error::NoConformLens { format: from })
        }
    }
}

/// The profile argument names the Rust conform lens defines for `format`.
fn conform_profiles(format: Format) -> Vec<&'static str> {
    match format {
        Format::Pdf => eikogram_pdf::conform::known_profiles(),
        Format::Cgm => vec![eikogram_cgm::conform::PROFILE_NAME],
        Format::Svg | Format::Emf | Format::Ps | Format::Png | Format::Dib | Format::Qr => {
            Vec::new()
        }
    }
}

// ---------------------------------------------------------------------------
// The rasterization lane: bytes -> Drawing -> Surface -> bytes.
// ---------------------------------------------------------------------------

/// Rasterizes the projected drawing through the
/// `eikogram` rasterization lane (`eikogram::raster::rasterize`) into the
/// target surface-projected format. A rasterizer [`LossReport`] is answered
/// as [`Error::Projection`], never a silent drop.
fn vector_to_raster(drawing: &Drawing, to: Format) -> Result<(Vec<u8>, LossReport), Error> {
    let options = eikogram::raster::RasterOptions::default();
    let surface = eikogram::raster::rasterize(drawing, &options)
        .map_err(|loss| Error::Projection { loss })?;
    surface_to(&surface, to)
}

// ---------------------------------------------------------------------------
// The vector lane: bytes -> Drawing -> bytes.
// ---------------------------------------------------------------------------

/// DOS EPS stores the program offset and length before its binary previews.
fn eps_program(bytes: &[u8]) -> Result<&[u8], Error> {
    if !bytes.starts_with(b"\xC5\xD0\xD3\xC6") {
        return Ok(bytes);
    }
    let invalid_header = || Error::Decode {
        format: Format::Ps,
        detail: "invalid binary EPS program offset or length".into(),
    };
    let header = bytes.get(..30).ok_or_else(invalid_header)?;
    let offset = u32::from_le_bytes(header[4..8].try_into().unwrap()) as usize;
    let length = u32::from_le_bytes(header[8..12].try_into().unwrap()) as usize;
    if offset < header.len() || length == 0 {
        return Err(invalid_header());
    }
    bytes
        .get(offset..)
        .and_then(|data| data.get(..length))
        .ok_or_else(invalid_header)
}

/// Legacy EPS comments may contain arbitrary bytes. Keep program text
/// strict, including percent signs inside escaped or nested literal strings.
fn postscript_source(bytes: &[u8]) -> Result<Cow<'_, str>, Error> {
    let bytes = eps_program(bytes)?;
    if !bytes.contains(&b'\r') {
        if let Ok(source) = std::str::from_utf8(bytes) {
            return Ok(Cow::Borrowed(source));
        }
    }
    let mut source = bytes.to_vec();
    let mut depth = 0;
    let mut escaped = false;
    let mut comment = false;
    for (index, byte) in source.iter_mut().enumerate() {
        match *byte {
            b'\r' | b'\n' if comment => {
                // The PostScript lexer scans comments up to LF only.
                if *byte == b'\r' && bytes.get(index + 1) != Some(&b'\n') {
                    *byte = b'\n';
                }
                comment = false;
            }
            _ if comment => {
                if !byte.is_ascii() {
                    *byte = b'?';
                }
            }
            _ if escaped => escaped = false,
            b'\\' if depth > 0 => escaped = true,
            b'(' => depth += 1,
            b')' if depth > 0 => depth -= 1,
            b'%' if depth == 0 => comment = true,
            _ => {}
        }
    }
    String::from_utf8(source)
        .map(Cow::Owned)
        .map_err(|error| Error::Decode {
            format: Format::Ps,
            detail: format!("input is not UTF-8: {error}"),
        })
}

/// Decodes `bytes` as `format` and projects it into an Eikogram Drawing
/// through the format model's [`ToDrawing`] impl.
fn drawing_from(bytes: &[u8], format: Format, loss: &mut LossReport) -> Result<Drawing, Error> {
    match format {
        Format::Svg => {
            let source = std::str::from_utf8(bytes).map_err(|error| Error::Decode {
                format,
                detail: format!("input is not UTF-8: {error}"),
            })?;
            SvgSource::new(source)
                .to_drawing()
                .map_err(|loss| Error::Projection { loss })
        }
        Format::Emf => {
            let document = eikogram_emf::parse(bytes, &eikogram_emf::ParseLimits::default())
                .map_err(|failure| Error::Decode {
                    format,
                    detail: failure.to_string(),
                })?;
            document
                .to_drawing()
                .map_err(|loss| Error::Projection { loss })
        }
        Format::Cgm => {
            let document = parse_cgm(bytes)?;
            document
                .to_drawing()
                .map_err(|loss| Error::Projection { loss })
        }
        Format::Pdf => {
            let document = eikogram_pdf::parse(bytes).map_err(|error| Error::Decode {
                format,
                detail: error.to_string(),
            })?;
            document
                .to_drawing()
                .map_err(|loss| Error::Projection { loss })
        }
        Format::Ps => {
            let source = postscript_source(bytes)?;
            let mut document =
                eikogram_postscript::Document::parse(&source).map_err(|error| Error::Decode {
                    format,
                    detail: error.to_string(),
                })?;
            // A nonempty program may finish without painting its implicit page.
            if document.pages.is_empty() && !source.trim().is_empty() {
                document
                    .pages
                    .push(eikogram_postscript::Page::new(Vec::new()));
            }
            let projected = eikogram_postscript::document_to_drawing(&document)
                .map_err(|loss| Error::Projection { loss })?;
            loss.merge(projected.loss);
            Ok(projected.drawing)
        }
        Format::Png | Format::Dib | Format::Qr => Err(Error::Unsupported {
            from: format,
            to: format,
        }),
    }
}

/// Parses a CGM metafile in either the binary encoding (ISO/IEC 8632-3) or
/// the clear-text encoding (ISO/IEC 8632-4).
fn parse_cgm(bytes: &[u8]) -> Result<eikogram_cgm::Document, Error> {
    let first = bytes
        .iter()
        .copied()
        .find(|byte| !byte.is_ascii_whitespace());
    let looks_clear_text = first.is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'%');
    if looks_clear_text {
        eikogram_cgm::Document::parse_cleartext(bytes).map_err(|error| Error::Decode {
            format: Format::Cgm,
            detail: error.to_string(),
        })
    } else {
        eikogram_cgm::Document::parse(bytes).map_err(|error| Error::Decode {
            format: Format::Cgm,
            detail: error.to_string(),
        })
    }
}

/// Projects `drawing` into `format` through the target format model's
/// [`FromDrawing`] impl and serializer.
fn drawing_to(drawing: &Drawing, format: Format) -> Result<(Vec<u8>, LossReport), Error> {
    match format {
        Format::Svg => {
            let svg =
                SvgDocument::from_drawing(drawing).map_err(|loss| Error::Projection { loss })?;
            let bytes = eikogram_svg::serialize(&svg, SvgProfile::EmfsvgSvgBuilder).into_bytes();
            Ok((bytes, LossReport::faithful()))
        }
        Format::Emf => {
            let emf = eikogram_emf::eikogram::drawing_to_emf(drawing).map_err(|failure| {
                Error::Serialize {
                    format,
                    detail: failure.to_string(),
                }
            })?;
            Ok((emf, LossReport::faithful()))
        }
        Format::Cgm => {
            let document = eikogram_cgm::Document::from_drawing(drawing)
                .map_err(|loss| Error::Projection { loss })?;
            Ok((document.to_bytes().to_vec(), LossReport::faithful()))
        }
        Format::Pdf => {
            let lowered = eikogram_pdf::drawing_to_document(drawing)
                .map_err(|loss| Error::Projection { loss })?;
            let pdf = eikogram_pdf::writer::write(&lowered.document).map_err(|error| {
                Error::Serialize {
                    format,
                    detail: error.to_string(),
                }
            })?;
            Ok((pdf, lowered.loss))
        }
        Format::Ps => {
            let bytes = eikogram_postscript::drawing_to_postscript(drawing)
                .map_err(|loss| Error::Projection { loss })?;
            Ok((bytes, LossReport::faithful()))
        }
        Format::Png | Format::Dib | Format::Qr => Err(Error::Unsupported {
            from: format,
            to: format,
        }),
    }
}

// ---------------------------------------------------------------------------
// The raster lane: bytes -> Surface -> bytes.
// ---------------------------------------------------------------------------

/// Decodes `bytes` as `format` and projects it into an `eikopixel` pixel
/// surface through the format model's `ToSurface` impl.
fn surface_from(bytes: &[u8], format: Format) -> Result<eikopixel::Surface, Error> {
    match format {
        Format::Png => {
            let png = eikopixel_png::Png::decode(bytes).map_err(|error| Error::Decode {
                format,
                detail: error.to_string(),
            })?;
            png.to_surface().map_err(|loss| Error::Projection {
                loss: lift_surface_loss(loss),
            })
        }
        Format::Dib => {
            let image = eikopixel_dib::DibImage::parse(bytes).map_err(|error| Error::Decode {
                format,
                detail: error.to_string(),
            })?;
            image.to_surface().map_err(|loss| Error::Projection {
                loss: lift_surface_loss(loss),
            })
        }
        Format::Svg | Format::Emf | Format::Cgm | Format::Pdf | Format::Ps | Format::Qr => {
            Err(Error::Unsupported {
                from: format,
                to: format,
            })
        }
    }
}

/// Projects `surface` into `format` through the target format model's
/// `FromSurface` impl and serializer.
fn surface_to(
    surface: &eikopixel::Surface,
    format: Format,
) -> Result<(Vec<u8>, LossReport), Error> {
    match format {
        Format::Png => {
            let png =
                eikopixel_png::Png::from_surface(surface).map_err(|loss| Error::Projection {
                    loss: lift_surface_loss(loss),
                })?;
            Ok((png.serialize(), LossReport::faithful()))
        }
        Format::Dib => {
            let image = eikopixel_dib::DibImage::from_surface(surface).map_err(|loss| {
                Error::Projection {
                    loss: lift_surface_loss(loss),
                }
            })?;
            Ok((
                eikopixel_dib::serialize_image(&image),
                LossReport::faithful(),
            ))
        }
        Format::Svg | Format::Emf | Format::Cgm | Format::Pdf | Format::Ps | Format::Qr => {
            Err(Error::Unsupported {
                from: format,
                to: format,
            })
        }
    }
}

// ---------------------------------------------------------------------------
// The matrix lane: bytes -> eikomatrix matrix symbol -> bytes.
// ---------------------------------------------------------------------------

/// Whether the hub wires any projection (drawing, surface, or matrix) for
/// this format.
fn has_any_projection(format: Format) -> bool {
    format.has_drawing_projection()
        || format.has_surface_projection()
        || format.has_matrix_projection()
}

/// The canonical `Qr` byte form: the standalone PNG rendering of the symbol
/// (`eikomatrix_qr::to_png` with default options).
fn qr_bytes(matrix: &QrMatrix) -> Vec<u8> {
    eikomatrix_qr::to_png(matrix, &eikomatrix_qr::PngOptions::default())
}

/// Converts `bytes` from `from` to `to` through the `eikomatrix`
/// matrix-symbol super-model: one side is [`Format::Qr`], the other is a
/// vector format (through the drawing model) or a raster format (through
/// the pixel surface).
fn matrix_convert(bytes: &[u8], from: Format, to: Format) -> Result<(Vec<u8>, LossReport), Error> {
    if !has_any_projection(from) || !has_any_projection(to) {
        return Err(Error::Unsupported { from, to });
    }
    let mut loss = LossReport::faithful();
    let matrix = matrix_from(bytes, from, &mut loss)?;
    let (output, target_loss) = matrix_to(&matrix, to)?;
    loss.merge(target_loss);
    Ok((output, loss))
}

/// Decodes `bytes` as `format` and projects it into a [`QrMatrix`]:
/// `Qr` through its canonical PNG bytes and the `eikopixel` surface; a
/// vector format through its drawing projection and
/// [`QrMatrix::from_drawing`]; a raster format through its surface
/// projection and `eikomatrix_qr::from_surface`.
fn matrix_from(bytes: &[u8], format: Format, loss: &mut LossReport) -> Result<QrMatrix, Error> {
    match format {
        Format::Qr => {
            let png = eikopixel_png::Png::decode(bytes).map_err(|error| Error::Decode {
                format,
                detail: error.to_string(),
            })?;
            let surface = png.to_surface().map_err(|loss| Error::Projection {
                loss: lift_surface_loss(loss),
            })?;
            eikomatrix_qr::from_surface(&surface).map_err(|loss| Error::Projection {
                loss: lift_matrix_loss(loss),
            })
        }
        Format::Svg | Format::Emf | Format::Cgm | Format::Pdf | Format::Ps => {
            let drawing = drawing_from(bytes, format, loss)?;
            QrMatrix::from_drawing(&drawing).map_err(|loss| Error::Projection { loss })
        }
        Format::Png | Format::Dib => {
            let surface = surface_from(bytes, format)?;
            eikomatrix_qr::from_surface(&surface).map_err(|loss| Error::Projection {
                loss: lift_matrix_loss(loss),
            })
        }
    }
}

/// Projects `matrix` into `format`: `Qr` as its canonical PNG bytes, a
/// vector format through the drawing model (`QrMatrix::to_drawing`), a
/// raster format through the pixel surface (`QrMatrix::to_surface`).
fn matrix_to(matrix: &QrMatrix, to: Format) -> Result<(Vec<u8>, LossReport), Error> {
    match to {
        Format::Qr => Ok((qr_bytes(matrix), LossReport::faithful())),
        Format::Svg | Format::Emf | Format::Cgm | Format::Pdf | Format::Ps => {
            let drawing = matrix
                .to_drawing()
                .map_err(|loss| Error::Projection { loss })?;
            drawing_to(&drawing, to)
        }
        Format::Png | Format::Dib => {
            let surface = matrix.to_surface().map_err(|loss| Error::Projection {
                loss: lift_surface_loss(loss),
            })?;
            surface_to(&surface, to)
        }
    }
}

/// Lifts an `eikomatrix::LossReport` into the hub's [`LossReport`], one
/// entry per recorded loss.
fn lift_matrix_loss(loss: eikomatrix::LossReport) -> LossReport {
    let mut report = LossReport::faithful();
    for entry in loss.entries() {
        report.push(entry.code.clone(), entry.detail.clone());
    }
    report
}

/// Lifts an `eikopixel::LossReport` into the hub's [`LossReport`], one
/// `surface-projection` entry per recorded loss.
fn lift_surface_loss(loss: eikopixel::LossReport) -> LossReport {
    let mut report = LossReport::faithful();
    for message in loss.into_losses() {
        report.push("surface-projection", message);
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORMATS: [Format; 8] = [
        Format::Svg,
        Format::Emf,
        Format::Cgm,
        Format::Pdf,
        Format::Ps,
        Format::Png,
        Format::Dib,
        Format::Qr,
    ];

    #[test]
    fn same_format_is_never_supported() {
        for format in FORMATS {
            assert!(!supports(format, format), "{format} -> {format}");
        }
    }

    #[test]
    fn raster_to_vector_tracing_is_unsupported() {
        for from in [Format::Png, Format::Dib] {
            for to in [
                Format::Svg,
                Format::Emf,
                Format::Cgm,
                Format::Pdf,
                Format::Ps,
            ] {
                assert!(!supports(from, to), "{from} -> {to}");
            }
        }
    }

    #[test]
    fn vector_matrix_is_supported() {
        for from in [
            Format::Svg,
            Format::Emf,
            Format::Cgm,
            Format::Pdf,
            Format::Ps,
        ] {
            for to in [
                Format::Svg,
                Format::Emf,
                Format::Cgm,
                Format::Pdf,
                Format::Ps,
                Format::Png,
                Format::Dib,
                Format::Qr,
            ] {
                if from == to {
                    continue;
                }
                assert!(supports(from, to), "{from} -> {to}");
            }
        }
    }

    #[test]
    fn raster_lane_covers_png_dib_and_qr() {
        assert!(supports(Format::Png, Format::Dib));
        assert!(supports(Format::Dib, Format::Png));
        for from in [Format::Png, Format::Dib] {
            assert!(supports(from, Format::Qr));
            assert!(supports(Format::Qr, from));
        }
    }

    #[test]
    fn qr_reaches_every_other_format() {
        for to in [
            Format::Svg,
            Format::Emf,
            Format::Cgm,
            Format::Pdf,
            Format::Ps,
            Format::Png,
            Format::Dib,
        ] {
            assert!(supports(Format::Qr, to), "qr -> {to}");
            assert!(supports(to, Format::Qr), "{to} -> qr");
        }
    }

    #[test]
    fn unsupported_pair_agrees_with_convert() {
        for from in FORMATS {
            for to in FORMATS {
                if supports(from, to) {
                    continue;
                }
                assert!(matches!(
                    convert(&[], from, to),
                    Err(Error::Unsupported { .. })
                ));
            }
        }
    }
}
