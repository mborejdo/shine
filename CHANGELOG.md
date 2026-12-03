# Changelog

Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions follow semver.

## 0.3.0 - 2026-12-03

### Added

- `#glow(from, to)[..]`: the glow fades from `from` on the content's left edge to `to` on its
  right.

### Fixed

- Glowing text keeps clean edges: an antialiased pixel glows as much as it is ink (it glowed
  fully, which ate into the letters). The gain map is stored at JPEG quality 98 (was 90).

## 0.2.0 - 2026-12-03

### Added

- Typst documents: `shine card.typ` renders a Typst file into an Ultra HDR JPEG. `#glow(level)[..]`
  and `#halo(width)[..]` are in scope in every document and mark what shines, down to the glyph
  outlines. `--input key=value`, `--font-path DIR`, `--width PX`. Feature `typst` (default),
  via typstkit from presiterm v0.4.0.
- `examples/card/card.typ`: a profile card with a glowing halo and subheadline.
- **Library:** `shine::halo` (a ring around a coverage mask), `shine::document::{render,
  Settings}`, `Error::Typst`.

### Changed

- rust-version 1.92 (the Typst stack's floor).

## 0.1.0 - 2026-12-03

### Added

- `shine`: an image in, an Ultra HDR JPEG out (base JPEG, gain map, container XMP, MPF).
- What glows: a transparent backdrop (`--backdrop`, `--subject`), a ring around the subject
  (`--halo`), colours (`--color`, `--tolerance`), a mask (`--mask`) or luminance
  (`--threshold`). `--boost` up to 16x, `--soften`, `--debug` writes the gain map.
- `--halo-color`: the ring painted into the base too, for dark backgrounds.
- Missing output folders are created.
