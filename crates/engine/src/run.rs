//! The steps from a photo to a frame. The window and the command line both use these.

use crate::align::{self, Sprite, Strip};
use crate::clean::{Clean, Cleaning, clean};
use crate::find::{Drawing, drawings, one_each, whole};
use crate::geom::{P, area, convex};
use crate::img::{Rgb, Rgba, fitted, smaller};
use crate::page::{self, Found};
use crate::photo;
use crate::project::{Frame, Photo, Project, Split};
use rayon::prelude::*;
use std::path::Path;

/// A photo, turned upright, and the sheet on it.
#[derive(Clone, Debug)]
pub struct Seen {
    pub size: [usize; 2],
    pub found: Option<Found>,
}

pub fn load(path: &Path, turn: u8) -> Result<Rgb, String> {
    let g = photo::read(path)?;
    Ok(if turn.is_multiple_of(4) { g } else { g.turned(turn) })
}

pub fn look(photo: &Rgb) -> Seen {
    Seen { size: [photo.w, photo.h], found: page::find(photo) }
}

/// The corners that count for a photo, in its points. Nothing means that the photo is used as it is.
pub fn corners(photo: &Photo, seen: &Seen, page: bool) -> Option<[P; 4]> {
    if photo.whole {
        return None;
    }
    if let Some(c) = photo.corners {
        let [w, h] = seen.size.map(|v| v as f64);
        let c = c.map(|p| [p[0] as f64 * w - 0.5, p[1] as f64 * h - 0.5]);
        return (convex(&c) && area(&c) > 400.0).then_some(c);
    }
    seen.found.filter(|_| page).map(|f| f.corners)
}

/// The size of every flat page. Sheets of the same shape get the same size, because then a drawing
/// has the same size on all of them, however far away the phone was.
pub fn sizes(project: &Project, seen: &[Option<Seen>]) -> Vec<[usize; 2]> {
    let most = project.detail as usize;
    let own: Vec<([usize; 2], bool)> = (0..project.photos.len())
        .map(|i| {
            let Some(s) = seen.get(i).and_then(Option::as_ref) else { return ([1, 1], false) };
            match corners(&project.photos[i], s, project.settings.page) {
                Some(c) => (page::flat_size(&c, s.size, most), true),
                None => {
                    let k = (most as f64 / s.size[0].max(s.size[1]) as f64).min(1.0);
                    (s.size.map(|v| ((v as f64 * k).round() as usize).max(16)), false)
                }
            }
        })
        .collect();
    let mut out: Vec<[usize; 2]> = own.iter().map(|o| o.0).collect();
    for lying in [false, true] {
        let of: Vec<usize> = (0..own.len()).filter(|i| own[*i].1 && (own[*i].0[0] >= own[*i].0[1]) == lying).collect();
        let ratio = |i: usize| own[i].0[0] as f64 / own[i].0[1] as f64;
        let mut all: Vec<f64> = of.iter().map(|i| ratio(*i)).collect();
        all.sort_by(f64::total_cmp);
        let Some(&middle) = all.get(all.len() / 2) else { continue };
        let same: Vec<usize> = of.into_iter().filter(|i| (ratio(*i) / middle).ln().abs() < 0.12).collect();
        let long = same.iter().map(|i| own[*i].0[0].max(own[*i].0[1])).max().unwrap_or(1) as f64;
        let size = if lying { [long, long / middle] } else { [long * middle, long] }.map(|v| v.round() as usize);
        same.into_iter().for_each(|i| out[i] = size);
    }
    out
}

/// A page after everything that is done to it.
#[derive(Clone, Default)]
pub struct Page {
    pub flat: Rgb,
    pub clean: Clean,
    /// Every drawing on its own
    pub many: Vec<Drawing>,
}

pub fn flat(photo: &Rgb, corners: Option<&[P; 4]>, size: [usize; 2]) -> Rgb {
    corners.and_then(|c| page::lay_flat(photo, c, size)).unwrap_or_else(|| smaller(photo, size[0], size[1]))
}

pub fn cleaned(flat: Rgb, set: &Cleaning, switched: &[[f32; 2]], join: f32) -> Page {
    let clean = clean(&flat, set, switched);
    let many = drawings(&clean, join);
    Page { flat, clean, many }
}

/// Does every photo give one frame?
pub fn one(split: Split, pages: &[Option<&Page>]) -> bool {
    match split {
        Split::One => true,
        Split::Many => false,
        Split::Auto => one_each(&pages.iter().flatten().map(|p| p.many.clone()).collect::<Vec<_>>()),
    }
}

/// Puts what was found into the project.
pub fn put_all(project: &mut Project, pages: &[Option<&Page>]) {
    let one = one(project.settings.split, pages);
    for (i, p) in pages.iter().enumerate() {
        if let Some(p) = p {
            let found = if one { whole(&p.clean).into_iter().collect() } else { p.many.clone() };
            project.put(i, &found, &p.clean);
        }
    }
}

/// Cuts a frame out of its page. `others` are the frames of the same page: a part that lies
/// completely in one of them is not taken along.
pub fn sprite(frame: &Frame, others: &[&Frame], clean: &Clean) -> Option<Sprite> {
    let (w, h) = (clean.part.w, clean.part.h);
    let rect = |r: &[f32; 4]| {
        let n = |v: f32, n: usize| ((v * n as f32).round().max(0.0) as usize).min(n);
        [n(r[0], w), n(r[1], h), n(r[2], w), n(r[3], h)]
    };
    let mine = rect(&frame.rect);
    let mut take = vec![false; clean.parts.len() + 1];
    if let Some(seeds) = &frame.parts {
        for s in seeds {
            // The numbers may have changed since, and edges may have moved by a point.
            let (x, y) = ((s[0] * w as f32) as i64, (s[1] * h as f32) as i64);
            let near = (0..=6i64).flat_map(|r| (-r..=r).flat_map(move |a| (-r..=r).map(move |b| (x + a, y + b))));
            if let Some(n) = near.map(|(x, y)| clean.part.near(x, y)).find(|n| *n > 0) {
                take[n as usize] = true;
            }
        }
        // The rectangle may have become too small for its parts.
        let mut r = [w, h, 0, 0];
        for (i, a) in clean.parts.iter().enumerate().filter(|(i, _)| take[i + 1]) {
            let _ = i;
            r = [r[0].min(a.x0 as usize), r[1].min(a.y0 as usize), r[2].max(a.x1 as usize + 1), r[3].max(a.y1 as usize + 1)];
        }
        return align::cut(clean, r, |n| take[n as usize]);
    }
    let mut inside = vec![0u32; take.len()];
    for y in mine[1]..mine[3] {
        for x in mine[0]..mine[2] {
            inside[clean.part.at(x, y) as usize] += 1;
        }
    }
    let within = |a: &crate::img::Area, r: &[usize; 4]| a.x0 as usize >= r[0] && a.y0 as usize >= r[1] && a.x1 as usize <= r[2] && a.y1 as usize <= r[3];
    let (mut all_of, mut rest) = (vec![false; take.len()], vec![false; take.len()]);
    for (i, a) in clean.parts.iter().enumerate().filter(|(i, _)| inside[i + 1] > 0) {
        let n = i + 1;
        // Nearly everything of it is here, so the few points outside belong to it, too.
        all_of[n] = inside[n] as f32 >= 0.97 * a.count as f32;
        rest[n] = all_of[n] || !others.iter().any(|o| within(a, &rect(&o.rect)));
    }
    let mut r = mine;
    for a in clean.parts.iter().enumerate().filter(|(i, _)| all_of[i + 1]).map(|(_, a)| a) {
        r = [r[0].min(a.x0 as usize), r[1].min(a.y0 as usize), r[2].max(a.x1 as usize + 1), r[3].max(a.y1 as usize + 1)];
    }
    if r == mine {
        return align::cut(clean, mine, |n| rest[n as usize]);
    }
    // Points outside of the rectangle only count for parts that are here as a whole.
    let mut only = clean.clone();
    for y in r[1]..r[3] {
        for x in r[0]..r[2] {
            let inside = x >= mine[0] && x < mine[2] && y >= mine[1] && y < mine[3];
            let p = &mut only.part.px[y * w + x];
            if !inside && !all_of[*p as usize] {
                *p = 0;
            }
        }
    }
    align::cut(&only, r, |n| rest[n as usize])
}

/// The frames that are shown, lined up.
#[derive(Clone, Default)]
pub struct Lined {
    /// Which frame of the project each one is
    pub frame: Vec<usize>,
    pub sprites: Vec<Sprite>,
    pub strip: Strip,
}

pub fn line_up(project: &Project, clean_of: &(dyn Fn(usize) -> Option<std::sync::Arc<Page>> + Sync)) -> Lined {
    let cut = |(i, f): (usize, &Frame)| {
        let page = clean_of(f.photo)?;
        let others: Vec<&Frame> = project.frames.iter().enumerate().filter(|(j, o)| *j != i && o.photo == f.photo).map(|(_, o)| o).collect();
        Some((i, page.flat.long(), sprite(f, &others, &page.clean)?))
    };
    let shown: Vec<(usize, &Frame)> = project.frames.iter().enumerate().filter(|(_, f)| !f.hidden).collect();
    let all: Vec<(usize, usize, Sprite)> = shown.into_par_iter().filter_map(cut).collect();
    let refs: Vec<&Sprite> = all.iter().map(|a| &a.2).collect();
    let mut places = align::line_up(&refs, project.settings.line_up);
    for (p, (i, long, _)) in places.iter_mut().zip(&all) {
        let n = project.frames[*i].nudge;
        *p = [p[0] + n[0] * *long as f32, p[1] + n[1] * *long as f32];
    }
    let mut strip = align::strip(&refs, &places, 0);
    // The empty edge is counted in finished points.
    let k = scale(project, strip.h);
    if project.settings.room > 0 {
        strip = align::strip(&refs, &places, (project.settings.room as f32 / k).ceil() as usize);
    }
    Lined { frame: all.iter().map(|a| a.0).collect(), sprites: all.into_iter().map(|a| a.2).collect(), strip }
}

/// How much smaller the finished frames are. Drawings are never made larger.
pub fn scale(project: &Project, height: usize) -> f32 {
    match project.settings.height {
        0 => 1.0,
        h => (h as f32 / height.max(1) as f32).min(1.0),
    }
}

impl Lined {
    /// Size of the finished frames
    pub fn size(&self, project: &Project) -> [usize; 2] {
        let s = &self.strip;
        let h = match project.settings.height as usize {
            0 => s.h,
            h => h.min(s.h),
        };
        [((s.w * h) as f32 / s.h.max(1) as f32).round().max(1.0) as usize, h]
    }

    pub fn finished(&self, i: usize, size: [usize; 2]) -> Rgba {
        smaller(&align::framed(&self.sprites[i], &self.strip, i), size[0], size[1])
    }

    /// A small picture for a list
    pub fn thumb(&self, i: usize, side: usize) -> Rgba {
        fitted(&align::framed(&self.sprites[i], &self.strip, i), side)
    }
}

/// Everything that came out of all photos of a project
pub struct All {
    pub pages: Vec<std::sync::Arc<Page>>,
    /// Was the sheet on this photo laid flat?
    pub flat: Vec<bool>,
}

/// Works through all photos, one after the other. `tell` hears the number of the photo, how many
/// there are, and which one it is.
pub fn all(project: &mut Project, tell: &dyn Fn(usize, usize, &Path)) -> Result<All, String> {
    let n = project.photos.len();
    if n == 0 {
        return Err("there are no photos".into());
    }
    let mut seen = Vec::with_capacity(n);
    // The size of a page depends on all photos, so they are looked at twice. Only the last one
    // stays in memory.
    let mut last = None;
    for p in &project.photos {
        let raw = load(&p.path, p.turn)?;
        // Without a need for the sheet there is nothing to look for.
        let needed = project.settings.page && p.corners.is_none() && !p.whole;
        seen.push(Some(if needed { look(&raw) } else { Seen { size: [raw.w, raw.h], found: None } }));
        last = Some(raw);
    }
    let sizes = sizes(project, &seen);
    let mut done = All { pages: Vec::with_capacity(n), flat: Vec::with_capacity(n) };
    for (i, p) in project.photos.iter().enumerate() {
        tell(i, n, &p.path);
        let raw = if n == 1 { last.take().ok_or("no photo")? } else { load(&p.path, p.turn)? };
        let c = seen[i].as_ref().and_then(|s| corners(p, s, project.settings.page));
        done.flat.push(c.is_some());
        let flat = flat(&raw, c.as_ref(), sizes[i]);
        drop(raw);
        done.pages.push(std::sync::Arc::new(cleaned(flat, &project.settings.cleaning, &p.rooms, project.settings.join)));
    }
    let refs: Vec<Option<&Page>> = done.pages.iter().map(|p| Some(&**p)).collect();
    put_all(project, &refs);
    Ok(done)
}
