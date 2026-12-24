//! What egui's textures are, by all that was sent of them (ui/spec.html, Work in flight: a lost device). egui gives each change of a
//! texture once, and takes for granted that whoever draws has kept it: its fonts' letters as they were first needed, the icons, a
//! picture shown in the chrome. A graphics device made anew, after a driver's reset or a sleep, has none of them; from here it is given
//! them whole.

use std::{collections::HashMap, sync::Arc};

use egui::{
  epaint::{ColorImage, ImageData, ImageDelta},
  TextureId, TextureOptions, TexturesDelta,
};

#[derive(Default)]
pub struct Sent(HashMap<TextureId, (Arc<ColorImage>, TextureOptions)>);

impl Sent {
  /// A build's changes, on their way to the device.
  pub fn note(&mut self, d: &TexturesDelta) {
    for (id, changes) in &d.set {
      for c in changes {
        let ImageData::Color(part) = &c.image;
        let Some([x, y]) = c.pos else {
          self.0.insert(*id, (part.clone(), c.options));
          continue;
        };
        let Some((whole, options)) = self.0.get_mut(id) else { continue };
        *options = c.options;
        let ([w, _], [across, _]) = (part.resolution(), whole.resolution());
        let texels = Arc::make_mut(whole).pixels_mut();
        for (k, row) in part.pixels().chunks_exact(w.max(1)).enumerate() {
          let at = (y + k) * across + x;
          texels[at..at + w].copy_from_slice(row);
        }
      }
    }
    for id in &d.free {
      self.0.remove(id);
    }
  }

  /// All of them, for a device that has none.
  pub fn whole(&self) -> TexturesDelta {
    let mut d = TexturesDelta::default();
    for (id, (image, options)) in &self.0 {
      d.push(*id, ImageDelta::full(image.clone(), *options));
    }
    d
  }
}

#[cfg(test)]
mod tests {
  use egui::Color32;

  use super::*;

  #[test]
  fn a_texture_is_what_its_changes_made_of_it_and_gone_once_it_is_let_go_of() {
    let (a, b) = (TextureId::Managed(1), TextureId::Managed(2));
    let of = |w: usize, h: usize, c: u8| ColorImage::filled([w, h], Color32::from_gray(c));
    let sent = |s: &mut Sent, f: &dyn Fn(&mut TexturesDelta)| {
      let mut d = TexturesDelta::default();
      f(&mut d);
      s.note(&d);
      d.clear();
    };
    let mut s = Sent::default();
    // whole and a part in one build, and a part in another
    sent(&mut s, &|d| {
      d.push(a, ImageDelta::full(of(4, 3, 10), TextureOptions::NEAREST));
      d.push(a, ImageDelta::partial([1, 1], of(2, 1, 20), TextureOptions::NEAREST));
      d.push(b, ImageDelta::full(of(1, 1, 5), TextureOptions::LINEAR));
    });
    sent(&mut s, &|d| d.push(a, ImageDelta::partial([3, 0], of(1, 3, 30), TextureOptions::NEAREST)));
    sent(&mut s, &|d| d.free(b));
    let mut w = s.whole();
    assert_eq!(w.set.keys().collect::<Vec<_>>(), [&a]);
    let c = &w.set[&a][0];
    let ImageData::Color(image) = &c.image;
    let grey: Vec<u8> = image.pixels().iter().map(|p| p.r()).collect();
    assert_eq!((c.pos, c.options, image.resolution()), (None, TextureOptions::NEAREST, [4, 3]));
    assert_eq!(grey, [10, 10, 10, 30, 10, 20, 20, 30, 10, 10, 10, 30]);
    w.clear();
    // made larger, as the letters' is: what it was is not what it is
    sent(&mut s, &|d| d.push(a, ImageDelta::full(of(2, 2, 7), TextureOptions::LINEAR)));
    let mut w = s.whole();
    assert_eq!(w.set[&a][0].image.resolution(), [2, 2]);
    w.clear();
  }
}
