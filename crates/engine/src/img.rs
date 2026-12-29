//! Pictures as plain lists of points, and the few things that are done to them.

use rayon::prelude::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Grid<T> {
    pub w: usize,
    pub h: usize,
    pub px: Vec<T>,
}

pub type Rgb = Grid<[u8; 3]>;
/// Red, green, blue and how solid a point is, not multiplied with each other.
pub type Rgba = Grid<[u8; 4]>;
pub type Plane = Grid<f32>;
pub type Colour = Grid<[f32; 3]>;

impl<T: Copy + Send + Sync> Grid<T> {
    pub fn new(w: usize, h: usize, v: T) -> Self {
        Self { w, h, px: vec![v; w * h] }
    }

    pub fn from_fn(w: usize, h: usize, f: impl Fn(usize, usize) -> T + Sync) -> Self {
        let mut px = Vec::with_capacity(w * h);
        (0..w * h).into_par_iter().with_min_len(4096).map(|i| f(i % w, i / w)).collect_into_vec(&mut px);
        Self { w, h, px }
    }

    pub fn map<U: Copy + Send + Sync>(&self, f: impl Fn(T) -> U + Sync) -> Grid<U> {
        let mut px = Vec::with_capacity(self.px.len());
        self.px.par_iter().with_min_len(4096).map(|v| f(*v)).collect_into_vec(&mut px);
        Grid { w: self.w, h: self.h, px }
    }

    #[inline]
    pub fn at(&self, x: usize, y: usize) -> T {
        self.px[y * self.w + x]
    }

    /// The nearest point, also for places outside.
    #[inline]
    pub fn near(&self, x: i64, y: i64) -> T {
        self.at(x.clamp(0, self.w as i64 - 1) as usize, y.clamp(0, self.h as i64 - 1) as usize)
    }

    pub fn long(&self) -> usize {
        self.w.max(self.h)
    }

    /// Turned to the right by a quarter, `n` times.
    pub fn turned(&self, n: u8) -> Self {
        let (w, h) = (self.w, self.h);
        match n % 4 {
            0 => self.clone(),
            1 => Self::from_fn(h, w, |x, y| self.at(y, h - 1 - x)),
            2 => Self::from_fn(w, h, |x, y| self.at(w - 1 - x, h - 1 - y)),
            _ => Self::from_fn(h, w, |x, y| self.at(w - 1 - y, x)),
        }
    }

    pub fn cropped(&self, x: usize, y: usize, w: usize, h: usize) -> Self {
        let mut px = Vec::with_capacity(w * h);
        for r in y..y + h {
            px.extend_from_slice(&self.px[r * self.w + x..][..w]);
        }
        Self { w, h, px }
    }
}

/// Things that can be averaged.
pub trait Mean: Copy + Send + Sync + 'static {
    type Sum: Copy + Send + Sync;
    const ZERO: Self::Sum;
    fn add(sum: &mut Self::Sum, v: Self, k: f32);
    fn done(sum: Self::Sum, k: f32) -> Self;
}

impl Mean for f32 {
    type Sum = f32;
    const ZERO: f32 = 0.0;
    fn add(sum: &mut f32, v: f32, k: f32) {
        *sum += v * k;
    }
    fn done(sum: f32, k: f32) -> f32 {
        sum / k
    }
}

impl Mean for [f32; 3] {
    type Sum = [f32; 3];
    const ZERO: [f32; 3] = [0.0; 3];
    fn add(sum: &mut [f32; 3], v: [f32; 3], k: f32) {
        (0..3).for_each(|i| sum[i] += v[i] * k);
    }
    fn done(sum: [f32; 3], k: f32) -> [f32; 3] {
        sum.map(|v| v / k)
    }
}

impl Mean for [u8; 3] {
    type Sum = [f32; 3];
    const ZERO: [f32; 3] = [0.0; 3];
    fn add(sum: &mut [f32; 3], v: [u8; 3], k: f32) {
        (0..3).for_each(|i| sum[i] += v[i] as f32 * k);
    }
    fn done(sum: [f32; 3], k: f32) -> [u8; 3] {
        sum.map(|v| (v / k + 0.5) as u8)
    }
}

/// Colours count as much as they are solid, so that nothing bleeds in from see-through points.
impl Mean for [u8; 4] {
    type Sum = [f32; 4];
    const ZERO: [f32; 4] = [0.0; 4];
    fn add(sum: &mut [f32; 4], v: [u8; 4], k: f32) {
        let a = v[3] as f32 * k;
        (0..3).for_each(|i| sum[i] += v[i] as f32 * a);
        sum[3] += a;
    }
    fn done(sum: [f32; 4], k: f32) -> [u8; 4] {
        let a = sum[3] / k;
        if a < 0.5 {
            return [0; 4];
        }
        let c = |i: usize| (sum[i] / sum[3] + 0.5).min(255.0) as u8;
        [c(0), c(1), c(2), (a + 0.5).min(255.0) as u8]
    }
}

/// Makes a picture smaller. Every new point is the average of the area that it covers.
pub fn smaller<T: Mean>(g: &Grid<T>, w: usize, h: usize) -> Grid<T> {
    let (w, h) = (w.clamp(1, g.w), h.clamp(1, g.h));
    if (w, h) == (g.w, g.h) {
        return g.clone();
    }
    let parts = |n: usize, from: usize| -> Vec<(usize, Vec<f32>)> {
        let k = from as f64 / n as f64;
        (0..n)
            .map(|i| {
                let (a, b) = (i as f64 * k, (i + 1) as f64 * k);
                let first = a as usize;
                let last = (b.ceil() as usize).min(from).max(first + 1);
                (first, (first..last).map(|j| (b.min(j as f64 + 1.0) - a.max(j as f64)).max(0.0) as f32).collect())
            })
            .collect()
    };
    let (xs, ys) = (parts(w, g.w), parts(h, g.h));
    let row = |(y0, wy): &(usize, Vec<f32>)| -> Vec<T> {
        let of = |(x0, wx): &(usize, Vec<f32>)| {
            let (mut sum, mut all) = (T::ZERO, 0.0);
            for (j, ky) in wy.iter().enumerate() {
                let row = &g.px[(y0 + j) * g.w + x0..];
                for (i, kx) in wx.iter().enumerate() {
                    T::add(&mut sum, row[i], kx * ky);
                    all += kx * ky;
                }
            }
            T::done(sum, all)
        };
        xs.iter().map(of).collect()
    };
    let rows: Vec<Vec<T>> = ys.par_iter().map(row).collect();
    Grid { w, h, px: rows.concat() }
}

/// Fits a picture into a square. Never makes it larger.
pub fn fitted<T: Mean>(g: &Grid<T>, side: usize) -> Grid<T> {
    let long = g.long();
    if long <= side {
        return g.clone();
    }
    let s = |v: usize| ((v * side + long / 2) / long).max(1);
    smaller(g, s(g.w), s(g.h))
}

/// Softens with a bell curve.
pub fn soft<T: Mean>(g: &Grid<T>, sigma: f32) -> Grid<T> {
    if sigma <= 0.0 {
        return g.clone();
    }
    let r = (sigma * 2.8).ceil() as i64;
    let k: Vec<f32> = (-r..=r).map(|i| (-0.5 * (i as f32 / sigma).powi(2)).exp()).collect();
    let all: f32 = k.iter().sum();
    let sum = |f: &dyn Fn(i64) -> T| {
        let mut s = T::ZERO;
        k.iter().enumerate().for_each(|(i, k)| T::add(&mut s, f(i as i64 - r), *k));
        T::done(s, all)
    };
    let rows = Grid::from_fn(g.w, g.h, |x, y| sum(&|d| g.near(x as i64 + d, y as i64)));
    Grid::from_fn(g.w, g.h, |x, y| sum(&|d| rows.near(x as i64, y as i64 + d)))
}

/// The largest (or, turned around, the smallest) value in a square around each point.
pub fn largest(g: &Plane, r: usize) -> Plane {
    pass(&pass(g, r, f32::max), r, f32::max)
}

pub fn smallest(g: &Plane, r: usize) -> Plane {
    pass(&pass(g, r, f32::min), r, f32::min)
}

/// One direction, after van Herk: the time does not depend on `r`. The result lies on its side, so
/// that two passes put it upright again.
fn pass(g: &Plane, r: usize, pick: fn(f32, f32) -> f32) -> Plane {
    let (w, h, n) = (g.w, g.h, 2 * r + 1);
    let edge = g.px.first().map_or(0.0, |_| if pick(0.0, 1.0) == 1.0 { f32::MIN } else { f32::MAX });
    let rows: Vec<Vec<f32>> = (0..h)
        .into_par_iter()
        .map(|y| {
            let mut line = vec![edge; w + 2 * r];
            line[r..r + w].copy_from_slice(&g.px[y * w..][..w]);
            let len = line.len();
            let (mut left, mut right) = (line.clone(), line.clone());
            for i in 1..len {
                if i % n != 0 {
                    left[i] = pick(left[i], left[i - 1]);
                }
            }
            for i in (0..len - 1).rev() {
                if (i + 1) % n != 0 {
                    right[i] = pick(right[i], right[i + 1]);
                }
            }
            (0..w).map(|x| pick(right[x], left[x + 2 * r])).collect()
        })
        .collect();
    Grid::from_fn(h, w, |x, y| rows[x][y])
}

/// The distance of every point to the nearest one that is set. After Felzenszwalb and Huttenlocher.
pub fn distance(w: usize, h: usize, set: impl Fn(usize) -> bool + Sync) -> Plane {
    const FAR: f32 = 1e12;
    let line = |f: &[f32], out: &mut Vec<f32>, v: &mut Vec<usize>, z: &mut Vec<f32>| {
        let n = f.len();
        v.clear();
        z.clear();
        for q in 0..n {
            if f[q] >= FAR {
                continue;
            }
            let s = loop {
                let Some(&p) = v.last() else { break f32::MIN };
                let s = ((f[q] + (q * q) as f32) - (f[p] + (p * p) as f32)) / (2.0 * (q - p) as f32);
                if s > z[v.len() - 1] {
                    break s;
                }
                v.pop();
                z.pop();
            };
            v.push(q);
            z.push(s);
        }
        out.clear();
        if v.is_empty() {
            out.resize(n, FAR);
            return;
        }
        let mut k = 0;
        for q in 0..n {
            while k + 1 < v.len() && z[k + 1] < q as f32 {
                k += 1;
            }
            let d = q as f32 - v[k] as f32;
            out.push(d * d + f[v[k]]);
        }
    };
    let across = |g: Plane| {
        let rows: Vec<Vec<f32>> =
            g.px.par_chunks(g.w)
                .map_init(
                    || (Vec::new(), Vec::new()),
                    |(v, z), row| {
                        let mut out = Vec::with_capacity(row.len());
                        line(row, &mut out, v, z);
                        out
                    },
                )
                .collect();
        Grid::from_fn(g.h, g.w, |x, y| rows[x][y])
    };
    if w == 0 || h == 0 {
        return Grid::default();
    }
    let start = Grid::from_fn(w, h, |x, y| if set(y * w + x) { 0.0 } else { FAR });
    across(across(start)).map(|v| v.sqrt())
}

/// One connected area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x0: u32,
    pub y0: u32,
    /// The last column and row, so an area of one point has the same as first and last.
    pub x1: u32,
    pub y1: u32,
    pub count: u32,
    /// Any one of its points.
    pub at: [u32; 2],
}

impl Area {
    pub fn w(&self) -> u32 {
        self.x1 - self.x0 + 1
    }
    pub fn h(&self) -> u32 {
        self.y1 - self.y0 + 1
    }
}

/// Numbers all connected areas from 1. Points that are not set stay 0. `corners` also connects
/// points that only touch with a corner.
pub fn areas(w: usize, h: usize, corners: bool, set: impl Fn(usize) -> bool + Sync) -> (Grid<u32>, Vec<Area>) {
    let mut labels: Vec<u32> = vec![0; w * h];
    let mut parent: Vec<u32> = vec![0];
    fn root(p: &mut [u32], mut i: u32) -> u32 {
        while p[i as usize] != i {
            p[i as usize] = p[p[i as usize] as usize];
            i = p[i as usize];
        }
        i
    }
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !set(i) {
                continue;
            }
            let mut mine = 0;
            let mut join = |n: u32, parent: &mut Vec<u32>| {
                if n != 0 {
                    let r = root(parent, n);
                    if mine == 0 {
                        mine = r;
                    } else if r != mine {
                        let (lo, hi) = (mine.min(r), mine.max(r));
                        parent[hi as usize] = lo;
                        mine = lo;
                    }
                }
            };
            if x > 0 {
                join(labels[i - 1], &mut parent);
            }
            if y > 0 {
                join(labels[i - w], &mut parent);
                if corners && x > 0 {
                    join(labels[i - w - 1], &mut parent);
                }
                if corners && x + 1 < w {
                    join(labels[i - w + 1], &mut parent);
                }
            }
            if mine == 0 {
                mine = parent.len() as u32;
                parent.push(mine);
            }
            labels[i] = mine;
        }
    }
    let mut number = vec![0u32; parent.len()];
    let mut all: Vec<Area> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if labels[i] == 0 {
                continue;
            }
            let r = root(&mut parent, labels[i]) as usize;
            let (xx, yy) = (x as u32, y as u32);
            if number[r] == 0 {
                all.push(Area { x0: xx, y0: yy, x1: xx, y1: yy, count: 0, at: [xx, yy] });
                number[r] = all.len() as u32;
            }
            labels[i] = number[r];
            let a = &mut all[number[r] as usize - 1];
            a.x0 = a.x0.min(xx);
            a.x1 = a.x1.max(xx);
            a.y1 = yy;
            a.count += 1;
        }
    }
    (Grid { w, h, px: labels }, all)
}

/// The value below which a share `q` of all values lies.
pub fn quantile(v: &mut [f32], q: f64) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    let k = ((v.len() - 1) as f64 * q).round() as usize;
    *v.select_nth_unstable_by(k, f32::total_cmp).1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_four_times_changes_nothing() {
        let g = Grid::from_fn(5, 3, |x, y| y * 5 + x);
        let once = g.turned(1);
        assert_eq!((once.w, once.h), (3, 5));
        // The lower left corner comes to the top.
        assert_eq!(once.at(0, 0), 10);
        assert_eq!(once.turned(3), g);
        assert_eq!(once.turned(1), g.turned(2));
    }

    #[test]
    fn a_smaller_picture_keeps_its_average() {
        let g = Grid::from_fn(100, 70, |x, y| (x * y) as f32);
        let s = smaller(&g, 33, 21);
        let mean = |g: &Plane| g.px.iter().sum::<f32>() / g.px.len() as f32;
        assert!((mean(&g) / mean(&s) - 1.0).abs() < 1e-3);
        assert_eq!((fitted(&g, 50).w, fitted(&g, 50).h), (50, 35));
    }

    #[test]
    fn see_through_points_do_not_colour_their_neighbours() {
        let g = Rgba { w: 2, h: 1, px: vec![[200, 10, 10, 255], [0, 255, 0, 0]] };
        assert_eq!(smaller(&g, 1, 1).px, [[200, 10, 10, 128]]);
    }

    #[test]
    fn distances_are_exact() {
        let (w, h) = (31, 23);
        let set = [(4usize, 5usize), (20, 17), (30, 0)];
        let d = distance(w, h, |i| set.contains(&(i % w, i / w)));
        for y in 0..h {
            for x in 0..w {
                let want = set.iter().map(|s| (s.0 as f32 - x as f32).hypot(s.1 as f32 - y as f32)).fold(f32::MAX, f32::min);
                assert!((d.at(x, y) - want).abs() < 1e-3);
            }
        }
        assert!(distance(4, 4, |_| false).px.iter().all(|v| *v > 1e5));
    }

    #[test]
    fn the_largest_value_around() {
        let g = Grid::from_fn(17, 9, |x, y| ((x * 7 + y * 13) % 11) as f32);
        for r in [1usize, 2, 4] {
            let (big, small) = (largest(&g, r), smallest(&g, r));
            for y in 0..9i64 {
                for x in 0..17i64 {
                    let r = r as i64;
                    let all = (-r..=r).flat_map(|a| (-r..=r).map(move |b| (x + a, y + b))).filter(|(a, b)| (0..17).contains(a) && (0..9).contains(b));
                    let all: Vec<f32> = all.map(|(a, b)| g.at(a as usize, b as usize)).collect();
                    assert_eq!(big.at(x as usize, y as usize), all.iter().copied().fold(f32::MIN, f32::max));
                    assert_eq!(small.at(x as usize, y as usize), all.iter().copied().fold(f32::MAX, f32::min));
                }
            }
        }
    }

    #[test]
    fn areas_are_counted_and_measured() {
        let text = ["##..#", "..##.", "#....", "#.###"];
        let set = |i: usize| text[i / 5].as_bytes()[i % 5] == b'#';
        let (g, all) = areas(5, 4, false, set);
        assert_eq!(all.len(), 5);
        assert_eq!(g.at(0, 3), g.at(0, 2));
        let (_, all) = areas(5, 4, true, set);
        assert_eq!(all.len(), 3);
        assert_eq!((all[0].w(), all[0].h(), all[0].count), (5, 2, 5));
    }
}
