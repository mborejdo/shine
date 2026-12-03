//! A Typst document in, an Ultra HDR JPEG out (feature `typst`).
//!
//! Two functions are in scope in every document, no import needed:
//!
//! - `#glow(0.8)[...]` (or `#glow[...]` for 1.0): the content glows at that level;
//!   `#glow(0.2, 1.0)[...]` fades from 0.2 on its left edge to 1.0 on its right.
//! - `#halo(40)[...]` (or `#halo[...]` for 40): a ring that many points wide glows around the
//!   content's outline, a photo cutout or a shape.
//!
//! The document is rendered once as it is (the picture everyone sees), then once per distinct
//! `glow` level and `halo` width with that content hidden: what changes is exactly that
//! content, down to the glyph outlines. Glow levels become the gain map directly; halo
//! outlines become rings around them ([`crate::halo`]).
//!
//! ```no_run
//! let out = shine::document::render(
//!     std::path::Path::new("card.typ"),
//!     &shine::document::Settings::default(),
//! ).unwrap();
//! std::fs::write("card.jpg", out.jpeg).unwrap();
//! ```

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use image::{GrayImage, Luma, RgbaImage};
use typstkit::{Engine, Input, Main};

use crate::{Error, Glow, Options, Shine, halo, shine};

/// The functions every document gets, ahead of its own source.
const PRELUDE: &str = r#"#let _shine-mode = sys.inputs.at("shine-mode", default: "")
#let _shine-mark(kind, default, args) = { let pos = args.pos(); let (v, body) = if pos.len() >= 2 { (pos.at(0), pos.at(1)) } else { (default, pos.at(0)) }; let key = kind + ":" + str(v); [#metadata(key)<shine>]; if _shine-mode == key { hide(body) } else { body } }
#let glow(..args) = { let pos = args.pos(); if pos.len() >= 3 { let key = "glow:" + str(pos.at(0)) + "~" + str(pos.at(1)); [#metadata(key)<shine>]; if _shine-mode == key { hide(pos.at(2)) } else { pos.at(2) } } else { _shine-mark("glow", 1.0, args) } }
#let halo(..args) = _shine-mark("halo", 40, args)
"#;

/// How to render a document.
#[derive(Debug, Clone)]
pub struct Settings {
    /// Output width in pixels; `None` draws one pixel per point.
    pub width: Option<u32>,
    /// `sys.inputs` for the document (`theme` = `dark`, ...).
    pub inputs: Vec<(String, String)>,
    /// Directories whose `.otf` and `.ttf` files are added to the vendored Inter and Fira Code.
    pub font_dirs: Vec<PathBuf>,
    /// Peak gain, 1 to 16 (see [`Options::boost`]).
    pub boost: f32,
    /// JPEG quality of the base image.
    pub quality: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            width: None,
            inputs: Vec::new(),
            font_dirs: Vec::new(),
            boost: 4.0,
            quality: 92,
        }
    }
}

/// Renders the Typst file at `path` (images and imports resolve next to it) into an Ultra HDR
/// JPEG whose `glow` and `halo` content shines.
pub fn render(path: &Path, settings: &Settings) -> Result<Shine, Error> {
    let typst = |e: anyhow::Error| Error::Typst(format!("{e:#}"));
    let text = std::fs::read_to_string(path)
        .map_err(|e| Error::Typst(format!("{}: {e}", path.display())))?;
    let source = format!("{PRELUDE}{text}");
    let root = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut builder = Engine::builder().root(root);
    for dir in &settings.font_dirs {
        let entries =
            std::fs::read_dir(dir).map_err(|e| Error::Typst(format!("{}: {e}", dir.display())))?;
        for entry in entries.flatten() {
            let file = entry.path();
            if matches!(
                file.extension().and_then(|e| e.to_str()),
                Some("otf" | "ttf" | "OTF" | "TTF")
            ) {
                let bytes = std::fs::read(&file)
                    .map_err(|e| Error::Typst(format!("{}: {e}", file.display())))?;
                builder = builder.font(bytes);
            }
        }
    }
    let engine = builder.build();
    let main = Main::Source(&source);
    let raster = |mode: &str, ppi: f32| {
        let mut inputs: Vec<(&str, Input<'_>)> = settings
            .inputs
            .iter()
            .map(|(k, v)| (k.as_str(), Input::Text(v.as_str())))
            .collect();
        inputs.push(("shine-mode", Input::Text(mode)));
        engine.raster(main, &inputs, ppi).map_err(typst)
    };

    let mut ppi = 72.0;
    let mut base = raster("", ppi)?;
    if let Some(width) = settings.width
        && width != base.width
    {
        ppi = 72.0 * width as f32 / base.width as f32;
        base = raster("", ppi)?;
    }
    let inputs: Vec<(&str, Input<'_>)> = settings
        .inputs
        .iter()
        .map(|(k, v)| (k.as_str(), Input::Text(v.as_str())))
        .collect();
    let keys: BTreeSet<String> = engine
        .query(main, &inputs, "shine")
        .map_err(typst)?
        .into_iter()
        .map(|f| f.value)
        .collect();

    let (w, h) = (base.width, base.height);
    let mut gain = GrayImage::new(w, h);
    for key in &keys {
        let Some((kind, value)) = key.split_once(':') else {
            continue;
        };
        let hidden = raster(key, ppi)?;
        let diff = difference(&base.rgb, &hidden.rgb, w, h);
        let layer = if kind == "glow" {
            let (from, to) = levels(value)?;
            glow_layer(&diff, from, to)
        } else {
            // Generous: any visible change is the subject, so the ring stays outside it.
            let width = levels(value)?.0;
            halo(&fill_holes(&coverage(&diff, 48)), width * ppi / 72.0)
        };
        for (g, l) in gain.pixels_mut().zip(layer.pixels()) {
            g[0] = g[0].max(l[0]);
        }
    }

    let rgba = RgbaImage::from_fn(w, h, |x, y| {
        let i = ((y * w + x) * 3) as usize;
        image::Rgba([base.rgb[i], base.rgb[i + 1], base.rgb[i + 2], 255])
    });
    shine(
        &rgba,
        &Options {
            boost: settings.boost,
            background: [255; 3],
            glow: Glow::Mask(gain),
            soften: 0.0,
            quality: settings.quality,
        },
    )
}

/// `a` or `a~b` (a fade, `glow(a, b)`) as numbers.
fn levels(value: &str) -> Result<(f32, f32), Error> {
    let number = |v: &str| {
        v.parse::<f32>()
            .map_err(|_| Error::Typst(format!("not a number: {v}")))
    };
    if let Some((a, b)) = value.split_once('~') {
        Ok((number(a)?, number(b)?))
    } else {
        let v = number(value)?;
        Ok((v, v))
    }
}

/// The gain of one `glow`: proportional to the ink (an antialiased edge glows as much as it is
/// ink), fading from `from` on the content's left edge to `to` on its right.
fn glow_layer(diff: &GrayImage, from: f32, to: f32) -> GrayImage {
    let cover = coverage(diff, solid(diff));
    let (left, right) = span(&cover);
    let (from, to) = (from.clamp(0.0, 1.0), to.clamp(0.0, 1.0));
    GrayImage::from_fn(cover.width(), cover.height(), |x, y| {
        let t = if right > left {
            x.saturating_sub(left) as f32 / (right - left) as f32
        } else {
            0.0
        };
        let level = (to - from).mul_add(t.min(1.0), from);
        Luma([(f32::from(cover.get_pixel(x, y)[0]) * level).round() as u8])
    })
}

/// The largest channel difference per pixel between two renders: the content hidden in
/// `hidden`.
fn difference(shown: &[u8], hidden: &[u8], w: u32, h: u32) -> GrayImage {
    GrayImage::from_fn(w, h, |x, y| {
        let at = ((y * w + x) * 3) as usize;
        let diff = (0..3)
            .map(|c| shown[at + c].abs_diff(hidden[at + c]))
            .max()
            .unwrap_or(0);
        Luma([diff])
    })
}

/// `diff` scaled so that `full` and above count as fully covered (255).
fn coverage(diff: &GrayImage, full: u8) -> GrayImage {
    let full = u16::from(full.max(1));
    GrayImage::from_fn(diff.width(), diff.height(), |x, y| {
        Luma([(u16::from(diff.get_pixel(x, y)[0]) * 255 / full).min(255) as u8])
    })
}

/// The difference a fully covered pixel shows: the 99th percentile of the changed pixels, so a
/// glyph edge that is half ink gets half the glow instead of a full one.
fn solid(diff: &GrayImage) -> u8 {
    let mut changed: Vec<u8> = diff.pixels().map(|p| p[0]).filter(|&d| d > 8).collect();
    if changed.is_empty() {
        return 255;
    }
    changed.sort_unstable();
    changed[(changed.len() - 1) * 99 / 100]
}

/// The leftmost and rightmost column with any coverage: where a fade starts and ends.
fn span(cover: &GrayImage) -> (u32, u32) {
    let columns = (0..cover.width())
        .filter(|&x| (0..cover.height()).any(|y| cover.get_pixel(x, y)[0] > 0))
        .collect::<Vec<_>>();
    (
        columns.first().copied().unwrap_or(0),
        columns.last().copied().unwrap_or(0),
    )
}

/// Marks enclosed gaps as covered: a photo pixel that happens to match the background would
/// otherwise leave a hole and a ring inside the subject.
fn fill_holes(cover: &GrayImage) -> GrayImage {
    let (w, h) = cover.dimensions();
    let open = |x: u32, y: u32| cover.get_pixel(x, y)[0] < 128;
    let mut outside = vec![false; (w * h) as usize];
    let mut stack: Vec<(u32, u32)> = Vec::new();
    for x in 0..w {
        stack.push((x, 0));
        stack.push((x, h - 1));
    }
    for y in 0..h {
        stack.push((0, y));
        stack.push((w - 1, y));
    }
    while let Some((x, y)) = stack.pop() {
        let i = (y * w + x) as usize;
        if outside[i] || !open(x, y) {
            continue;
        }
        outside[i] = true;
        if x > 0 {
            stack.push((x - 1, y));
        }
        if x + 1 < w {
            stack.push((x + 1, y));
        }
        if y > 0 {
            stack.push((x, y - 1));
        }
        if y + 1 < h {
            stack.push((x, y + 1));
        }
    }
    GrayImage::from_fn(w, h, |x, y| {
        if outside[(y * w + x) as usize] {
            *cover.get_pixel(x, y)
        } else {
            Luma([255])
        }
    })
}
