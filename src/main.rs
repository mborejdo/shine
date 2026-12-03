//! `shine`: an image or a Typst document in, an Ultra HDR JPEG out.

use clap::Parser;
use shine::{Glow, Options};
use std::path::PathBuf;

/// An image or a Typst document in, a JPEG with an HDR gain map out: chosen pixels shine on HDR
/// displays.
#[derive(Debug, Parser)]
#[command(version)]
struct Args {
    /// PNG or JPEG (with transparency, the backdrop glows: see --backdrop, --subject, --halo),
    /// or a Typst file whose #glow and #halo content shines
    input: PathBuf,
    /// Typst: a sys.inputs value, key=value (repeatable): --input theme=dark
    #[arg(long = "input", value_name = "KEY=VALUE")]
    input_value: Vec<String>,
    /// Typst: also load the .otf and .ttf fonts in this directory (repeatable)
    #[arg(long, value_name = "DIR")]
    font_path: Vec<PathBuf>,
    /// Typst: output width in pixels [default: one pixel per point]
    #[arg(long, value_name = "PX")]
    width: Option<u32>,
    /// Output JPEG [default: <input>-shine.jpg]
    #[arg(short, long)]
    out: Option<PathBuf>,
    /// Peak brightness of glowing pixels, in multiples of SDR white (1-16)
    #[arg(long, default_value_t = 4.0)]
    boost: f32,
    /// What transparent pixels become in the base image
    #[arg(long, default_value = "#ffffff")]
    background: String,
    /// How much the transparent backdrop glows (0-1)
    #[arg(long, default_value_t = 1.0)]
    backdrop: f32,
    /// How much the opaque subject glows (0-1)
    #[arg(long, default_value_t = 0.0)]
    subject: f32,
    /// A glowing ring this many pixels wide around the subject
    #[arg(long, default_value_t = 0.0)]
    halo: f32,
    /// Paint the halo into the image in this colour too (for dark backgrounds)
    #[arg(long)]
    halo_color: Option<String>,
    /// Pixels close to this colour glow (#rrggbb, repeatable)
    #[arg(long)]
    color: Vec<String>,
    /// RGB distance at which the colour glow has faded out (0-441)
    #[arg(long, default_value_t = 60.0)]
    tolerance: f32,
    /// Grayscale mask, same size as the input: white glows, black stays
    #[arg(long, conflicts_with = "color")]
    mask: Option<PathBuf>,
    /// Opaque input without --color or --mask: luminance above this glows (0-1)
    #[arg(long, default_value_t = 0.85)]
    threshold: f32,
    /// Blur radius for the mask edge, in pixels
    #[arg(long, default_value_t = 1.5)]
    soften: f32,
    /// JPEG quality of the base image
    #[arg(long, default_value_t = 92)]
    quality: u8,
    /// Also write the gain map as <out>-gainmap.png
    #[arg(long)]
    debug: bool,
}

fn main() {
    if let Err(e) = run(&Args::parse()) {
        eprintln!("shine: {e}");
        std::process::exit(1);
    }
}

fn run(a: &Args) -> Result<(), String> {
    if a.input.extension().and_then(|e| e.to_str()) == Some("typ") {
        return document(a);
    }
    let img = image::open(&a.input)
        .map_err(|e| format!("{}: {e}", a.input.display()))?
        .to_rgba8();
    let glow = if let Some(m) = &a.mask {
        Glow::Mask(
            image::open(m)
                .map_err(|e| format!("{}: {e}", m.display()))?
                .to_luma8(),
        )
    } else if !a.color.is_empty() {
        let colors = a.color.iter().map(|c| hex(c)).collect::<Result<_, _>>()?;
        Glow::Colors {
            colors,
            tolerance: a.tolerance,
        }
    } else if img.pixels().any(|p| p[3] < 255) {
        Glow::Alpha {
            backdrop: a.backdrop,
            subject: a.subject,
            halo: a.halo,
            halo_color: a.halo_color.as_deref().map(hex).transpose()?,
        }
    } else {
        Glow::Auto {
            threshold: a.threshold,
        }
    };
    let opt = Options {
        boost: a.boost,
        background: hex(&a.background)?,
        glow,
        soften: a.soften,
        quality: a.quality,
    };
    let out = shine::shine(&img, &opt).map_err(|e| e.to_string())?;
    write(a, &out)
}

#[cfg(feature = "typst")]
fn document(a: &Args) -> Result<(), String> {
    let inputs = a
        .input_value
        .iter()
        .map(|kv| {
            kv.split_once('=')
                .map(|(k, v)| (k.to_owned(), v.to_owned()))
                .ok_or_else(|| format!("--input: expected key=value, got {kv}"))
        })
        .collect::<Result<_, _>>()?;
    let settings = shine::document::Settings {
        width: a.width,
        inputs,
        font_dirs: a.font_path.clone(),
        boost: a.boost,
        quality: a.quality,
    };
    let out = shine::document::render(&a.input, &settings).map_err(|e| e.to_string())?;
    write(a, &out)
}

#[cfg(not(feature = "typst"))]
fn document(_: &Args) -> Result<(), String> {
    Err("Typst documents need the `typst` feature".into())
}

/// Writes the JPEG (and with --debug the gain map) and prints the one-line report.
fn write(a: &Args, out: &shine::Shine) -> Result<(), String> {
    let path = a.out.clone().unwrap_or_else(|| {
        let stem = a.input.file_stem().unwrap_or_default().to_string_lossy();
        let name = if a.input.extension().and_then(|e| e.to_str()) == Some("typ") {
            format!("{stem}.jpg")
        } else {
            format!("{stem}-shine.jpg")
        };
        a.input.with_file_name(name)
    });
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(&path, &out.jpeg).map_err(|e| format!("{}: {e}", path.display()))?;
    if a.debug {
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let gm = path.with_file_name(format!("{stem}-gainmap.png"));
        out.gain_map
            .save(&gm)
            .map_err(|e| format!("{}: {e}", gm.display()))?;
    }
    let (w, h) = out.gain_map.dimensions();
    let lit = out.gain_map.pixels().filter(|p| p[0] > 127).count() as f32 / (w * h) as f32;
    #[allow(clippy::print_stdout, reason = "the CLI's one-line report")]
    {
        println!(
            "{}  {w}x{h}  boost {:.1}x  {:.0}% glow  {} KB",
            path.display(),
            a.boost,
            lit * 100.0,
            out.jpeg.len() / 1024
        );
    }
    Ok(())
}

fn hex(s: &str) -> Result<[u8; 3], String> {
    let t = s.trim_start_matches('#');
    u32::from_str_radix(t, 16)
        .ok()
        .filter(|_| t.len() == 6)
        .map(|v| [(v >> 16) as u8, (v >> 8) as u8, v as u8])
        .ok_or_else(|| format!("not a #rrggbb colour: {s}"))
}
