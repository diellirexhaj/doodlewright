//! The large picture in the middle: the photo with its corners, the page with its frames, the onion
//! skin and the animation.

use crate::desk::{Desk, Tab, Tool};
use crate::icons::{self, Icon};
use crate::theme::*;
use crate::widgets::*;
use doodlewright_engine::geom::View;
use egui::{Align, Color32, CursorIcon, Painter, PointerButton, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, TextureHandle, Ui, Vec2, pos2, vec2};

/// How closely the stage is looked at
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Eye {
    pub zoom: f32,
    pub shift: Vec2,
}

impl Default for Eye {
    fn default() -> Self {
        Self { zoom: 1.0, shift: Vec2::ZERO }
    }
}

#[derive(Clone, Debug)]
pub enum Drag {
    /// A corner of the sheet
    Corner(usize),
    /// Sides of a frame that move with the mouse: left, top, right, bottom. And the frame as it was.
    Side(usize, [bool; 4], [f32; 4]),
    /// A new frame, from here
    New(Pos2),
    /// A cut from here through a frame
    Cut(Pos2),
    /// A frame that is moved over the one before, and where it was
    Nudge([f32; 2]),
}

const ALL: Rect = Rect { min: Pos2::ZERO, max: pos2(1.0, 1.0) };
/// The frame before and the one after in the onion skin
const BEFORE: Color32 = Color32::from_rgba_premultiplied(105, 38, 28, 105);
const NEXT: Color32 = Color32::from_rgba_premultiplied(28, 62, 100, 100);
/// How close the mouse has to be, in points of the screen
const REACH: f32 = 9.0;

pub const GROUNDS: [&str; 4] = ["Checks", "Light", "Dark", "Green"];

pub fn ground(p: &Painter, r: Rect, which: usize) {
    let fill = [Color32::from_gray(0x7c), Color32::from_gray(0xe9), Color32::from_gray(0x17), Color32::from_rgb(0x5f, 0x8f, 0x5a)][which];
    p.rect_filled(r, 0.0, fill);
    if which > 0 {
        return;
    }
    let (p, step) = (p.with_clip_rect(r.intersect(p.clip_rect())), 12.0);
    let see = p.clip_rect();
    let mut y = r.top();
    let mut row = 0;
    while y < r.bottom() {
        if y + step >= see.top() && y <= see.bottom() {
            let mut x = r.left() + if row % 2 == 0 { 0.0 } else { step };
            while x < r.right() {
                if x + step >= see.left() && x <= see.right() {
                    p.rect_filled(Rect::from_min_size(pos2(x, y), Vec2::splat(step)), 0.0, Color32::from_gray(0x88));
                }
                x += 2.0 * step;
            }
        }
        y += step;
        row += 1;
    }
}

/// The largest place for a picture in a rectangle. Small pictures grow up to four times.
pub fn fit(size: Vec2, into: Rect) -> Rect {
    let k = (into.width() / size.x).min(into.height() / size.y).min(4.0);
    Rect::from_center_size(into.center(), size * k)
}

fn at(r: Rect, p: [f32; 2]) -> Pos2 {
    pos2(r.left() + p[0] * r.width(), r.top() + p[1] * r.height())
}

fn share(r: Rect, p: Pos2) -> [f32; 2] {
    [((p.x - r.left()) / r.width()).clamp(0.0, 1.0), ((p.y - r.top()) / r.height()).clamp(0.0, 1.0)]
}

fn place(r: Rect, b: [f32; 4]) -> Rect {
    Rect::from_min_max(at(r, [b[0], b[1]]), at(r, [b[2], b[3]]))
}

/// Words on the stage that explain why it looks as it does
fn words(p: &Painter, r: Rect, text: &str, ink: Color32) {
    let g = p.layout(text.into(), crate::theme::text(), ink, r.width() - 80.0);
    let b = Rect::from_center_size(pos2(r.center().x, r.bottom() - 28.0), g.size() + vec2(24.0, 14.0));
    p.rect_filled(b, 6.0, Color32::from_rgba_unmultiplied(0x16, 0x16, 0x16, 235));
    p.galley(b.min + vec2(12.0, 7.0), g, ink);
}

impl Desk {
    pub fn stage(&mut self, ui: &mut Ui, rect: Rect) {
        dock(ui, rect, "stage", G0, |ui| {
            let bar = strip(ui, 44.0);
            self.stage_bar(ui, bar);
            let area = Rect::from_min_max(pos2(rect.left(), bar.bottom()), rect.max);
            let mut ui = ui.new_child(egui::UiBuilder::new().id_salt("picture").max_rect(area));
            ui.set_clip_rect(area);
            if self.tab == Tab::Play {
                return self.play_stage(&mut ui, area);
            }
            self.look_closer(&mut ui, area);
            match self.tab {
                Tab::Cut if self.fault(self.photo).is_none() => {
                    let page = Rect::from_min_max(area.min + vec2(96.0, 0.0), area.max);
                    self.cut_stage(&mut ui, page);
                    self.tools(&mut ui, area);
                }
                Tab::Photo | Tab::Cut => self.photo_stage(&mut ui, area),
                _ => self.line_stage(&mut ui, area),
            }
        });
    }

    /// The four steps, and what belongs to the picture below
    fn stage_bar(&mut self, ui: &mut Ui, r: Rect) {
        let labels = crate::desk::TABS.map(|t| t.1);
        let on = crate::desk::TABS.iter().position(|t| t.0 == self.tab).unwrap_or(0);
        let tabs = Rect::from_center_size(r.center(), vec2(312.0, 30.0));
        if let Some(i) = choice_at(ui, tabs, "Step", &labels, on) {
            self.show_tab(crate::desk::TABS[i].0);
        }
        if self.eye != Eye::default() {
            let b = Rect::from_min_size(pos2(r.right() - 74.0, r.top() + 8.0), vec2(64.0, 28.0));
            if button(ui, b, None, "Fit", Kind::Plain, true) {
                self.eye = Eye::default();
            }
        }
    }

    /// What the mouse does on the page
    fn tools(&mut self, ui: &mut Ui, r: Rect) {
        let tools = [
            (Tool::Pick, Icon::Pick, "Pick", "Choose frames, and drag their sides (V)"),
            (Tool::Draw, Icon::Draw, "New", "Draw a new frame (D)"),
            (Tool::Split, Icon::Split, "Split", "Cut a frame in two: drag along the cut (S)"),
            (Tool::White, Icon::White, "White", "Click a closed outline to make its inside white or see-through (W)"),
        ];
        for (i, (t, icon, name, help)) in tools.into_iter().enumerate() {
            let b = Rect::from_min_size(r.min + vec2(12.0, 16.0 + 36.0 * i as f32), vec2(84.0, 32.0));
            if tool_button(ui, b, icon, name, help, self.tool == t) {
                self.tool = t;
            }
        }
    }

    /// The wheel looks closer, the right or the middle button moves the picture.
    fn look_closer(&mut self, ui: &mut Ui, area: Rect) {
        let a = ui.interact(area, ui.scope_id().with("look"), Sense::hover());
        if !a.contains_pointer() {
            return;
        }
        let (wheel, moved, held, p) = ui.input(|i| {
            let held = i.pointer.button_down(PointerButton::Secondary) || i.pointer.button_down(PointerButton::Middle);
            (i.smooth_scroll_delta().y + 200.0 * (i.zoom_delta() - 1.0), i.pointer.delta(), held, i.pointer.hover_pos())
        });
        if held {
            self.eye.shift += moved;
            ui.set_cursor_icon(CursorIcon::Grabbing);
        }
        if wheel != 0.0
            && let Some(p) = p
        {
            let old = self.eye.zoom;
            self.eye.zoom = (old * (wheel * 0.004).exp()).clamp(1.0, 24.0);
            let from = p - area.center();
            self.eye.shift = from - (from - self.eye.shift) * (self.eye.zoom / old);
        }
        if self.eye.zoom <= 1.0 {
            self.eye.shift = Vec2::ZERO;
        }
    }

    fn seat(&self, size: Vec2, area: Rect) -> Rect {
        let r = fit(size, area.shrink2(vec2(28.0, 16.0)));
        let middle = area.center() + self.eye.shift + (r.center() - area.center()) * self.eye.zoom;
        Rect::from_center_size(middle, r.size() * self.eye.zoom)
    }

    fn wait(&self, ui: &Ui, area: Rect, text: &str) {
        write(ui.painter(), area.center(), Align::Center, text, crate::theme::text(), LOW);
    }

    // ---- photo

    fn photo_stage(&mut self, ui: &mut Ui, area: Rect) {
        let i = self.photo;
        let picture = match self.look(i) {
            None => return self.wait(ui, area, "Reading the photo …"),
            Some(Err(e)) => {
                let p = ui.painter();
                icons::draw(p, area.center() - vec2(0.0, 34.0), 26.0, 1.6, Icon::Warn, BAD);
                write(p, area.center(), Align::Center, "This photo cannot be used", medium(), INK);
                let g = p.layout(e.clone(), text(), MID, (area.width() - 80.0).min(520.0));
                p.galley(pos2(area.center().x - g.size().x * 0.5, area.center().y + 16.0), g, MID);
                return;
            }
            Some(Ok(l)) => l.picture.clone(),
        };
        let r = self.seat(picture.size_vec2(), area);
        ui.painter().image(picture.id(), r, ALL, Color32::WHITE);
        let Some(size) = self.seen(i).map(|s| s.size) else { return };
        let Some(c) = self.corners(i) else {
            let why = if !self.project.settings.page || self.project.photos[i].whole {
                "The whole photo is used."
            } else {
                "No edge of a sheet found, so the whole photo is used. Is there a sheet? Then set its corners on the right."
            };
            return words(ui.painter(), area, why, INK);
        };
        let q = c.map(|p| at(r, [((p[0] + 0.5) / size[0] as f64) as f32, ((p[1] + 0.5) / size[1] as f64) as f32]));
        shade(ui.painter(), r, &q);
        let p = ui.painter();
        p.add(Shape::closed_line(q.to_vec(), Stroke::new(1.5, ACCENT)));
        let names = ["Top left corner", "Top right corner", "Bottom right corner", "Bottom left corner"];
        let mut held = None;
        for k in 0..4 {
            let b = Rect::from_center_size(q[k], Vec2::splat(26.0));
            let a = ui.interact(b, ui.scope_id().with(("corner", k)), Sense::drag());
            a.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, names[k]));
            if a.drag_started() {
                self.drag = Some(Drag::Corner(k));
            }
            let on = a.hovered() || a.dragged();
            if on {
                ui.set_cursor_icon(CursorIcon::Crosshair);
            }
            ui.painter().circle(q[k], if on { 8.0 } else { 6.5 }, Color32::from_black_alpha(90), Stroke::new(2.0, ACCENT));
            if a.dragged()
                && let Some(m) = a.interact_pointer_pos()
            {
                let mut new = q.map(|p| share(r, p));
                new[k] = share(r, m);
                self.edit(&format!("corner {k}"));
                self.project.photos[i].corners = Some(new);
                self.project.photos[i].whole = false;
                held = Some(at(r, new[k]));
            }
            if a.drag_stopped() {
                self.drag = None;
            }
        }
        if let Some(m) = held {
            glass(ui.painter(), &picture, r, m, area);
        }
    }

    // ---- cut out

    fn cut_stage(&mut self, ui: &mut Ui, area: Rect) {
        let Some(t) = self.stage_picture() else { return self.wait(ui, area, "Cleaning the page …") };
        let r = self.seat(t.size_vec2(), area);
        let p = ui.painter().clone();
        ground(&p, r, self.play.ground);
        p.image(t.id(), r, ALL, Color32::WHITE);
        let mine: Vec<(usize, Rect)> =
            self.project.frames.iter().enumerate().filter(|(_, f)| f.photo == self.photo).map(|(i, f)| (i, place(r, f.rect))).collect();
        let a = ui.interact(r, ui.scope_id().with("page"), Sense::click_and_drag());
        a.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Page"));
        let mouse = ui.input(|i| i.pointer.latest_pos()).filter(|_| a.hovered() || a.dragged() || a.drag_stopped());
        // The smallest frame under the mouse is the one that is meant.
        let under = |m: Pos2| {
            let hit = mine.iter().filter(|(_, b)| b.expand(3.0).contains(m));
            hit.min_by(|x, y| x.1.area().total_cmp(&y.1.area())).copied()
        };
        let over = mouse.and_then(under);
        let light = self.play.ground == 1 || self.paper;
        for (i, b) in &mine {
            let on = self.chosen.contains(i);
            let near = over.is_some_and(|o| o.0 == *i) && matches!(self.tool, Tool::Pick | Tool::Split);
            let quiet = if light { Color32::from_gray(0x70) } else { Color32::from_gray(0xe0) };
            let line = if on { Stroke::new(2.0, ACCENT) } else { Stroke::new(1.0, if near { ACCENT } else { quiet }) };
            p.rect_stroke(*b, 0.0, line, StrokeKind::Outside);
            let (fill, ink) = if on { (ACCENT, ON_ACCENT) } else { (Color32::from_gray(0x2a), INK) };
            let name = (i + 1).to_string();
            let w = galley(&p, &name, small(), ink).size().x + 10.0;
            let tag = Rect::from_min_size(b.left_top() - vec2(1.0, 17.0), vec2(w, 17.0));
            p.rect_filled(tag, 2.0, fill);
            write(&p, tag.center(), Align::Center, &name, small(), ink);
        }
        if let (Tool::Pick, true, Some((_, b))) = (self.tool, self.chosen.len() == 1, mine.iter().find(|m| self.chosen.contains(&m.0))) {
            for c in [b.left_top(), b.right_top(), b.right_bottom(), b.left_bottom()] {
                p.rect(Rect::from_center_size(c, Vec2::splat(7.0)), 1.0, ACCENT, Stroke::new(1.0, ON_ACCENT), StrokeKind::Outside);
            }
        }
        if mine.is_empty() && self.page(self.photo).is_some() && self.tool == Tool::Pick {
            words(&p, area, "No drawing found here. Is it very light? Then try \"Faint lines\" on the right, or draw a frame by hand.", INK);
        }
        match self.tool {
            Tool::Pick => self.pick(ui, &a, r, mouse, over, &mine),
            Tool::Draw => {
                ui.set_cursor_icon(CursorIcon::Crosshair);
                self.new_frame(ui, &a, r, &p);
            }
            Tool::Split => self.cut(ui, &a, r, over, &mine, mouse, &p),
            Tool::White => self.white(ui, &a, r, mouse, &p),
        }
    }

    fn pick(&mut self, ui: &Ui, a: &egui::Response, r: Rect, mouse: Option<Pos2>, over: Option<(usize, Rect)>, mine: &[(usize, Rect)]) {
        let alone = (self.chosen.len() == 1).then(|| mine.iter().find(|m| self.chosen.contains(&m.0)).copied()).flatten();
        let sides = |m: Pos2, b: Rect| {
            let near = |v: f32, to: f32| (v - to).abs() <= REACH;
            let within = b.expand(REACH).contains(m);
            let s = [near(m.x, b.left()), near(m.y, b.top()), near(m.x, b.right()), near(m.y, b.bottom())].map(|v| v && within);
            // On a tiny frame only one side at a time
            [
                s[0] && !(s[2] && m.x > b.center().x),
                s[1] && !(s[3] && m.y > b.center().y),
                s[2] && !(s[0] && m.x <= b.center().x),
                s[3] && !(s[1] && m.y <= b.center().y),
            ]
        };
        let held = match &self.drag {
            Some(Drag::Side(_, s, _)) => Some(*s),
            _ => mouse.zip(alone).map(|(m, b)| sides(m, b.1)),
        };
        if let Some(s) = held {
            let (x, y) = (s[0] || s[2], s[1] || s[3]);
            ui.set_cursor_icon(match (x, y) {
                (true, true) if (s[0] && s[1]) || (s[2] && s[3]) => CursorIcon::ResizeNwSe,
                (true, true) => CursorIcon::ResizeNeSw,
                (true, false) => CursorIcon::ResizeHorizontal,
                (false, true) => CursorIcon::ResizeVertical,
                _ => CursorIcon::Default,
            });
        }
        if a.drag_started_by(PointerButton::Primary)
            && let (Some(m), Some((i, b))) = (ui.input(|i| i.pointer.press_origin()), alone)
        {
            let s = sides(m, b);
            if s.contains(&true) {
                self.drag = Some(Drag::Side(i, s, self.project.frames[i].rect));
            }
        }
        if let (Some(Drag::Side(i, s, old)), true) = (self.drag.clone(), a.dragged())
            && let Some(m) = a.interact_pointer_pos()
        {
            let (m, mut new) = (share(r, m), old);
            for k in 0..4 {
                if s[k] {
                    new[k] = m[k % 2];
                }
            }
            let least = 0.004;
            for k in 0..2 {
                if new[k + 2] - new[k] < least {
                    if s[k] { new[k] = new[k + 2] - least } else { new[k + 2] = new[k] + least }
                }
            }
            if new != self.project.frames[i].rect {
                self.edit("side");
                let f = &mut self.project.frames[i];
                (f.rect, f.parts) = (new, None);
                self.project.photos[self.photo].by_hand = true;
            }
        }
        if a.drag_stopped() {
            self.drag = None;
        }
        if a.clicked() {
            let more = ui.input(|i| i.modifiers.shift || i.modifiers.command);
            match over {
                Some((i, _)) if more => {
                    if !self.chosen.remove(&i) {
                        self.chosen.insert(i);
                    }
                    self.frame = i;
                }
                Some((i, _)) => self.show_frame(i),
                None => self.chosen.clear(),
            }
        }
    }

    fn new_frame(&mut self, ui: &Ui, a: &egui::Response, r: Rect, p: &Painter) {
        if a.drag_started_by(PointerButton::Primary) {
            self.drag = ui.input(|i| i.pointer.press_origin()).map(Drag::New);
        }
        let Some(Drag::New(from)) = self.drag else { return };
        let Some(to) = ui.input(|i| i.pointer.latest_pos()) else { return };
        let b = Rect::from_two_pos(from, to).intersect(r);
        p.rect(b, 0.0, ACCENT.gamma_multiply(0.12), Stroke::new(2.0, ACCENT), StrokeKind::Inside);
        if a.drag_stopped() {
            self.drag = None;
            if b.width() > 5.0 && b.height() > 5.0 {
                let (lo, hi) = (share(r, b.min), share(r, b.max));
                self.draw([lo[0], lo[1], hi[0], hi[1]]);
            }
        }
    }

    fn cut(&mut self, ui: &Ui, a: &egui::Response, r: Rect, over: Option<(usize, Rect)>, mine: &[(usize, Rect)], mouse: Option<Pos2>, p: &Painter) {
        ui.set_cursor_icon(CursorIcon::Crosshair);
        if a.drag_started_by(PointerButton::Primary) {
            self.drag = ui.input(|i| i.pointer.press_origin()).map(Drag::Cut);
        }
        let Some(m) = mouse else { return };
        let (i, across, m) = if let Some(Drag::Cut(from)) = self.drag {
            let (across, m, way) = ((m.y - from.y).abs() >= (m.x - from.x).abs(), from.lerp(m, 0.5), Rect::from_two_pos(from, m));
            // The frame that most of the way goes through
            let through = |b: Rect| {
                let x = way.expand(1.0).intersect(b);
                if x.is_positive() { x.width().max(x.height()) } else { 0.0 }
            };
            let all = mine.iter().map(|(i, b)| (*i, through(*b))).filter(|x| x.1 > 8.0);
            match all.max_by(|x, y| x.1.total_cmp(&y.1)) {
                Some((i, _)) => (i, across, m),
                None => {
                    if a.drag_stopped() {
                        self.drag = None;
                    }
                    return;
                }
            }
        } else {
            let Some((i, b)) = over else { return };
            (i, b.width() >= b.height(), m)
        };
        let b = place(r, self.project.frames[i].rect);
        let line = if across { [pos2(m.x, b.top()), pos2(m.x, b.bottom())] } else { [pos2(b.left(), m.y), pos2(b.right(), m.y)] };
        p.extend(Shape::dashed_line(&line, Stroke::new(2.0, ACCENT), 6.0, 4.0));
        if a.clicked() || (a.drag_stopped() && self.drag.is_some()) {
            self.drag = None;
            if b.shrink(3.0).contains(if across { pos2(m.x, b.center().y) } else { pos2(b.center().x, m.y) }) {
                self.split(i, across, share(r, m)[usize::from(!across)]);
            }
        }
    }

    fn white(&mut self, ui: &Ui, a: &egui::Response, r: Rect, mouse: Option<Pos2>, p: &Painter) {
        let Some(page) = self.page(self.photo) else { return };
        let (w, h) = (page.flat.w as f32, page.flat.h as f32);
        let rooms: Vec<Rect> =
            page.clean.rooms.iter().map(|q| place(r, [q.x0 as f32 / w, q.y0 as f32 / h, (q.x1 + 1) as f32 / w, (q.y1 + 1) as f32 / h])).collect();
        let hit = mouse.and_then(|m| rooms.iter().filter(|b| b.contains(m)).min_by(|x, y| x.area().total_cmp(&y.area())));
        if let Some(b) = hit {
            ui.set_cursor_icon(CursorIcon::PointingHand);
            p.rect_stroke(b.expand(3.0), 3.0, Stroke::new(1.5, ACCENT), StrokeKind::Outside);
        } else if rooms.is_empty() {
            words(p, p.clip_rect(), "There is no closed outline on this page. A larger \"Close gaps\" on the right may help.", INK);
        }
        if a.clicked()
            && let (Some(m), Some(_)) = (a.interact_pointer_pos(), hit)
        {
            self.edit("room");
            self.project.photos[self.photo].rooms.push(share(r, m));
        }
    }

    // ---- line up

    fn line_stage(&mut self, ui: &mut Ui, all: Rect) {
        // Below is a line of words.
        let area = Rect::from_min_max(all.min, pos2(all.right(), all.bottom() - 34.0));
        let Some(s) = &self.shown else { return self.wait(ui, area, "Lining up …") };
        if s.pictures.is_empty() {
            return self.wait(ui, area, "There are no frames yet. Look at \"Cut out\".");
        }
        let n = s.pictures.len();
        let now = s.lined.frame.iter().position(|f| *f == self.frame);
        let Some(now) = now else { return self.wait(ui, area, "This frame is hidden.") };
        let (strip, pictures) = (s.lined.strip.clone(), s.pictures.clone());
        let (nudges, order) = (s.nudges.clone(), s.lined.frame.clone());
        let r = self.seat(vec2(strip.w as f32, strip.h as f32), area);
        let k = r.width() / strip.w as f32;
        let long = self.page(self.project.frames[self.frame].photo).map_or(1.0, |p| p.flat.long() as f32);
        // Where a frame is now, before it was drawn again at its new place
        let moved = |i: usize| {
            let (new, old) = (self.project.frames.get(order[i]).map_or([0.0; 2], |f| f.nudge), nudges[i]);
            vec2(new[0] - old[0], new[1] - old[1]) * long * k
        };
        let p = ui.painter().clone();
        ground(&p, r, self.play.ground);
        let looped = self.project.settings.looped;
        let near = |by: i64| {
            let j = now as i64 + by;
            if looped && n > 1 { Some(j.rem_euclid(n as i64) as usize) } else { usize::try_from(j).ok().filter(|j| *j < n) }
        };
        for (on, by, tint) in [(self.onion[1], 1, NEXT), (self.onion[0], -1, BEFORE)] {
            if let Some(j) = near(by).filter(|j| on && *j != now) {
                p.image(pictures[j].id(), r.translate(moved(j)), ALL, tint);
            }
        }
        p.image(pictures[now].id(), r.translate(moved(now)), ALL, Color32::from_white_alpha(if self.onion.contains(&true) { 190 } else { 255 }));
        let pivot = pos2(r.left() + strip.pivot[0] as f32 * k, r.top() + strip.pivot[1] as f32 * k);
        use doodlewright_engine::align::LineUp;
        let help = Stroke::new(1.0, ACCENT.gamma_multiply(0.8));
        match self.project.settings.line_up {
            LineUp::Feet => {
                p.extend(Shape::dashed_line(&[pos2(area.left(), pivot.y + k), pos2(area.right(), pivot.y + k)], help, 5.0, 5.0));
            }
            LineUp::Centre | LineUp::Match => {
                p.line_segment([pivot - vec2(9.0, 0.0), pivot + vec2(9.0, 0.0)], help);
                p.line_segment([pivot - vec2(0.0, 9.0), pivot + vec2(0.0, 9.0)], help);
            }
            LineUp::Paper => {}
        }
        let a = ui.interact(area, ui.scope_id().with("nudge"), Sense::drag());
        a.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Onion skin"));
        if a.hovered() || a.dragged() {
            ui.set_cursor_icon(CursorIcon::Move);
        }
        if a.drag_started_by(PointerButton::Primary) {
            self.drag = Some(Drag::Nudge(self.project.frames[self.frame].nudge));
        }
        if let Some(Drag::Nudge(old)) = self.drag {
            let way = a.total_drag_delta().unwrap_or_default() / (long * k);
            let new = [old[0] + way.x, old[1] + way.y];
            if a.dragged() && new != self.project.frames[self.frame].nudge {
                self.edit("drag");
                self.project.frames[self.frame].nudge = new;
            }
            if a.drag_stopped() {
                self.drag = None;
            }
        }
        let name = format!("Frame {} of {n}", now + 1);
        write(&p, pos2(area.left() + 16.0, all.bottom() - 18.0), Align::Min, &name, text(), MID);
        write(&p, pos2(area.right() - 16.0, all.bottom() - 18.0), Align::Max, "Drag or use the arrow keys, with Shift ten times as far", small(), LOW);
    }

    // ---- play

    fn play_stage(&mut self, ui: &mut Ui, area: Rect) {
        let Some(now) = self.playing() else {
            let t = if self.shown.is_some() { "There are no frames yet. Look at \"Cut out\"." } else { "Lining up …" };
            return self.wait(ui, area, t);
        };
        let Some(s) = &self.shown else { return };
        let bar = Rect::from_min_max(pos2(area.left(), area.bottom() - 52.0), area.max);
        let both = Rect::from_min_max(area.min + vec2(20.0, 26.0), pos2(area.right() - 20.0, bar.top() - 8.0));
        let half = (both.width() - 20.0) * 0.5;
        let left = Rect::from_min_size(both.min, vec2(half, both.height()));
        let right = left.translate(vec2(half + 20.0, 0.0));
        let p = ui.painter().clone();
        for (r, name) in [(left, "Before"), (right, "After")] {
            write(&p, pos2(r.left(), r.top() - 12.0), Align::Min, name, small(), MID);
        }
        let id = s.lined.frame[now];
        let photo = self.project.frames.get(id).map_or(0, |f| f.photo);
        p.rect_filled(left, 4.0, G1);
        if let Some(Ok(l)) = self.look(photo) {
            let r = fit(l.picture.size_vec2(), left.shrink(1.0));
            p.image(l.picture.id(), r, ALL, Color32::WHITE);
            if self.project.frames.iter().filter(|f| f.photo == photo && !f.hidden).count() > 1 {
                self.mark_on_photo(&p, r, id, l.seen.size);
            }
        }
        ground(&p, right, self.play.ground);
        let t = &s.pictures[now];
        p.image(t.id(), fit(t.size_vec2(), right.shrink(12.0)), ALL, Color32::WHITE);

        let n = s.pictures.len();
        let y = bar.center().y;
        let b = |x: f32| Rect::from_center_size(pos2(x, y), Vec2::splat(32.0));
        let x = bar.left() + 38.0;
        if icon_button(ui, b(x), Icon::Left, "Frame before", false, n > 1) {
            self.play_step(-1);
        }
        let (icon, name) = if self.play.on { (Icon::Pause, "Pause (Space)") } else { (Icon::Play, "Play (Space)") };
        if icon_button(ui, b(x + 36.0), icon, name, true, n > 0) {
            self.toggle_play();
        }
        if icon_button(ui, b(x + 72.0), Icon::Right, "Next frame", false, n > 1) {
            self.play_step(1);
        }
        write(&p, pos2(x + 104.0, y), Align::Min, &format!("{} / {n}", now + 1), text(), MID);
        let mut fps = self.project.settings.fps;
        let r = Rect::from_min_max(pos2(bar.right() - 280.0, y - 9.0), pos2(bar.right() - 132.0, y + 9.0));
        if slider_at(ui, r, "Speed", &mut fps, 1.0, 30.0, 1.0) {
            self.edit("fps");
            self.project.settings.fps = fps;
        }
        write(&p, pos2(bar.right() - 20.0, y), Align::Max, &format!("{fps} per second"), text(), INK);
    }

    /// Shows on the photo which drawing is meant.
    fn mark_on_photo(&self, p: &Painter, r: Rect, frame: usize, size: [usize; 2]) {
        let Some(f) = self.project.frames.get(frame) else { return };
        let b = f.rect.map(|v| v as f64);
        let mut q = [[b[0], b[1]], [b[2], b[1]], [b[2], b[3]], [b[0], b[3]]];
        if let Some(c) = self.corners(f.photo) {
            let Some(v) = View::between(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], &c) else { return };
            q = q.map(|p| v.at(p)).map(|p| [p[0] / size[0] as f64, p[1] / size[1] as f64]);
        }
        p.add(Shape::closed_line(q.iter().map(|p| at(r, [p[0] as f32, p[1] as f32])).collect(), Stroke::new(2.0, Color32::from_rgb(0xe0, 0x8a, 0x00))));
    }
}

/// Everything beside the sheet gets darker.
fn shade(p: &Painter, r: Rect, q: &[Pos2; 4]) {
    let dark = Color32::from_black_alpha(120);
    let c = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    let mut m = egui::Mesh::default();
    for v in c.iter().chain(q) {
        m.colored_vertex(*v, dark);
    }
    for k in 0..4u32 {
        let j = (k + 1) % 4;
        m.add_triangle(k, j, 4 + k);
        m.add_triangle(j, 4 + j, 4 + k);
    }
    p.add(m);
}

/// A magnifying glass next to the corner that is dragged
fn glass(p: &Painter, t: &TextureHandle, r: Rect, m: Pos2, area: Rect) {
    let (side, k) = (150.0, 5.0);
    let x = if m.x < area.center().x { m.x + 100.0 } else { m.x - 100.0 };
    let y = m.y.clamp(area.top() + side * 0.5 + 6.0, area.bottom() - side * 0.5 - 6.0);
    let g = Rect::from_center_size(pos2(x, y), Vec2::splat(side));
    p.rect_filled(g, 0.0, Color32::BLACK);
    let q = p.with_clip_rect(g);
    q.image(t.id(), Rect::from_min_size(g.center() - (m - r.min) * k, r.size() * k), ALL, Color32::WHITE);
    q.hline(g.x_range(), g.center().y, Stroke::new(1.0, ACCENT));
    q.vline(g.center().x, g.y_range(), Stroke::new(1.0, ACCENT));
    p.rect_stroke(g, 0.0, Stroke::new(1.5, ACCENT), StrokeKind::Outside);
}
