//! The top strip as the main window's drawing has it (ui/spec.html, The main window, drawn), and what drops from it: the menus, and the
//! palette's list under its field.

use controls::{Edit, Field, Hangs, List, Pic, Row, Size, Stand, State as StateCell, States, Tap, Tip, Tool, WindowButtons};

use super::*;
use crate::app::{
  palette::{CombScene, PaletteScene},
  scene::MenuRow,
};

/// Between the palette's icon and its words (`.win .top .pal`).
const PALETTE_GAP: f32 = 10.0;

impl Build<'_> {
  /// The top strip (`.win .top`): on a float plate as wide as the window, the universe blurred under it as under every panel, the rulers'
  /// line its lower edge; the program's name and the menus at its left, the tools in its middle, the palette's field and the file's name at
  /// its right, Windows' three buttons at its right end. Dragging it where nothing else is moves the window.
  pub(super) fn strip(&mut self) {
    let s = self.scene;
    let rect = s.layout.strip_rect;
    let ctx = self.ctx.clone();
    self.area("strip", Pos2::ZERO, Order::Middle).show(&ctx, |ui| {
      ui.set_min_size(rect.size());
      controls::draw::stand_on(ui, self.under());
      crate::compose::kit::float_plate(ui.painter(), rect, false, false, false);
      // dragging the strip moves the window, as Windows' title bar does
      let drag = Instrument::Strip.at(ui, rect, Id::unique("strip drag"), "");
      if drag.drag_started() {
        self.out.intents.push(Command::Window(Request::DragWindow));
      }
      if drag.double_clicked() {
        self.out.intents.push(Command::Window(Request::MaximizeToggle));
      }
      let mid = rect.center().y;
      // the program's name, 24 in; 14 after it the menus (`.win .top`: padding 24, gap 14)
      let x = 24.0 + self.brand(ui, pos2(24.0, mid)) + 14.0;
      let menus_end = self.menus(ui, x);
      // the right end, from the right: Windows' buttons, the file's name, the palette's field, and
      // before it the line of what runs in the background
      self.window_buttons(ui, rect);
      let mut right = rect.max.x - RIGHT_W;
      if s.layout.strip.file_name {
        // (as much of it as leaves the field, and the line before it, clear of the tools)
        use crate::layout::{tools_width, BACKGROUND_W, FIELD_W, STRIP_GAP};
        let strip = &s.layout.strip;
        let end = if strip.tool_kinds > 0 { strip.tools_x + tools_width(strip.tool_kinds) } else { menus_end };
        let line = if strip.background { 20.0 + BACKGROUND_W } else { 0.0 };
        right = self.file_name(ui, right, mid, right - 20.0 - FIELD_W - line - STRIP_GAP - end) - 20.0;
      }
      // (what is typed has more room, as far as the menus: the tools whose places it takes give way for as long)
      let wide = match &s.palette {
        Some(p) if p.ask.is_some() => 380.0,
        Some(_) => 236.0,
        None => crate::layout::FIELD_W,
      }
      .min(right - menus_end - crate::layout::STRIP_GAP)
      .max(crate::layout::FIELD_W.min(right - 8.0));
      let field = Rect::from_min_size(pos2(right - wide, mid - Field::HIGH / 2.0), vec2(wide, Field::HIGH));
      self.tools(ui, field.min.x - TOOL_GAP);
      self.palette_field(ui, field);
      self.field = Some(field);
      if s.layout.strip.background && s.palette.is_none() {
        self.background_line(ui, field.min.x - 20.0, mid);
      }
      if s.corners {
        self.corners(ui);
      }
    });
  }

  /// The program's name with its left at `at.x`, on the strip's middle: Rajdhani Bold at the
  /// label's size in the ink, letter-spaced .16 em, on a line of 1.2 (`.win .top .brand`). Its
  /// width as CSS counts it, the spacing after its last letter in it.
  fn brand(&mut self, ui: &Ui, at: Pos2) -> f32 {
    let size = theme::size("--k-t-label");
    let font = egui::FontId::new(size, theme::bold());
    let spacing = 0.16 * size;
    let plain = ui.painter().layout_no_wrap("GHL".to_string(), font.clone(), Ink::ink()).size().x;
    let mut job = egui::text::LayoutJob::default();
    for ch in "GHL".chars() {
      job.append(&ch.to_string(), 0.0, egui::TextFormat { font_id: font.clone(), color: Ink::ink(), extra_letter_spacing: spacing, ..Default::default() });
    }
    set_line(ui.painter(), at.x, Align::Min, (at.y, size * 1.2), job);
    plain + 3.0 * spacing
  }

  // ---- the menus --------------------------------------------------------------------------

  /// The menus from `x` on, each a title that drops its list from the strip's lower edge; over a small window one title, whose list names
  /// them, the one the pointer is on with its rows beside it. Where they end.
  fn menus(&mut self, ui: &mut Ui, mut x: f32) -> f32 {
    let menus = self.scene.menus.clone();
    if self.scene.layout.strip.menu_button {
      return self.menu(ui, x, "Menus", |b, ui| b.menu_of_menus(ui, &menus));
    }
    for (name, rows) in &menus {
      x = self.menu(ui, x, name, |b, ui| {
        let at = ui.max_rect().min;
        b.menu_rows(ui, name, rows, at);
      });
    }
    x
  }

  /// A menu's title (`.k-menu > span`), and while it is open what `add` drops from it. Where it ends.
  fn menu(&mut self, ui: &mut Ui, x: f32, name: &str, add: impl FnOnce(&mut Self, &mut Ui)) -> f32 {
    let id = Id::unique(("menu open", name));
    let open = egui::Popup::is_id_open(&self.ctx, id);
    let (r, resp) = controls::menu_title(ui, pos2(x, STRIP / 2.0 - 14.0), name, open);
    // (a click in it that takes nothing leaves it open: a name among the menus, a command that cannot run)
    let popup = egui::Popup::menu(&resp).id(id).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    popup.at_position(pos2(r.min.x, STRIP)).gap(0.0).frame(egui::Frame::NONE).show(|ui| {
      crate::compose::gpu::apart(ui, true, |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        controls::draw::stand_on(ui, controls::draw::pop());
        add(self, ui);
      })
    });
    // a menu's title is a control: its hint letters show its rows in the palette
    self.lettered(&resp, name, Command::Menu(name.to_string()));
    r.max.x
  }

  /// A menu's rows (`frame.menu`) in a list from `at`: each with its icon and its key, a switch a contact in its tap, one that cannot run now
  /// with why. Where it lies.
  fn menu_rows(&mut self, ui: &mut Ui, name: &str, rows: &[MenuRow], at: Pos2) -> Rect {
    let list: Vec<Row> = rows
      .iter()
      .map(|r| Row {
        words: &r.label,
        pic: Some(Pic::Icon(&r.icon)),
        key: r.key.as_deref(),
        tap: match r.on {
          Some(true) => Tap::Closed,
          Some(false) => Tap::Open,
          None => Tap::Plain,
        },
        off: r.enabled.as_ref().err().map(String::as_str),
        ..Default::default()
      })
      .collect();
    let list = List::new(name, &list).role(egui::Role::MenuItem);
    let r = Rect::from_min_size(at, list.size(ui.painter(), 240.0));
    ui.allocate_rect(r, Sense::hover());
    for (i, resp) in list.show(ui, self.icons, r) {
      self.given(&resp, &rows[i].label, Command::act(&rows[i].action));
      if resp.clicked() {
        ui.close();
      }
    }
    r
  }

  /// The menus as one list, and the rows of the one the pointer was on last beside it.
  fn menu_of_menus(&mut self, ui: &mut Ui, menus: &[(String, Vec<MenuRow>)]) {
    let kept = Id::unique("the menu shown among the menus");
    let mut on: usize = ui.data(|d| d.get_temp(kept)).unwrap_or(0).min(menus.len().saturating_sub(1));
    let names: Vec<Row> = menus.iter().map(|m| Row { words: &m.0, ..Default::default() }).collect();
    let list = List::new("Menus", &names).role(egui::Role::MenuItem).on(Some(on));
    let at = ui.max_rect().min;
    let r = Rect::from_min_size(at, list.size(ui.painter(), 0.0));
    // (as high as the highest of them from the start: in a low window it is moved up once, and not under the pointer)
    let high = menus.iter().map(|m| List::high_of(m.1.len())).fold(r.height(), f32::max);
    ui.allocate_rect(Rect::from_min_size(at, vec2(r.width(), high)), Sense::hover());
    for (i, resp) in list.show(ui, self.icons, r) {
      if resp.hovered() || resp.clicked() {
        on = i;
      }
    }
    ui.data_mut(|d| d.insert_temp(kept, on));
    if let Some((name, rows)) = menus.get(on) {
      self.menu_rows(ui, name, rows, pos2(r.max.x + 3.0, at.y));
    }
  }

  // ---- the tools ----------------------------------------------------------------------------

  /// The tools (`.k-tools`), from the layout's place as far as `end`: each a square of 32 six under the strip's top (`.k-tool`), between two
  /// kinds a hairline of the second chrome at 70 %, 20 high (`.k-sep`). Resting on one shows its tip under the strip.
  fn tools(&mut self, ui: &mut Ui, end: f32) {
    let s = self.scene;
    let x0 = s.layout.strip.tools_x;
    let mid = STRIP / 2.0;
    for (i, t) in s.tools.iter().enumerate() {
      let x = x0 + i as f32 * (TOOL_W + TOOL_GAP) + t.kind as f32 * SEP_W;
      if x + TOOL_W > end {
        break;
      }
      if i > 0 && s.tools[i - 1].kind != t.kind {
        // 7 after the gap that follows the kind's last tool
        let pen = controls::Pen::of(ui);
        pen.v(x - TOOL_GAP - 8.0, mid - 10.0, mid + 10.0, pen.mix(Ink::chrome2(), 0.7));
      }
      let label = if t.action == "run.play" && t.icon == "pause" { "Pause" } else { t.label.as_str() };
      let off = t.enabled.as_ref().err().map(String::as_str);
      let resp = Tool::new(label, &t.icon).on(t.on == Some(true)).stand(Stand::default().off(off)).at(ui, self.icons, pos2(x, mid - TOOL_W / 2.0));
      self.given(&resp, label, Command::act(&t.action));
      // (what it says of itself; one that cannot run, why)
      let said = t.status.as_deref().filter(|_| off.is_none());
      let words = said.map(|w| if t.rate { format!("{w} · ") } else { w.to_string() });
      let live = if t.rate { self.rate_wide() } else { 0.0 };
      let tip = Tip::new(label).key(t.key.as_deref()).body(words.as_deref()).why(off).live(live);
      let shown = self.tells(&resp, &tip, Some(Hangs::At(pos2(x.floor() + 8.0, STRIP))));
      if let Some(shown) = shown.filter(|_| t.rate) {
        let face = self.out.faces[FaceId::VisBody as usize].clone();
        let rect = Rect::from_min_size(pos2(shown.live.min.x, shown.live.center().y - face.height / 2.0), vec2(live, face.height));
        let p = self.ctx.layer_painter(egui::LayerId::new(Order::Tooltip, Id::unique("a control's tip")));
        p.add(egui_wgpu::Callback::new_paint_callback(rect, SlotCallback { slot: Slot::TipRate }));
        self.out.slots.push(SlotPlace {
          slot: Slot::TipRate,
          rect,
          face: FaceId::VisBody,
          color: Ink::ink2(),
          align: Align::Min,
          nums: Some(FaceId::VisBodyNum),
          on: controls::draw::pop(),
          lead: None,
          unit: None,
        });
      }
    }
  }

  /// The room the rate had takes in a speed's tip ([`Slot::TipRate`]): its words with three significant digits and its power of ten, of as many
  /// digits as the rate's now (its digits are all as wide).
  fn rate_wide(&self) -> f32 {
    let e = crate::app::scene::dial_figure(self.scene.rate).1.unwrap_or(1);
    let words = format!("0.00 × 10{} generations a second had", e.unsigned_abs());
    // as the renderer sets them: the numbers in theirs, the words in the body's face
    let (face, num) = (&self.out.faces[FaceId::VisBody as usize], &self.out.faces[FaceId::VisBodyNum as usize]);
    words.chars().map(|c| if c.is_ascii_digit() || c == '.' { num.digits(1) } else { face.glyph(c).map_or(num.digits(1), |g| g.advance) }).sum::<f32>().ceil() + 1.0
  }

  /// Windows' three buttons at the strip's right end, as the head of a panel's own window has them: the last one ends the program.
  fn window_buttons(&mut self, ui: &mut Ui, strip: Rect) {
    let three = WindowButtons { maximized: self.scene.maximized, close: "Quit" };
    let does = [(None, Command::Window(Request::Minimize)), (None, Command::Window(Request::MaximizeToggle)), (self.keys.of("frame.quit"), Command::act("frame.quit"))];
    for ((resp, label), (key, cmd)) in three.show(ui, strip).into_iter().zip(three.names()).zip(does) {
      self.tells(&resp, &Tip::new(label).key(key), Some(Hangs::At(pos2(resp.rect.min.x + 8.0, STRIP))));
      self.given(&resp, label, cmd);
    }
  }

  /// The file's name (`.k-file`: Cascadia Mono at 11.5 points in the second holo blue, on a line of
  /// 1.2), ending at `right` on the strip's middle; one longer than `room` is cut short, the whole of it
  /// in its tip. With edits not saved it has the mark of what is changed before it, and the tip says so. Where it begins.
  fn file_name(&mut self, ui: &mut Ui, right: f32, mid: f32, room: f32) -> f32 {
    let font = egui::FontId::new(11.5, egui::FontFamily::Monospace);
    let unsaved = self.scene.unsaved;
    let before = if unsaved { MARKED } else { 0.0 };
    let job = one_line(ui.painter(), &self.scene.title, &font, Ink::holo2(), room - before);
    let cut = job.text != self.scene.title;
    let mut r = set_line(ui.painter(), right, Align::Max, (mid, font.size * 1.2), job);
    if unsaved {
      r.min.x -= MARKED;
      self.unsaved_mark(ui, pos2(r.min.x + 1.0 + 3.5, mid));
    }
    if cut || unsaved {
      let said = if unsaved { format!("{}, with edits not saved", self.scene.title) } else { self.scene.title.clone() };
      let resp = controls::said(ui, r, &said);
      let tip = Tip::new(&self.scene.title);
      let tip = if unsaved { tip.body(Some("It has edits not saved.")).key(self.keys.of("file.save")) } else { tip };
      self.tells(&resp, &tip, Some(Hangs::At(pos2(r.min.x, STRIP))));
    }
    r.min.x
  }

  /// The mark of a file with edits not saved, before its name (`.k-mod`).
  pub(super) fn unsaved_mark(&self, ui: &Ui, mid: Pos2) {
    controls::changed_mark(&Pen::of(ui), mid, Ink::hot());
  }

  // ---- the palette ------------------------------------------------------------------------

  /// The palette's field (`.k-input.pal`): the command's name and its key; while the palette is open, wider, over what is beside it in the strip,
  /// what is typed: a value's as wide as a path takes.
  fn palette_field(&mut self, ui: &mut Ui, r: Rect) {
    let name = "Find a command";
    let key = (!matches!(&self.scene.palette, Some(p) if p.ask.is_some())).then(|| self.keys.of("keys.palette")).flatten();
    let kept = Edit::new(name);
    let (text, open) = match &self.scene.palette {
      Some(p) => (&p.text, true),
      None => (&kept, false),
    };
    let mono = matches!(&self.scene.palette, Some(p) if p.rows.iter().any(|r| r.mono));
    let mut f = Field::new(if open { "The palette's line" } else { name }, text).icon("search").gap(PALETTE_GAP).stand(Stand::default().focus(open));
    if let Some(k) = key {
      f = f.key(k);
    }
    if mono {
      f = f.mono();
    }
    let t = f.show(ui, self.icons, r);
    if let Some(at) = t.at.filter(|_| open) {
      self.out.intents.push(Command::Caret(at));
    }
    if !open {
      self.given(&t.resp, name, Command::act("keys.palette"));
    }
  }

  /// What the palette offers (`keys.palette`): a list that drops from the strip under its field, at its head what is asked for where it is a
  /// value, the row the keys are on in hand, at its foot how many there are and what the keys do.
  pub(super) fn palette(&mut self) {
    let s = self.scene;
    let Some(p) = &s.palette else { return };
    let r = s.layout.palette;
    // (under the field as the strip drew it)
    let x = self.field.map_or(r.min.x, |f| f.min.x.min(s.layout.size.x - r.width() - 8.0).max(0.0));
    if let Some(c) = &p.comb {
      return self.palette_states(p, c, Rect::from_min_size(pos2(x, STRIP), r.size()));
    }
    let rows = palette_rows(p);
    let some = !rows.is_empty();
    let keys: Vec<(&str, &str)> = [some.then_some(("↑ ↓", "choose")), p.enter.map(|e| ("Enter", e)), Some(("Esc", "close"))].into_iter().flatten().collect();
    let head = match &p.ask {
      Some((what, takes)) => Some((what.as_str(), takes.as_str())),
      None => (!some).then_some(("Nothing found", "no command's name has these letters in their order")),
    };
    let list = List::new("The palette", &rows).size_of(Size::Large).on(some.then_some(p.selected)).head(head).foot(Some((&p.what, &keys)));
    let most = list.fits(r.height());
    let list = list.most(most);
    let at = Rect::from_min_size(pos2(x, STRIP), vec2(r.width(), list.high()));
    let field = self.palette_line(at);
    self.over("palette", at, |b, ui| {
      for (i, resp) in list.show(ui, b.icons, at) {
        let row = &p.rows[i];
        b.given(&resp, &row.label, Command::PaletteRow(i));
        // (one that cannot be taken: why, whole, where the row has cut it)
        if let Err(why) = &row.enabled {
          b.tells(&resp, &Tip::new(&row.label).why(Some(why)), None);
        }
      }
    });
    let turned = self.turned(at);
    if turned != 0 {
      self.out.intents.push(Command::PaletteAlong(turned));
    }
    if self.pressed_beside(&[at, field]) {
      self.out.intents.push(Command::PaletteOff);
    }
  }

  /// Where the palette is typed into, over its list `at`: the strip's field; where the strip is away, as much of it as the list is wide comes
  /// with that.
  fn palette_line(&mut self, at: Rect) -> Rect {
    if let Some(f) = self.field {
      return f;
    }
    let strip = Rect::from_min_size(pos2(at.min.x, 0.0), vec2(at.width(), STRIP));
    self.over("palette: its line", strip, |b, ui| {
      ui.painter().rect_filled(strip, 0.0, controls::draw::pop());
      b.palette_field(ui, Rect::from_center_size(strip.center(), vec2(strip.width() - 2.0 * PALETTE_GAP, Field::HIGH)));
    });
    strip
  }

  /// The rule's states to take one of (`edit.state`), in `room` under the palette's field: a honeycomb of them, each in its colour with the picture
  /// the rule gives it.
  fn palette_states(&mut self, p: &PaletteScene, c: &CombScene, room: Rect) {
    let pictures: Vec<Option<Icon>> = (0..c.colours.len()).map(|k| self.state_picture(c.pictures.as_ref()?, k)).collect();
    let of: Vec<StateCell> = c.colours.iter().zip(&pictures).map(|(&[r, g, b], pic)| StateCell { colour: Color32::from_rgb(r, g, b), picture: *pic, name: None }).collect();
    let of: Vec<StateCell> = of.into_iter().enumerate().map(|(k, s)| StateCell { name: c.name(k), ..s }).collect();
    let name = c.name(c.at).map_or(String::new(), |n| format!(", {n}"));
    let n = if c.unknown { "no state of the rule's".to_string() } else { format!("state {} of {}{name}", c.at, c.colours.len()) };
    let keys = [Some(("← ↑ ↓ →", "choose")), p.enter.map(|e| ("Enter", e)), Some(("Esc", "close"))].into_iter().flatten().collect::<Vec<_>>();
    let head = p.ask.as_ref().map_or(("", ""), |(what, takes)| (what.as_str(), takes.as_str()));
    let list = States { name: "The rule's states", of: &of, used: c.drawn, at: c.at, head, foot: (&n, &keys) };
    let at = Rect::from_min_size(room.min, vec2(room.width(), list.high(room.height())));
    let field = self.palette_line(at);
    self.over("palette", at, |b, ui| {
      for (i, resp) in list.show(ui, b.icons, at) {
        let label = format!("state {i}");
        b.given(&resp, &label, Command::PaletteRow(i));
        b.tells(&resp, &Tip::new(&label).body(c.name(i)), None);
      }
    });
    let turned = self.turned(at);
    if turned != 0 {
      self.out.intents.push(Command::PaletteAlong(turned));
    }
    if self.pressed_beside(&[at, field]) {
      self.out.intents.push(Command::PaletteOff);
    }
  }

  /// The picture the rule gives a state, 15 points a side, each of its pixels as many of the screen's.
  fn state_picture(&mut self, of: &crate::app::scene::Pictures, state: usize) -> Option<Icon> {
    use crate::app::scene::Pictures;
    let px = of.of(state as u8)?;
    let rgba: Vec<u8> = px.iter().flatten().copied().collect();
    self.icons.picture(&self.ctx, &format!("state {state} of {}", of.0.key), Pictures::SIDE as u32, &rgba)
  }

  /// What the engines do in the background (`frame.background`), ending at `right`: a line the
  /// renderer writes at every frame, empty while nothing runs, so that it never has the strip built
  /// again, and the spinner 3 before it.
  fn background_line(&mut self, ui: &Ui, right: f32, mid: f32) {
    let face = self.out.faces[FaceId::VisBodyNum as usize].clone();
    let chars = ((crate::layout::BACKGROUND_W - 12.0) / face.digits(1)).floor() as usize;
    let w = face.digits(chars);
    let rect = Rect::from_min_size(pos2(right - w, mid - face.height / 2.0), vec2(w, face.height));
    self.slot_at(ui, rect, Slot::Background, FaceId::VisBodyNum, Ink::ink2(), Align::Min);
    let spin = Rect::from_center_size(pos2(rect.min.x - 7.5, mid), vec2(9.0, 9.0));
    self.slot_at(ui, spin, Slot::Spin, FaceId::Cap, Ink::hot(), Align::Min);
    self.background_said(ui, rect.union(spin), "background", Some(Hangs::At(pos2(spin.min.x, STRIP))));
  }

  /// What the line of the background's work is, over `r`, and what its words mean in its tip.
  pub(super) fn background_said(&mut self, ui: &Ui, r: Rect, id: &'static str, hangs: Option<Hangs>) {
    let resp = ui.interact(r, Id::unique(id), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "What the engines are doing in the background"));
    self.tells(&resp, &Tip::new("In the background").body(Some(BACKGROUND_ABOUT)), hangs);
  }

  /// The screen's corners (`own.dressing`; `.k-corner`, the second chrome): a right triangle of the cut's size in
  /// the upper right corner under the strip, and one in the lower right corner; the lower left
  /// corner is the console's.
  fn corners(&mut self, ui: &Ui) {
    let size = self.scene.layout.size;
    let c = theme::size("--k-cut");
    let p = ui.painter();
    let top = STRIP + 2.0;
    p.add(egui::Shape::convex_polygon(vec![pos2(size.x - c, top), pos2(size.x, top), pos2(size.x, top + c)], Ink::chrome2(), Stroke::NONE));
    p.add(egui::Shape::convex_polygon(vec![pos2(size.x, size.y - c), pos2(size.x, size.y), pos2(size.x - c, size.y)], Ink::chrome2(), Stroke::NONE));
  }
}

fn palette_rows(p: &PaletteScene) -> Vec<Row<'_>> {
  p.rows
    .iter()
    .map(|r| Row {
      words: &r.label,
      lit: &r.lit,
      note: r.note.as_deref(),
      pic: match r.svg {
        Some((key, svg)) => Some(Pic::Svg(key, svg)),
        None => (!r.icon.is_empty()).then_some(Pic::Icon(&r.icon)),
      },
      tag: r.tag.as_deref(),
      key: r.key.as_deref(),
      off: r.enabled.as_ref().err().map(String::as_str),
      mono: r.mono,
      ..Default::default()
    })
    .collect()
}
