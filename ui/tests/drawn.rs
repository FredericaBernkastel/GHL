//! The main window against its own drawing (ui/spec.html, The main window, drawn): every part of the chrome on the pixels the drawing
//! has it on. Where the drawing has each is in `drawn.json`, written by `node ui/tools/mock_shot.mjs --parts ui/tests/drawn.json` from
//! the drawing as the browser draws it: each line of words, icon, lamp and mark with its box in pixels, and how bright each column and
//! each row of that box is. The program is rendered at the drawing's moment, and each part found again near its place.

use crate::common;

use common::{drawing::*, e2e::*};
use image::RgbaImage;

/// A part of the drawing's chrome.
struct Part {
  /// the item it is bound to, and its words or what it is
  of: String,
  name: String,
  /// its box, in pixels: left, top, right, bottom
  at: [i32; 4],
  /// how bright each column of the box is, and each row, 0 to 255
  across: Vec<f64>,
  down: Vec<f64>,
}

const DRAWN: &str = include_str!("drawn.json");

fn parts() -> Vec<Part> {
  let hex = |v: &serde_json::Value| -> Vec<f64> { v.as_str().unwrap().as_bytes().chunks(2).map(|c| u8::from_str_radix(std::str::from_utf8(c).unwrap(), 16).unwrap() as f64).collect() };
  let v: serde_json::Value = serde_json::from_str(DRAWN).expect("tests/drawn.json");
  v["parts"]
    .as_array()
    .unwrap()
    .iter()
    .map(|p| Part { of: p[0].as_str().unwrap().into(), name: p[1].as_str().unwrap().into(), at: std::array::from_fn(|k| p[2][k].as_i64().unwrap() as i32), across: hex(&p[3]), down: hex(&p[4]) })
    .collect()
}

/// How bright each column and each row of a box of a picture is, as `mock_shot.mjs` reckons it.
fn light(img: &RgbaImage, [x0, y0, x1, y1]: [i32; 4]) -> (Vec<f64>, Vec<f64>) {
  let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
  let (mut across, mut down) = (vec![0.0; w], vec![0.0; h]);
  for (j, down) in down.iter_mut().enumerate() {
    for (i, across) in across.iter_mut().enumerate() {
      let (x, y) = (x0 + i as i32, y0 + j as i32);
      if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        continue;
      }
      let p = img.get_pixel(x as u32, y as u32).0;
      let l = 0.3 * p[0] as f64 + 0.5 * p[1] as f64 + 0.2 * p[2] as f64;
      *across += l / h as f64;
      *down += l / w as f64;
    }
  }
  (across, down)
}

/// How alike two runs are, whatever the light they lie in: 1, the same shape.
fn alike(a: &[f64], b: &[f64]) -> f64 {
  let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
  let (ma, mb) = (mean(a), mean(b));
  let (mut ab, mut aa, mut bb) = (0.0, 1e-9, 1e-9);
  for (x, y) in a.iter().zip(b) {
    ab += (x - ma) * (y - mb);
    aa += (x - ma) * (x - ma);
    bb += (y - mb) * (y - mb);
  }
  ab / (aa * bb).sqrt()
}

/// How far from its place in the drawing a part stands in a picture, right and down, up to eight pixels, and how alike the two are
/// there, across and down. Down it is told to a pixel, for both set their lines on whole ones. Across to half a one: the drawing has
/// panels at fractions of a pixel and its letters at quarters, the program its panels, and the figures its renderer writes, on whole
/// pixels.
fn stands(img: &RgbaImage, p: &Part) -> ([f32; 2], [f64; 2]) {
  let moved = |dx: i32, dy: i32| light(img, [p.at[0] + dx, p.at[1] + dy, p.at[2] + dx, p.at[3] + dy]);
  let best = |to: i32, of: &dyn Fn(i32) -> f64| (-to..=to).map(|d: i32| (d, of(d))).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.abs().cmp(&a.0.abs()))).expect("some");
  let (mut d, mut q) = ([0i32, 0], [0.0, 0.0]);
  for _ in 0..2 {
    (d[1], q[1]) = best(8, &|k| alike(&p.down, &moved(d[0].div_euclid(2), k).1));
    (d[0], q[0]) = best(16, &|k| {
      let (a, b) = (moved(k.div_euclid(2), d[1]).0, moved(k.div_euclid(2) + k.rem_euclid(2), d[1]).0);
      alike(&p.across, &a.iter().zip(&b).map(|(a, b)| (a + b) / 2.0).collect::<Vec<_>>())
    });
  }
  ([d[0] as f32 / 2.0, d[1] as f32], q)
}

/// The lamps that are lit in one of the two and not in the other: the drawing's circuit is drawn as the word's, bit-planes among
/// it, and the program's is the visual Network. They stand where the drawing has them by their columns; the bar under the one that is
/// lit is in one picture alone.
const OTHERS_LIT: [&str; 2] = ["lamp visrule.network", "lamp visrule.planes"];

/// How alike a part's columns and rows are at the least, in the program and in the drawing.
const ALIKE: f64 = 0.7;

/// spec: frame.drawn-px, probe.drawn, file.drawer-drawn
#[test]
fn every_part_of_the_chrome_stands_on_the_pixels_the_drawing_has_it_on() {
  let (mut h, rs) = drawing();
  look(&mut h, &rs, "drawn");
  let img = h.render().expect("the window rendered");
  let mut said = String::new();
  let mut off = 0;
  for p in parts() {
    let ([dx, dy], [qx, qy]) = stands(&img, &p);
    let lit = OTHERS_LIT.contains(&&*p.name);
    // (the browser draws an icon that stands between two rows of pixels on both, the program on one)
    let ok = dx.abs() <= 0.5 && qx > ALIKE && (lit || dy == 0.0 && qy > ALIKE);
    off += !ok as usize;
    said += &format!("{} {:<22} {:<44} drawn at {:>4}, {:>4}   off by {dx:+.1} {dy:+}   alike {qx:.2} {qy:.2}\n", if ok { "  " } else { "✗ " }, p.of, p.name.chars().take(42).collect::<String>(), p.at[0], p.at[1]);
  }
  std::fs::write(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("drawn.txt"), &said).unwrap();
  assert_eq!(off, 0, "parts off the drawing's pixels:\n{}", said.lines().filter(|l| l.starts_with('✗')).collect::<Vec<_>>().join("\n"));
}

/// The drawing's markup as the specification has it is the one the parts were read from.
#[test]
fn the_parts_are_the_drawings_own() {
  let spec = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("spec.html")).expect("spec.html").replace('\r', "");
  let from = spec.find("<div class=\"win k-ground\"").expect("the drawing");
  let to = from + spec[from..].find("<a class=\"whole-close\"").expect("its end");
  let hash = spec.as_bytes()[from..to].iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
  let v: serde_json::Value = serde_json::from_str(DRAWN).expect("tests/drawn.json");
  assert_eq!(v["drawing"].as_str(), Some(&*format!("{hash:016x}")), "the drawing is another: run node ui/tools/mock_shot.mjs --parts ui/tests/drawn.json");
}
