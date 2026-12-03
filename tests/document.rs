//! Typst documents: `#glow` lights its content at its level, `#halo` a ring around it.
#![cfg(feature = "typst")]

use shine::document::{Settings, render};

const DOC: &str = r"#set page(width: 200pt, height: 100pt, margin: 0pt, fill: white)
#place(dx: 10pt, dy: 10pt, glow(0.5)[#rect(width: 40pt, height: 40pt, fill: blue)])
#place(dx: 120pt, dy: 30pt, halo(10)[#rect(width: 40pt, height: 40pt, fill: gray)])
";

#[test]
fn glow_and_halo_light_what_they_wrap() {
    let dir = std::env::temp_dir().join(format!("shine-doc-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("t.typ");
    std::fs::write(&path, DOC).unwrap();
    let out = render(&path, &Settings::default()).unwrap();
    let gm = out.gain_map;
    assert_eq!(gm.dimensions(), (200, 100));
    let at = |x, y| gm.get_pixel(x, y)[0];
    assert!(
        (120..=135).contains(&at(30, 30)),
        "glow 0.5 inside: {}",
        at(30, 30)
    );
    assert_eq!(at(140, 50), 0, "inside the halo'd shape");
    assert!(at(116, 50) > 60, "just outside it: {}", at(116, 50));
    assert_eq!(at(195, 5), 0, "far away");
    assert!(image::load_from_memory(&out.jpeg).is_ok());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_bad_document_is_a_typst_error() {
    let dir = std::env::temp_dir().join(format!("shine-bad-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("bad.typ");
    std::fs::write(&path, "#nope(").unwrap();
    assert!(matches!(
        render(&path, &Settings::default()),
        Err(shine::Error::Typst(_))
    ));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_glow_fades_from_left_to_right() {
    let dir = std::env::temp_dir().join(format!("shine-fade-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("fade.typ");
    std::fs::write(
        &path,
        "#set page(width: 200pt, height: 50pt, margin: 0pt, fill: white)\n#place(dx: 10pt, dy: 10pt, glow(0.0, 1.0)[#rect(width: 180pt, height: 30pt, fill: black)])\n",
    )
    .unwrap();
    let gm = render(&path, &Settings::default()).unwrap().gain_map;
    let (left, mid, right) = (
        gm.get_pixel(12, 25)[0],
        gm.get_pixel(100, 25)[0],
        gm.get_pixel(187, 25)[0],
    );
    assert!(left < 20, "left {left}");
    assert!((110..=145).contains(&mid), "middle {mid}");
    assert!(right > 235, "right {right}");
    std::fs::remove_dir_all(&dir).ok();
}
