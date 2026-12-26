//! What light the frames of a run ask of the display (ui/spec.html, Light): a diagnosis by hand. An OLED has a thousand nits for a few
//! parts in a hundred of its area; asked for more of it, it dims the whole picture until the brightest is what it has to give.
//!
//!     cargo test --release --offline --test alone -- frame_light --ignored --nocapture
//!
//! In the environment: `OPENS=misc/squares.rle,32x32 movie/32x32 movie.mc` the patterns; `PEAK=1000` and `WHITE=280` the display's, in nits;
//! `SECONDS=6` how long each plays.

use crate::common;

use std::time::Instant;

use common::{gpu::*, *};
use egui::vec2;
use ghl_ui::app::{light::Display, App, AppConfig, Command};

fn asked(name: &str, or: &str) -> String {
  std::env::var(name).unwrap_or_else(|_| or.into())
}

#[test]
#[ignore = "a diagnosis, by hand"]
fn the_light_a_run_asks_for() {
  let nits = |name, or| asked(name, or).parse::<f32>().unwrap_or_else(|_| panic!("{name} is a number of nits"));
  let (peak, white) = (nits("PEAK", "1000"), nits("WHITE", "280"));
  let seconds = asked("SECONDS", "6").parse::<f64>().expect("SECONDS is a number");
  for name in asked("OPENS", "misc/squares.rle,32x32 movie/32x32 movie.mc").split(',') {
    let mut a = App::new(AppConfig { open: Some(hutton32(name)), size: vec2(2560.0, 1440.0), ..Default::default() });
    a.apply(Command::Display(Display::hdr(peak, white)));
    for act in ["view.one", "run.max", "run.play"] {
      a.apply(Command::act(act));
    }
    let mut off = Offscreen::new(&a, wgpu::TextureFormat::Rgba16Float);
    let (t0, base) = (Instant::now(), a.now);
    println!("{name}: seconds, mean nits (by the eye's weights, by the strongest primary), the brightest, and what share of the screen is brighter than 100, 300, 500 and 900 nits");
    let (mut drawn, mut said) = (0, 0.0);
    while t0.elapsed().as_secs_f64() < seconds {
      let at = t0.elapsed().as_secs_f64();
      a.tick(base + at);
      let p = off.render(&mut a);
      drawn += 1;
      if at < said {
        continue;
      }
      said += 0.75;
      let n = p.px.len() as f32;
      let (mut eye, mut top, mut most, mut over) = (0f64, 0f64, 0f32, [0u32; 4]);
      for c in &p.px {
        let m = c[0].max(c[1]).max(c[2]) * 80.0;
        eye += f64::from(0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]) * 80.0;
        top += f64::from(m);
        most = most.max(m);
        for (k, limit) in over.iter_mut().zip([100.0, 300.0, 500.0, 900.0]) {
          *k += u32::from(m > limit);
        }
      }
      let share = over.map(|k| format!("{:5.1} %", k as f32 / n * 100.0)).join(" ");
      println!("{at:5.2}  {:6.1} {:6.1}  {most:6.0}  {share}  at generation {:.2e}, a limit of {:.2}", eye / n as f64, top / n as f64, a.session.status().generation as f64, off.res.stats().map_or(1.0, |s| s.scale));
    }
    println!("({drawn} frames drawn)");
  }
}
