//! What the empty paper would look like on this photo: its colour, the light and the shadows on it.

use crate::img::{Area, Colour, Grid, Rgb, areas, fitted, quantile, soft};

/// Long side of the small picture on which this is worked out.
const LOOK: usize = 800;

pub struct Paper {
    /// The colour of the empty paper, smooth, on a small picture
    pub shade: Colour,
    /// Where empty paper was seen
    pub seen: Grid<bool>,
}

impl Paper {
    /// Every photo has the same white paper.
    pub fn white(w: usize, h: usize) -> Self {
        Self { shade: Grid::new(w, h, [1.0; 3]), seen: Grid::new(w, h, true) }
    }
}

pub fn paper(page: &Rgb) -> Paper {
    let small = fitted(&page.map(|p| p.map(|v| (v as f32 / 255.0).max(0.004))), LOOK);
    let (w, h) = (small.w, small.h);
    // Shadows change slowly and drawings suddenly. So paper is where neighbours look the same.
    let logs = soft(&small, 1.0).map(|p| p.map(f32::ln));
    let range = Grid::from_fn(w, h, |x, y| {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for dy in -1..=1 {
            for dx in -1..=1 {
                let p = logs.near(x as i64 + dx, y as i64 + dy);
                (0..3).for_each(|i| (lo[i], hi[i]) = (lo[i].min(p[i]), hi[i].max(p[i])));
            }
        }
        (0..3).map(|i| hi[i] - lo[i]).fold(0.0, f32::max)
    });
    let limit = (4.0 * quantile(&mut range.px.clone(), 0.4)).clamp(0.05, 0.16);
    let (label, all) = areas(w, h, false, |i| range.px[i] < limit);
    let total = (w * h) as f32;
    let Some(main) = all.iter().enumerate().max_by_key(|(_, a)| a.count).map(|(i, _)| i) else {
        // Nothing even at all: take the brightest parts everywhere.
        return Paper { shade: soft(&small, w.max(h) as f32 / 12.0), seen: Grid::new(w, h, false) };
    };
    let mut middle = vec![[0f64; 3]; all.len()];
    for (i, l) in label.px.iter().enumerate().filter(|(_, l)| **l > 0) {
        (0..3).for_each(|k| middle[*l as usize - 1][k] += logs.px[i][k] as f64);
    }
    middle.iter_mut().zip(&all).for_each(|(m, a)| (0..3).for_each(|k| m[k] /= a.count as f64));
    let mut is_paper = vec![false; all.len()];
    is_paper[main] = true;
    let mut shade = Grid::default();
    for _ in 0..3 {
        shade = spread(&small, |i| label.px[i] > 0 && is_paper[label.px[i] as usize - 1]);
        let mut changed = false;
        for (n, a) in all.iter().enumerate().filter(|(_, a)| a.count >= 12) {
            if is_paper[n] {
                continue;
            }
            let around = around(&shade, &label, a, n as u32 + 1);
            let off = [0, 1, 2].map(|k| middle[n][k] as f32 - around[k]);
            let grey = (off[0] + off[1] + off[2]) / 3.0;
            let tint = off.iter().map(|o| (o - grey).abs()).fold(0.0, f32::max);
            // White inside of an outline
            let same = grey.abs() < 0.07 && tint < 0.03;
            // A shadow with a sharp edge: the same colour, only darker, and it comes from outside or is large.
            let outside = a.x0 == 0 || a.y0 == 0 || a.x1 as usize == w - 1 || a.y1 as usize == h - 1;
            let share = a.count as f32 / total;
            let shadow = grey > -1.1 && tint < 0.09 && (outside && share > 0.004 || share > 0.06);
            if same || shadow {
                is_paper[n] = true;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let seen = label.map(|l| l > 0 && is_paper[l as usize - 1]);
    Paper { shade: soft(&shade, 1.5), seen }
}

/// The mean of the paper's logarithm where an area lies.
fn around(shade: &Colour, label: &Grid<u32>, a: &Area, n: u32) -> [f32; 3] {
    let (mut sum, mut count) = ([0f32; 3], 0f32);
    for y in a.y0 as usize..=a.y1 as usize {
        for x in a.x0 as usize..=a.x1 as usize {
            if label.at(x, y) == n {
                let p = shade.at(x, y);
                (0..3).for_each(|k| sum[k] += p[k].ln());
                count += 1.0;
            }
        }
    }
    sum.map(|s| s / count.max(1.0))
}

/// Fills everything that is not known smoothly from what is around it: halves the picture until
/// nothing is unknown, then comes back with the gaps filled.
fn spread(g: &Colour, known: impl Fn(usize) -> bool + Sync) -> Colour {
    let first: Grid<[f32; 4]> = Grid::from_fn(g.w, g.h, |x, y| {
        let i = y * g.w + x;
        let p = g.px[i];
        if known(i) { [p[0], p[1], p[2], 1.0] } else { [0.0; 4] }
    });
    let mut levels = vec![first];
    while levels.last().is_some_and(|l| l.w > 1 || l.h > 1) {
        let l = &levels[levels.len() - 1];
        let (w, h) = (l.w.div_ceil(2), l.h.div_ceil(2));
        let next = Grid::from_fn(w, h, |x, y| {
            let mut s = [0f32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                if 2 * x + dx < l.w && 2 * y + dy < l.h {
                    let p = l.at(2 * x + dx, 2 * y + dy);
                    (0..4).for_each(|k| s[k] += p[k]);
                }
            }
            let k = if s[3] > 1.0 { 1.0 / s[3] } else { 1.0 };
            s.map(|v| v * k)
        });
        levels.push(next);
    }
    let mut full = levels.pop().unwrap_or_default().map(|p| if p[3] > 0.0 { [p[0] / p[3], p[1] / p[3], p[2] / p[3]] } else { [1.0; 3] });
    while let Some(l) = levels.pop() {
        full = Grid::from_fn(l.w, l.h, |x, y| {
            let p = l.at(x, y);
            let below = between(&full, (x as f32 - 0.5) * 0.5, (y as f32 - 0.5) * 0.5);
            [0, 1, 2].map(|k| p[k] + below[k] * (1.0 - p[3]))
        });
    }
    full
}

/// The colour between four points.
#[inline]
pub fn between(g: &Colour, x: f32, y: f32) -> [f32; 3] {
    let (x, y) = (x.clamp(0.0, (g.w - 1) as f32), y.clamp(0.0, (g.h - 1) as f32));
    let (i, j) = (x as usize, y as usize);
    let (u, v) = (x - i as f32, y - j as f32);
    let (i1, j1) = ((i + 1).min(g.w - 1), (j + 1).min(g.h - 1));
    let (a, b, c, d) = (g.at(i, j), g.at(i1, j), g.at(i, j1), g.at(i1, j1));
    [0, 1, 2].map(|k| (a[k] * (1.0 - u) + b[k] * u) * (1.0 - v) + (c[k] * (1.0 - u) + d[k] * u) * v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gaps_are_filled_from_around() {
        let g = Grid::from_fn(60, 40, |x, _| [0.4 + 0.01 * x as f32, 0.5, 0.6]);
        let hole = |i: usize| !((20..35).contains(&(i % 60)) && (10..30).contains(&(i / 60)));
        let f = spread(&g, hole);
        for y in 0..40 {
            for x in 0..60 {
                assert!((f.at(x, y)[0] - g.at(x, y)[0]).abs() < 0.05, "{x} {y}");
                assert!((f.at(x, y)[2] - 0.6).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn an_empty_page_is_all_paper() {
        let p = paper(&Grid::new(300, 200, [231, 220, 200]));
        assert!(p.seen.px.iter().all(|s| *s));
        assert!((p.shade.at(20, 20)[2] - 200.0 / 255.0).abs() < 1e-3);
    }
}
