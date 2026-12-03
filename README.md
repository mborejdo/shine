# shine

An image in, an Ultra HDR JPEG out: a normal JPEG plus a gain map, so chosen pixels shine
brighter than white on HDR displays. Everywhere else it is just the JPEG. A CLI and a library,
pure Rust.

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
