//! What goes wrong most easily.

mod common;

use common::{compare, developed, judge};
use doodlewright_engine::clean::{Cleaning, clean};
use doodlewright_engine::img::{Grid, Rgb, smaller};
use doodlewright_engine::{find, page, run};
use doodlewright_sample::art::{Tool, oval};
use doodlewright_sample::{Sheet, Shot, Table, doodles, photograph, walk};

const GREY: [f32; 3] = [0.45, 0.45, 0.47];

fn on_white(s: &Sheet, k: usize) -> Rgb {
    let px = s.ink.iter().map(|p| [0, 1, 2].map(|i| ((p[i] * p[3] + 1.0 - p[3]) * 235.0) as u8)).collect();
    smaller(&Grid { w: s.w, h: s.h, px }, s.w / k, s.h / k)
}

fn flattened(photo: &Rgb) -> Rgb {
    let q = page::find(photo).expect("a page");
    run::flat(photo, Some(&q.corners), page::flat_size(&q.corners, [photo.w, photo.h], 3000))
}

#[test]
fn a_photo_with_nothing_but_paper_is_used_as_it_is() {
    let s = doodles();
    let shot = Shot { size: [2000, 1500], fill: 1.25, table: Table::None, shadow: Some([0.8, 0.9, 0.5, 0.35]), ..Shot::default() };
    let photo = developed(&photograph(&s, &shot));
    assert!(page::find(&photo).is_none(), "{:?}", page::find(&photo));
    let done = run::cleaned(photo, &Cleaning::default(), &[], 14.0);
    // Some of the drawings are cut by the edge of the photo, the others are all there.
    assert!((6..=9).contains(&done.many.len()), "{}", done.many.len());
    let solid = done.clean.rgba.px.iter().filter(|p| p[3] > 128).count() as f64 / done.clean.rgba.px.len() as f64;
    assert!((0.1..0.35).contains(&solid), "{solid}");
}

#[test]
fn a_part_of_the_table_does_not_become_a_drawing() {
    // The sheet reaches over the upper and lower edge, so its shape cannot be known.
    let s = walk(0, 8);
    let shot = Shot { size: [2000, 1500], fill: 1.6, roll: 0.03, ..Shot::default() };
    let photo = developed(&photograph(&s, &shot));
    assert!(page::find(&photo).is_none());
    let done = run::cleaned(photo, &Cleaning::default(), &[], 14.0);
    let all = done.clean.rgba.px.iter().filter(|p| p[3] > 0).count();
    let edge = |x: usize| (0..done.clean.rgba.h).filter(|y| done.clean.rgba.at(x, *y)[3] > 0).count();
    assert!(all > 0 && edge(20) < 20 && edge(1980) < 20, "{} {}", edge(20), edge(1980));
}

#[test]
fn an_empty_page_gives_nothing() {
    for shadow in [None, Some([0.8, 1.0, 0.55, 0.45])] {
        let s = Sheet::a4(1);
        let photo = developed(&photograph(&s, &Shot { size: [1500, 2000], tilt: 0.2, shadow, noise: 0.02, ..Shot::default() }));
        let done = run::cleaned(flattened(&photo), &Cleaning::default(), &[], 14.0);
        assert_eq!(done.many.len(), 0, "{:?}", done.clean.parts);
        assert!(find::whole(&done.clean).is_none());
    }
}

#[test]
fn a_frame_drawn_on_the_paper_is_not_the_page() {
    let mut s = Sheet::new(297.0, 210.0, 4);
    s.line(&[[30.0, 25.0], [265.0, 25.0], [265.0, 185.0], [30.0, 185.0], [30.0, 25.0]], 1.5, Tool::Ink, [0.2; 3]);
    // Only paper on the photo
    let near = Shot { size: [2000, 1500], fill: 1.12, table: Table::None, shadow: None, ..Shot::default() };
    assert!(page::find(&developed(&photograph(&s, &near))).is_none());
    // The whole sheet on a table
    let p = photograph(&s, &Shot { size: [2000, 1500], ..Shot::default() });
    let q = page::find(&developed(&p)).expect("a page");
    assert!(doodlewright_engine::geom::dist(q.corners[0], p.corners[0]) < 4.0, "{:?} {:?}", q.corners, p.corners);
}

#[test]
fn drawings_that_touch_are_one_and_can_be_split_by_hand() {
    let mut s = Sheet::new(297.0, 210.0, 5);
    s.shape(&oval(90.0, 100.0, 40.0, 40.0), Some([0.9, 0.2, 0.2]), 1.6, Tool::Pencil);
    s.shape(&oval(169.0, 100.0, 40.0, 40.0), Some([0.2, 0.3, 0.9]), 1.6, Tool::Pencil);
    let done = run::cleaned(on_white(&s, 2), &Cleaning::default(), &[], 14.0);
    assert_eq!(done.many.len(), 1);
    let whole = doodlewright_engine::project::frame(0, &done.many[0], &done.clean);
    let (left, right) = (
        doodlewright_engine::project::Frame { rect: [whole.rect[0], whole.rect[1], 129.5 / 297.0, whole.rect[3]], parts: None, ..whole.clone() },
        doodlewright_engine::project::Frame { rect: [129.5 / 297.0, whole.rect[1], whole.rect[2], whole.rect[3]], parts: None, ..whole.clone() },
    );
    let (a, b) = (run::sprite(&left, &[&right], &done.clean).unwrap(), run::sprite(&right, &[&left], &done.clean).unwrap());
    assert!((a.rgba.w as i32 - b.rgba.w as i32).abs() < 12, "{} {}", a.rgba.w, b.rgba.w);
    let red = a.rgba.px.iter().filter(|p| p[3] > 250 && p[0] > 180 && p[2] < 120).count();
    let blue = b.rgba.px.iter().filter(|p| p[3] > 250 && p[2] > 180 && p[0] < 120).count();
    assert!(red > 20_000 && blue > 20_000);
}

#[test]
fn a_very_light_pencil_stays() {
    // About as dark as a hard pencil without pressure: 88 % of the paper's brightness
    let mut s = Sheet::a4(6);
    let ring = oval(100.0, 120.0, 45.0, 60.0);
    s.body(&ring);
    let mut closed = ring.clone();
    closed.push(ring[0]);
    s.line(&closed, 1.0, Tool::Flat, [0.88; 3]);
    for noise in [0.006, 0.012] {
        let p = photograph(&s, &Shot { size: [1950, 2600], noise, tilt: 0.15, ..Shot::default() });
        let d = judge(&s, &p, &Cleaning { faint: 0.8, ..Cleaning::default() }).unwrap();
        println!("noise {noise}: {:?}", d.marks);
        assert!(d.marks.same > 0.97 && d.marks.leftover < 60.0, "{:?}", d.marks);
    }
}

#[test]
fn an_outline_with_a_gap_is_still_filled() {
    let mut s = Sheet::a4(7);
    // A gap of about 1 mm at the right side
    let c: Vec<[f32; 2]> = (1..=298).map(|i| i as f32 / 300.0 * std::f32::consts::TAU).map(|t| [100.0 + 30.0 * t.cos(), 100.0 + 30.0 * t.sin()]).collect();
    s.line(&c, 1.0, Tool::Ink, GREY);
    let page = on_white(&s, 2);
    let middle = |set: &Cleaning, sw: &[[f32; 2]]| clean(&page, set, sw).rgba.at(500, 500);
    let set = Cleaning::default();
    assert_eq!(middle(&set, &[]), [255, 255, 255, 255]);
    assert_eq!(middle(&Cleaning { gap: 0.0, ..set }, &[]), [0; 4]);
    assert_eq!(middle(&Cleaning { fill: false, ..set }, &[]), [0; 4]);
    // One click turns a single room around.
    let here = [500.0 / page.w as f32, 500.0 / page.h as f32];
    assert_eq!(middle(&set, &[here]), [0; 4]);
    assert_eq!(middle(&Cleaning { fill: false, ..set }, &[here]), [255, 255, 255, 255]);
    // Outside nothing is filled.
    let done = clean(&page, &set, &[]);
    assert_eq!(done.rgba.at(750, 500), [0; 4]);
    assert_eq!(done.parts.len(), 1);
}

#[test]
fn dust_goes_and_dots_stay() {
    let mut s = Sheet::a4(8);
    s.line(&[[100.0, 60.0], [100.0, 110.0]], 3.0, Tool::Ink, GREY);
    // The dot of the i, and dust
    s.line(&[[100.0, 52.0], [100.1, 52.0]], 1.6, Tool::Ink, GREY);
    s.line(&[[30.0, 250.0], [30.1, 250.0]], 1.2, Tool::Ink, GREY);
    s.line(&[[160.0, 200.0], [160.1, 200.0]], 0.5, Tool::Ink, GREY);
    let page = on_white(&s, 2);
    assert_eq!(clean(&page, &Cleaning::default(), &[]).parts.len(), 2);
    assert_eq!(clean(&page, &Cleaning { specks: 0.0, ..Cleaning::default() }, &[]).parts.len(), 4);
}

#[test]
fn eight_drawings_in_reading_order() {
    let s = doodles();
    let p = doodlewright_sample::page_photo(2400);
    let photo = developed(&p);
    let q = page::find(&photo).unwrap();
    let size = page::flat_size(&q.corners, [photo.w, photo.h], 2970);
    let done = run::cleaned(run::flat(&photo, Some(&q.corners), size), &Cleaning::default(), &[], 14.0);
    assert_eq!(done.many.len(), 8);
    let k = size[0] as f32 / 297.0;
    for (d, want) in done.many.iter().zip(doodlewright_sample::art::DOODLES) {
        let got = [d.x0, d.y0, d.x1, d.y1].map(|v| v as f32 / k);
        for i in 0..4 {
            assert!((got[i] - want[i]).abs() < 4.0, "{got:?} {want:?}");
        }
    }
    let _ = compare;
    let _ = s;
}
