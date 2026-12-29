//! Takes the photo: the view from an angle, the table, light, shadow, blur, noise and JPEG.

use crate::art::Sheet;
use crate::{hash, hills};
use rayon::prelude::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Table {
    Wood,
    Dark,
    Cloth,
    /// The camera is so close that nothing but paper is on the photo.
    None,
}

#[derive(Clone, Debug)]
pub struct Shot {
    pub size: [usize; 2],
    /// Angles in radians
    pub tilt: f32,
    pub pan: f32,
    pub roll: f32,
    /// How much of the photo the sheet reaches over
    pub fill: f32,
    pub table: Table,
    /// How strong the red, green and blue part of the light is
    pub light: [f32; 3],
    /// How much darker the far side is
    pub falloff: f32,
    /// Middle x and y and size as a share of the sheet, and how much light it takes
    pub shadow: Option<[f32; 4]>,
    /// Width of the edge of the shadow, as a share of the sheet
    pub penumbra: f32,
    pub blur: f32,
    pub noise: f32,
    pub quality: u8,
    pub seed: u64,
}

impl Default for Shot {
    fn default() -> Self {
        Self {
            size: [3000, 4000],
            tilt: 0.0,
            pan: 0.0,
            roll: 0.0,
            fill: 0.9,
            table: Table::Wood,
            light: [0.86, 0.74, 0.56],
            falloff: 0.35,
            shadow: Some([0.8, 1.0, 0.55, 0.4]),
            penumbra: 0.16,
            blur: 1.2,
            noise: 0.012,
            quality: 90,
            seed: 1,
        }
    }
}

pub struct Photo {
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<[u8; 3]>,
    /// Where the corners of the sheet are: top left, top right, bottom right, bottom left
    pub corners: [[f64; 2]; 4],
    pub quality: u8,
    to_photo: [[f64; 3]; 3],
}

impl Photo {
    /// Where a point of the sheet is on the photo.
    pub fn at(&self, p: [f64; 2]) -> [f64; 2] {
        carry(&self.to_photo, p)
    }

    pub fn jpeg(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let flat = self.rgb.as_flattened();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, self.quality)
            .encode(flat, self.w as u32, self.h as u32, image::ExtendedColorType::Rgb8)
            .expect("a picture in memory can be written");
        out
    }
}

fn carry(m: &[[f64; 3]; 3], p: [f64; 2]) -> [f64; 2] {
    let r = |i: usize| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2];
    [r(0) / r(2), r(1) / r(2)]
}

fn inverse(m: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let c = |a: usize, b: usize, i: usize, j: usize| m[a][i] * m[b][j] - m[a][j] * m[b][i];
    let det = m[0][0] * c(1, 2, 1, 2) - m[0][1] * c(1, 2, 0, 2) + m[0][2] * c(1, 2, 0, 1);
    [
        [c(1, 2, 1, 2) / det, -c(0, 2, 1, 2) / det, c(0, 1, 1, 2) / det],
        [-c(1, 2, 0, 2) / det, c(0, 2, 0, 2) / det, -c(0, 1, 0, 2) / det],
        [c(1, 2, 0, 1) / det, -c(0, 2, 0, 1) / det, c(0, 1, 0, 1) / det],
    ]
}

/// Between numbers in a file and amounts of light.
fn lit(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn stored(v: f32) -> f32 {
    if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

/// How a phone above the sheet sees it. The lens is 0.75 times as long as the photo.
fn view(sheet: &Sheet, shot: &Shot) -> [[f64; 3]; 3] {
    let (sw, sh) = (sheet.w as f64, sheet.h as f64);
    let (w, h) = (shot.size[0] as f64, shot.size[1] as f64);
    let lens = 0.75 * w.max(h);
    let (tilt, pan, roll) = (shot.tilt as f64, shot.pan as f64, shot.roll as f64);
    // Turned on the table, then seen from an angle. Rows are the axes of the camera.
    let (cr, sr, ct, st, cp, sp) = (roll.cos(), roll.sin(), tilt.cos(), tilt.sin(), pan.cos(), pan.sin());
    let turn = |x: f64, y: f64| {
        let (x, y) = (x * cr - y * sr, x * sr + y * cr);
        let (y, z) = (y * ct, -y * st);
        [x * cp + z * sp, y, -x * sp + z * cp]
    };
    let place = |far: f64, dx: f64, dy: f64| {
        let (ax, ay) = (turn(1.0, 0.0), turn(0.0, 1.0));
        let c = turn(-(sw - 1.0) / 2.0, -(sh - 1.0) / 2.0);
        let (cx, cy) = ((w - 1.0) / 2.0 + dx, (h - 1.0) / 2.0 + dy);
        let mut m = [[0.0; 3]; 3];
        for (k, a) in [ax, ay, [c[0], c[1], c[2] + far]].iter().enumerate() {
            m[0][k] = lens * a[0] + cx * a[2];
            m[1][k] = lens * a[1] + cy * a[2];
            m[2][k] = a[2];
        }
        m
    };
    let reach = |m: &[[f64; 3]; 3]| {
        let q = [[0.0, 0.0], [sw, 0.0], [sw, sh], [0.0, sh]].map(|p| carry(m, p));
        let f = |i: usize| q.map(|p| p[i]);
        let lo = |i: usize| f(i).into_iter().fold(f64::MAX, f64::min);
        let hi = |i: usize| f(i).into_iter().fold(f64::MIN, f64::max);
        ([lo(0), lo(1)], [hi(0), hi(1)])
    };
    // Goes away from the table until the sheet reaches over the wanted share.
    let (mut near, mut far) = (sw.max(sh) * 0.3, sw.max(sh) * 30.0);
    for _ in 0..60 {
        let mid = (near + far) / 2.0;
        let (a, b) = reach(&place(mid, 0.0, 0.0));
        if (b[0] - a[0]) / w > shot.fill as f64 || (b[1] - a[1]) / h > shot.fill as f64 { near = mid } else { far = mid }
    }
    // The lens of a phone looks at the middle, and people hold it so that the sheet is there.
    place(far, 0.0, 0.0)
}

pub fn photograph(sheet: &Sheet, shot: &Shot) -> Photo {
    let [w, h] = shot.size;
    let to_photo = view(sheet, shot);
    let back = inverse(&to_photo);
    let (sw, sh) = (sheet.w as f32, sheet.h as f32);
    let seed = shot.seed;
    let lit_ink: Vec<[f32; 3]> = sheet.ink.par_iter().map(|p| if p[3] == 0.0 { [1.0; 3] } else { [0, 1, 2].map(|i| lit(p[i] * p[3] + 1.0 - p[3])) }).collect();
    let ink = |x: i64, y: i64| -> [f32; 3] {
        let (x, y) = (x.clamp(0, sheet.w as i64 - 1), y.clamp(0, sheet.h as i64 - 1));
        lit_ink[y as usize * sheet.w + x as usize]
    };
    let paper = |p: [f64; 2]| -> [f32; 3] {
        let (x, y) = (p[0].floor(), p[1].floor());
        let (u, v) = ((p[0] - x) as f32, (p[1] - y) as f32);
        let (x, y) = (x as i64, y as i64);
        let (a, b, c, d) = (ink(x, y), ink(x + 1, y), ink(x, y + 1), ink(x + 1, y + 1));
        let fibre = 0.985 + 0.03 * hills(p[0] as f32, p[1] as f32, 5.0, 3);
        [0, 1, 2].map(|i| ((a[i] * (1.0 - u) + b[i] * u) * (1.0 - v) + (c[i] * (1.0 - u) + d[i] * u) * v) * fibre * 0.88)
    };
    let table = |x: f32, y: f32| -> [f32; 3] {
        match shot.table {
            Table::Wood => {
                let ring = hills(x * 0.05, y + 60.0 * hills(x, y, 900.0, 4), 34.0, 5);
                let fine = hills(x * 0.03, y, 7.0, 6);
                let v = 0.55 + 0.35 * ring + 0.18 * fine;
                [0.33 * v, 0.175 * v, 0.085 * v]
            }
            Table::Dark => [0.028 + 0.01 * hills(x, y, 20.0, 7); 3],
            Table::Cloth => {
                let v = 0.8 + 0.4 * hills(x, y, 14.0, 8);
                [0.10 * v, 0.16 * v, 0.27 * v]
            }
            Table::None => [0.0; 3],
        }
    };
    // Four looks per point, as the sheet can be finer than the photo.
    let looks = [[-0.25, -0.25], [0.25, -0.25], [-0.25, 0.25], [0.25, 0.25]];
    let light = |p: [f64; 2]| -> f32 {
        let (u, v) = (p[0] as f32 / sw, p[1] as f32 / sh);
        let mut k = 1.0 - shot.falloff * (0.35 * u + 0.65 * v).clamp(-0.3, 1.4);
        if let Some([x, y, r, deep]) = shot.shadow {
            // The arm and the phone: a round blob that reaches down to the lower edge
            let wave = 0.06 * (hills(u * 10.0, v * 10.0, 2.0, seed) - 0.5);
            let d = ((u - x).powi(2) + ((v - y).min(0.0) * 1.3).powi(2)).sqrt() - r + wave;
            let t = (0.5 - d / shot.penumbra.max(1e-4)).clamp(0.0, 1.0);
            k *= 1.0 - deep * t * t * (3.0 - 2.0 * t);
        }
        k
    };
    let mut raw = vec![[0f32; 3]; w * h];
    raw.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        for (x, out) in row.iter_mut().enumerate() {
            for l in looks {
                let p = carry(&back, [x as f64 + l[0], y as f64 + l[1]]);
                let (px, py) = (p[0] as f32, p[1] as f32);
                let on = px > -0.5 && py > -0.5 && px < sw - 0.5 && py < sh - 0.5;
                let c = if on || shot.table == Table::None {
                    paper(p)
                } else {
                    // The sheet throws a small shadow on the table.
                    let off = (-px).max(px - sw).max(-py).max(py - sh);
                    let k = 0.55 + 0.45 * (off / 26.0).clamp(0.0, 1.0);
                    table(px, py).map(|v| v * k)
                };
                let k = light(p);
                (0..3).for_each(|i| out[i] += 0.25 * c[i] * k * shot.light[i]);
            }
        }
    });
    let raw = blurred(raw, w, h, shot.blur);
    let mut rgb = vec![[0u8; 3]; w * h];
    let table: Vec<u8> = (0..=65535).map(|i| (stored(i as f32 / 65535.0) * 255.0 + 0.5) as u8).collect();
    rgb.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        for (x, out) in row.iter_mut().enumerate() {
            let c = raw[y * w + x];
            // Bright points have more noise in amounts of light, and all have some.
            let bell = |k: i64| (0..3).map(|j| hash(x as i64, y as i64, seed ^ (k as u64 * 97 + j * 13 + 1))).sum::<f32>() - 1.5;
            for i in 0..3 {
                let v = c[i] + bell(i as i64) * shot.noise * (0.15 + c[i].sqrt()) * if i == 2 { 1.5 } else { 1.0 };
                out[i] = table[(v.clamp(0.0, 1.0) * 65535.0) as usize];
            }
        }
    });
    let edge = [[-0.5, -0.5], [sheet.w as f64 - 0.5, -0.5], [sheet.w as f64 - 0.5, sheet.h as f64 - 0.5], [-0.5, sheet.h as f64 - 0.5]];
    Photo { w, h, rgb, corners: edge.map(|p| carry(&to_photo, p)), quality: shot.quality, to_photo }
}

fn blurred(g: Vec<[f32; 3]>, w: usize, h: usize, sigma: f32) -> Vec<[f32; 3]> {
    if sigma <= 0.0 {
        return g;
    }
    let r = (sigma * 2.6).ceil() as i64;
    let k: Vec<f32> = (-r..=r).map(|i| (-0.5 * (i as f32 / sigma).powi(2)).exp()).collect();
    let all: f32 = k.iter().sum();
    let pass = |g: &[[f32; 3]], dx: i64, dy: i64| {
        let mut out = vec![[0f32; 3]; w * h];
        out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            for (x, o) in row.iter_mut().enumerate() {
                for (i, k) in k.iter().enumerate() {
                    let d = i as i64 - r;
                    let xx = (x as i64 + d * dx).clamp(0, w as i64 - 1) as usize;
                    let yy = (y as i64 + d * dy).clamp(0, h as i64 - 1) as usize;
                    let p = g[yy * w + xx];
                    (0..3).for_each(|c| o[c] += p[c] * k / all);
                }
            }
        });
        out
    };
    pass(&pass(&g, 1, 0), 0, 1)
}
