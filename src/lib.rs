//! An image in, an Ultra HDR JPEG out.
//!
//! The file is a normal JPEG (what every viewer shows) plus a grayscale gain map and its
//! metadata. On an HDR display the viewer multiplies each pixel by up to `boost` times, as the
//! gain map says, so chosen pixels shine brighter than the white around them.
//!
//! ```no_run
//! let img = image::open("photo.png").unwrap().to_rgba8();
//! let out = shine::shine(&img, &shine::Options::default()).unwrap();
//! std::fs::write("photo-shine.jpg", out.jpeg).unwrap();
//! ```

use image::{GrayImage, Luma, Rgb, RgbImage, RgbaImage, imageops};
use jpeg_encoder::{ColorType, Encoder};
use std::fmt;

#[cfg(feature = "typst")]
pub mod document;

/// What glows, and how bright.
#[derive(Debug, Clone)]
pub struct Options {
    /// Peak brightness of a fully glowing pixel, in multiples of SDR white (1 to 16).
    pub boost: f32,
    /// What transparent pixels become in the base image.
    pub background: [u8; 3],
    /// Which pixels glow.
    pub glow: Glow,
    /// Blur radius for the mask edge, in pixels (0 = hard edge).
    pub soften: f32,
    /// JPEG quality of the base image (1 to 100).
    pub quality: u8,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            boost: 4.0,
            background: [255; 3],
            glow: Glow::Auto { threshold: 0.85 },
            soften: 1.5,
            quality: 92,
        }
    }
}

/// Which pixels glow.
#[derive(Debug, Clone)]
pub enum Glow {
    /// Transparent input: the backdrop and the subject each glow this much (0 to 1), plus a
    /// ring `halo` pixels wide around the subject. Opaque input: like `Auto`.
    Alpha {
        /// Glow of the transparent part.
        backdrop: f32,
        /// Glow of the opaque part.
        subject: f32,
        /// Width of a glowing ring outside the subject, in pixels (0 = none).
        halo: f32,
        /// Paint the ring into the base image in this colour too, so it shows on every
        /// screen (needed on dark backgrounds, where a gain alone stays dark).
        halo_color: Option<[u8; 3]>,
    },
    /// Pixels close to one of these colours glow; `tolerance` is the RGB distance (0 to 441)
    /// at which the glow has faded out.
    Colors {
        /// The colours that glow.
        colors: Vec<[u8; 3]>,
        /// Distance at which the glow ends.
        tolerance: f32,
    },
    /// A grayscale mask the size of the image: white glows, black stays.
    Mask(GrayImage),
    /// Pixels brighter than `threshold` (relative luminance, 0 to 1) glow, ramping up to white.
    Auto {
        /// Where the glow starts.
        threshold: f32,
    },
}

/// The result of [`shine`].
#[derive(Debug, Clone)]
pub struct Shine {
    /// The Ultra HDR JPEG.
    pub jpeg: Vec<u8>,
    /// The gain map as written (0 = SDR, 255 = `boost` times).
    pub gain_map: GrayImage,
}

/// Why [`shine`] failed.
#[derive(Debug)]
pub enum Error {
    /// An option is out of range.
    Option(String),
    /// The JPEG encoder failed.
    Encode(String),
    /// A Typst document did not compile or render (feature `typst`).
    Typst(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Option(s) | Self::Encode(s) | Self::Typst(s) => f.write_str(s),
        }
    }
}

impl std::error::Error for Error {}

/// Builds the base image and gain map for `img` and writes them as one Ultra HDR JPEG.
pub fn shine(img: &RgbaImage, opt: &Options) -> Result<Shine, Error> {
    if !(1.0..=16.0).contains(&opt.boost) {
        return Err(Error::Option(format!(
            "boost {} is not within 1 to 16",
            opt.boost
        )));
    }
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 || w > u32::from(u16::MAX) || h > u32::from(u16::MAX) {
        return Err(Error::Option(format!("{w}x{h}: JPEG sides are 1 to 65535")));
    }
    let mut base = flatten(img, opt.background);
    let mut gain_map = weights(img, &base, &opt.glow)?;
    if opt.soften > 0.0 {
        gain_map = imageops::blur(&gain_map, opt.soften);
    }
    if let Glow::Alpha {
        halo, halo_color, ..
    } = opt.glow
        && halo > 0.0
        && has_alpha(img)
    {
        add_halo(img, &mut gain_map, &mut base, halo, halo_color);
    }
    let sdr = encode(base.as_raw(), w, h, ColorType::Rgb, opt.quality)?;
    let gm = encode(gain_map.as_raw(), w, h, ColorType::Luma, 98)?;
    Ok(Shine {
        jpeg: ultrahdr(&sdr, &gm, opt.boost.log2()),
        gain_map,
    })
}

fn has_alpha(img: &RgbaImage) -> bool {
    img.pixels().any(|p| p[3] < 255)
}

/// Transparent pixels over `bg`: the SDR base everyone sees.
fn flatten(img: &RgbaImage, bg: [u8; 3]) -> RgbImage {
    RgbImage::from_fn(img.width(), img.height(), |x, y| {
        let p = img.get_pixel(x, y);
        let t = f32::from(p[3]) / 255.0;
        let mix = |c: u8, b: u8| f32::from(c).mul_add(t, f32::from(b) * (1.0 - t)).round() as u8;
        Rgb([mix(p[0], bg[0]), mix(p[1], bg[1]), mix(p[2], bg[2])])
    })
}

fn weights(img: &RgbaImage, base: &RgbImage, glow: &Glow) -> Result<GrayImage, Error> {
    let (w, h) = img.dimensions();
    let luma = |p: &Rgb<u8>| {
        0.0722f32.mul_add(
            f32::from(p[2]),
            0.2126f32.mul_add(f32::from(p[0]), 0.7152 * f32::from(p[1])),
        ) / 255.0
    };
    let auto = |p: &Rgb<u8>, t: f32| smooth((luma(p) - t) / (1.0 - t).max(0.01));
    let to_u8 = |v: f32| Luma([(v.clamp(0.0, 1.0) * 255.0).round() as u8]);
    Ok(match glow {
        Glow::Mask(m) => {
            if m.dimensions() != (w, h) {
                return Err(Error::Option(format!(
                    "mask is {}x{}, image is {w}x{h}",
                    m.width(),
                    m.height()
                )));
            }
            m.clone()
        },
        Glow::Alpha {
            backdrop, subject, ..
        } if has_alpha(img) => GrayImage::from_fn(w, h, |x, y| {
            let t = f32::from(img.get_pixel(x, y)[3]) / 255.0;
            to_u8((1.0 - t).mul_add(backdrop.clamp(0.0, 1.0), t * subject.clamp(0.0, 1.0)))
        }),
        Glow::Alpha { .. } => {
            GrayImage::from_fn(w, h, |x, y| to_u8(auto(base.get_pixel(x, y), 0.85)))
        },
        Glow::Auto { threshold } => {
            GrayImage::from_fn(w, h, |x, y| to_u8(auto(base.get_pixel(x, y), *threshold)))
        },
        Glow::Colors { colors, tolerance } => GrayImage::from_fn(w, h, |x, y| {
            let p = base.get_pixel(x, y);
            let v = colors
                .iter()
                .map(|c| {
                    let d = (0..3)
                        .map(|i| (f32::from(p[i]) - f32::from(c[i])).powi(2))
                        .sum::<f32>()
                        .sqrt();
                    smooth(1.0 - d / tolerance.max(1.0))
                })
                .fold(0.0, f32::max);
            to_u8(v)
        }),
    })
}

/// A ring `width` px wide around the opaque part of `coverage` (0 = outside, 255 = inside):
/// the subject spread outward, minus the subject, fading out. 255 at its brightest.
#[must_use]
pub fn halo(coverage: &GrayImage, width: f32) -> GrayImage {
    let spread = imageops::blur(coverage, width / 2.0);
    GrayImage::from_fn(coverage.width(), coverage.height(), |x, y| {
        let inside = f32::from(coverage.get_pixel(x, y)[0]) / 255.0;
        let ring = (f32::from(spread.get_pixel(x, y)[0]) / 255.0 * 2.0).min(1.0) * (1.0 - inside);
        Luma([(smooth(ring) * 255.0).round() as u8])
    })
}

/// Adds a [`halo`] around the opaque part of `img` to the gain map; with a colour, paints the
/// ring into the base as well.
fn add_halo(
    img: &RgbaImage,
    gm: &mut GrayImage,
    base: &mut RgbImage,
    width: f32,
    color: Option<[u8; 3]>,
) {
    let alpha = GrayImage::from_fn(img.width(), img.height(), |x, y| {
        Luma([img.get_pixel(x, y)[3]])
    });
    let ring = halo(&alpha, width);
    for (x, y, p) in gm.enumerate_pixels_mut() {
        let r = ring.get_pixel(x, y)[0];
        p[0] = p[0].max(r);
        if let Some(c) = color {
            let t = f32::from(r) / 255.0;
            let b = base.get_pixel_mut(x, y);
            for i in 0..3 {
                b[i] = f32::from(c[i])
                    .mul_add(t, f32::from(b[i]) * (1.0 - t))
                    .round() as u8;
            }
        }
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * 2.0f32.mul_add(-t, 3.0)
}

fn encode(data: &[u8], w: u32, h: u32, ct: ColorType, q: u8) -> Result<Vec<u8>, Error> {
    let mut buf = Vec::new();
    Encoder::new(&mut buf, q.clamp(1, 100))
        .encode(data, w as u16, h as u16, ct)
        .map_err(|e| Error::Encode(e.to_string()))?;
    Ok(buf)
}

fn segment(marker: u8, payload: &[u8]) -> Vec<u8> {
    let mut s = vec![0xFF, marker];
    s.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
    s.extend_from_slice(payload);
    s
}

fn xmp(body: &str) -> Vec<u8> {
    let mut p = b"http://ns.adobe.com/xap/1.0/\0".to_vec();
    p.extend_from_slice(
        format!(
            r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">{body}</rdf:RDF></x:xmpmeta>"#
        )
        .as_bytes(),
    );
    segment(0xE1, &p)
}

/// `jpeg` with `segs` inserted right after SOI.
fn after_soi(jpeg: &[u8], segs: &[&[u8]]) -> Vec<u8> {
    let mut v = jpeg[..2].to_vec();
    for s in segs {
        v.extend_from_slice(s);
    }
    v.extend_from_slice(&jpeg[2..]);
    v
}

/// MPF (CIPA DC-007) APP2 segment for two images: the primary and the gain map.
fn mpf(primary_len: u32, gm_len: u32, gm_offset: u32) -> Vec<u8> {
    let mut p = b"MPF\0MM\0\x2A".to_vec();
    p.extend_from_slice(&8u32.to_be_bytes());
    p.extend_from_slice(&3u16.to_be_bytes());
    let mut entry = |tag: u16, ty: u16, n: u32, val: [u8; 4]| {
        p.extend_from_slice(&tag.to_be_bytes());
        p.extend_from_slice(&ty.to_be_bytes());
        p.extend_from_slice(&n.to_be_bytes());
        p.extend_from_slice(&val);
    };
    entry(0xB000, 7, 4, *b"0100"); // MPFVersion
    entry(0xB001, 4, 1, 2u32.to_be_bytes()); // NumberOfImages
    entry(0xB002, 7, 32, 50u32.to_be_bytes()); // MPEntry, after the IFD: 8 + 2 + 3 * 12 + 4
    p.extend_from_slice(&0u32.to_be_bytes());
    for (attr, size, off) in [(0x0003_0000_u32, primary_len, 0), (0, gm_len, gm_offset)] {
        p.extend_from_slice(&attr.to_be_bytes());
        p.extend_from_slice(&size.to_be_bytes());
        p.extend_from_slice(&off.to_be_bytes());
        p.extend_from_slice(&[0; 4]);
    }
    segment(0xE2, &p)
}

/// Joins a base JPEG and a gain-map JPEG into Ultra HDR (gain map v1): the primary carries
/// the container XMP and MPF, the gain map its `hdrgm` XMP. `max_log2` is log2 of the boost.
#[must_use]
pub fn ultrahdr(sdr: &[u8], gm: &[u8], max_log2: f32) -> Vec<u8> {
    let gm_xmp = xmp(&format!(
        r#"<rdf:Description xmlns:hdrgm="http://ns.adobe.com/hdr-gain-map/1.0/" hdrgm:Version="1.0" hdrgm:GainMapMin="0" hdrgm:GainMapMax="{max_log2}" hdrgm:Gamma="1" hdrgm:OffsetSDR="0.015625" hdrgm:OffsetHDR="0.015625" hdrgm:HDRCapacityMin="0" hdrgm:HDRCapacityMax="{max_log2}" hdrgm:BaseRenditionIsHDR="False"/>"#
    ));
    let gm_full = after_soi(gm, &[&gm_xmp]);
    let primary_xmp = xmp(&format!(
        r#"<rdf:Description xmlns:Container="http://ns.google.com/photos/1.0/container/" xmlns:Item="http://ns.google.com/photos/1.0/container/item/" xmlns:hdrgm="http://ns.adobe.com/hdr-gain-map/1.0/" hdrgm:Version="1.0"><Container:Directory><rdf:Seq><rdf:li rdf:parseType="Resource"><Container:Item Item:Semantic="Primary" Item:Mime="image/jpeg"/></rdf:li><rdf:li rdf:parseType="Resource"><Container:Item Item:Semantic="GainMap" Item:Mime="image/jpeg" Item:Length="{}"/></rdf:li></rdf:Seq></Container:Directory></rdf:Description>"#,
        gm_full.len()
    ));
    let primary_len = (sdr.len() + primary_xmp.len() + mpf(0, 0, 0).len()) as u32;
    // MPF offsets count from its TIFF header: SOI, XMP, APP2 marker and length, "MPF\0".
    let tiff_start = (2 + primary_xmp.len() + 4 + 4) as u32;
    let app2 = mpf(primary_len, gm_full.len() as u32, primary_len - tiff_start);
    let mut out = after_soi(sdr, &[&primary_xmp, &app2]);
    out.extend_from_slice(&gm_full);
    out
}
