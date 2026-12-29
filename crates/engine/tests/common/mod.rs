//! Runs made-up photos through the program and compares with the drawing that was photographed.
#![allow(dead_code)]

use doodlewright_engine::clean::Cleaning;
use doodlewright_engine::geom::{View, dist};
use doodlewright_engine::img::{Grid, Rgb, Rgba, distance, smaller};
use doodlewright_engine::{page, photo, run};
use doodlewright_sample::{Photo, Sheet};

/// Through JPEG, like a real one.
pub fn developed(p: &Photo) -> Rgb {
    photo::decode(&p.jpeg()).expect("a photo")
}

pub fn answer(s: &Sheet, w: usize, h: usize) -> Rgba {
    let px = s.answer().iter().map(|p| p.map(|v| (v * 255.0 + 0.5) as u8)).collect();
    smaller(&Grid { w: s.w, h: s.h, px }, w, h)
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Marks {
    /// Largest distance of a corner from the right place, in thousandths of the long side
    pub corner: f64,
    /// How much of both cut-outs is the same, from 0 to 1
    pub same: f64,
    /// Points that should be empty, more than half a millimetre from any line, per million of the page
    pub leftover: f64,
    /// Share of the drawing that is missing
    pub lost: f64,
    /// Mean difference of the colours inside, from 0 to 255
    pub colour: f64,
    /// How much brighter the outermost points are than the line behind them, compared with the original
    pub border: f64,
}

pub struct Done {
    pub page: run::Page,
    pub marks: Marks,
}

pub fn judge(sheet: &Sheet, shot: &Photo, set: &Cleaning) -> Option<Done> {
    let photo = developed(shot);
    let found = page::find(&photo)?;
    let long = shot.w.max(shot.h) as f64;
    let corner = found.corners.iter().zip(shot.corners).map(|(a, b)| dist(*a, b)).fold(0.0, f64::max) * 1000.0 / long;
    let size = page::flat_size(&found.corners, [photo.w, photo.h], sheet.w.max(sheet.h));
    let flat = run::flat(&photo, Some(&found.corners), size);
    let page = run::cleaned(flat, set, &[], 14.0);
    let marks = Marks { corner, ..compare(&page.clean.rgba, &answer(sheet, size[0], size[1])) };
    Some(Done { page, marks })
}

pub fn compare(got: &Rgba, want: &Rgba) -> Marks {
    let (w, h) = (got.w, got.h);
    let mm = w.max(h) as f32 / 297.0;
    let solid = |g: &Rgba, i: usize| g.px[i][3] >= 128;
    let (mut both, mut any, mut wanted, mut lost) = (0f64, 0f64, 0f64, 0f64);
    for i in 0..w * h {
        let (a, b) = (solid(got, i), solid(want, i));
        both += (a && b) as u8 as f64;
        any += (a || b) as u8 as f64;
        wanted += b as u8 as f64;
    }
    let from_want = distance(w, h, |i| want.px[i][3] >= 40);
    let from_got = distance(w, h, |i| got.px[i][3] >= 40);
    let far = 0.5 * mm;
    let leftover = (0..w * h).filter(|i| got.px[*i][3] >= 12 && from_want.px[*i] > far).count() as f64;
    lost += (0..w * h).filter(|i| solid(want, *i) && from_got.px[*i] > far).count() as f64;
    // Colours are compared as means of small squares, because the grain of a crayon moves by a point.
    let n = (2.0 * mm) as usize;
    let (mut colour, mut squares) = (0f64, 0f64);
    for y in (0..h - n).step_by(n) {
        for x in (0..w - n).step_by(n) {
            let all = || (0..n * n).map(|k| (y + k / n) * w + x + k % n);
            if all().all(|i| got.px[i][3] > 250 && want.px[i][3] > 250) {
                let mean = |g: &Rgba, c: usize| all().map(|i| g.px[i][c] as f64).sum::<f64>() / (n * n) as f64;
                colour += (0..3).map(|c| (mean(got, c) - mean(want, c)).abs()).sum::<f64>() / 3.0;
                squares += 1.0;
            }
        }
    }
    // The outer rim, two points wide, against the line right behind it. A pale border would show here.
    let rim = |g: &Rgba| {
        let out = distance(w, h, |i| g.px[i][3] < 100);
        let mean = |from: f32, to: f32| {
            let (mut sum, mut n) = (0f64, 0f64);
            for i in (0..w * h).filter(|i| out.px[*i] > from && out.px[*i] <= to) {
                let p = g.px[i];
                sum += (p[0] as f64 + p[1] as f64 + p[2] as f64) / 3.0;
                n += 1.0;
            }
            sum / n.max(1.0)
        };
        mean(0.0, 2.0) - mean(2.0, 4.0)
    };
    Marks {
        corner: 0.0,
        same: both / any.max(1.0),
        leftover: leftover * 1e6 / (w * h) as f64,
        lost: lost / wanted.max(1.0),
        colour: colour / squares.max(1.0),
        border: rim(got) - rim(want),
    }
}

/// Where a view brings a point of the sheet on the flat page.
pub fn on_page(shot: &Photo, corners: &[[f64; 2]; 4], size: [usize; 2], p: [f64; 2]) -> [f64; 2] {
    let (x, y) = (size[0] as f64 - 0.5, size[1] as f64 - 0.5);
    let v = View::between(corners, &[[-0.5, -0.5], [x, -0.5], [x, y], [-0.5, y]]).expect("a view");
    v.at(shot.at(p))
}
