//! What the user has chosen. Places are kept as shares of the photo or the page, so they stay right
//! when the pictures are worked on larger or smaller.

use crate::align::LineUp;
use crate::clean::{Clean, Cleaning};
use crate::find::Drawing;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const ENDING: &str = "doodle";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Split {
    /// Looks whether most photos have one main drawing
    #[default]
    Auto,
    /// One frame per photo
    One,
    /// Every drawing on a page is a frame
    Many,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    /// Look for the sheet and lay it flat
    pub page: bool,
    pub cleaning: Cleaning,
    pub split: Split,
    /// Parts closer than this belong together, in thousandths of the long side of the page
    pub join: f32,
    pub line_up: LineUp,
    /// Height of the finished frames in points, 0 leaves them as large as they were photographed
    pub height: u32,
    /// Empty points around every frame
    pub room: u32,
    pub fps: f32,
    pub looped: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { page: true, cleaning: Cleaning::default(), split: Split::Auto, join: 14.0, line_up: LineUp::Feet, height: 512, room: 2, fps: 8.0, looped: true }
    }
}

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Photo {
    pub path: PathBuf,
    /// Quarters to the right
    pub turn: u8,
    /// Set by hand: top left, top right, bottom right, bottom left, as shares of the turned photo
    pub corners: Option<[[f32; 2]; 4]>,
    /// Use the photo as it is
    pub whole: bool,
    /// Closed rooms that are the other way than the rest, as shares of the page
    pub rooms: Vec<[f32; 2]>,
    /// The frames of this photo were corrected and are not looked for again.
    pub by_hand: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    pub photo: usize,
    /// Left, top, right, bottom as shares of the page
    pub rect: [f32; 4],
    /// One point of each part that belongs to it. Without them, it is whatever lies in the rectangle.
    #[serde(default)]
    pub parts: Option<Vec<[f32; 2]>>,
    /// Moved by hand, in shares of the long side of the page
    #[serde(default)]
    pub nudge: [f32; 2],
    /// For how many pictures it is shown
    #[serde(default = "one")]
    pub hold: u32,
    #[serde(default)]
    pub hidden: bool,
}

fn one() -> u32 {
    1
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub version: u32,
    pub name: String,
    /// Longest side of a page in points
    pub detail: u32,
    #[serde(default)]
    pub settings: Settings,
    pub photos: Vec<Photo>,
    #[serde(default)]
    pub frames: Vec<Frame>,
}

impl Default for Project {
    fn default() -> Self {
        Self { version: 1, name: "sprite".into(), detail: 0, settings: Settings::default(), photos: Vec::new(), frames: Vec::new() }
    }
}

/// So large that details stay, and so small that all pages fit into about half a gigabyte.
pub fn detail(photos: usize) -> u32 {
    ((48e6 * 1.41 / photos.max(1) as f64).sqrt() as u32).clamp(1200, 4000)
}

/// A name that works as a file name everywhere and as an animation in Godot.
pub fn plain_name(text: &str) -> String {
    let ok = |c: char| if c.is_alphanumeric() || c == '-' { c } else { '_' };
    let s: String = text.trim().chars().map(ok).collect();
    let s = s.trim_matches('_').chars().take(60).collect::<String>();
    let reserved = ["con", "prn", "aux", "nul"].contains(&s.to_lowercase().as_str());
    if s.is_empty() || reserved { "sprite".into() } else { s }
}

impl Project {
    /// Named after the photos: walk_1.jpg, walk_2.jpg gives walk.
    pub fn new(paths: Vec<PathBuf>) -> Self {
        let mut p = Self { detail: detail(paths.len()), ..Self::default() };
        if let Some(stem) = paths.first().and_then(|p| p.file_stem()) {
            let stem = stem.to_string_lossy();
            let bare = stem.trim_end_matches(|c: char| c.is_ascii_digit() || " _-.()".contains(c));
            // Names that phones give say nothing.
            let phone = ["img", "dsc", "pxl", "photo", "image", "scan", "p", "dscn", "dcim"].contains(&bare.to_lowercase().as_str());
            p.name = if phone || bare.is_empty() { "sprite".into() } else { plain_name(bare) };
        }
        p.photos = paths.into_iter().map(|path| Photo { path, ..Photo::default() }).collect();
        p
    }

    /// Takes what was found on a page, unless its frames were corrected by hand.
    pub fn put(&mut self, photo: usize, found: &[Drawing], clean: &Clean) {
        if self.photos[photo].by_hand {
            return;
        }
        let old: Vec<Frame> = self.frames.iter().filter(|f| f.photo == photo).cloned().collect();
        let place = self.frames.iter().position(|f| f.photo == photo).unwrap_or_else(|| self.frames.iter().rposition(|f| f.photo < photo).map_or(0, |i| i + 1));
        let mut new: Vec<Frame> = found.iter().map(|d| frame(photo, d, clean)).collect();
        if new.len() == old.len() {
            for (n, o) in new.iter_mut().zip(&old) {
                (n.nudge, n.hold, n.hidden) = (o.nudge, o.hold, o.hidden);
            }
        }
        self.frames.retain(|f| f.photo != photo);
        self.frames.splice(place..place, new);
    }

    pub fn remove_photo(&mut self, i: usize) {
        self.photos.remove(i);
        self.frames.retain(|f| f.photo != i);
        self.frames.iter_mut().filter(|f| f.photo > i).for_each(|f| f.photo -= 1);
    }

    pub fn save(&self, file: &Path) -> Result<(), String> {
        let folder = file.parent().unwrap_or(Path::new(""));
        let mut p = self.clone();
        // Photos next to the project are found again after both have moved.
        for f in &mut p.photos {
            if let Ok(near) = f.path.strip_prefix(folder) {
                f.path = PathBuf::from(near.to_string_lossy().replace('\\', "/"));
            }
        }
        let text = serde_json::to_string_pretty(&p).map_err(|e| e.to_string())?;
        // First beside the old file, so that a full disk does not cost it.
        let beside = file.with_extension("doodle-new");
        std::fs::write(&beside, text).and_then(|()| std::fs::rename(&beside, file)).map_err(|e| format!("{}: {e}", file.display()))
    }

    pub fn open(file: &Path) -> Result<Self, String> {
        let told = |e: &dyn std::fmt::Display| format!("{}: {e}", file.display());
        let text = std::fs::read_to_string(file).map_err(|e| told(&e))?;
        let mut p: Self = serde_json::from_str(&text).map_err(|e| told(&format!("this is not a Doodlewright project ({e})")))?;
        if p.version != 1 {
            return Err(told(&"this project comes from a newer version"));
        }
        let folder = file.parent().unwrap_or(Path::new(""));
        p.photos.iter_mut().for_each(|f| f.path = folder.join(&f.path));
        p.detail = p.detail.clamp(400, 8000);
        p.name = plain_name(&p.name);
        let n = p.photos.len();
        let good = |v: &f32| v.is_finite() && (-1.0..=2.0).contains(v);
        p.frames.retain(|f| f.photo < n && f.rect.iter().all(good) && f.nudge.iter().all(good) && f.rect[0] < f.rect[2] && f.rect[1] < f.rect[3]);
        p.frames.iter_mut().for_each(|f| f.hold = f.hold.clamp(1, 60));
        p.photos.iter_mut().for_each(|f| f.turn %= 4);
        p.settings.fps = p.settings.fps.clamp(1.0, 60.0);
        p.settings.height = p.settings.height.min(8000);
        p.settings.room = p.settings.room.min(256);
        Ok(p)
    }
}

/// A frame for something that was found on a page.
pub fn frame(photo: usize, d: &Drawing, clean: &Clean) -> Frame {
    let (w, h) = (clean.part.w as f32, clean.part.h as f32);
    let seed = |n: &u16| {
        let a = clean.parts[*n as usize - 1].at;
        [(a[0] as f32 + 0.5) / w, (a[1] as f32 + 0.5) / h]
    };
    Frame {
        photo,
        rect: [d.x0 as f32 / w, d.y0 as f32 / h, (d.x1 + 1) as f32 / w, (d.y1 + 1) as f32 / h],
        parts: Some(d.parts.iter().map(seed).collect()),
        nudge: [0.0; 2],
        hold: 1,
        hidden: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        let p = |n: &str| Project::new(vec![n.into()]).name;
        assert_eq!(p("a/knight walk_01.jpg"), "knight_walk");
        assert_eq!(p("IMG_2031.JPG"), "sprite");
        assert_eq!(p("20261229_1.jpg"), "sprite");
        assert_eq!(p("Müller-3.png"), "Müller");
        assert_eq!(plain_name("../../x"), "x");
        assert_eq!(plain_name("NUL"), "sprite");
    }

    #[test]
    fn a_project_comes_back_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Project::new(vec![dir.path().join("in").join("a_1.jpg"), "C:/elsewhere/b.jpg".into()]);
        p.photos[0].corners = Some([[0.1, 0.2], [0.9, 0.2], [0.9, 0.8], [0.12, 0.81]]);
        p.frames.push(Frame { photo: 1, rect: [0.1, 0.1, 0.5, 0.6], parts: None, nudge: [0.01, -0.02], hold: 3, hidden: true });
        let file = dir.path().join("a.doodle");
        p.save(&file).unwrap();
        assert!(std::fs::read_to_string(&file).unwrap().contains("\"in/a_1.jpg\""));
        let q = Project::open(&file).unwrap();
        assert_eq!(q.frames, p.frames);
        assert_eq!(q.photos[0].corners, p.photos[0].corners);
        assert_eq!(q.photos[0].path.file_name(), p.photos[0].path.file_name());
        std::fs::write(&file, "{}").unwrap();
        assert!(Project::open(&file).unwrap_err().contains("not a Doodlewright project"));
    }

    #[test]
    fn a_photo_can_go() {
        let mut p = Project::new(vec!["a1.png".into(), "a2.png".into(), "a3.png".into()]);
        let f = |photo| Frame { photo, rect: [0.0, 0.0, 1.0, 1.0], parts: None, nudge: [0.0; 2], hold: 1, hidden: false };
        p.frames = vec![f(0), f(1), f(1), f(2)];
        p.remove_photo(1);
        assert_eq!(p.frames, [f(0), f(1)]);
    }
}
