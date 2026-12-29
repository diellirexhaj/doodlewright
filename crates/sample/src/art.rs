//! Pencil, ink and crayon on a sheet of paper. Lengths are in millimetres.

use crate::{hash, hills};
use rayon::prelude::*;

/// Points per millimetre.
pub const DOTS: f32 = 10.0;

/// What is on the sheet: colour, and how much of the paper it covers.
#[derive(Clone)]
pub struct Sheet {
    pub w: usize,
    pub h: usize,
    pub ink: Vec<[f32; 4]>,
    /// Inside of closed outlines, where the white of the paper belongs to the drawing.
    pub inside: Vec<bool>,
    /// How far this drawing was moved on purpose, in points.
    pub moved: [f32; 2],
    seed: u64,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tool {
    /// Even and dark
    Ink,
    /// Grey with a little grain
    Pencil,
    /// Coloured, the paper shows through
    Crayon,
    /// Even, for measuring
    Flat,
}

pub type Spot = [f32; 2];

const DARK: [f32; 3] = [0.20, 0.20, 0.23];

impl Sheet {
    pub fn new(mm_w: f32, mm_h: f32, seed: u64) -> Self {
        let (w, h) = ((mm_w * DOTS) as usize, (mm_h * DOTS) as usize);
        Self { w, h, ink: vec![[1.0, 1.0, 1.0, 0.0]; w * h], inside: vec![false; w * h], moved: [0.0; 2], seed }
    }

    pub fn a4(seed: u64) -> Self {
        Self::new(210.0, 297.0, seed)
    }

    /// Colours the points for which `cover` is above 0, in a rectangle.
    fn lay(
        &mut self,
        a: Spot,
        b: Spot,
        tool: Tool,
        colour: [f32; 3],
        cover: impl Fn(f32) -> Vec<[Spot; 2]> + Sync,
        of: impl Fn(&[[Spot; 2]], f32, f32) -> f32 + Sync,
    ) {
        let (w, seed) = (self.w, self.seed);
        let moved = self.moved;
        let lo = |v: f32, m: f32| (v * DOTS + m - 2.0).max(0.0) as usize;
        let hi = |v: f32, m: f32, n: usize| ((v * DOTS + m + 3.0).max(0.0) as usize).min(n);
        let (x0, x1, y0, y1) = (lo(a[0], moved[0]), hi(b[0], moved[0], self.w), lo(a[1], moved[1]), hi(b[1], moved[1], self.h));
        self.ink.par_chunks_mut(w).enumerate().take(y1).skip(y0.min(y1)).for_each(|(y, row)| {
            let near = cover(y as f32 - moved[1]);
            for x in x0..x1.max(x0) {
                let c = of(&near, x as f32 - moved[0], y as f32 - moved[1]).clamp(0.0, 1.0);
                if c <= 0.0 {
                    continue;
                }
                let (fx, fy) = (x as f32, y as f32);
                let k = match tool {
                    Tool::Ink | Tool::Flat => 1.0,
                    Tool::Pencil => 0.72 + 0.28 * hills(fx, fy, 2.2, seed ^ 5),
                    Tool::Crayon => {
                        let g = 0.6 * hills(fx, fy, 3.0, seed ^ 6) + 0.4 * hills(fx, fy, 7.0, seed ^ 8);
                        ((g - 0.24) * 5.0).clamp(0.22, 1.0)
                    }
                };
                let (a, p) = (c * k, &mut row[x]);
                let all = a + p[3] * (1.0 - a);
                (0..3).for_each(|i| p[i] = (colour[i] * a + p[i] * p[3] * (1.0 - a)) / all);
                p[3] = all;
            }
        });
    }

    /// A line through some points, `wide` millimetres thick.
    pub fn line(&mut self, points: &[Spot], wide: f32, tool: Tool, colour: [f32; 3]) {
        let r = wide * 0.5 * DOTS;
        let scaled: Vec<Spot> = points.iter().map(|p| [p[0] * DOTS, p[1] * DOTS]).collect();
        let (a, b) = bounds(points, wide);
        // Rows only look at the pieces that are near.
        let row = |y: f32| scaled.windows(2).map(|s| [s[0], s[1]]).filter(|[p, q]| y >= p[1].min(q[1]) - r - 1.0 && y <= p[1].max(q[1]) + r + 1.0).collect();
        let near = |pieces: &[[Spot; 2]], x: f32, y: f32| {
            let mut best = f32::MAX;
            for &[p, q] in pieces {
                let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
                let t = (((x - p[0]) * dx + (y - p[1]) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
                best = best.min((x - p[0] - t * dx).hypot(y - p[1] - t * dy));
            }
            r + 0.5 - best
        };
        self.lay(a, b, tool, colour, row, near);
    }

    /// Fills an outline with colour, a little uneven at the edge, as with a crayon.
    pub fn fill(&mut self, points: &[Spot], tool: Tool, colour: [f32; 3]) {
        let scaled: Vec<Spot> = points.iter().map(|p| [p[0] * DOTS, p[1] * DOTS]).collect();
        let (a, b) = bounds(points, 0.0);
        let row = |y: f32| (0..scaled.len()).map(|i| [scaled[i], scaled[(i + 1) % scaled.len()]]).filter(|[a, b]| (a[1] > y) != (b[1] > y)).collect();
        self.lay(a, b, tool, colour, row, |sides, x, y| if crossed(sides, x, y) { 1.0 } else { 0.0 });
    }

    /// Remembers that the inside of an outline belongs to the drawing.
    pub fn body(&mut self, points: &[Spot]) {
        let scaled: Vec<Spot> = points.iter().map(|p| [p[0] * DOTS + self.moved[0], p[1] * DOTS + self.moved[1]]).collect();
        let (w, h) = (self.w, self.h);
        let reach = |i: usize, n: usize| {
            let all = || scaled.iter().map(|p| p[i]);
            (all().fold(f32::MAX, f32::min).max(0.0) as usize, ((all().fold(0.0, f32::max) + 2.0) as usize).min(n))
        };
        let ((x0, x1), (y0, y1)) = (reach(0, w), reach(1, h));
        self.inside.par_chunks_mut(w).enumerate().take(y1).skip(y0).for_each(|(y, row)| {
            let y = y as f32;
            let sides: Vec<[Spot; 2]> =
                (0..scaled.len()).map(|i| [scaled[i], scaled[(i + 1) % scaled.len()]]).filter(|[a, b]| (a[1] > y) != (b[1] > y)).collect();
            for x in x0..x1 {
                row[x] |= crossed(&sides, x as f32, y);
            }
        });
    }

    /// A closed outline by hand: filled if a colour is given, then drawn.
    pub fn shape(&mut self, points: &[Spot], fill: Option<[f32; 3]>, wide: f32, tool: Tool) {
        let mut closed = shaky(points, self.seed ^ points.len() as u64 ^ (points[0][0] * 10.0) as u64);
        closed.push(closed[0]);
        self.body(&closed);
        if let Some(c) = fill {
            self.fill(&closed, Tool::Crayon, c);
        }
        self.line(&closed, wide, tool, DARK);
    }

    pub fn stroke(&mut self, points: &[Spot], wide: f32, tool: Tool, colour: [f32; 3]) {
        let line = shaky(points, self.seed ^ (points[0][1] * 10.0) as u64);
        self.line(&line, wide, tool, colour);
    }

    /// The perfect cut-out: colour and solidness, with the white of the paper where it belongs.
    pub fn answer(&self) -> Vec<[f32; 4]> {
        let one = |(p, inside): (&[f32; 4], &bool)| {
            if *inside {
                let c = |i: usize| p[i] * p[3] + 1.0 - p[3];
                [c(0), c(1), c(2), 1.0]
            } else {
                *p
            }
        };
        self.ink.iter().zip(&self.inside).map(one).collect()
    }
}

fn bounds(points: &[Spot], more: f32) -> (Spot, Spot) {
    let f = |i: usize| points.iter().map(move |p| p[i]);
    let lo = |i: usize| f(i).fold(f32::MAX, f32::min) - more;
    let hi = |i: usize| f(i).fold(f32::MIN, f32::max) + more;
    ([lo(0), lo(1)], [hi(0), hi(1)])
}

/// Is a place inside of an outline whose sides at this height are known?
fn crossed(sides: &[[Spot; 2]], x: f32, y: f32) -> bool {
    sides.iter().filter(|[a, b]| x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0]).count() % 2 == 1
}

/// Lines by hand are never quite straight.
fn shaky(points: &[Spot], seed: u64) -> Vec<Spot> {
    let wave = |v: f32, k: u64| (hills(v, 0.5, 9.0, seed ^ k) - 0.5) * 0.9;
    points.iter().enumerate().map(|(i, p)| [p[0] + wave(i as f32, 1), p[1] + wave(i as f32, 2)]).collect()
}

pub fn oval(x: f32, y: f32, rx: f32, ry: f32) -> Vec<Spot> {
    (0..72).map(|i| i as f32 / 72.0 * std::f32::consts::TAU).map(|t| [x + rx * t.cos(), y + ry * t.sin()]).collect()
}

/// A smooth line through a few points.
pub fn curve(points: &[Spot]) -> Vec<Spot> {
    let n = points.len();
    let mut out = Vec::new();
    for i in 0..n - 1 {
        let p = |k: i64| points[(i as i64 + k).clamp(0, n as i64 - 1) as usize];
        let (a, b, c, d) = (p(-1), p(0), p(1), p(2));
        for s in 0..10 {
            let t = s as f32 / 10.0;
            let f = |i: usize| {
                0.5 * (2.0 * b[i]
                    + (c[i] - a[i]) * t
                    + (2.0 * a[i] - 5.0 * b[i] + 4.0 * c[i] - d[i]) * t * t
                    + (3.0 * b[i] - a[i] - 3.0 * c[i] + d[i]) * t * t * t)
            };
            out.push([f(0), f(1)]);
        }
    }
    out.push(points[n - 1]);
    out
}

const RED: [f32; 3] = [0.86, 0.22, 0.18];
const BLUE: [f32; 3] = [0.15, 0.38, 0.78];
const GREEN: [f32; 3] = [0.22, 0.62, 0.27];
const YELLOW: [f32; 3] = [0.97, 0.78, 0.12];
const ORANGE: [f32; 3] = [0.95, 0.50, 0.12];
const BROWN: [f32; 3] = [0.50, 0.32, 0.18];

/// One step of a walking knight with a paper-white face. The head and the body bob, the feet reach
/// the same ground, and every sheet has the drawing at another place.
pub fn walk(step: usize, steps: usize) -> Sheet {
    let r = |k: i64| hash(step as i64, k, 31) * 2.0 - 1.0;
    let mut s = Sheet::a4(500 + step as u64);
    s.moved = [(90.0 * r(0)).round(), (110.0 * r(1)).round()];
    knight(&mut s, step as f32 / steps as f32);
    s
}

/// Draws the knight at a place of the walk between 0 and 1.
pub fn knight(s: &mut Sheet, phase: f32) {
    use std::f32::consts::TAU;
    let t = phase * TAU;
    let ground = 226.0;
    let bob = 2.6 * (2.0 * t).cos();
    let (hip, neck) = ([104.0, 168.0 + bob], [105.0, 116.0 + bob]);
    // A foot is on the ground for half of the time and swings forward for the other half.
    let foot = |p: f32| {
        let p = p.rem_euclid(1.0);
        if p < 0.5 { [hip[0] + 27.0 - 108.0 * p, ground - 5.5] } else { [hip[0] - 27.0 + 108.0 * (p - 0.5), ground - 5.5 - 15.0 * ((p - 0.5) * TAU).sin()] }
    };
    let leg = |s: &mut Sheet, p: f32, far: bool| {
        let f = foot(p);
        let knee = [(hip[0] + f[0]) * 0.5 + 8.0, (hip[1] + f[1]) * 0.5];
        s.line(&curve(&[hip, knee, f]), 9.5, Tool::Flat, DARK);
        s.line(&curve(&[hip, knee, f]), 6.5, Tool::Crayon, if far { [0.42, 0.44, 0.52] } else { [0.60, 0.63, 0.72] });
        let shoe = [
            [f[0] - 7.0, f[1] - 5.0],
            [f[0] + 4.0, f[1] - 5.0],
            [f[0] + 13.0, f[1] + 0.5],
            [f[0] + 13.5, f[1] + 5.0],
            [f[0] - 7.5, f[1] + 5.0],
            [f[0] - 7.0, f[1] - 5.0],
        ];
        s.shape(&dense(&shoe), Some(BLUE), 1.5, Tool::Pencil);
    };
    let arm = |s: &mut Sheet, p: f32, far: bool| {
        let a = 0.65 * (p * TAU).cos();
        let shoulder = [neck[0], neck[1] + 13.0];
        let hand = [shoulder[0] + 38.0 * a.sin() + 6.0, shoulder[1] + 38.0 * a.cos()];
        let elbow = [(shoulder[0] + hand[0]) * 0.5 - 6.0, (shoulder[1] + hand[1]) * 0.5 + 2.0];
        s.line(&curve(&[shoulder, elbow, hand]), 8.5, Tool::Flat, DARK);
        s.line(&curve(&[shoulder, elbow, hand]), 5.6, Tool::Crayon, if far { [0.62, 0.15, 0.13] } else { RED });
        s.shape(&oval(hand[0], hand[1], 5.2, 5.0), None, 1.4, Tool::Pencil);
    };
    arm(s, phase + 0.5, true);
    leg(s, phase + 0.5, true);
    // Cape
    let sway = 6.0 * (t + 0.8).sin();
    let cape = curve(&[
        [neck[0] - 9.0, neck[1] + 4.0],
        [neck[0] - 30.0, neck[1] + 26.0],
        [neck[0] - 40.0 + sway, neck[1] + 52.0],
        [neck[0] - 24.0 + sway * 0.6, neck[1] + 55.0],
        [neck[0] - 8.0, neck[1] + 46.0],
    ]);
    s.shape(&cape, Some(GREEN), 1.6, Tool::Pencil);
    leg(s, phase, false);
    let body = curve(&[
        [neck[0] - 14.0, neck[1] + 3.0],
        [neck[0] + 14.0, neck[1] + 3.0],
        [hip[0] + 20.0, hip[1] - 14.0],
        [hip[0] + 17.0, hip[1] + 6.0],
        [hip[0] - 17.0, hip[1] + 6.0],
        [hip[0] - 18.0, hip[1] - 14.0],
        [neck[0] - 14.0, neck[1] + 3.0],
    ]);
    s.shape(&body, Some(RED), 1.7, Tool::Pencil);
    s.stroke(&curve(&[[hip[0] - 18.0, hip[1] - 9.0], [hip[0], hip[1] - 6.0], [hip[0] + 19.0, hip[1] - 9.0]]), 4.0, Tool::Crayon, YELLOW);
    // Head with a helmet and a white face
    let head = [neck[0] + 2.0, neck[1] - 24.0];
    s.shape(&oval(head[0], head[1], 25.0, 27.0), None, 1.8, Tool::Pencil);
    let helmet = curve(&[
        [head[0] - 26.0, head[1] - 3.0],
        [head[0] - 21.0, head[1] - 22.0],
        [head[0], head[1] - 31.0],
        [head[0] + 20.0, head[1] - 22.0],
        [head[0] + 26.0, head[1] - 4.0],
        [head[0], head[1] - 9.0],
        [head[0] - 26.0, head[1] - 3.0],
    ]);
    s.shape(&helmet, Some([0.62, 0.66, 0.74]), 1.7, Tool::Pencil);
    let plume = curve(&[
        [head[0], head[1] - 31.0],
        [head[0] - 8.0, head[1] - 46.0 - sway * 0.3],
        [head[0] - 26.0, head[1] - 46.0 + sway * 0.4],
        [head[0] - 18.0, head[1] - 34.0],
        [head[0], head[1] - 30.0],
    ]);
    s.shape(&plume, Some(ORANGE), 1.5, Tool::Pencil);
    for x in [5.0, 17.0] {
        s.line(&[[head[0] + x, head[1] + 1.0], [head[0] + x, head[1] + 5.0]], 3.6, Tool::Ink, DARK);
    }
    s.stroke(&curve(&[[head[0] + 1.0, head[1] + 13.0], [head[0] + 9.0, head[1] + 17.0], [head[0] + 18.0, head[1] + 12.0]]), 1.6, Tool::Ink, DARK);
    arm(s, phase, false);
}

/// Many points along straight sides, so that they can shake.
fn dense(points: &[Spot]) -> Vec<Spot> {
    points.windows(2).flat_map(|s| (0..8).map(|i| i as f32 / 8.0).map(|t| [s[0][0] + (s[1][0] - s[0][0]) * t, s[0][1] + (s[1][1] - s[0][1]) * t])).collect()
}

/// A page with eight things of different size.
pub fn doodles() -> Sheet {
    let mut s = Sheet::new(297.0, 210.0, 900);
    // Star
    let star = |x: f32, y: f32, r: f32| -> Vec<Spot> {
        let p: Vec<Spot> = (0..=10)
            .map(|i| (i as f32 / 10.0 * std::f32::consts::TAU - 1.57, if i % 2 == 0 { r } else { r * 0.45 }))
            .map(|(a, r)| [x + r * a.cos(), y + r * a.sin()])
            .collect();
        dense(&p)
    };
    s.shape(&star(42.0, 45.0, 24.0), Some(YELLOW), 1.6, Tool::Pencil);
    // House with a white wall
    s.shape(&dense(&[[92.0, 42.0], [142.0, 42.0], [142.0, 84.0], [92.0, 84.0], [92.0, 42.0]]), None, 1.6, Tool::Pencil);
    s.shape(&dense(&[[84.0, 43.0], [117.0, 16.0], [150.0, 43.0], [84.0, 43.0]]), Some(RED), 1.6, Tool::Pencil);
    s.shape(&dense(&[[112.0, 84.0], [112.0, 62.0], [125.0, 62.0], [125.0, 84.0], [112.0, 84.0]]), Some(BROWN), 1.4, Tool::Pencil);
    s.shape(&dense(&[[97.0, 50.0], [107.0, 50.0], [107.0, 60.0], [97.0, 60.0], [97.0, 50.0]]), Some([0.55, 0.78, 0.95]), 1.3, Tool::Pencil);
    // Tree
    s.shape(&dense(&[[186.0, 92.0], [188.0, 60.0], [198.0, 60.0], [200.0, 92.0], [186.0, 92.0]]), Some(BROWN), 1.5, Tool::Pencil);
    let crown: Vec<Spot> = (0..90)
        .map(|i| i as f32 / 90.0 * std::f32::consts::TAU)
        .map(|a| (a, 22.0 + 2.4 * (a * 8.0).sin()))
        .map(|(a, r)| [193.0 + r * a.cos(), 40.0 + r * a.sin()])
        .collect();
    s.shape(&crown, Some(GREEN), 1.6, Tool::Pencil);
    // Fish
    s.shape(&dense(&[[262.0, 36.0], [279.0, 24.0], [277.0, 38.0], [280.0, 53.0], [262.0, 41.0]]), Some(ORANGE), 1.5, Tool::Pencil);
    s.shape(&oval(246.0, 38.0, 20.0, 12.0), Some(ORANGE), 1.6, Tool::Pencil);
    s.line(&oval(236.0, 35.0, 1.2, 1.2), 1.6, Tool::Ink, DARK);
    // Ghost, all paper, with eyes that do not touch its outline
    let ghost = curve(&[
        [28.0, 168.0],
        [27.0, 128.0],
        [48.0, 108.0],
        [69.0, 128.0],
        [70.0, 168.0],
        [62.0, 160.0],
        [55.0, 169.0],
        [48.0, 160.0],
        [41.0, 169.0],
        [34.0, 160.0],
        [28.0, 168.0],
    ]);
    s.shape(&ghost, None, 1.7, Tool::Pencil);
    for x in [42.0, 55.0] {
        s.fill(&oval(x, 130.0, 3.0, 4.4), Tool::Ink, DARK);
    }
    s.fill(&oval(49.0, 144.0, 3.4, 5.0), Tool::Ink, DARK);
    // Mushroom
    s.shape(&curve(&[[108.0, 146.0], [106.0, 172.0], [126.0, 172.0], [123.0, 146.0], [108.0, 146.0]]), None, 1.6, Tool::Pencil);
    s.shape(
        &curve(&[[90.0, 147.0], [96.0, 122.0], [116.0, 112.0], [136.0, 123.0], [142.0, 147.0], [116.0, 150.0], [90.0, 147.0]]),
        Some(RED),
        1.6,
        Tool::Pencil,
    );
    // Slime
    s.shape(
        &curve(&[[164.0, 172.0], [168.0, 146.0], [190.0, 132.0], [211.0, 146.0], [216.0, 172.0], [190.0, 176.0], [164.0, 172.0]]),
        Some([0.55, 0.82, 0.38]),
        1.7,
        Tool::Pencil,
    );
    for x in [180.0, 200.0] {
        s.line(&[[x, 150.0], [x, 156.0]], 3.4, Tool::Ink, DARK);
    }
    // Key, only lines: its ring is a hole that is closed
    s.shape(&oval(246.0, 138.0, 10.0, 10.0), None, 2.4, Tool::Ink);
    s.stroke(&dense(&[[246.0, 148.0], [246.0, 180.0], [256.0, 180.0]]), 2.4, Tool::Ink, DARK);
    s.stroke(&dense(&[[246.0, 171.0], [254.0, 171.0]]), 2.4, Tool::Ink, DARK);
    s
}

/// Where the things of [`doodles`] are, in reading order: left, top, right, bottom in millimetres.
pub const DOODLES: [[f32; 4]; 8] = [
    [19.0, 21.0, 66.0, 65.0],
    [83.0, 15.0, 151.0, 85.0],
    [168.0, 15.0, 218.0, 93.0],
    [225.0, 23.0, 281.0, 54.0],
    [26.0, 107.0, 71.0, 170.0],
    [88.0, 110.0, 143.0, 174.0],
    [162.0, 130.0, 217.0, 177.0],
    [235.0, 127.0, 257.0, 182.0],
];
