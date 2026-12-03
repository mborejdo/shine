# shine

An image or a Typst document in, an Ultra HDR JPEG out: a normal JPEG plus a gain map, so
chosen pixels shine brighter than white on HDR displays. Everywhere else it is just the JPEG. A
CLI and a library, pure Rust.

<img src="examples/word-halo.jpg" alt="The word shine with a glowing halo around the letters" width="560">

<sub>On an HDR screen (MacBook Pro, iPhone, Pixel, an HDR monitor in Chrome) the ring around
the letters glows. On any other screen it is a plain white picture.</sub>

## Install

```sh
cargo install --git https://github.com/mborejdo/shine --locked
```

## Usage

```sh
shine photo.png                            # photo-shine.jpg; a transparent backdrop glows
shine photo.png --backdrop 0 --halo 80     # only a ring around the subject glows
shine photo.png --subject 0.3              # the subject lights up a little too
shine photo.png --background '#0d1117' --backdrop 0 --halo 40 --halo-color '#8b949e'
                                           # dark backdrop: the ring is painted in too
shine cloud.png --color '#ff4f00'          # pixels close to this colour glow
shine image.png --mask glow.png            # white in the mask glows
shine image.jpg --threshold 0.8            # the brightest parts glow
shine photo.png --boost 8                  # up to 8x SDR white (default 4)
shine photo.png --debug                    # also writes the gain map as a PNG
```

`shine --help` lists all flags.

| Input | Glows by default |
|---|---|
| PNG with transparency | the transparent part (over `--background`, white) |
| `--color` | pixels within `--tolerance` of the colours |
| `--mask` | white in the mask |
| anything else | luminance above `--threshold` |

## Typst documents

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="examples/card/card-dark.jpg">
  <img src="examples/card/card.jpg" alt="A profile card for Ada Example: a silhouette with a glowing halo, a name and a glowing subheadline" width="100%">
</picture>

```sh
shine examples/card/card.typ                          # examples/card/card.jpg
shine examples/card/card.typ --input theme=dark -o card-dark.jpg
shine card.typ --font-path fonts --width 600          # your fonts, built at 600 px
```

Two functions are in scope in every document, no import needed:

```typst
#halo(40)[#image("photo.png", width: 440pt)]          // a ring 40 pt wide around the outline
#glow(0.8)[Software architect & fullstack engineer]   // the content glows at 80%
#glow[Shiny]                                          // level 1
#glow(0.2, 1.0)[Fades in]                             // dim on the left, full on the right
```

shine renders the document once as it is, then once per `glow` level and `halo` width with that
content hidden: what changes is exactly that content, down to the glyph outlines, so glyph edges
and photo cutouts glow precisely. `--input key=value` sets `sys.inputs`, `--font-path DIR` adds
fonts to the vendored Inter and Fira Code, `--width PX` sets the output size (default: one
pixel per point). Images and imports resolve next to the file.
[`examples/card/card.typ`](examples/card/card.typ) is a complete profile card.

## Examples

| | |
|---|---|
| <img src="examples/word-halo.jpg" width="400"> | `shine examples/word.png --backdrop 0 --halo 60` |
| <img src="examples/word-backdrop.jpg" width="400"> | `shine examples/word.png` |
| <img src="examples/cloud-shine.jpg" width="400"> | `shine examples/cloud.png --color '#ff4f00' --tolerance 90 --boost 6` |

## Where it shines

The gain map has to reach the viewer untouched. GitHub READMEs, your own site and files passed
around as files keep it. Chrome, Edge, Safari and the Android and Apple photo apps show it.
LinkedIn re-encodes uploads (profile photos included) and drops it: there you get the plain
JPEG.

## Library

```rust
let out = shine::shine(&rgba, &shine::Options::default())?;          // an image
let ring = shine::halo(&coverage, 40.0);                              // a halo ring on its own
let card = shine::document::render(path, &shine::document::Settings::default())?;  // Typst
```

The `typst` feature (on by default) brings the Typst engine; `default-features = false`
leaves the core: image, JPEG and gain map only.

## How it works

- Transparent pixels are laid over the background colour: the SDR base everyone sees.
- A weight from 0 to 1 per pixel says how much it glows: from transparency, a colour, a mask
  or luminance. A halo blurs the subject outward and keeps the part outside it.
- The weight is the gain map. With `GainMapMin` 0, `GainMapMax` log2(boost) and gamma 1, a
  pixel shows `(sdr + 1/64) * boost^weight - 1/64` on a display with enough headroom, and
  less where there is less.
- The file is Ultra HDR (gain map v1): the base JPEG with container XMP and an MPF index, then
  the gain map JPEG with its `hdrgm` XMP.

## Development

```sh
cargo fmt --all --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --all-features --locked
cargo deny check
```

## License

[Apache-2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option.
