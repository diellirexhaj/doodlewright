//! Lines drawings up, so that an animation does not jump.

use crate::clean::Clean;
use crate::img::{Grid, Rgba, smaller};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LineUp {
    /// The lowest point of every drawing on one line, the bodies above each other
    #[default]
    Feet,
    /// The middle of every drawing at one place
    Centre,
    /// Every drawing where it fits best over the one before
    Match,
    /// Every sheet exactly over the one before, for drawings that were traced
    Paper,
}

/// A drawing cut out of its page.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Sprite {
    pub rgba: Rgba,
    /// Where its upper left point was on the page
    pub x: i32,
    pub y: i32,
}

/// Cuts a rectangle (left, top, right, bottom, the last ones not included) out of a page. `parts`
/// says which numbers belong to it.
pub fn cut(clean: &Clean, r: [usize; 4], belongs: impl Fn(u16) -> bool + Sync) -> Option<Sprite> {
    let (x0, y0, x1, y1) = (r[0], r[1], r[2].min(clean.part.w), r[3].min(clean.part.h));
    let (mut lo, mut hi) = ([usize::MAX; 2], [0usize; 2]);
    for y in y0..y1 {
        for x in x0..x1 {
            let n = clean.part.at(x, y);
            if n > 0 && belongs(n) {
                (lo[0], lo[1], hi[0], hi[1]) = (lo[0].min(x), lo[1].min(y), hi[0].max(x), hi[1].max(y));
            }
        }
    }
    if lo[0] > hi[0] {
        return None;
    }
    let rgba = Grid::from_fn(hi[0] - lo[0] + 1, hi[1] - lo[1] + 1, |x, y| {
        let (x, y) = (x + lo[0], y + lo[1]);
        let n = clean.part.at(x, y);
        if n > 0 && belongs(n) { clean.rgba.at(x, y) } else { [0; 4] }
    });
    Some(Sprite { rgba, x: lo[0] as i32, y: lo[1] as i32 })
}

impl Sprite {
    /// The middle of everything that is solid.
    pub fn middle(&self) -> [f32; 2] {
        let (mut x, mut y, mut all) = (0f64, 0f64, 0f64);
        for (i, p) in self.rgba.px.iter().enumerate().filter(|(_, p)| p[3] > 0) {
            let a = p[3] as f64;
            x += a * (i % self.rgba.w) as f64;
            y += a * (i / self.rgba.w) as f64;
            all += a;
        }
        [(x / all.max(1.0)) as f32, (y / all.max(1.0)) as f32]
    }

    /// The row on which it stands. One stray point does not count.
    pub fn sole(&self) -> f32 {
        let need = (self.rgba.w / 150).max(1);
        let row = |y: &usize| self.rgba.px[y * self.rgba.w..][..self.rgba.w].iter().filter(|p| p[3] > 128).count() >= need;
        (0..self.rgba.h).rev().find(row).unwrap_or(self.rgba.h - 1) as f32
    }
}

/// How far each drawing has to move, so that all fit over each other. In points, where 0, 0 leaves
/// its upper left point at the start.
pub fn line_up(all: &[&Sprite], how: LineUp) -> Vec<[f32; 2]> {
    let mut out: Vec<[f32; 2]> = Vec::with_capacity(all.len());
    for (i, s) in all.iter().enumerate() {
        let m = s.middle();
        let centred = [-m[0], -m[1]];
        let over = |guess: [f32; 2]| {
            let (before, at) = (all[i - 1], out[i - 1]);
            best_match(&before.rgba, &s.rgba, [guess[0] - at[0], guess[1] - at[1]]).map(|d| [at[0] + d[0], at[1] + d[1]])
        };
        out.push(match how {
            LineUp::Paper => [s.x as f32, s.y as f32],
            LineUp::Centre => centred,
            LineUp::Match if i > 0 => over(centred).unwrap_or(centred),
            LineUp::Match => centred,
            LineUp::Feet => {
                let y = -s.sole();
                let x = if i > 0 { over([centred[0], y]).map_or(centred[0], |p| p[0]) } else { centred[0] };
                [x, y]
            }
        });
    }
    out.iter().map(|p| p.map(f32::round)).collect()
}

/// Colours that are already multiplied with how solid they are.
type Soft = Grid<[f32; 4]>;

/// Where `b` has to lie over `a`: tried on a tiny picture first, then finer around the best place.
/// Nothing if they do not look alike.
fn best_match(a: &Rgba, b: &Rgba, guess: [f32; 2]) -> Option<[f32; 2]> {
    let long = a.long().max(b.long());
    let level = |side: usize| {
        let k = (long as f32 / side as f32).max(1.0);
        let small = |g: &Rgba| -> Soft {
            let s = |v: usize| ((v as f32 / k).round() as usize).max(1);
            smaller(g, s(g.w), s(g.h)).map(|p| {
                let a = p[3] as f32 / 255.0;
                [p[0] as f32 / 255.0 * a, p[1] as f32 / 255.0 * a, p[2] as f32 / 255.0 * a, a]
            })
        };
        (k, small(a), small(b))
    };
    let mut at = guess;
    let mut alike = 1.0;
    for (i, side) in [48usize, 96, 192, 384, 768].into_iter().enumerate() {
        let (k, a, b) = level(side);
        let reach = if i == 0 { 14i64 } else { 2 };
        let mid = [(at[0] / k).round() as i64, (at[1] / k).round() as i64];
        let n = 2 * reach + 1;
        let all: Vec<(f32, i64, i64)> = (0..n * n)
            .into_par_iter()
            .map(|j| {
                let (dx, dy) = (mid[0] + j % n - reach, mid[1] + j / n - reach);
                (difference(&a, &b, dx, dy), dx, dy)
            })
            .collect();
        let best = all.iter().min_by(|x, y| x.0.total_cmp(&y.0))?;
        at = [best.1 as f32 * k, best.2 as f32 * k];
        alike = best.0;
        if k <= 1.0 {
            break;
        }
    }
    (alike < 0.62).then_some(at)
}

/// 0 when both are the same, about 1 when they have nothing in common.
fn difference(a: &Soft, b: &Soft, dx: i64, dy: i64) -> f32 {
    let sum = |g: &Soft| g.px.iter().map(|p| p.iter().map(|v| v * v).sum::<f32>()).sum::<f32>();
    let (x0, x1) = (dx.max(0), (dx + b.w as i64).min(a.w as i64));
    let (y0, y1) = (dy.max(0), (dy + b.h as i64).min(a.h as i64));
    let mut both = 0f32;
    for y in y0..y1 {
        let ra = &a.px[y as usize * a.w..][..a.w];
        let rb = &b.px[(y - dy) as usize * b.w..][..b.w];
        for x in x0..x1 {
            let (p, q) = (ra[x as usize], rb[(x - dx) as usize]);
            both += p[0] * q[0] + p[1] * q[1] + p[2] * q[2] + p[3] * q[3];
        }
    }
    let all = sum(a) + sum(b);
    if all > 0.0 { 1.0 - 2.0 * both / all } else { 1.0 }
}

/// All drawings in frames of the same size.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Strip {
    pub w: usize,
    pub h: usize,
    /// Where the upper left point of every drawing lies in its frame
    pub at: Vec<[i32; 2]>,
    /// The place that stays the same in all frames
    pub pivot: [i32; 2],
}

/// Finds the smallest frame that holds all drawings at their places.
pub fn strip(all: &[&Sprite], places: &[[f32; 2]], room: usize) -> Strip {
    if all.is_empty() {
        return Strip::default();
    }
    let at: Vec<[i32; 2]> = places.iter().map(|p| p.map(|v| v.round() as i32)).collect();
    let lo = |i: usize| at.iter().map(|p| p[i]).min().unwrap_or(0) - room as i32;
    let hi = |i: usize, n: fn(&Rgba) -> usize| at.iter().zip(all).map(|(p, s)| p[i] + n(&s.rgba) as i32).max().unwrap_or(0) + room as i32;
    let (x0, y0) = (lo(0), lo(1));
    let (x1, y1) = (hi(0, |g| g.w), hi(1, |g| g.h));
    Strip { w: (x1 - x0) as usize, h: (y1 - y0) as usize, at: at.iter().map(|p| [p[0] - x0, p[1] - y0]).collect(), pivot: [-x0, -y0] }
}

/// A drawing in its frame.
pub fn framed(s: &Sprite, strip: &Strip, i: usize) -> Rgba {
    let mut out = Grid::new(strip.w, strip.h, [0u8; 4]);
    let [x, y] = strip.at[i].map(|v| v as usize);
    for r in 0..s.rgba.h {
        out.px[(y + r) * strip.w + x..][..s.rgba.w].copy_from_slice(&s.rgba.px[r * s.rgba.w..][..s.rgba.w]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A body with a head, and an arm that points somewhere.
    fn figure(arm: f32) -> Sprite {
        let rgba = Grid::from_fn(300, 420, |x, y| {
            let (x, y) = (x as f32 - 150.0, y as f32);
            let head = x.hypot(y - 70.0) < 60.0;
            let body = x.abs() < 40.0 && (120.0..400.0).contains(&y);
            let (dx, dy) = (arm.cos(), arm.sin());
            let along = x * dx + (y - 180.0) * dy;
            let hand = (0.0..130.0).contains(&along) && (x * dy - (y - 180.0) * dx).abs() < 9.0;
            if head {
                [240, 220, 200, 255]
            } else if hand {
                [30, 30, 40, 255]
            } else if body {
                [200, 40, 40, 255]
            } else {
                [0; 4]
            }
        });
        Sprite { rgba, x: 0, y: 0 }
    }

    #[test]
    fn a_moved_arm_does_not_move_the_body() {
        let all = [figure(0.1), figure(1.0), figure(2.9), figure(0.4)];
        let r: Vec<&Sprite> = all.iter().collect();
        for how in [LineUp::Match, LineUp::Feet] {
            let p = line_up(&r, how);
            for q in &p {
                // All were drawn at the same place, so all have to move by the same way.
                assert!((q[0] - p[0][0]).abs() <= 2.0, "{how:?} {p:?}");
                assert!((q[1] - p[0][1]).abs() <= 2.0, "{how:?} {p:?}");
            }
        }
        // The middle does move with the arm. That is why it is not the first choice.
        let p = line_up(&r, LineUp::Centre);
        assert!((p[2][0] - p[0][0]).abs() > 3.0);
    }

    #[test]
    fn a_frame_holds_every_drawing() {
        let (a, b) = (figure(0.1), figure(1.0));
        let s = strip(&[&a, &b], &[[0.0, 0.0], [-20.0, 31.0]], 3);
        assert_eq!((s.w, s.h), (326, 457));
        assert_eq!(s.at, [[23, 3], [3, 34]]);
        let f = framed(&b, &s, 1);
        assert_eq!(f.at(3 + 150, 34 + 70), [240, 220, 200, 255]);
    }
}
