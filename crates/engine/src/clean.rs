//! Makes the paper see-through and keeps the drawing.

use crate::img::{Area, Grid, Rgb, Rgba, areas, distance, largest, quantile, smallest, soft};
use crate::light::{Paper, between, paper};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Cleaning {
    /// Even out light and shadows
    pub light: bool,
    /// From 0, only strong lines, to 1, also the faintest ones
    pub faint: f32,
    /// Spots up to this size go, in thousandths of the long side of the page
    pub specks: f32,
    /// White inside of closed outlines stays white
    pub fill: bool,
    /// Outlines with gaps up to this size still count as closed, in thousandths of the long side
    pub gap: f32,
    /// Makes colours stronger, from 0 to 1
    pub stronger: f32,
}

impl Default for Cleaning {
    fn default() -> Self {
        Self { light: true, faint: 0.5, specks: 2.5, fill: true, gap: 6.0, stronger: 0.0 }
    }
}

/// A page without its paper.
#[derive(Clone, Default)]
pub struct Clean {
    pub rgba: Rgba,
    /// Which part every point belongs to, 0 is nothing
    pub part: Grid<u16>,
    /// Part 1 is the first one here.
    pub parts: Vec<Area>,
    /// Closed rooms inside of outlines, filled or not
    pub rooms: Vec<Area>,
}

/// `switched` are places in rooms that shall be the other way than `fill` says, as shares of the page.
pub fn clean(page: &Rgb, set: &Cleaning, switched: &[[f32; 2]]) -> Clean {
    let (w, h) = (page.w, page.h);
    let long = page.long() as f32;
    let paper = if set.light { paper(page) } else { flat_paper(page) };
    let (kx, ky) = (paper.shade.w as f32 / w as f32, paper.shade.h as f32 / h as f32);
    let shade = |x: usize, y: usize| between(&paper.shade, (x as f32 + 0.5) * kx - 0.5, (y as f32 + 0.5) * ky - 0.5);
    // How the drawing would look on white paper in even light
    let even: Rgb = Grid::from_fn(w, h, |x, y| {
        let (p, s) = (page.at(x, y), shade(x, y));
        [0, 1, 2].map(|k| (p[k] as f32 / s[k].max(0.004) + 0.5).clamp(0.0, 255.0) as u8)
    });
    let ink = soft(&even.map(|p| 1.0 - p[0].min(p[1]).min(p[2]) as f32 / 255.0), 0.8);
    let (weak, strong) = limits(&ink, &paper, set.faint);

    // Everything that is a bit darker than paper, as long as some of it is clearly darker
    let (label, all) = areas(w, h, true, |i| ink.px[i] > weak);
    let mut most = vec![0f32; all.len() + 1];
    label.px.iter().zip(&ink.px).for_each(|(l, v)| most[*l as usize] = most[*l as usize].max(*v));
    let speck = (set.specks * 0.001 * long).max(0.0);
    let keep: Vec<bool> = std::iter::once(false)
        .chain(all.iter().enumerate().map(|(i, a)| most[i + 1] > strong && a.count as f32 >= 0.12 * speck * speck && !at_the_edge(a, w, h)))
        .collect();
    let kept = |i: usize| keep[label.px[i] as usize];

    // The edge of a line on a photo is a mix of its colour and paper. How much of it is line follows
    // from the darkest point close by. Without this, a pale border would stay.
    let r = ((long / 700.0).round() as usize).clamp(3, 6);
    let (core, low) = (largest(&ink, r), smallest(&ink, r));
    let cut = weak * 0.4;
    let share = |i: usize| {
        let edge = ((ink.px[i] - cut) / (core.px[i] - cut).max(0.02)).clamp(0.0, 1.0);
        edge + (1.0 - edge) * step(weak, 2.2 * weak, low.px[i])
    };
    let solid: Grid<u8> = Grid::from_fn(w, h, |x, y| {
        let i = y * w + x;
        if kept(i) { ((((share(i) - 0.22) / 0.6).clamp(0.0, 1.0)) * 255.0 + 0.5) as u8 } else { 0 }
    });
    drop(label);

    let (room, rooms) = rooms(&solid, set.gap * 0.001 * long);
    let mut filled = vec![set.fill; rooms.len() + 1];
    filled[0] = false;
    let place = |p: &[f32; 2]| ((p[1] * h as f32) as usize).min(h - 1) * w + ((p[0] * w as f32) as usize).min(w - 1);
    for p in switched {
        let n = room.px[place(p)] as usize;
        filled[n] = n > 0 && !filled[n];
    }
    let white = behind(&solid, &room, &filled, 2 * r);

    let power = 1.0 + 1.2 * set.stronger.clamp(0.0, 1.0);
    let rgba: Rgba = Grid::from_fn(w, h, |x, y| {
        let i = y * w + x;
        let (s, c) = (solid.px[i], even.px[i].map(|v| v as f32 / 255.0));
        if white.px[i] {
            // On its own white paper, without the noise of the photo
            let k = if s == 0 { 0.0 } else { step(cut, weak * 1.3, ink.px[i]) };
            let c = c.map(|v| (1.0 - k * (1.0 - v)).powf(power));
            [byte(c[0]), byte(c[1]), byte(c[2]), 255]
        } else if s == 0 {
            [0; 4]
        } else {
            // Soft points take the colour of the line next to them.
            let a = share(i);
            let line = if a < 0.995 { darkest(&even, &ink, x, y, r) } else { c };
            let k = step(0.94, 1.0, a);
            let c = [0, 1, 2].map(|j| (line[j] + (c[j] - line[j]) * k).powf(power));
            [byte(c[0]), byte(c[1]), byte(c[2]), s]
        }
    });
    let (rgba, part, parts) = without_specks(rgba, speck, long);
    Clean { rgba, part, parts, rooms }
}

/// The colour of the darkest point close by.
fn darkest(even: &Rgb, ink: &Grid<f32>, x: usize, y: usize, r: usize) -> [f32; 3] {
    let mut best = (f32::MIN, 0);
    for yy in y.saturating_sub(r)..=(y + r).min(ink.h - 1) {
        for xx in x.saturating_sub(r)..=(x + r).min(ink.w - 1) {
            let i = yy * ink.w + xx;
            // Of two that are about as dark, the closer one
            let far = ((xx as f32 - x as f32).hypot(yy as f32 - y as f32)) * 0.03;
            if ink.px[i] - far > best.0 {
                best = (ink.px[i] - far, i);
            }
        }
    }
    even.px[best.1].map(|v| v as f32 / 255.0)
}

fn byte(v: f32) -> u8 {
    (v * 255.0 + 0.5) as u8
}

/// From 0 below `a` to 1 above `b`, smoothly.
fn step(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// One paper colour for the whole page.
fn flat_paper(page: &Rgb) -> Paper {
    let mut out = Paper::white(8, 8);
    let colour = [0, 1, 2].map(|k| {
        let mut v: Vec<f32> = page.px.iter().step_by(37).map(|p| p[k] as f32 / 255.0).collect();
        quantile(&mut v, 0.8).max(0.004)
    });
    out.shade.px.fill(colour);
    out
}

/// How dark a point has to be to belong to a drawing, and how dark some of its points have to be.
/// Grainy photos need more.
fn limits(ink: &Grid<f32>, paper: &Paper, faint: f32) -> (f32, f32) {
    let (kx, ky) = (paper.seen.w as f32 / ink.w as f32, paper.seen.h as f32 / ink.h as f32);
    let mut v: Vec<f32> = Vec::new();
    for y in (0..ink.h).step_by(7) {
        for x in (0..ink.w).step_by(7) {
            if paper.seen.at((x as f32 * kx) as usize, (y as f32 * ky) as usize) {
                v.push(ink.at(x, y));
            }
        }
    }
    let middle = quantile(&mut v, 0.5);
    // Half of the distance between the points where 16 and 84 of 100 lie below
    let grain = if v.len() < 50 { 0.01 } else { 0.5 * (quantile(&mut v, 0.84) - quantile(&mut v, 0.16)) };
    let k = 2f32.powf(1.0 - 2.0 * faint.clamp(0.0, 1.0));
    let weak = (0.05 * k).max(middle + 3.6 * grain);
    (weak, (0.105 * k).max(middle + 7.0 * grain))
}

/// The shadow along the edge of a sheet, or a bit of table that is still on the picture.
fn at_the_edge(a: &Area, w: usize, h: usize) -> bool {
    let (aw, ah) = (a.w() as f32, a.h() as f32);
    let (w1, h1) = (w as f32, h as f32);
    let rim = 0.004 * w1.max(h1);
    let (left, right) = (a.x0 as f32 <= rim, a.x1 as f32 >= w1 - 1.0 - rim);
    let (top, bottom) = (a.y0 as f32 <= rim, a.y1 as f32 >= h1 - 1.0 - rim);
    let thin = 0.03 * w1.max(h1);
    let full = a.count as f32 / (aw * ah);
    (left || right) && aw < thin && (ah > 1.5 * aw || ah < thin)
        || (top || bottom) && ah < thin && (aw > 1.5 * ah || aw < thin)
        // All around the sheet
        || left && right && top && bottom && full < 0.25
        // Table beyond an edge that was not found
        || (left && right || top && bottom) && full > 0.6 && a.count as f32 > 0.02 * w1 * h1
}

/// Finds what is enclosed by lines. Numbers rooms from 1.
fn rooms(solid: &Grid<u8>, gap: f32) -> (Grid<u32>, Vec<Area>) {
    let (w, h) = (solid.w, solid.h);
    let outside = |a: &Area| a.x0 == 0 || a.y0 == 0 || a.x1 as usize == w - 1 || a.y1 as usize == h - 1;
    let (mut label, all) = areas(w, h, false, |i| solid.px[i] < 128);
    let mut number = vec![0u32; all.len() + 1];
    let mut out: Vec<Area> = Vec::new();
    for (i, a) in all.iter().enumerate().filter(|(_, a)| !outside(a)) {
        out.push(*a);
        number[i + 1] = out.len() as u32;
    }
    label.px.par_iter_mut().for_each(|l| *l = number[*l as usize]);
    if gap < 1.0 {
        return (label, out);
    }
    // Lines that nearly meet: made thicker by half of the gap they close, and what is then still
    // free has to be a real room, not only a slit between two lines.
    let far = distance(w, h, |i| solid.px[i] >= 128);
    let (tight, more) = areas(w, h, false, |i| far.px[i] > gap * 0.5 && label.px[i] == 0);
    let mut deep = vec![0f32; more.len() + 1];
    tight.px.iter().zip(&far.px).for_each(|(l, d)| deep[*l as usize] = deep[*l as usize].max(*d));
    let mut take = vec![0u32; more.len() + 1];
    for (i, a) in more.iter().enumerate().filter(|(i, a)| !outside(a) && deep[i + 1] > 1.6 * gap) {
        out.push(*a);
        take[i + 1] = out.len() as u32;
    }
    let grow = gap.mul_add(0.5, 1.5);
    let steps = grow.ceil() as i64;
    for (i, a) in more.iter().enumerate().filter(|(i, _)| take[i + 1] > 0) {
        // Back to the lines
        let n = take[i + 1];
        let (x0, x1) = ((a.x0 as i64 - steps).max(0) as usize, (a.x1 as usize + steps as usize).min(w - 1));
        let (y0, y1) = ((a.y0 as i64 - steps).max(0) as usize, (a.y1 as usize + steps as usize).min(h - 1));
        let (bw, bh) = (x1 - x0 + 1, y1 - y0 + 1);
        let near = distance(bw, bh, |k| tight.at(x0 + k % bw, y0 + k / bw) == i as u32 + 1);
        for y in 0..bh {
            for x in 0..bw {
                let k = (y0 + y) * w + x0 + x;
                if near.at(x, y) <= grow && solid.px[k] < 128 && label.px[k] == 0 {
                    label.px[k] = n;
                }
            }
        }
    }
    (label, out)
}

/// Points that lie on white: the filled rooms and the soft edge of the lines around them.
fn behind(solid: &Grid<u8>, room: &Grid<u32>, filled: &[bool], reach: usize) -> Grid<bool> {
    let (w, h) = (solid.w, solid.h);
    let mut out = room.map(|r| filled[r as usize]);
    let mut now: Vec<u32> = (0..w * h).into_par_iter().filter(|i| out.px[*i]).map(|i| i as u32).collect();
    // The dark middle of a line stops the white.
    for _ in 0..reach {
        let mut next = Vec::new();
        for i in now {
            let (x, y) = (i as usize % w, i as usize / w);
            let mut to = |x: usize, y: usize| {
                let k = y * w + x;
                if !out.px[k] && room.px[k] == 0 && (1..250).contains(&solid.px[k]) {
                    out.px[k] = true;
                    next.push(k as u32);
                }
            };
            if x > 0 {
                to(x - 1, y);
            }
            if x + 1 < w {
                to(x + 1, y);
            }
            if y > 0 {
                to(x, y - 1);
            }
            if y + 1 < h {
                to(x, y + 1);
            }
        }
        now = next;
    }
    out
}

/// Numbers what is left and takes away what is too small to be drawn on purpose.
fn without_specks(mut rgba: Rgba, speck: f32, long: f32) -> (Rgba, Grid<u16>, Vec<Area>) {
    let (w, h) = (rgba.w, rgba.h);
    let (label, all) = areas(w, h, true, |i| rgba.px[i][3] > 0);
    let size = |a: &Area| a.w().max(a.h()) as f32;
    let great: Vec<&Area> = all.iter().filter(|a| size(a) > 0.02 * long).collect();
    let alone = |a: &Area| {
        let far = |b: &&Area| {
            let gap = |a0: u32, a1: u32, b0: u32, b1: u32| (b0 as f32 - a1 as f32).max(a0 as f32 - b1 as f32).max(0.0);
            gap(a.x0, a.x1, b.x0, b.x1).hypot(gap(a.y0, a.y1, b.y0, b.y1)) > 0.03 * long
        };
        !great.is_empty() && great.iter().all(far)
    };
    let mut number = vec![0u16; all.len() + 1];
    let mut parts = Vec::new();
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by_key(|i| std::cmp::Reverse(all[*i].count));
    for i in order {
        let a = &all[i];
        // Dust lies alone, dots of an i do not.
        let dust = speck > 0.0 && (size(a) < speck || size(a) < 3.0 * speck && alone(a));
        if !dust && parts.len() < u16::MAX as usize {
            parts.push(*a);
            number[i + 1] = parts.len() as u16;
        }
    }
    let part = label.map(|l| number[l as usize]);
    rgba.px.par_iter_mut().zip(&part.px).filter(|(_, n)| **n == 0).for_each(|(p, _)| *p = [0; 4]);
    (rgba, part, parts)
}
