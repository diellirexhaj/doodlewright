//! From eight photos to an animation: are the drawings in line, and are the files right?

mod common;

use common::{developed, on_page};
use doodlewright_engine::align::LineUp;
use doodlewright_engine::export::{self, What};
use doodlewright_engine::project::{Project, Split};
use doodlewright_engine::run::{self, Lined, Page};
use doodlewright_sample::art::DOTS;
use doodlewright_sample::{Photo, photograph, walk, walk_shot};
use std::path::Path;
use std::sync::{Arc, OnceLock};

struct Walk {
    project: Project,
    pages: Vec<Arc<Page>>,
    lined: Lined,
    /// The place between the shoulders and the ground below it, on every flat page
    body: Vec<[f64; 2]>,
    ground: Vec<[f64; 2]>,
}

fn work(project: &mut Project, photos: &[Photo]) -> (Vec<Arc<Page>>, Vec<[usize; 2]>, Vec<[[f64; 2]; 4]>) {
    let raw: Vec<_> = photos.iter().map(developed).collect();
    let seen: Vec<_> = raw.iter().map(|r| Some(run::look(r))).collect();
    let sizes = run::sizes(project, &seen);
    let corners: Vec<_> = seen.iter().map(|s| s.as_ref().unwrap().found.expect("a page").corners).collect();
    let set = project.settings;
    let pages: Vec<Arc<Page>> =
        (0..raw.len()).map(|i| Arc::new(run::cleaned(run::flat(&raw[i], Some(&corners[i]), sizes[i]), &set.cleaning, &[], set.join))).collect();
    let refs: Vec<Option<&Page>> = pages.iter().map(|p| Some(&**p)).collect();
    run::put_all(project, &refs);
    (pages, sizes, corners)
}

fn walked() -> &'static Walk {
    static ONE: OnceLock<Walk> = OnceLock::new();
    ONE.get_or_init(|| {
        let sheets: Vec<_> = (0..8).map(|i| walk(i, 8)).collect();
        let photos: Vec<_> = sheets.iter().enumerate().map(|(i, s)| photograph(s, &walk_shot(i, 2200))).collect();
        let mut project = Project::new((1..=8).map(|i| format!("walk_{i}.jpg").into()).collect());
        let (pages, sizes, corners) = work(&mut project, &photos);
        assert!(sizes.iter().all(|s| *s == sizes[0]), "{sizes:?}");
        let lined = run::line_up(&project, &|i| Some(pages[i].clone()));
        let place = |x: f32, y: f32| {
            (0..8)
                .map(|i| on_page(&photos[i], &corners[i], sizes[i], [(x * DOTS + sheets[i].moved[0]) as f64, (y * DOTS + sheets[i].moved[1]) as f64]))
                .collect()
        };
        Walk { body: place(105.0, 130.0), ground: place(105.0, 226.0), project, pages, lined }
    })
}

/// Largest distance from the mean, in thousandths of the height of the drawing
fn spread(v: impl Iterator<Item = f64>, height: usize) -> f64 {
    let v: Vec<f64> = v.collect();
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    v.iter().map(|x| (x - mean).abs()).fold(0.0, f64::max) * 1000.0 / height as f64
}

fn errors(w: &Walk, lined: &Lined) -> (f64, f64) {
    let at = |i: usize, p: &[f64; 2], k: usize| p[k] - [lined.sprites[i].x, lined.sprites[i].y][k] as f64 + lined.strip.at[i][k] as f64;
    let h = lined.strip.h;
    (spread((0..8).map(|i| at(i, &w.body[i], 0)), h), spread((0..8).map(|i| at(i, &w.ground[i], 1)), h))
}

#[test]
fn one_frame_per_photo_and_all_on_the_same_ground() {
    let w = walked();
    assert_eq!(w.project.name, "walk");
    assert_eq!(w.lined.sprites.len(), 8);
    let (x, y) = errors(w, &w.lined);
    println!("feet: sideways {x:.1} ‰, ground {y:.1} ‰ of the height");
    assert!(x < 12.0 && y < 6.0, "{x} {y}");
    // Without lining up they would be this far apart.
    let mut p = w.project.clone();
    p.settings.line_up = LineUp::Paper;
    let (x0, y0) = errors(w, &run::line_up(&p, &|i| Some(w.pages[i].clone())));
    println!("not lined up: {x0:.1} ‰, {y0:.1} ‰");
    assert!(x0 > 5.0 * x && y0 > 5.0 * y);
    for how in [LineUp::Match, LineUp::Centre] {
        p.settings.line_up = how;
        let (x, y) = errors(w, &run::line_up(&p, &|i| Some(w.pages[i].clone())));
        println!("{how:?}: {x:.1} ‰, {y:.1} ‰");
        assert!(x < 40.0 && y < 40.0);
    }
}

#[test]
fn files_for_a_game() {
    let w = walked();
    let dir = tempfile::tempdir().unwrap();
    let files = export::write(&w.project, &w.lined, dir.path(), What::default()).unwrap();
    assert_eq!(files, export::plan(&w.project, 8, dir.path(), What::default()));
    let open = |n: &str| image::open(dir.path().join(n)).unwrap().into_rgba8();
    let one = open("walk_01.png");
    let size = one.dimensions();
    assert_eq!(size.1, 512);
    let list: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.path().join("walk.json")).unwrap()).unwrap();
    let sheet = open("walk.png");
    assert_eq!(list["meta"]["size"]["w"], sheet.width());
    for i in 1..=8 {
        let f = open(&format!("walk_{i:02}.png"));
        assert_eq!(f.dimensions(), size);
        // Nothing touches the edge of a frame.
        assert!(f.enumerate_pixels().all(|(x, y, p)| p[3] == 0 || x > 0 && y > 0 && x + 1 < size.0 && y + 1 < size.1));
        // The sheet holds the same points.
        let r = &list["frames"][format!("walk_{i:02}")]["frame"];
        let n = |k: &str| r[k].as_u64().unwrap() as u32;
        let part = image::imageops::crop_imm(&sheet, n("x"), n("y"), n("w"), n("h")).to_image();
        assert_eq!(part, f);
    }
    assert!(std::fs::read_to_string(dir.path().join("walk.tres")).unwrap().contains("path=\"walk.png\""));
}

#[test]
fn a_photo_is_never_overwritten() {
    let w = walked();
    let dir = tempfile::tempdir().unwrap();
    let photo = dir.path().join("walk_03.png");
    std::fs::write(&photo, "my photo").unwrap();
    let mut p = w.project.clone();
    p.photos[2].path = photo.clone();
    let e = export::write(&p, &w.lined, dir.path(), What::default()).unwrap_err();
    assert!(e.contains("one of your photos"), "{e}");
    assert_eq!(std::fs::read_to_string(&photo).unwrap(), "my photo");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn frames_corrected_by_hand_are_kept() {
    let w = walked();
    let mut p = w.project.clone();
    p.frames[3].nudge = [0.01, 0.0];
    p.frames[3].hold = 4;
    p.photos[5].by_hand = true;
    p.frames[5].rect[2] -= 0.05;
    let before = p.frames.clone();
    let refs: Vec<Option<&Page>> = w.pages.iter().map(|p| Some(&**p)).collect();
    run::put_all(&mut p, &refs);
    assert_eq!(p.frames, before);
    // A few points of a hand-made frame may be missing, but the place in the row stays.
    p.settings.split = Split::Many;
    run::put_all(&mut p, &refs);
    assert!(p.frames.windows(2).all(|f| f[0].photo <= f[1].photo));
    let _ = Path::new("");
}

#[test]
fn a_moved_frame_moves() {
    let w = walked();
    let mut p = w.project.clone();
    p.frames[2].nudge = [0.1, 0.0];
    let l = run::line_up(&p, &|i| Some(w.pages[i].clone()));
    let long = w.pages[0].flat.long() as f32;
    let by = |l: &Lined| l.strip.at[2][0] - l.strip.at[1][0];
    assert!((by(&l) - by(&w.lined) - (0.1 * long).round() as i32).abs() <= 1);
    p.frames[0].hidden = true;
    assert_eq!(run::line_up(&p, &|i| Some(w.pages[i].clone())).frame, [1, 2, 3, 4, 5, 6, 7]);
}
