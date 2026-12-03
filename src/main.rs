//! `shine`: an image in, an Ultra HDR JPEG out.

use clap::Parser;
use shine::{Glow, Options};
use std::path::PathBuf;

/// An image in, a JPEG with an HDR gain map out: chosen pixels shine on HDR displays.
#[derive(Debug, Parser)]
#[command(version)]
struct Args {
    /// PNG or JPEG. With transparency, the backdrop glows (see --backdrop, --subject, --halo)
    input: PathBuf,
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
    let path = a.out.clone().unwrap_or_else(|| {
        let stem = a.input.file_stem().unwrap_or_default().to_string_lossy();
        a.input.with_file_name(format!("{stem}-shine.jpg"))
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
    let (w, h) = img.dimensions();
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
