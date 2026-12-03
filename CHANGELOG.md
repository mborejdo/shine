# Changelog

Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions follow semver.

## 0.1.0 - 2026-12-03

### Added

- `shine`: an image in, an Ultra HDR JPEG out (base JPEG, gain map, container XMP, MPF).
- What glows: a transparent backdrop (`--backdrop`, `--subject`), a ring around the subject
  (`--halo`), colours (`--color`, `--tolerance`), a mask (`--mask`) or luminance
  (`--threshold`). `--boost` up to 16x, `--soften`, `--debug` writes the gain map.
- `--halo-color`: the ring painted into the base too, for dark backgrounds.
- Missing output folders are created.
