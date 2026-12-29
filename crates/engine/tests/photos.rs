//! How close the result comes to the drawing that was photographed. All photos are made up.

mod common;

use common::{Marks, judge};
use doodlewright_engine::clean::Cleaning;
use doodlewright_sample::{Shot, Table, doodles, photograph, walk};

fn check(name: &str, m: &Marks) {
    println!(
        "{name:<28} corner {:.2} ‰  same {:.2} %  leftover {:.0} ppm  lost {:.3} %  colour {:.1}  border {:+.1}",
        m.corner,
        100.0 * m.same,
        m.leftover,
        100.0 * m.lost,
        m.colour,
        m.border
    );
    assert!(m.corner < 1.5, "{name}: {m:?}");
    assert!(m.same > 0.96, "{name}: {m:?}");
    assert!(m.leftover < 60.0, "{name}: {m:?}");
    assert!(m.lost < 0.004, "{name}: {m:?}");
    assert!(m.colour < 9.0, "{name}: {m:?}");
    assert!(m.border.abs() < 6.0, "{name}: {m:?}");
}

fn upright(shot: Shot, name: &str) {
    let s = walk(2, 8);
    let p = photograph(&s, &Shot { size: [1950, 2600], ..shot });
    let d = judge(&s, &p, &Cleaning::default()).unwrap_or_else(|| panic!("{name}: no page found"));
    check(name, &d.marks);
}

#[test]
fn from_straight_above() {
    upright(Shot { shadow: None, falloff: 0.0, ..Shot::default() }, "straight above, even light");
}

#[test]
fn from_an_angle_with_a_shadow() {
    upright(Shot { tilt: 0.35, pan: 0.2, roll: 0.15, ..Shot::default() }, "angle, soft shadow");
}

#[test]
fn a_deep_shadow() {
    upright(Shot { tilt: -0.2, roll: -0.2, shadow: Some([0.2, 0.7, 0.5, 0.6]), ..Shot::default() }, "deep shadow");
}

#[test]
fn a_shadow_with_a_sharp_edge() {
    upright(Shot { shadow: Some([0.9, 1.0, 0.5, 0.45]), penumbra: 0.02, ..Shot::default() }, "sharp shadow");
}

#[test]
fn very_warm_light() {
    upright(Shot { light: [0.9, 0.62, 0.34], tilt: 0.2, ..Shot::default() }, "very warm light");
}

#[test]
fn cold_light_on_a_dark_table() {
    upright(Shot { light: [0.62, 0.75, 0.92], table: Table::Dark, roll: 0.3, ..Shot::default() }, "cold light, dark table");
}

#[test]
fn a_blue_cloth() {
    upright(Shot { table: Table::Cloth, tilt: 0.3, pan: -0.25, ..Shot::default() }, "blue cloth");
}

#[test]
fn a_grainy_photo_in_the_evening() {
    upright(Shot { light: [0.42, 0.33, 0.22], noise: 0.03, blur: 1.8, quality: 75, ..Shot::default() }, "dark and grainy");
}

#[test]
fn a_page_of_small_drawings() {
    let s = doodles();
    let p = doodlewright_sample::page_photo(3600);
    let d = judge(&s, &p, &Cleaning::default()).unwrap();
    check("page of eight drawings", &d.marks);
}
