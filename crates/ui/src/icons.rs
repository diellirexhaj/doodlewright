//! Small signs, drawn with lines on a square of 16.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Ok,
    No,
    Warn,
    Plus,
    Undo,
    Redo,
    Left,
    Right,
    Hide,
    Show,
    Bin,
    Export,
    Play,
    Pause,
    Pick,
    Draw,
    Split,
    White,
}

/// Lines: M and L with points, C with three points for a curve, O with middle and radius for a
/// circle, Z closes.
const fn path(i: Icon) -> &'static str {
    match i {
        Icon::Ok => "M3 8.5 L6.2 11.5 L13 4.5",
        Icon::No => "M4 4 L12 12 M12 4 L4 12",
        Icon::Warn => "M8 2.6 L14 13 L2 13 Z M8 6.6 L8 9.6 M8 11.2 L8 11.5",
        Icon::Plus => "M8 3 L8 13 M3 8 L13 8",
        Icon::Undo => "M6 3 L2.5 6.5 L6 10 M2.5 6.5 L10 6.5 C15 6.5 15 13 10 13 L7 13",
        Icon::Redo => "M10 3 L13.5 6.5 L10 10 M13.5 6.5 L6 6.5 C1 6.5 1 13 6 13 L9 13",
        Icon::Left => "M10 3 L5 8 L10 13",
        Icon::Right => "M6 3 L11 8 L6 13",
        Icon::Hide => "M2 8 C5 3 11 3 14 8 C11 13 5 13 2 8 M3 13 L13 3",
        Icon::Show => "M2 8 C5 3 11 3 14 8 C11 13 5 13 2 8 O8 8 1.8",
        Icon::Bin => "M3 4.5 L13 4.5 M6 4.5 L6 2.5 L10 2.5 L10 4.5 M4.5 4.5 L5.2 13.5 L10.8 13.5 L11.5 4.5",
        Icon::Export => "M8 2 L8 10 M5 7 L8 10 L11 7 M2 13.5 L14 13.5",
        Icon::Play => "M4.5 3 L12.5 8 L4.5 13 Z",
        Icon::Pause => "M5 3 L5 13 M11 3 L11 13",
        Icon::Pick => "M4 2 L4 12 L6.7 9.6 L8.5 13.6 L10.3 12.8 L8.5 8.9 L12 8.6 Z",
        Icon::Draw => "M2.5 3.5 L13.5 3.5 L13.5 12.5 L2.5 12.5 Z M8 6 L8 10 M6 8 L10 8",
        Icon::Split => "M2.5 3.5 L6 3.5 M10 3.5 L13.5 3.5 L13.5 12.5 L10 12.5 M6 12.5 L2.5 12.5 L2.5 3.5 M8 1.5 L8 4 M8 6.5 L8 9.5 M8 12 L8 14.5",
        Icon::White => "M8 2 C12 7 13 9 12 11 C11 14 5 14 4 11 C3 9 4 7 8 2",
    }
}

pub fn draw(p: &Painter, middle: Pos2, size: f32, width: f32, icon: Icon, color: Color32) {
    let k = size / 16.0;
    let at = |x: f32, y: f32| pos2(middle.x + (x - 8.0) * k, middle.y + (y - 8.0) * k);
    let stroke = Stroke::new(width * k.max(0.7), color);
    let text = path(icon);
    let mut line: Vec<Pos2> = Vec::new();
    let mut words = text.split_whitespace().peekable();
    let number = |w: Option<&str>| w.and_then(|w| w.parse::<f32>().ok()).unwrap_or(0.0);
    let flush = |line: &mut Vec<Pos2>, closed: bool| {
        if line.len() > 1 {
            let points = std::mem::take(line);
            p.add(if closed { Shape::closed_line(points, stroke) } else { Shape::line(points, stroke) });
        }
        line.clear();
    };
    while let Some(w) = words.next() {
        let (kind, first) = w.split_at(1);
        match kind {
            "M" | "L" => {
                if kind == "M" {
                    flush(&mut line, false);
                }
                let x = number(Some(first));
                line.push(at(x, number(words.next())));
            }
            "O" => {
                flush(&mut line, false);
                let x = number(Some(first));
                let y = number(words.next());
                p.circle_stroke(at(x, y), number(words.next()) * k, stroke);
            }
            "C" => {
                let mut v = [0.0; 6];
                v[0] = number(Some(first));
                for v in &mut v[1..] {
                    *v = number(words.next());
                }
                let (a, b, c, d) = (line.last().copied().unwrap_or(middle), at(v[0], v[1]), at(v[2], v[3]), at(v[4], v[5]));
                for i in 1..=8 {
                    let t = i as f32 / 8.0;
                    let s = 1.0 - t;
                    let mix = |a: f32, b: f32, c: f32, d: f32| s * s * s * a + 3.0 * s * s * t * b + 3.0 * s * t * t * c + t * t * t * d;
                    line.push(pos2(mix(a.x, b.x, c.x, d.x), mix(a.y, b.y, c.y, d.y)));
                }
            }
            _ => flush(&mut line, true),
        }
    }
    flush(&mut line, false);
}

/// The sign of the program: a dashed frame with a pencil line that stands in it.
pub fn mark(p: &Painter, r: Rect) {
    let k = r.width() / 17.0;
    let at = |x: f32, y: f32| pos2(r.left() + x * k, r.top() + y * k);
    let frame = [at(1.0, 1.0), at(16.0, 1.0), at(16.0, 16.0), at(1.0, 16.0), at(1.0, 1.0)];
    p.extend(Shape::dashed_line(&frame, Stroke::new(1.5 * k, Color32::from_gray(200)), 3.0 * k, 2.0 * k));
    p.add(Shape::line(doodle().iter().map(|q| at(q[0], q[1])).collect(), Stroke::new(1.9 * k, crate::theme::ACCENT)));
}

/// A little ghost, drawn in one line on a square of 17.
pub fn doodle() -> Vec<[f32; 2]> {
    let mut out = vec![[4.4, 13.2]];
    for i in 0..=16 {
        let t = std::f32::consts::PI * (1.0 - i as f32 / 16.0);
        out.push([8.5 + 4.1 * t.cos(), 7.9 - 4.4 * t.sin()]);
    }
    out.extend([[12.6, 13.2], [10.6, 11.6], [8.5, 13.2], [6.4, 11.6], [4.4, 13.2]]);
    out
}
