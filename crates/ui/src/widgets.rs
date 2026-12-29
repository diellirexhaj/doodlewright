//! Buttons, switches and sliders, all drawn the same way.

use crate::icons::{self, Icon};
use crate::theme::*;
use egui::{
    Align, Align2, Color32, FontId, Galley, Layout, Painter, Pos2, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};
use std::sync::Arc;

pub fn galley(p: &Painter, text: &str, font: FontId, color: Color32) -> Arc<Galley> {
    p.layout_no_wrap(text.to_string(), font, color)
}

/// Text with its middle at the height of `at`. Returns its width.
pub fn write(p: &Painter, at: Pos2, align: Align, text: &str, font: FontId, color: Color32) -> f32 {
    let a = match align {
        Align::Min => Align2::LEFT_CENTER,
        Align::Center => Align2::CENTER_CENTER,
        Align::Max => Align2::RIGHT_CENTER,
    };
    p.text(at, a, text, font, color).width()
}

/// The start of a text that has to fit into a width, with "…" where it was cut.
pub fn fitted(p: &Painter, text: &str, font: FontId, width: f32) -> String {
    if galley(p, text, font.clone(), INK).size().x <= width {
        return text.to_string();
    }
    let all: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0, all.len());
    while lo + 1 < hi {
        let m = (lo + hi) / 2;
        let t: String = all[..m].iter().chain(&['…']).collect();
        if galley(p, &t, font.clone(), INK).size().x <= width { lo = m } else { hi = m }
    }
    all[..lo].iter().chain(&['…']).collect()
}

/// A panel at a place of the window.
pub fn dock<R>(ui: &mut Ui, rect: Rect, name: &str, fill: Color32, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.painter().rect_filled(rect, 0.0, fill);
    let mut child = ui.new_child(UiBuilder::new().id_salt(name).max_rect(rect).layout(Layout::top_down(Align::Min)));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    add(&mut child)
}

pub fn strip(ui: &mut Ui, height: f32) -> Rect {
    ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover()).0
}

/// The title of a group in a panel.
pub fn title(ui: &mut Ui, words: &str) {
    let r = strip(ui, 34.0);
    write(ui.painter(), pos2(r.left() + 16.0, r.center().y + 3.0), Align::Min, words, medium(), INK);
}

pub fn line(ui: &mut Ui) {
    let r = strip(ui, 13.0);
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, LINE));
}

pub fn gap(ui: &mut Ui, height: f32) {
    strip(ui, height);
}

/// A few lines of quiet text.
pub fn note(ui: &mut Ui, words: &str) {
    note_in(ui, words, LOW);
}

pub fn note_in(ui: &mut Ui, words: &str, ink: Color32) {
    let g = ui.painter().layout(words.to_string(), small(), ink, ui.available_width() - 32.0);
    let r = strip(ui, g.size().y + 8.0);
    ui.painter().galley(pos2(r.left() + 16.0, r.top() + 2.0), g, ink);
}

/// Name on the left, value on the right.
pub fn pair(ui: &mut Ui, name: &str, words: &str) {
    let r = strip(ui, 22.0);
    let p = ui.painter();
    let w = write(p, pos2(r.right() - 16.0, r.center().y), Align::Max, words, text(), INK);
    let name = fitted(p, name, text(), r.width() - w - 44.0);
    write(p, pos2(r.left() + 16.0, r.center().y), Align::Min, &name, text(), MID);
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Plain,
    /// The one that is meant to be pressed next
    Main,
    /// Without a ground of its own
    Quiet,
}

/// A button, with a sign in front of its words if there is one.
pub fn button(ui: &mut Ui, rect: Rect, icon: Option<Icon>, label: &str, kind: Kind, enabled: bool) -> bool {
    let id = ui.scope_id().with(("button", label, rect.left() as i32, rect.top() as i32));
    let a = ui.interact(rect, id, if enabled { Sense::click() } else { Sense::hover() });
    a.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    let over = enabled && (a.hovered() || a.has_focus());
    let (fill, ink) = match kind {
        _ if !enabled => (if kind == Kind::Quiet { Color32::TRANSPARENT } else { G2 }, Color32::from_gray(0x66)),
        Kind::Main => (if over { Color32::from_rgb(0xff, 0xd9, 0x73) } else { ACCENT }, ON_ACCENT),
        Kind::Plain => (if over { G4 } else { G3 }, INK),
        Kind::Quiet => (if over { G3 } else { Color32::TRANSPARENT }, INK),
    };
    let p = ui.painter();
    p.rect_filled(rect, ROUND, fill);
    if a.has_focus() {
        p.rect_stroke(rect, ROUND, Stroke::new(1.0, ACCENT), StrokeKind::Inside);
    }
    let font = if kind == Kind::Main { medium() } else { text() };
    let w = galley(p, label, font.clone(), ink).size().x;
    let sign = if icon.is_some() { 19.0 } else { 0.0 };
    let x = rect.center().x - (w + sign) * 0.5;
    if let Some(i) = icon {
        icons::draw(p, pos2(x + 6.0, rect.center().y), 13.0, 1.8, i, ink);
    }
    write(p, pos2(x + sign, rect.center().y), Align::Min, label, font, ink);
    a.clicked()
}

/// A button that is only a sign. Its name shows up below the pointer.
pub fn icon_button(ui: &mut Ui, rect: Rect, icon: Icon, name: &str, on: bool, enabled: bool) -> bool {
    let a = ui.interact(rect, ui.scope_id().with(("icon", name)), if enabled { Sense::click() } else { Sense::hover() });
    a.widget_info(|| WidgetInfo::selected(Role::Button, enabled, on, name));
    let p = ui.painter();
    let (fill, ink) = match (enabled, on) {
        (false, _) => (Color32::TRANSPARENT, Color32::from_gray(0x5a)),
        (_, true) => (ACCENT, ON_ACCENT),
        _ => (if a.hovered() || a.has_focus() { G4 } else { Color32::TRANSPARENT }, INK),
    };
    p.rect_filled(rect, ROUND, fill);
    icons::draw(p, rect.center(), 15.0, 1.7, icon, ink);
    a.on_hover_text(name).clicked()
}

/// A sign and its name, one of a few of which one is on.
pub fn tool_button(ui: &mut Ui, rect: Rect, icon: Icon, name: &str, help: &str, on: bool) -> bool {
    let a = ui.interact(rect, ui.scope_id().with(("tool", name)), Sense::click());
    a.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, format!("Tool: {name}")));
    let p = ui.painter();
    let over = a.hovered() || a.has_focus();
    let (fill, ink) = if on { (ACCENT, ON_ACCENT) } else { (if over { G4 } else { G2 }, INK) };
    p.rect_filled(rect, ROUND, fill);
    icons::draw(p, pos2(rect.left() + 18.0, rect.center().y), 14.0, 1.6, icon, ink);
    write(p, pos2(rect.left() + 34.0, rect.center().y), Align::Min, name, text(), ink);
    a.on_hover_text(help).clicked()
}

/// Buttons side by side in a row of a panel. Gives the number of the one that was pressed.
pub fn buttons(ui: &mut Ui, all: &[(&str, bool)]) -> Option<usize> {
    let r = strip(ui, 34.0).shrink2(vec2(16.0, 3.0));
    let w = (r.width() - 8.0 * (all.len() as f32 - 1.0)) / all.len() as f32;
    let mut hit = None;
    for (i, (label, enabled)) in all.iter().enumerate() {
        let b = Rect::from_min_size(pos2(r.left() + i as f32 * (w + 8.0), r.top()), vec2(w, r.height()));
        if button(ui, b, None, label, Kind::Plain, *enabled) {
            hit = Some(i);
        }
    }
    hit
}

/// Switches of which one is on, in a row of a panel. `what` they are about is for screen readers.
pub fn choice(ui: &mut Ui, what: &str, labels: &[&str], on: usize) -> Option<usize> {
    let r = strip(ui, 34.0).shrink2(vec2(16.0, 3.0));
    choice_at(ui, r, what, labels, on)
}

pub fn choice_at(ui: &mut Ui, r: Rect, what: &str, labels: &[&str], on: usize) -> Option<usize> {
    ui.painter().rect_filled(r, ROUND, G0);
    let need: Vec<f32> = labels.iter().map(|l| galley(ui.painter(), l, text(), INK).size().x).collect();
    let more = (r.width() - 4.0 - need.iter().sum::<f32>()) / labels.len() as f32;
    let mut x = r.left() + 2.0;
    let mut hit = None;
    for (i, l) in labels.iter().enumerate() {
        let b = Rect::from_min_size(pos2(x, r.top() + 2.0), vec2(need[i] + more, r.height() - 4.0));
        x += b.width();
        let a = ui.interact(b, ui.scope_id().with(("choice", what, i)), Sense::click());
        a.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on == i, format!("{what}: {l}")));
        let ink = if on == i { INK } else { MID };
        let p = ui.painter();
        if on == i || a.hovered() {
            p.rect_filled(b, ROUND - 1.0, if on == i { G4 } else { G2 });
        }
        if a.has_focus() {
            p.rect_stroke(b, ROUND - 1.0, Stroke::new(1.0, ACCENT), StrokeKind::Inside);
        }
        write(p, b.center(), Align::Center, l, text(), ink);
        if a.clicked() {
            hit = Some(i);
        }
    }
    hit
}

/// Something that is on or off. True when it was pressed.
pub fn toggle(ui: &mut Ui, name: &str, on: bool) -> bool {
    let (r, a) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    a.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, on, name));
    let p = ui.painter();
    write(p, pos2(r.left() + 16.0, r.center().y), Align::Min, name, text(), if a.hovered() { INK } else { MID });
    let s = Rect::from_center_size(pos2(r.right() - 31.0, r.center().y), vec2(30.0, 16.0));
    p.rect_filled(s, 8.0, if on { ACCENT } else { G4 });
    if a.has_focus() {
        p.rect_stroke(s.expand(2.0), 10.0, Stroke::new(1.0, ACCENT), StrokeKind::Inside);
    }
    let x = if on { s.right() - 8.0 } else { s.left() + 8.0 };
    p.circle_filled(pos2(x, s.center().y), 6.0, if on { ON_ACCENT } else { MID });
    a.clicked()
}

/// A name, its value and a slider below. True while it is moved.
pub fn slider(ui: &mut Ui, name: &str, shown: &str, value: &mut f32, lo: f32, hi: f32, step: f32) -> bool {
    let r = strip(ui, 44.0);
    let p = ui.painter();
    write(p, pos2(r.left() + 16.0, r.top() + 13.0), Align::Min, name, text(), MID);
    write(p, pos2(r.right() - 16.0, r.top() + 13.0), Align::Max, shown, text(), INK);
    let bar = Rect::from_min_max(pos2(r.left() + 16.0, r.top() + 23.0), pos2(r.right() - 16.0, r.top() + 41.0));
    slider_at(ui, bar, name, value, lo, hi, step)
}

pub fn slider_at(ui: &mut Ui, bar: Rect, name: &str, value: &mut f32, lo: f32, hi: f32, step: f32) -> bool {
    let a: Response = ui.interact(bar, ui.scope_id().with(("slider", name)), Sense::click_and_drag());
    let old = *value;
    if let Some(p) = a.interact_pointer_pos().filter(|_| a.is_pointer_button_down_on() || a.dragged()) {
        let t = ((p.x - bar.left() - 7.0) / (bar.width() - 14.0)).clamp(0.0, 1.0);
        *value = ((lo + t * (hi - lo)) / step).round() * step;
    }
    if a.has_focus() {
        ui.memory_mut(|m| m.set_focus_lock_filter(a.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
        let (l, r) = ui.input(|i| (i.num_presses(egui::Key::ArrowLeft), i.num_presses(egui::Key::ArrowRight)));
        *value += (r as f32 - l as f32) * step;
    }
    *value = value.clamp(lo, hi);
    a.widget_info(|| WidgetInfo::slider(true, *value as f64, name));
    let p = ui.painter();
    let (y, t) = (bar.center().y, (*value - lo) / (hi - lo));
    let x = bar.left() + 7.0 + t * (bar.width() - 14.0);
    let track = |a: f32, b: f32| Rect::from_min_max(pos2(a, y - 1.5), pos2(b, y + 1.5));
    p.rect_filled(track(bar.left(), bar.right()), 1.5, G4);
    p.rect_filled(track(bar.left(), x), 1.5, ACCENT.gamma_multiply(0.75));
    p.circle_filled(pos2(x, y), if a.hovered() || a.dragged() || a.has_focus() { 7.0 } else { 6.0 }, if a.dragged() || a.has_focus() { ACCENT } else { INK });
    *value != old
}

pub fn plural(n: usize, what: &str) -> String {
    match n {
        0 => format!("no {what}s"),
        1 => format!("1 {what}"),
        n => format!("{n} {what}s"),
    }
}
