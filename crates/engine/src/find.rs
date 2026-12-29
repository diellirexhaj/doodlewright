//! Finds the drawings on a cleaned page.

use crate::clean::Clean;
use crate::img::{Area, areas, distance};

/// One drawing: a rectangle, and which parts of the page belong to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    pub x0: u32,
    pub y0: u32,
    pub x1: u32,
    pub y1: u32,
    /// Numbers of its parts, from 1
    pub parts: Vec<u16>,
    /// Points that it covers
    pub count: u32,
}

impl Drawing {
    fn of(parts: Vec<u16>, clean: &Clean) -> Self {
        let all = || parts.iter().map(|p| &clean.parts[*p as usize - 1]);
        let min = |f: fn(&Area) -> u32| all().map(f).min().unwrap_or(0);
        let max = |f: fn(&Area) -> u32| all().map(f).max().unwrap_or(0);
        Self { x0: min(|a| a.x0), y0: min(|a| a.y0), x1: max(|a| a.x1), y1: max(|a| a.y1), count: all().map(|a| a.count).sum(), parts }
    }

    fn holds(&self, o: &Self) -> bool {
        self.x0 <= o.x0 && self.y0 <= o.y0 && self.x1 >= o.x1 && self.y1 >= o.y1
    }

    fn long(&self) -> u32 {
        (self.x1 - self.x0).max(self.y1 - self.y0) + 1
    }
}

/// Everything on the page as one drawing.
pub fn whole(clean: &Clean) -> Option<Drawing> {
    let all: Vec<u16> = (1..=clean.parts.len() as u16).collect();
    (!all.is_empty()).then(|| Drawing::of(all, clean))
}

/// Separate drawings in reading order. Parts that are closer than `join` thousandths of the long
/// side belong together.
pub fn drawings(clean: &Clean, join: f32) -> Vec<Drawing> {
    let (w, h) = (clean.part.w, clean.part.h);
    if clean.parts.is_empty() {
        return Vec::new();
    }
    // A small map is enough to see what is close.
    let k = w.max(h).div_ceil(900).max(1);
    let (sw, sh) = (w.div_ceil(k), h.div_ceil(k));
    let mut map = vec![false; sw * sh];
    for y in 0..h {
        for x in 0..w {
            if clean.part.at(x, y) > 0 {
                map[y / k * sw + x / k] = true;
            }
        }
    }
    let half = join * 0.001 * w.max(h) as f32 / k as f32 * 0.5;
    let near = distance(sw, sh, |i| map[i]);
    let (label, groups) = areas(sw, sh, true, |i| near.px[i] <= half);
    let mut members: Vec<Vec<u16>> = vec![Vec::new(); groups.len()];
    for (i, p) in clean.parts.iter().enumerate() {
        let n = label.at(p.at[0] as usize / k, p.at[1] as usize / k);
        members[n as usize - 1].push(i as u16 + 1);
    }
    let mut all: Vec<Drawing> = members.into_iter().filter(|m| !m.is_empty()).map(|m| Drawing::of(m, clean)).collect();
    // Eyes of a face that is not closed lie inside of its rectangle.
    all.sort_by_key(|d| std::cmp::Reverse((d.x1 - d.x0 + 1) as u64 * (d.y1 - d.y0 + 1) as u64));
    let mut out: Vec<Drawing> = Vec::new();
    for d in all {
        match out.iter_mut().find(|o| o.holds(&d)) {
            Some(o) => {
                o.parts.extend(d.parts);
                *o = Drawing::of(std::mem::take(&mut o.parts), clean);
            }
            None => out.push(d),
        }
    }
    // What is tiny next to the others was hardly meant as a drawing of its own.
    let largest = out.iter().map(Drawing::long).max().unwrap_or(0);
    out.retain(|d| d.long() * 14 > largest);
    reading_order(&mut out);
    out
}

/// Rows from the top, and every row from the left. Drawings stand in one row if they share half of
/// the height of the smaller one.
fn reading_order(all: &mut Vec<Drawing>) {
    all.sort_by_key(|d| d.y0 + d.y1);
    let mut rows: Vec<(u32, u32, Vec<Drawing>)> = Vec::new();
    for d in all.drain(..) {
        let shares = |r: &(u32, u32, Vec<Drawing>)| {
            let both = (r.1.min(d.y1) + 1).saturating_sub(r.0.max(d.y0));
            2 * both >= (d.y1 - d.y0 + 1).min(r.1 - r.0 + 1)
        };
        match rows.iter_mut().rev().find(|r| shares(r)) {
            Some(r) => {
                // The row keeps to what its members have in common, so that it does not swallow the next one.
                let (y0, y1) = (r.0.max(d.y0), r.1.min(d.y1));
                if y1 > y0 {
                    (r.0, r.1) = (y0, y1);
                }
                r.2.push(d);
            }
            None => rows.push((d.y0, d.y1, vec![d])),
        }
    }
    rows.sort_by_key(|r| r.0 + r.1);
    for mut r in rows {
        r.2.sort_by_key(|d| d.x0 + d.x1);
        all.extend(r.2);
    }
}

/// Is there mostly one drawing on every page?
pub fn one_each(pages: &[Vec<Drawing>]) -> bool {
    let main = |p: &&Vec<Drawing>| {
        let all: u64 = p.iter().map(|d| d.count as u64).sum();
        p.iter().any(|d| d.count as u64 * 10 >= all * 7)
    };
    pages.len() > 1 && pages.iter().filter(|p| !p.is_empty()).filter(main).count() * 2 > pages.iter().filter(|p| !p.is_empty()).count()
}
