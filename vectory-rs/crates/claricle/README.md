# claricle — the claricle hub

The single conversion entry point over the format models and the super-models
(architecture: claricle/claricle#125):

```rust
let (bytes, report) = claricle::convert(input, Format::Svg, Format::Pdf)?;
```

Every conversion composes through a super-model — the Eikogram Drawing Model
(`eikogram`) for vector formats, the Eikogram Pixel Model (`eikopixel`) for
raster formats, and the Eikomatrix Matrix Symbol Model (`eikomatrix`) for the
QR lane — and returns the converted bytes plus a `LossReport` (faithful or
loud).

## Conformance

`claricle::conform` composes the Rust conformance lenses folded into the
format crates (`eikogram_pdf::conform`, `eikogram_cgm::conform`) and returns
the diagnostics-v1 `lens_core::Report` (claricle/claricle#172):

```rust
let report = claricle::conform(input, Format::Pdf, Some("pdfa4"))?;
assert_eq!(report.profile.id, "pdf-a-4");
for diagnostic in report.diagnostics() {
    println!("{} {}: {}", diagnostic.severity, diagnostic.requirement_id, diagnostic.message);
}
```

| format | Rust lens | profiles (default) |
|---|---|---|
| `pdf` | `eikogram-pdf` (`conform` module) | `pdfa4`, `pdfua2`, `wtpdf` (`structural`) |
| `cgm` | `eikogram-cgm` (`conform` module) | `webcgm21` (`webcgm21`) |

`profile: None` runs the lens's default profile. A format with no Rust
conformance lens (SVG, EMF, PostScript, PNG, DIB, QR) answers
`Error::NoConformLens` — never a fake pass; an undefined profile answers
`Error::UnknownProfile`, and unparseable bytes `Error::Decode`. The report
is the diagnostics-v1 model of `eikogram::diagnostics` (formerly the
standalone lens-core crate), re-exported here as `claricle::lens_core`; it
is the same wire model the Ruby lens gems return (`claricle/lens_core`).

## Format coverage

| from \ to | `svg` | `emf` | `cgm` | `pdf` | `ps` | `png` | `dib` | `qr` |
|-----------|-------|-------|-------|-------|------|-------|-------|------|
| `svg`     | —     | YES   | YES   | YES   | YES  | YES   | YES   | YES  |
| `emf`     | YES   | —     | YES   | YES   | YES  | YES   | YES   | YES  |
| `cgm`     | YES   | YES   | —     | YES   | YES  | YES   | YES   | YES  |
| `pdf`     | YES   | YES   | YES   | —     | YES  | YES   | YES   | YES  |
| `ps`      | YES   | YES   | YES   | YES   | —    | YES   | YES   | YES  |
| `png`     | —     | —     | —     | —     | —    | —     | YES   | YES  |
| `dib`     | —     | —     | —     | —     | —    | YES   | —     | YES  |
| `qr`      | YES   | YES   | YES   | YES   | YES  | YES   | YES   | —    |

`YES` marks a pair wired in the hub. `—` answers `Error::Unsupported`.

### Vector lane (`svg`, `emf`, `cgm`, `pdf`, `ps`)

Every ordered vector pair composes `source -> Drawing -> target` through the
`ToDrawing` / `FromDrawing` projections:

| format | source decode `ToDrawing` | target encode `FromDrawing` |
|--------|---------------------------|-----------------------------|
| `svg`  | `eikogram-svg` (`SvgSource`, the emfsvg-parity ingest) | `eikogram-svg` (`Document::from_drawing`, `EmfsvgSvgBuilder` profile) |
| `emf`  | `eikogram-emf` 0.1.0 | `eikogram-emf` 0.1.0 (`drawing_to_emf`) |
| `cgm`  | `eikogram-cgm` 0.1.2 (binary and clear-text encodings) | `eikogram-cgm` 0.1.2 |
| `pdf`  | `eikogram-pdf` 0.1.2 (first page) | `eikogram-pdf` 0.1.2 (`drawing_to_document`, `to_bytes`) |
| `ps`   | `eikogram-postscript` 0.1.3 (PS/EPS source, first page) | `eikogram-postscript` 0.1.3 (`drawing_to_postscript`) |

### Raster lane (`png`, `dib`)

`png <-> dib` composes through the `eikopixel` 0.1.0 `Surface` with the
published `eikopixel-png` 0.2.0 and `eikopixel-dib` 0.1.0 format models
(`ToSurface` / `FromSurface`).

Every vector source (`svg`, `emf`, `cgm`, `pdf`, `ps`) -> `png` / `dib` composes
`source -> Drawing -> Surface -> target` through the `eikogram` 0.1.3
rasterization lane (`eikogram::raster::rasterize`, the `raster` feature) at
scale 1.0 with a transparent background: the `eikogram-svg`/`eikogram-emf`/
`eikogram-cgm`/`eikogram-pdf`/`eikogram-postscript` drawing projection, then the
rasterizer, then the `eikopixel-png` / `eikopixel-dib` surface projection.
Raster -> vector (tracing) has no projection yet and answers
`Error::Unsupported`.

### Matrix lane (`qr`)

The QR lane composes through the `eikomatrix` 0.1.0 matrix-symbol super-model:
`eikomatrix-qr` 0.1.1 projects a `QrMatrix` to and from `eikomatrix::Matrix`
(`ToMatrix` / `FromMatrix`), to and from the Eikogram Drawing Model
(`ToDrawing` / `FromDrawing`, module-unit shapes), and to and from the
`eikopixel` pixel surface (`ToSurface` / `FromSurface`).

**The `qr` byte representation.** A QR symbol is a module matrix, not a file
format, so its bytes are ambiguous; the hub fixes one canonical form:
`Format::Qr` bytes are the standalone PNG rendering of the symbol —
`eikomatrix_qr::to_png` with default options (4 pixels per module, the
symbol's quiet zone, opaque black on white). That form round-trips: the PNG
is decoded through the `eikopixel` surface and `eikomatrix_qr::from_surface`
samples the module grid back. SVG input reaches the symbol through the
drawing model: `svg -> qr` runs `SvgSource::to_drawing` and then
`QrMatrix::from_drawing` (the drawing must hold one filled shape per dark
module on a uniform quiet zone, as `qr -> svg` emits it). The standalone SVG
text of `eikomatrix_qr::to_svg` is an output rendering only and is not a hub
input; `qr -> svg` emits the hub's standard SVG through the drawing model
(`QrMatrix::to_drawing`, then the `eikogram-svg` projection).

### Not yet wired

* Same-format pairs are not conversions and answer `Error::Unsupported`.

## Loss semantics

The hub returns target bytes with any losses from PostScript input and PDF
output, in projection order. A PS program without `showpage` uses its implicit
page. For binary EPS, the hub reads the program section specified by the
header. Legacy comment bytes are accepted while the program itself must
decode as UTF-8. Invalid program text and parse failures return `Error::Decode`.

When a projection cannot produce a result, or a strict projection would
lose information, the hub returns `Error::Projection` with the `LossReport`.
Some common sources of projection loss are:

* `svg -> cgm` and `svg -> pdf` — CGM refuses device-space fields
  (`cgm-lower-draw-field`). PDF records omitted device paint
  (`run-device-paint`) alongside the document;
* `emf -> cgm` — the EMF projection carries stroke line style
  (`cgm-lower-line-style`); a `pdf -> cgm` conversion with stroke state is
  loud for the same reason;
* `cgm -> pdf` — circles and ellipses lower as cubic Béziers
  (`shape-approximated`);
* `emf -> qr` — the EMF projection lowers the drawing to path bodies the
  matrix projection does not recover as module shapes (`empty-matrix`);
  `qr -> ps` lowers the symbol's rectangles as paths (`shape-approximated`);
  every other `qr` pair is faithful for a matrix-symbol source;
* `svg -> ps` — the SVG ingest carries device-space paint and shape
  provenance the PostScript lowering refuses (`run-device-paint`,
  `shape-approximated`, `empty-paint`); `emf -> ps` splits a combined
  fill/stroke run (`paint-split`); `ps` sources report losses for content
  the drawing does not model (`operator-unsupported`,
  `color-space-cmyk`, `fill-rule`, `page-multiple`);
* every vector -> raster pair — content the rasterizer does not model (text
  runs, embedded images, pattern and hatch fills, `clip-from-path`) answers
  the rasterizer's loss code (`text`, `image`, `pattern-fill`, `hatch-fill`,
  `clip-from-path`).
