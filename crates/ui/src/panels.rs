//! Everything around the large picture.

use crate::desk::{After, Desk, Sheet, Tab, Tone};
use crate::icons::{self, Icon};
use crate::stage::GROUNDS;
use crate::theme::*;
use crate::widgets::*;
use doodlewright_engine::align::LineUp;
use doodlewright_engine::export::{self, What};
use doodlewright_engine::project::{Split, plain_name};
use egui::{Align, Color32, CursorIcon, Id, Rect, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2, pos2, vec2};
use std::path::Path;

const ALL: Rect = Rect { min: egui::Pos2::ZERO, max: pos2(1.0, 1.0) };

const LINES: [(LineUp, &str, &str); 4] = [
    (LineUp::Feet, "Feet", "The lowest point of every drawing stands on one line. Sideways, the bodies lie over each other. Good for walking and standing."),
    (LineUp::Centre, "Centre", "The middle of every drawing is at one place. Good for things that spin or fly."),
    (LineUp::Match, "Match", "Every drawing lies where it fits best over the one before. Good for jumps and small changes."),
    (LineUp::Paper, "Paper", "Every sheet lies exactly over the one before. Only good if you traced the drawings, edge on edge."),
];

const HEIGHTS: [(u32, &str); 5] = [(0, "Full"), (128, "128"), (256, "256"), (512, "512"), (1024, "1024")];

fn file_name(p: &Path) -> String {
    p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned())
}

impl Desk {
    pub fn header(&mut self, ui: &mut Ui, r: Rect) {
        dock(ui, r, "header", G1, |ui| {
            let y = r.center().y;
            icons::mark(ui.painter(), Rect::from_center_size(pos2(r.left() + 25.0, y), Vec2::splat(20.0)));
            let w = write(ui.painter(), pos2(r.left() + 44.0, y), Align::Min, "Doodlewright", medium(), INK);
            let empty = self.project.photos.is_empty();
            let mut x = r.left() + 44.0 + w + 20.0;
            if !empty {
                let b = Rect::from_min_size(pos2(x, y - 14.0), vec2(190.0, 28.0));
                let mut name = self.project.name.clone();
                let field = TextEdit::singleline(&mut name)
                    .font(text())
                    .char_limit(60)
                    .margin(egui::Margin::symmetric(8, 6))
                    .hint_text("Name of the animation")
                    .background_color(G0);
                let a = ui.put(b, field).on_hover_text("Name of the files and the animation");
                if a.changed() {
                    self.edit("name");
                    self.project.name = name;
                }
                if a.lost_focus() {
                    self.project.name = plain_name(&self.project.name);
                }
                x = b.right() + 10.0;
                let can = self.can();
                for (i, (icon, name)) in [(Icon::Undo, "Undo (Ctrl+Z)"), (Icon::Redo, "Redo (Ctrl+Y)")].into_iter().enumerate() {
                    if icon_button(ui, Rect::from_min_size(pos2(x + 32.0 * i as f32, y - 15.0), Vec2::splat(30.0)), icon, name, false, can[i]) {
                        self.step(i == 0);
                    }
                }
                x += 74.0;
                if self.unsaved() {
                    write(ui.painter(), pos2(x, y), Align::Min, "not saved", small(), LOW);
                }
            }
            let mut right = r.right() - 12.0;
            let mut put = |w: f32| {
                let b = Rect::from_min_size(pos2(right - w, y - 15.0), vec2(w, 30.0));
                right -= w + 8.0;
                b
            };
            if !empty {
                let ready = self.shown.as_ref().is_some_and(|s| !s.lined.sprites.is_empty());
                if button(ui, put(96.0), Some(Icon::Export), "Export", Kind::Main, ready) {
                    self.ask_export();
                }
                if button(ui, put(64.0), None, "Save", Kind::Plain, true) {
                    self.save();
                }
            }
            if button(ui, put(68.0), None, "Open", Kind::Plain, true) {
                self.ask_open();
            }
            if !empty && button(ui, put(60.0), None, "New", Kind::Quiet, true) {
                self.first_save(After::New);
            }
        });
    }

    /// What is there before there is a photo
    pub fn welcome(&mut self, ui: &mut Ui, r: Rect) {
        dock(ui, r, "welcome", G0, |ui| {
            let p = ui.painter().clone();
            let hover = ui.input(|i| !i.raw.hovered_files.is_empty());
            let size = self.start.as_ref().map_or(vec2(640.0, 300.0), |t| t.size_vec2() * 0.5);
            let k = ((r.height() - 330.0) / size.y).min((r.width() - 80.0) / size.x).clamp(0.4, 1.0);
            let size = size * k;
            let top = r.center().y - (size.y + 250.0) * 0.5;
            let c = r.center().x;
            if let Some(t) = &self.start {
                p.image(t.id(), Rect::from_min_size(pos2(c - size.x * 0.5, top), size), ALL, Color32::WHITE);
            }
            let mut y = top + size.y + 40.0;
            write(&p, pos2(c, y), Align::Center, "From paper to game", large(), INK);
            y += 32.0;
            write(&p, pos2(c, y), Align::Center, "Take photos of your drawings with a phone and drop them here.", text(), MID);
            y += 20.0;
            write(&p, pos2(c, y), Align::Center, "One drawing per photo, or many on one page.", text(), MID);
            y += 28.0;
            if button(ui, Rect::from_min_size(pos2(c - 176.0, y), vec2(170.0, 36.0)), Some(Icon::Plus), "Choose photos", Kind::Main, true) {
                self.ask_open();
            }
            if button(ui, Rect::from_min_size(pos2(c + 6.0, y), vec2(170.0, 36.0)), Some(Icon::Play), "Try the example", Kind::Plain, true) {
                self.example();
            }
            y += 66.0;
            let tips = "Best photos: the whole sheet in the picture, on a table that is darker than the paper, in daylight.";
            write(&p, pos2(c, y), Align::Center, tips, small(), LOW);
            if hover {
                p.rect_stroke(r.shrink(12.0), 8.0, Stroke::new(2.0, ACCENT), StrokeKind::Inside);
            }
        });
    }

    pub fn photos(&mut self, ui: &mut Ui, r: Rect) {
        dock(ui, r, "photos", G1, |ui| {
            title(ui, &plural(self.project.photos.len(), "photo"));
            let list = Rect::from_min_max(ui.cursor().min, pos2(r.right(), r.bottom() - 48.0));
            let mut inner = ui.new_child(egui::UiBuilder::new().id_salt("list").max_rect(list));
            ScrollArea::vertical().auto_shrink(false).show(&mut inner, |ui| {
                for i in 0..self.project.photos.len() {
                    if self.photo_row(ui, i) {
                        return;
                    }
                }
            });
            let b = Rect::from_min_max(pos2(r.left() + 12.0, r.bottom() - 40.0), pos2(r.right() - 12.0, r.bottom() - 10.0));
            if button(ui, b, Some(Icon::Plus), "Add photos", Kind::Plain, true) {
                self.ask_open();
            }
        });
    }

    /// True when the photo was removed.
    fn photo_row(&mut self, ui: &mut Ui, i: usize) -> bool {
        let (r, a) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::click());
        let name = file_name(&self.project.photos[i].path);
        let on = self.photo == i;
        a.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("Photo {name}")));
        let p = ui.painter().clone();
        let over = ui.rect_contains_pointer(r);
        if on || over || a.has_focus() {
            p.rect_filled(r.shrink2(vec2(6.0, 1.0)), ROUND, if on { CHOSEN } else { HOVER });
        }
        let pic = Rect::from_min_size(r.min + vec2(12.0, 6.0), vec2(46.0, 46.0));
        p.rect_filled(pic, 3.0, G0);
        let count = self.project.frames.iter().filter(|f| f.photo == i).count();
        let known = self.page(i).is_some();
        let (state, ink) = match self.look(i) {
            None => ("waiting …".to_string(), LOW),
            Some(Err(_)) => ("cannot be read".into(), BAD),
            Some(Ok(l)) => {
                p.image(l.thumb.id(), crate::stage::fit(l.thumb.size_vec2(), pic), ALL, Color32::WHITE);
                match (known, count) {
                    (false, _) => ("cleaning …".into(), LOW),
                    (_, 0) => ("no drawing".into(), WARN),
                    _ if self.project.settings.page && !self.project.photos[i].whole && self.corners(i).is_none() => ("no sheet edge".into(), WARN),
                    (_, n) => (plural(n, "drawing"), if on { ON_CHOSEN } else { LOW }),
                }
            }
        };
        let left = pic.right() + 10.0;
        let room = r.right() - left - if over { 36.0 } else { 12.0 };
        write(&p, pos2(left, r.center().y - 9.0), Align::Min, &fitted(&p, &name, text(), room), text(), if on { ON_CHOSEN } else { INK });
        write(&p, pos2(left, r.center().y + 9.0), Align::Min, &state, small(), ink);
        if a.clicked() {
            self.show_photo(i);
        }
        let bin = Rect::from_center_size(pos2(r.right() - 22.0, r.center().y), Vec2::splat(24.0));
        if over && icon_button(ui, bin, Icon::No, &format!("Remove {name}"), false, true) {
            self.remove_photo(i);
            return true;
        }
        false
    }

    /// The frames in their order
    pub fn film(&mut self, ui: &mut Ui, r: Rect) {
        dock(ui, r, "film", G1, |ui| {
            let n = self.project.frames.len();
            let bar = strip(ui, 34.0);
            write(ui.painter(), pos2(bar.left() + 16.0, bar.center().y), Align::Min, &plural(n, "frame"), medium(), INK);
            if self.worker.busy {
                write(ui.painter(), pos2(bar.left() + 96.0, bar.center().y), Align::Min, "working …", small(), LOW);
            }
            if let Some((hold, hidden)) = self.project.frames.get(self.frame).map(|f| (f.hold, f.hidden)) {
                let at = |i: f32| Rect::from_center_size(pos2(bar.right() - 24.0 - 32.0 * i, bar.center().y + 1.0), Vec2::splat(26.0));
                if icon_button(ui, at(0.0), if hidden { Icon::Hide } else { Icon::Show }, "Leave this frame out, or take it back", false, true) {
                    self.hide();
                }
                if icon_button(ui, at(1.0), Icon::Right, "Move this frame later", false, self.frame + 1 < n) {
                    self.move_frame(self.frame, self.frame + 1);
                }
                if icon_button(ui, at(2.0), Icon::Left, "Move this frame earlier", false, self.frame > 0) {
                    self.move_frame(self.frame, self.frame - 1);
                }
                let x = bar.right() - 116.0;
                let more = Rect::from_center_size(pos2(x - 12.0, bar.center().y + 1.0), Vec2::splat(26.0));
                let less = more.translate(vec2(-62.0, 0.0));
                write(ui.painter(), pos2(x - 43.0, bar.center().y + 1.0), Align::Center, &format!("× {hold}"), text(), INK);
                write(ui.painter(), pos2(less.left() - 6.0, bar.center().y + 1.0), Align::Max, "Hold", small(), LOW);
                let mut to = hold;
                if button(ui, less, None, "−", Kind::Quiet, hold > 1) {
                    to -= 1;
                }
                if button(ui, more, None, "+", Kind::Quiet, hold < 60) {
                    to += 1;
                }
                if to != hold {
                    self.edit("hold");
                    self.project.frames[self.frame].hold = to;
                }
            }
            let area = Rect::from_min_max(pos2(r.left() + 8.0, bar.bottom()), pos2(r.right() - 8.0, r.bottom() - 6.0));
            let mut inner = ui.new_child(egui::UiBuilder::new().id_salt("frames").max_rect(area).layout(egui::Layout::left_to_right(Align::Min)));
            let playing = if self.tab == Tab::Play { self.playing().and_then(|n| self.shown.as_ref()?.lined.frame.get(n).copied()) } else { None };
            ScrollArea::horizontal().auto_shrink(false).show(&mut inner, |ui| {
                let mut goes = None;
                for i in 0..n {
                    self.film_frame(ui, i, playing, area.height() - 8.0, &mut goes);
                }
                if let Some((from, to)) = goes {
                    self.move_frame(from, to);
                }
            });
        });
    }

    fn film_frame(&mut self, ui: &mut Ui, i: usize, playing: Option<usize>, h: f32, goes: &mut Option<(usize, usize)>) {
        let (r, a) = ui.allocate_exact_size(vec2(h + 4.0, h), Sense::click_and_drag());
        let f = &self.project.frames[i];
        let (hidden, hold) = (f.hidden, f.hold);
        let on = self.frame == i;
        a.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("Frame {}", i + 1)));
        let p = ui.painter().clone();
        let b = Rect::from_min_max(r.min + vec2(2.0, 1.0), r.max - vec2(2.0, 1.0));
        // So light that dark pencil lines can be seen on it
        p.rect_filled(b, 3.0, Color32::from_gray(if a.hovered() { 0x78 } else { 0x6a }));
        let picture = self.shown.as_ref().and_then(|s| Some(&s.pictures[s.lined.frame.iter().position(|f| *f == i)?]));
        match picture {
            Some(t) if !hidden => {
                p.image(t.id(), crate::stage::fit(t.size_vec2(), b.shrink2(vec2(6.0, 8.0))), ALL, Color32::WHITE);
            }
            _ if hidden => icons::draw(&p, b.center(), 18.0, 1.6, Icon::Hide, LOW),
            _ => {}
        }
        let edge = if on { Some(ACCENT) } else { (playing == Some(i)).then_some(INK) };
        if let Some(c) = edge {
            p.rect_stroke(b, 3.0, Stroke::new(2.0, c), StrokeKind::Inside);
        }
        write(&p, b.left_top() + vec2(7.0, 11.0), Align::Min, &(i + 1).to_string(), small(), if on { ACCENT } else { INK });
        if hold > 1 {
            write(&p, b.right_top() + vec2(-7.0, 11.0), Align::Max, &format!("× {hold}"), small(), INK);
        }
        if a.clicked() {
            self.show_frame(i);
        }
        if a.dragged()
            && let Some(m) = a.interact_pointer_pos()
        {
            ui.set_cursor_icon(CursorIcon::Grabbing);
            // Frames are all as wide as this one.
            let to = (i as f32 + (m.x - r.center().x) / r.width()).round().clamp(0.0, self.project.frames.len() as f32 - 1.0) as usize;
            let x = if to > i { r.left() + (to + 1 - i) as f32 * r.width() } else { r.left() - (i - to) as f32 * r.width() };
            ui.painter().with_clip_rect(ui.clip_rect()).vline(x, r.y_range(), Stroke::new(2.0, ACCENT));
            ui.data_mut(|d| d.insert_temp(Id::unique("film"), to));
        }
        if a.drag_stopped()
            && let Some(to) = ui.data_mut(|d| d.remove_temp::<usize>(Id::unique("film")))
        {
            *goes = Some((i, to));
        }
    }

    pub fn panel(&mut self, ui: &mut Ui, r: Rect) {
        dock(ui, r, "panel", G1, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                gap(ui, 4.0);
                match self.tab {
                    Tab::Photo => self.photo_panel(ui),
                    Tab::Cut => self.cut_panel(ui),
                    Tab::Line => self.line_panel(ui),
                    Tab::Play => self.play_panel(ui),
                }
                gap(ui, 12.0);
            });
        });
    }

    fn photo_panel(&mut self, ui: &mut Ui) {
        let i = self.photo;
        title(ui, "Sheet on this photo");
        let p = &self.project.photos[i];
        let on = if p.whole { 2 } else { usize::from(p.corners.is_some()) };
        if let Some(k) = choice(ui, "Sheet", &["Find", "By hand", "None"], on).filter(|k| *k != on) {
            // By hand begins with what is known.
            let known =
                self.corners(i).zip(self.seen(i)).map(|(c, s)| c.map(|p| [((p[0] + 0.5) / s.size[0] as f64) as f32, ((p[1] + 0.5) / s.size[1] as f64) as f32]));
            self.edit("sheet");
            let p = &mut self.project.photos[i];
            p.whole = k == 2;
            p.corners = (k == 1).then(|| known.unwrap_or([[0.08, 0.08], [0.92, 0.08], [0.92, 0.92], [0.08, 0.92]]));
        }
        note(
            ui,
            [
                "The four edges of the sheet are looked for. Drag a corner if one is wrong.",
                "Drag the four corners onto the corners of the sheet.",
                "The whole photo is used. Good for scans and cropped pictures.",
            ][on],
        );
        gap(ui, 6.0);
        title(ui, "Turn");
        if let Some(k) = buttons(ui, &[("To the left", true), ("To the right", true)]) {
            self.edit("turn");
            let p = &mut self.project.photos[i];
            let by = [3, 1][k];
            p.turn = (p.turn + by) % 4;
            // Corners, rooms and frames were for the photo as it lay before.
            p.corners = None;
            p.rooms.clear();
            p.by_hand = false;
        }
        line(ui);
        title(ui, "All photos");
        if toggle(ui, "Look for the sheet", self.project.settings.page) {
            self.edit("page");
            self.project.settings.page ^= true;
        }
        if toggle(ui, "Even out light and shadows", self.project.settings.cleaning.light) {
            self.edit("light");
            self.project.settings.cleaning.light ^= true;
        }
        if let Some(s) = self.seen(i) {
            line(ui);
            let [w, h] = s.size;
            pair(ui, "Photo", &format!("{w} × {h}"));
            if let Some(p) = self.page(i) {
                pair(ui, "Page after this step", &format!("{} × {}", p.flat.w, p.flat.h));
            }
        }
    }

    fn cut_panel(&mut self, ui: &mut Ui) {
        title(ui, "Drawings on a photo");
        let all = [Split::Auto, Split::One, Split::Many];
        let on = all.iter().position(|s| *s == self.project.settings.split).unwrap_or(0);
        if let Some(k) = choice(ui, "Drawings on a photo", &["Automatic", "One", "Many"], on).filter(|k| *k != on) {
            self.edit("split");
            self.project.settings.split = all[k];
        }
        if on != 1 {
            self.set(ui, "Parts belong together up to", "join", 0.0, 60.0, 1.0, "‰", |s| &mut s.join);
        }
        let several = self.chosen.len();
        match buttons(ui, &[("Join (J)", self.can_join()), ("Delete (Del)", several > 0)]) {
            Some(0) => self.join(),
            Some(_) => self.delete(),
            None => {}
        }
        if self.project.photos[self.photo].by_hand {
            if buttons(ui, &[("Find the frames again", true)]).is_some() {
                self.edit("again");
                self.project.photos[self.photo].by_hand = false;
            }
            note(ui, "The frames of this photo were changed by hand, so new settings do not move them.");
        } else {
            note(ui, "Click a frame to change it, Shift and click to choose several.");
        }
        line(ui);
        title(ui, "Cleaning");
        self.set(ui, "Faint lines", "faint", 0.0, 100.0, 5.0, "%", |s| &mut s.cleaning.faint);
        self.set(ui, "Remove specks up to", "specks", 0.0, 15.0, 0.5, "‰", |s| &mut s.cleaning.specks);
        self.set(ui, "Stronger colours", "stronger", 0.0, 100.0, 5.0, "%", |s| &mut s.cleaning.stronger);
        line(ui);
        if toggle(ui, "White inside stays white", self.project.settings.cleaning.fill) {
            self.edit("fill");
            self.project.settings.cleaning.fill ^= true;
        }
        if self.project.settings.cleaning.fill {
            self.set(ui, "Close gaps up to", "gap", 0.0, 25.0, 0.5, "‰", |s| &mut s.cleaning.gap);
        }
        note(ui, "‰ means thousandths of the long side of the sheet. On A4, 3 ‰ are about 1 mm.");
        line(ui);
        title(ui, "Show");
        if toggle(ui, "Page before cleaning", self.paper) {
            self.paper ^= true;
        }
        self.ground_choice(ui);
    }

    /// A slider for a setting. Shares between 0 and 1 are shown in per cent.
    fn set(
        &mut self,
        ui: &mut Ui,
        name: &str,
        tag: &str,
        lo: f32,
        hi: f32,
        step: f32,
        unit: &str,
        of: impl Fn(&mut doodlewright_engine::project::Settings) -> &mut f32,
    ) {
        let k = if unit == "%" { 100.0 } else { 1.0 };
        let mut v = *of(&mut self.project.settings) * k;
        let shown = format!("{} {unit}", (v * 10.0).round() / 10.0);
        if slider(ui, name, &shown, &mut v, lo, hi, step) {
            self.edit(tag);
            *of(&mut self.project.settings) = v / k;
        }
    }

    fn ground_choice(&mut self, ui: &mut Ui) {
        if let Some(k) = choice(ui, "Ground", &GROUNDS, self.play.ground) {
            self.play.ground = k;
        }
    }

    fn line_panel(&mut self, ui: &mut Ui) {
        title(ui, "What stays in place");
        let on = LINES.iter().position(|l| l.0 == self.project.settings.line_up).unwrap_or(0);
        if let Some(k) = choice(ui, "What stays in place", &LINES.map(|l| l.1), on).filter(|k| *k != on) {
            self.edit("line up");
            self.project.settings.line_up = LINES[k].0;
        }
        note(ui, LINES[on].2);
        line(ui);
        title(ui, "Onion skin");
        for (k, name) in ["Frame before, in red", "Next frame, in blue"].into_iter().enumerate() {
            if toggle(ui, name, self.onion[k]) {
                self.onion[k] ^= true;
            }
        }
        line(ui);
        title(ui, "Background");
        self.ground_choice(ui);
        line(ui);
        title(ui, "Moved by hand");
        let Some((long, k)) = self.measure(self.frame) else { return };
        let n = self.project.frames[self.frame].nudge;
        // Without a minus in front of a zero
        let v = n.map(|v| (v * long * k).round() + 0.0);
        pair(ui, "This frame", &format!("{} across, {} down", v[0], v[1]));
        let any = self.project.frames.iter().any(|f| f.nudge != [0.0; 2]);
        match buttons(ui, &[("Back", n != [0.0; 2]), ("All back", any)]) {
            Some(0) => {
                self.edit("back");
                self.project.frames[self.frame].nudge = [0.0; 2];
            }
            Some(_) => {
                self.edit("all back");
                self.project.frames.iter_mut().for_each(|f| f.nudge = [0.0; 2]);
            }
            None => {}
        }
    }

    fn play_panel(&mut self, ui: &mut Ui) {
        title(ui, "Animation");
        if toggle(ui, "Again and again", self.project.settings.looped) {
            self.edit("loop");
            self.project.settings.looped ^= true;
        }
        line(ui);
        title(ui, "Background");
        self.ground_choice(ui);
        line(ui);
        self.size_choice(ui);
        let all: u32 = self.holds().iter().sum();
        pair(ui, "Length", &format!("{:.1} seconds", all as f32 / self.project.settings.fps));
        note(ui, "A frame can stay longer: choose it below and raise \"Hold\".");
    }

    fn size_choice(&mut self, ui: &mut Ui) {
        title(ui, "Height of the frames");
        let h = self.project.settings.height;
        let on = HEIGHTS.iter().position(|x| x.0 == h).unwrap_or(HEIGHTS.len());
        if let Some(k) = choice(ui, "Height", &HEIGHTS.map(|x| x.1), on).filter(|k| *k != on) {
            self.edit("height");
            self.project.settings.height = HEIGHTS[k].0;
        }
        let Some(s) = &self.shown else { return };
        let [w, h] = s.lined.size(&self.project);
        pair(ui, "Every frame", &format!("{w} × {h} pixels"));
        if self.project.settings.height > s.lined.strip.h as u32 {
            note(ui, "The drawings are smaller than this in the photos. They are not made larger.");
        }
    }

    /// A message at the bottom of the stage
    pub fn note(&mut self, ui: &mut Ui, all: Rect) {
        let Some(m) = &self.message else { return };
        let folder = m.folder.clone();
        let p = ui.painter().clone();
        let ink = INK;
        let g = p.layout(m.text.clone(), text(), ink, (all.width() - 200.0).min(620.0));
        let more = if folder.is_some() { 122.0 } else { 0.0 };
        let size = g.size() + vec2(84.0 + more, 24.0);
        let low = if self.project.photos.is_empty() { 24.0 } else { 146.0 };
        let r = Rect::from_min_size(pos2(all.center().x - size.x * 0.5, all.bottom() - low - size.y), size);
        p.rect_filled(r, 6.0, POPUP);
        p.rect_stroke(r, 6.0, Stroke::new(1.0, EDGE), StrokeKind::Inside);
        let (icon, c) = if m.tone == Tone::Good { (Icon::Ok, ACCENT) } else { (Icon::Warn, BAD) };
        icons::draw(&p, pos2(r.left() + 22.0, r.center().y), 15.0, 1.8, icon, c);
        p.galley(pos2(r.left() + 40.0, r.center().y - g.size().y * 0.5), g, ink);
        // The message lies over everything else and takes its own clicks.
        let mut gone = false;
        egui::Area::new(Id::unique("message")).order(egui::Order::Foreground).fixed_pos(r.min).show(ui.ctx(), |ui| {
            let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(r));
            if let Some(f) = &folder
                && button(
                    &mut inner,
                    Rect::from_min_size(pos2(r.right() - 156.0, r.center().y - 14.0), vec2(112.0, 28.0)),
                    None,
                    "Open folder",
                    Kind::Plain,
                    true,
                )
            {
                open_folder(f);
            }
            let x = Rect::from_center_size(pos2(r.right() - 22.0, r.center().y), Vec2::splat(26.0));
            gone = icon_button(&mut inner, x, Icon::No, "Close the message", false, true);
        });
        if gone {
            self.message = None;
        }
    }

    /// The question that lies over the window
    pub fn ask(&mut self, ui: &mut Ui, all: Rect) {
        let height = if matches!(self.sheet, Some(Sheet::Export { .. })) { 430.0 } else { 170.0 };
        let r = Rect::from_center_size(all.center(), vec2(460.0, height));
        ui.painter().rect_filled(r, 8.0, G1);
        ui.painter().rect_stroke(r, 8.0, Stroke::new(1.0, EDGE), StrokeKind::Outside);
        let mut inner = ui.new_child(egui::UiBuilder::new().id_salt("sheet").max_rect(r).layout(egui::Layout::top_down(Align::Min)));
        inner.set_clip_rect(r);
        match self.sheet.take() {
            Some(Sheet::Export { folder, what }) => self.export_sheet(&mut inner, r, folder, what),
            Some(Sheet::Unsaved(after)) => self.unsaved_sheet(&mut inner, r, after),
            None => {}
        }
    }

    fn unsaved_sheet(&mut self, ui: &mut Ui, r: Rect, after: After) {
        gap(ui, 14.0);
        title(ui, "Save the changes first?");
        note(ui, "Your corrections would be lost. The photos themselves are never changed.");
        let y = r.bottom() - 48.0;
        let b = |x: f32, w: f32| Rect::from_min_size(pos2(x, y), vec2(w, 32.0));
        if button(ui, b(r.right() - 106.0, 90.0), None, "Save", Kind::Main, true) {
            if self.save() {
                self.go_on(after);
            } else {
                self.sheet = Some(Sheet::Unsaved(after));
            }
        } else if button(ui, b(r.right() - 224.0, 110.0), None, "Do not save", Kind::Plain, true) {
            self.go_on(after);
        } else if !button(ui, b(r.left() + 16.0, 80.0), None, "Cancel", Kind::Quiet, true) {
            self.sheet = Some(Sheet::Unsaved(after));
        }
    }

    fn export_sheet(&mut self, ui: &mut Ui, r: Rect, mut folder: std::path::PathBuf, mut what: What) {
        gap(ui, 10.0);
        title(ui, "Export");
        for (on, name) in
            [(&mut what.frames, "One PNG for every frame"), (&mut what.sheet, "One sprite sheet, with JSON"), (&mut what.godot, "SpriteFrames for Godot 4")]
        {
            if toggle(ui, name, *on) {
                *on = !*on;
            }
        }
        line(ui);
        self.size_choice(ui);
        line(ui);
        title(ui, "Folder");
        let row = strip(ui, 32.0);
        let p = ui.painter().clone();
        let place = Rect::from_min_max(pos2(row.left() + 16.0, row.top() + 1.0), pos2(row.right() - 112.0, row.bottom() - 1.0));
        p.rect_filled(place, ROUND, G0);
        write(&p, pos2(place.left() + 10.0, place.center().y), Align::Min, &shortened(&p, &folder.display().to_string(), place.width() - 20.0), text(), INK);
        let b = Rect::from_min_max(pos2(place.right() + 8.0, place.top()), pos2(row.right() - 16.0, place.bottom()));
        if button(ui, b, None, "Choose", Kind::Plain, true)
            && self.dialogs
            && let Some(f) = rfd::FileDialog::new().set_title("Folder for the finished files").pick_folder()
        {
            folder = f;
        }
        let frames = self.shown.as_ref().map_or(0, |s| s.lined.sprites.len());
        let files = export::plan(&self.project, frames, &folder, what);
        let there = files.iter().filter(|f| f.exists()).count();
        gap(ui, 4.0);
        match (files.len(), there) {
            (0, _) => note(ui, "Choose at least one kind of file."),
            (n, 0) => note(ui, &format!("{} with the name \"{}\"", plural(n, "file"), plain_name(&self.project.name))),
            (n, t) => note_in(
                ui,
                &format!("{}. {} there already and will be replaced.", plural(n, "file"), if t == 1 { "1 is".into() } else { format!("{t} are") }),
                WARN,
            ),
        }
        let y = r.bottom() - 48.0;
        let b = |x: f32, w: f32| Rect::from_min_size(pos2(x, y), vec2(w, 32.0));
        if button(ui, b(r.right() - 126.0, 110.0), Some(Icon::Export), "Export", Kind::Main, !files.is_empty()) {
            self.export(folder, what);
        } else if !button(ui, b(r.left() + 16.0, 80.0), None, "Cancel", Kind::Quiet, true) {
            self.sheet = Some(Sheet::Export { folder, what });
        }
    }
}

/// The end of a long path says more than its start.
fn shortened(p: &egui::Painter, text_of: &str, width: f32) -> String {
    let all: Vec<char> = text_of.chars().collect();
    let fits = |t: &str| galley(p, t, text(), INK).size().x <= width;
    (0..all.len()).map(|i| if i == 0 { text_of.to_string() } else { format!("…{}", all[i..].iter().collect::<String>()) }).find(|t| fits(t)).unwrap_or_default()
}

fn open_folder(folder: &Path) {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(program).arg(folder).spawn();
}
