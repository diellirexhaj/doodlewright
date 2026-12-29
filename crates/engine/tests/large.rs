//! A photo with twelve million points, as phones take them. On its own, so that the time means something.

mod common;

use common::developed;
use doodlewright_engine::clean::Cleaning;
use doodlewright_engine::{page, run};
use doodlewright_sample::{Shot, doodles, photograph};
use std::time::Instant;

#[test]
fn twelve_megapixels() {
    let photo = developed(&photograph(&doodles(), &Shot { size: [4032, 3024], tilt: 0.2, ..Shot::default() }));
    let begun = Instant::now();
    let q = page::find(&photo).expect("a page");
    let found = begun.elapsed();
    let size = page::flat_size(&q.corners, [photo.w, photo.h], 4000);
    let flat = run::flat(&photo, Some(&q.corners), size);
    let laid = begun.elapsed();
    let done = run::cleaned(flat, &Cleaning::default(), &[], 14.0);
    let all = begun.elapsed();
    println!("{size:?}: page found {found:.2?}, flat after {laid:.2?}, clean and cut after {all:.2?}");
    assert_eq!(done.many.len(), 8);
    // Far above what it needs, so that a busy computer does not fail it
    assert!(all.as_secs() < 30, "{all:?}");
}
