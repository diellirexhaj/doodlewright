//! Finds the sheet of paper on a photo and lays it flat.

use crate::geom::{self, P, View, area, dist, four, hull, mix, ordered};
use crate::img::{Colour, Grid, Plane, Rgb, areas, fitted, largest, quantile, smallest, soft};
use rayon::prelude::*;

/// The sheet on a photo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    /// Top left, top right, bottom right, bottom left, in points of the photo
    pub corners: [P; 4],
    /// How clearly its edges can be seen, from 0 to 1
    pub sure: f64,
}

/// Long side of the small picture on which the sheet is looked for.
const LOOK: usize = 640;

/// Looks for a sheet with four visible edges. The paper has to be brighter than what is around it.
pub fn find(photo: &Rgb) -> Option<Found> {
    let small = fitted(photo, LOOK);
    let k = photo.w as f64 / small.w as f64;
    let rough = search(&soft(&small.map(|p| p.map(|v| v as f32 / 255.0)), 1.0))?;
    // Once more on a larger picture, close to the first answer.
    let corners = rough.corners.map(|p| p.map(|v| (v + 0.5) * k - 0.5));
    let mid = fitted(photo, 2400);
    let m = photo.w as f64 / mid.w as f64;
    let colour = mid.map(|p| p.map(|v| v as f32 / 255.0));
    let near = corners.map(|p| p.map(|v| (v + 0.5) / m - 0.5));
    let reach = (2.5 * k / m).max(3.0);
    let fine = follow(&colour, &near, reach).map_or(near, |(q, _)| q);
    let corners = fine.map(|p| p.map(|v| (v + 0.5) * m - 0.5));
    Some(Found { corners, sure: rough.sure })
}

fn search(g: &Colour) -> Option<Found> {
    // Paper is bright in all colours. Wood, cloth and skin are not, at least in one.
    let least = g.map(|p| p[0].min(p[1]).min(p[2]));
    let mean = g.map(|p| (p[0] + p[1] + p[2]) / 3.0);
    let mut best: Option<Found> = None;
    for plane in [&least, &mean] {
        // Lines and small drawings are closed first.
        let r = g.long() / 90;
        let whole = smallest(&largest(plane, r), r);
        let mut all = whole.px.clone();
        let mut last = f32::MIN;
        for i in 1..20 {
            let t = quantile(&mut all, i as f64 / 20.0);
            let (lo, hi) = (quantile(&mut all, 0.02), quantile(&mut all, 0.98));
            let even = lo + (hi - lo) * i as f32 / 20.0;
            for t in [t, even] {
                if (t - last).abs() < 0.004 {
                    continue;
                }
                last = t;
                if let Some(f) = attempt(g, &whole, t).filter(|f| best.is_none_or(|b| f.sure > b.sure)) {
                    best = Some(f);
                }
            }
        }
    }
    best
}

/// Takes the largest area that is brighter than a limit for the sheet, and checks its edges.
fn attempt(g: &Colour, bright: &Plane, limit: f32) -> Option<Found> {
    let (w, h) = (g.w, g.h);
    let (labels, all) = areas(w, h, false, |i| bright.px[i] > limit);
    let (n, a) = all.iter().enumerate().max_by_key(|(_, a)| a.count)?;
    if (a.count as f64) < 0.08 * (w * h) as f64 {
        return None;
    }
    // The first and last point of every row are enough for the outline.
    let mut edge: Vec<P> = Vec::new();
    for y in a.y0 as usize..=a.y1 as usize {
        let row = &labels.px[y * w..][..w];
        let mine = |v: &u32| *v == n as u32 + 1;
        if let (Some(l), Some(r)) = (row.iter().position(mine), row.iter().rposition(mine)) {
            edge.extend([[l as f64, y as f64], [r as f64, y as f64]]);
        }
    }
    let outline = hull(edge);
    let q = ordered(four(outline.clone())?);
    if !fits(&q, w, h) || area(&outline) < 0.86 * area(&q) || (a.count as f64) < 0.6 * area(&q) {
        return None;
    }
    let (q, seen) = follow(g, &q, 7.0)?;
    let (q, seen) = follow(g, &q, 4.0).unwrap_or((q, seen));
    if !fits(&q, w, h) {
        return None;
    }
    let least = seen.iter().copied().fold(1.0, f64::min);
    let mean = seen.iter().sum::<f64>() / 4.0;
    // A finger or a clip may hide a part of one edge, but not half of the sheet.
    (least > 0.55 && mean > 0.75).then_some(Found { corners: q, sure: mean * (0.5 + 0.5 * least) })
}

fn fits(q: &[P; 4], w: usize, h: usize) -> bool {
    let (w, h) = (w as f64, h as f64);
    let out = 0.12 * w.max(h);
    let short = (0..4).map(|i| dist(q[i], q[(i + 1) % 4])).fold(f64::MAX, f64::min);
    geom::convex(q) && area(q) > 0.08 * w * h && short > 0.12 * w.max(h) && q.iter().all(|p| p[0] > -out && p[1] > -out && p[0] < w + out && p[1] < h + out)
}

/// Moves four sides to where the brightness really falls, at most `reach` points away. Also says
/// which share of every side could be seen.
fn follow(g: &Colour, q: &[P; 4], reach: f64) -> Option<([P; 4], [f64; 4])> {
    let mut lines = [[[0.0; 2]; 2]; 4];
    let mut seen = [0.0; 4];
    let bright = |p: P| -> Option<f32> {
        let (x, y) = (p[0].round() as i64, p[1].round() as i64);
        if x < 0 || y < 0 || x >= g.w as i64 || y >= g.h as i64 {
            return None;
        }
        let c = g.at(x as usize, y as usize);
        Some(c[0].min(c[1]).min(c[2]) * 0.5 + (c[0] + c[1] + c[2]) / 6.0)
    };
    for s in 0..4 {
        let (a, b) = (q[s], q[(s + 1) % 4]);
        let long = dist(a, b);
        // Points to the outside, as the corners go clockwise on the screen
        let out = [(b[1] - a[1]) / long, -(b[0] - a[0]) / long];
        let n = 120;
        let mut hits: Vec<(f64, f64)> = Vec::new();
        for i in 0..n {
            let t = 0.05 + 0.9 * i as f64 / (n - 1) as f64;
            let p = mix(a, b, t);
            let along = |d: f64| bright([p[0] + out[0] * d, p[1] + out[1] * d]);
            // The mean of a few points on both sides, so that one dark line does not count as an edge.
            let mean = |from: f64, sign: f64| {
                let v: Vec<f32> = (1..=4).filter_map(|k| along(from + sign * k as f64 * (reach / 5.0).max(1.0))).collect();
                (v.len() == 4).then(|| v.iter().sum::<f32>() / 4.0)
            };
            let steps = (reach * 2.0) as i64;
            let step = |d: f64| Some(mean(d, -1.0)? - mean(d, 1.0)?);
            let best = (-steps..=steps).filter_map(|k| Some((k as f64 * 0.5, step(k as f64 * 0.5)?))).max_by(|x, y| x.1.total_cmp(&y.1));
            if let Some((d, drop)) = best.filter(|b| b.1 > 0.045) {
                // Between the points: where it is halfway down
                let (l, r) = (step(d - 0.5).unwrap_or(0.0), step(d + 0.5).unwrap_or(0.0));
                let bend = l + r - 2.0 * drop;
                let more = if bend < -1e-5 { (0.25 * (l - r) / bend).clamp(-0.5, 0.5) as f64 } else { 0.0 };
                hits.push((t, d + more));
            }
        }
        let (k, m, good) = straight(&hits, (reach * 0.16).max(0.8))?;
        seen[s] = good as f64 / n as f64;
        let at = |t: f64| {
            let (p, d) = (mix(a, b, t), k * t + m);
            [p[0] + out[0] * d, p[1] + out[1] * d]
        };
        lines[s] = [at(0.0), at(1.0)];
    }
    let mut corners = [[0.0; 2]; 4];
    for s in 0..4 {
        corners[s] = geom::meet(lines[(s + 3) % 4], lines[s])?;
    }
    Some((corners, seen))
}

/// The line that most of the points agree on: slope, start and how many agree.
fn straight(hits: &[(f64, f64)], near: f64) -> Option<(f64, f64, usize)> {
    if hits.len() < 12 {
        return None;
    }
    let mut best = (0.0, 0.0, 0);
    for i in (0..hits.len()).step_by(3) {
        for j in (i + hits.len() / 4..hits.len()).step_by(3) {
            let (a, b) = (hits[i], hits[j]);
            let k = (b.1 - a.1) / (b.0 - a.0);
            let m = a.1 - k * a.0;
            let n = hits.iter().filter(|h| (k * h.0 + m - h.1).abs() < near).count();
            if n > best.2 {
                best = (k, m, n);
            }
        }
    }
    let (mut k, mut m, mut n) = best;
    for _ in 0..3 {
        let good: Vec<&(f64, f64)> = hits.iter().filter(|h| (k * h.0 + m - h.1).abs() < near).collect();
        n = good.len();
        let c = n as f64;
        let (x, y) = (good.iter().map(|h| h.0).sum::<f64>() / c, good.iter().map(|h| h.1).sum::<f64>() / c);
        let xx: f64 = good.iter().map(|h| (h.0 - x).powi(2)).sum();
        let xy: f64 = good.iter().map(|h| (h.0 - x) * (h.1 - y)).sum();
        if xx < 1e-9 {
            break;
        }
        k = xy / xx;
        m = y - k * x;
    }
    Some((k, m, n))
}

/// How large a flat sheet comes out: as fine as on the photo, but not longer than `most`.
pub fn flat_size(corners: &[P; 4], photo: [usize; 2], most: usize) -> [usize; 2] {
    let r = geom::known_paper(geom::proportion(corners, photo));
    let side = |a: usize, b: usize| dist(corners[a], corners[b]);
    let (across, down) = (side(0, 1).max(side(3, 2)), side(0, 3).max(side(1, 2)));
    let long = across.max(down).min(most as f64).max(64.0);
    if r >= 1.0 { [long.round() as usize, (long / r).round() as usize] } else { [(long * r).round() as usize, long.round() as usize] }
}

/// Looks at a part of the photo from straight above.
pub fn lay_flat(photo: &Rgb, corners: &[P; 4], size: [usize; 2]) -> Option<Rgb> {
    let [w, h] = size;
    let (x, y) = (w as f64 - 0.5, h as f64 - 0.5);
    let view = View::between(&[[-0.5, -0.5], [x, -0.5], [x, y], [-0.5, y]], corners)?;
    // Where the photo is finer than the result, several looks per point keep it calm.
    let finer = (area(corners).abs() / (w * h) as f64).sqrt();
    let n = (finer.ceil() as usize).clamp(1, 4);
    let mut out = Grid::new(w, h, [0u8; 3]);
    out.px.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        for (x, p) in row.iter_mut().enumerate() {
            let mut sum = [0f32; 3];
            for i in 0..n * n {
                let off = |k: usize| (k as f64 + 0.5) / n as f64 - 0.5;
                let c = look(photo, view.at([x as f64 + off(i % n), y as f64 + off(i / n)]));
                (0..3).for_each(|k| sum[k] += c[k]);
            }
            *p = sum.map(|v| (v / (n * n) as f32 + 0.5) as u8);
        }
    });
    Some(out)
}

/// The colour between four points.
#[inline]
fn look(g: &Rgb, p: P) -> [f32; 3] {
    let (fx, fy) = (p[0].floor(), p[1].floor());
    let (u, v) = ((p[0] - fx) as f32, (p[1] - fy) as f32);
    let (x, y) = (fx as i64, fy as i64);
    let (a, b, c, d) = (g.near(x, y), g.near(x + 1, y), g.near(x, y + 1), g.near(x + 1, y + 1));
    let m = |i: usize| (a[i] as f32 * (1.0 - u) + b[i] as f32 * u) * (1.0 - v) + (c[i] as f32 * (1.0 - u) + d[i] as f32 * u) * v;
    [m(0), m(1), m(2)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_with_wrong_points() {
        let mut hits: Vec<(f64, f64)> = (0..60).map(|i| i as f64 / 60.0).map(|t| (t, 2.0 * t - 1.0)).collect();
        (0..20).for_each(|i| hits[i * 3].1 = 6.0 - (i * 7 % 20) as f64);
        let (k, m, n) = straight(&hits, 0.8).unwrap();
        assert!((k - 2.0).abs() < 0.3 && (m + 1.0).abs() < 0.3 && n >= 40, "{k} {m} {n}");
    }

    #[test]
    fn laying_flat_what_is_flat_changes_nothing() {
        let g = Grid::from_fn(40, 30, |x, y| [(x * 6) as u8, (y * 8) as u8, 77]);
        let c = [[-0.5, -0.5], [39.5, -0.5], [39.5, 29.5], [-0.5, 29.5]];
        assert_eq!(lay_flat(&g, &c, [40, 30]).unwrap(), g);
    }
}
