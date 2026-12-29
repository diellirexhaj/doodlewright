//! Made-up drawings on made-up paper, photographed with a made-up phone. The right answer is known
//! for every point, so the tests can measure how close the program comes. Real photos can still
//! behave in other ways.

pub mod art;
pub mod camera;

pub use art::{Sheet, doodles, walk};
pub use camera::{Photo, Shot, Table, photograph};

/// A number between 0 and 1 that looks random and is always the same for the same place.
pub fn hash(x: i64, y: i64, seed: u64) -> f32 {
    let mut v = (x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (y as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f) ^ seed.wrapping_mul(0x1656_67b1_9e37_79f9);
    v = (v ^ (v >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    v = (v ^ (v >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((v ^ (v >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// Smooth hills between 0 and 1, about one per `size` points.
pub fn hills(x: f32, y: f32, size: f32, seed: u64) -> f32 {
    let (x, y) = (x / size, y / size);
    let (i, j) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (ease(x - i), ease(y - j));
    let c = |a: i64, b: i64| hash(i as i64 + a, j as i64 + b, seed);
    (c(0, 0) * (1.0 - u) + c(1, 0) * u) * (1.0 - v) + (c(0, 1) * (1.0 - u) + c(1, 1) * u) * v
}

/// Photos of a walk in eight steps, one drawing per sheet, each lying a bit elsewhere.
pub fn walk_photos(long: usize) -> Vec<Photo> {
    (0..8).map(|i| photograph(&walk(i, 8), &walk_shot(i, long))).collect()
}

pub fn walk_shot(i: usize, long: usize) -> Shot {
    let r = |k: i64| hash(i as i64, k, 77) * 2.0 - 1.0;
    Shot {
        size: [long * 3 / 4, long],
        tilt: 0.12 + 0.14 * r(0).abs(),
        pan: 0.13 * r(1),
        roll: 0.11 * r(2),
        fill: 0.9 + 0.03 * r(3),
        shadow: Some([0.75 + 0.3 * r(4), 0.95 + 0.2 * r(5), 0.55, 0.45]),
        seed: 100 + i as u64,
        ..Shot::default()
    }
}

/// One photo of a page full of small drawings.
pub fn page_photo(long: usize) -> Photo {
    photograph(&doodles(), &Shot { size: [long, long * 3 / 4], tilt: 0.22, pan: -0.1, roll: -0.05, seed: 9, ..Shot::default() })
}

/// Writes the photos of the walk, and the page of small drawings into a folder of its own.
pub fn write_example(folder: &std::path::Path) -> Result<Vec<std::path::PathBuf>, String> {
    let told = |p: &std::path::Path, e: std::io::Error| format!("{}: {e}", p.display());
    let page = folder.join("page");
    let walk = folder.join("walk");
    for f in [&page, &walk] {
        std::fs::create_dir_all(f).map_err(|e| told(f, e))?;
    }
    let mut out = Vec::new();
    let mut save = |to: std::path::PathBuf, p: &Photo| {
        std::fs::write(&to, p.jpeg()).map_err(|e| told(&to, e))?;
        out.push(to);
        Ok::<(), String>(())
    };
    for (i, p) in walk_photos(2600).iter().enumerate() {
        save(walk.join(format!("walk_{}.jpg", i + 1)), p)?;
    }
    save(page.join("doodles.jpg"), &page_photo(3600))?;
    Ok(out)
}
