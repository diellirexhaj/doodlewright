//! Pictures are worked on in a thread of their own, one after the other. The window only asks and
//! listens, so it never waits.

use doodlewright_engine::clean::Cleaning;
use doodlewright_engine::export::{self, What};
use doodlewright_engine::geom::P;
use doodlewright_engine::img::{Rgb, Rgba, fitted, smaller};
use doodlewright_engine::project::Project;
use doodlewright_engine::run::{self, Lined, Page, Seen};
use egui::{Color32, ColorImage, Context};
use rayon::prelude::*;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

/// A photo and how it is turned
pub type Which = (PathBuf, u8);

pub enum Ask {
    Look(Which, usize),
    Page { key: u64, which: Which, corners: Option<[P; 4]>, size: [usize; 2], set: Cleaning, rooms: Vec<[f32; 2]>, join: f32 },
    Line { key: u64, project: Box<Project>, pages: Vec<Option<Arc<Page>>> },
    Write { project: Box<Project>, lined: Arc<Lined>, folder: PathBuf, what: What },
    Example(PathBuf),
}

pub enum Tell {
    /// What is on the photo, the photo for the stage, and a small one
    Look(Which, Result<(Seen, ColorImage, ColorImage), String>),
    Page(u64, Which, Result<Arc<Page>, String>),
    Line(u64, Arc<Lined>, Vec<ColorImage>),
    Write(Result<Vec<PathBuf>, String>),
    Example(Result<Vec<PathBuf>, String>),
}

pub struct Worker {
    send: Sender<Ask>,
    get: Receiver<Tell>,
    pub busy: bool,
}

/// Long side of the pictures for the stage of the finished frames
const VIEW: usize = 900;
/// Long side of a photo on the screen
const PREVIEW: usize = 1800;

// Not on several cores: the window calls these, and it must not queue behind the worker.

pub fn opaque(g: &Rgb) -> ColorImage {
    ColorImage::new([g.w, g.h], g.px.iter().map(|p| Color32::from_rgb(p[0], p[1], p[2])).collect())
}

pub fn clear(g: &Rgba) -> ColorImage {
    let one = |p: &[u8; 4]| match p[3] {
        0 => Color32::TRANSPARENT,
        255 => Color32::from_rgb(p[0], p[1], p[2]),
        a => Color32::from_rgba_unmultiplied(p[0], p[1], p[2], a),
    };
    ColorImage::new([g.w, g.h], g.px.iter().map(one).collect())
}

impl Worker {
    pub fn new(ctx: &Context) -> Self {
        let (send, asks) = channel::<Ask>();
        let (tell, get) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            // The last photo stays, so that a slider does not have to read it again.
            let mut last: Option<(Which, Rgb)> = None;
            let mut flat: Option<(Which, Option<[P; 4]>, [usize; 2], Rgb)> = None;
            while let Ok(ask) = asks.recv() {
                let answer = match ask {
                    Ask::Look(w, most) => {
                        let r = photo(&mut last, &w).map(|g| {
                            let shown = fitted(g, PREVIEW.min(most));
                            (run::look(g), opaque(&shown), opaque(&fitted(&shown, 128)))
                        });
                        Tell::Look(w, r)
                    }
                    Ask::Page { key, which, corners, size, set, rooms, join } => {
                        let known = flat.as_ref().is_some_and(|f| f.0 == which && f.1 == corners && f.2 == size);
                        let ready = if known {
                            Ok(())
                        } else {
                            photo(&mut last, &which).map(|g| flat = Some((which.clone(), corners, size, run::flat(g, corners.as_ref(), size))))
                        };
                        let page = ready.and_then(|()| {
                            let f = flat.as_ref().ok_or("no page")?;
                            Ok(Arc::new(run::cleaned(f.3.clone(), &set, &rooms, join)))
                        });
                        Tell::Page(key, which, page)
                    }
                    Ask::Line { key, project, pages } => {
                        let l = run::line_up(&project, &|i| pages.get(i).cloned().flatten());
                        let long = l.strip.w.max(l.strip.h).max(1);
                        let k = (VIEW as f32 / long as f32).min(1.0);
                        let size = [l.strip.w, l.strip.h].map(|v| ((v as f32 * k).round() as usize).max(1));
                        let small = |i| clear(&smaller(&doodlewright_engine::align::framed(&l.sprites[i], &l.strip, i), size[0], size[1]));
                        let all = (0..l.sprites.len()).into_par_iter().map(small).collect();
                        Tell::Line(key, Arc::new(l), all)
                    }
                    Ask::Write { project, lined, folder, what } => Tell::Write(export::write(&project, &lined, &folder, what)),
                    Ask::Example(folder) => Tell::Example(doodlewright_sample::write_example(&folder)),
                };
                if tell.send(answer).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
        Self { send, get, busy: false }
    }

    pub fn ask(&mut self, a: Ask) {
        self.busy = self.send.send(a).is_ok();
    }

    pub fn hear(&mut self) -> Option<Tell> {
        let t = self.get.try_recv().ok()?;
        self.busy = false;
        Some(t)
    }
}

fn photo<'a>(last: &'a mut Option<(Which, Rgb)>, which: &Which) -> Result<&'a Rgb, String> {
    if last.as_ref().is_none_or(|l| l.0 != *which) {
        *last = Some((which.clone(), run::load(&which.0, which.1)?));
    }
    last.as_ref().map(|l| &l.1).ok_or_else(|| "no photo".into())
}
