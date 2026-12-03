//! The written file: a valid JPEG with an MPF index and a gain map at the offset it names.

use image::{Rgba, RgbaImage};
use shine::{Glow, Options, shine};

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn sample() -> RgbaImage {
    RgbaImage::from_fn(64, 48, |x, _| {
        if (16..48).contains(&x) {
            Rgba([20, 20, 20, 255])
        } else {
            Rgba([0, 0, 0, 0])
        }
    })
}

#[test]
fn primary_decodes_and_indexes_the_gain_map() {
    let out = shine(&sample(), &Options::default()).unwrap();
    let j = &out.jpeg;
    assert_eq!(&j[..2], &[0xFF, 0xD8]);
    assert!(image::load_from_memory(j).is_ok());

    // MPF: two entries, the second points at a JPEG that starts with SOI.
    let mpf = find(j, b"MPF\0").unwrap() + 4;
    let be = |o: usize| u32::from_be_bytes([j[o], j[o + 1], j[o + 2], j[o + 3]]) as usize;
    let entries = mpf + 50;
    let primary_len = be(entries + 4);
    let (gm_len, gm_off) = (be(entries + 16 + 4), be(entries + 16 + 8));
    assert_eq!(mpf + gm_off, primary_len);
    assert_eq!(primary_len + gm_len, j.len());
    let gm = &j[primary_len..];
    assert_eq!(&gm[..2], &[0xFF, 0xD8]);
    assert!(find(gm, b"hdrgm:GainMapMax=\"2\"").is_some());
    assert!(find(&j[..primary_len], b"Item:Semantic=\"GainMap\"").is_some());

    let decoded = image::load_from_memory(gm).unwrap().to_luma8();
    assert_eq!(decoded.dimensions(), (64, 48));
}

#[test]
fn backdrop_glows_subject_does_not() {
    let opt = Options {
        soften: 0.0,
        ..Options::default()
    };
    let gm = shine(&sample(), &opt).unwrap().gain_map;
    assert_eq!(gm.get_pixel(2, 10)[0], 255);
    assert_eq!(gm.get_pixel(32, 10)[0], 0);
}

#[test]
fn halo_rings_the_subject_only() {
    let opt = Options {
        soften: 0.0,
        glow: Glow::Alpha {
            backdrop: 0.0,
            subject: 0.0,
            halo: 8.0,
            halo_color: None,
        },
        ..Options::default()
    };
    let gm = shine(&sample(), &opt).unwrap().gain_map;
    assert!(gm.get_pixel(14, 10)[0] > 100, "just outside glows");
    assert_eq!(gm.get_pixel(32, 10)[0], 0, "inside stays");
    assert!(
        gm.get_pixel(1, 10)[0] < gm.get_pixel(14, 10)[0],
        "fades out"
    );
}

#[test]
fn boost_out_of_range_is_an_error() {
    let opt = Options {
        boost: 20.0,
        ..Options::default()
    };
    assert!(shine(&sample(), &opt).is_err());
}
