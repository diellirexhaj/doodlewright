//! Reads photos the right way up, and puts their names into the order that people expect.

use crate::img::{Grid, Rgb};
use image::{DynamicImage, ImageDecoder, ImageReader};
use std::cmp::Ordering;
use std::path::{Path, PathBuf};

pub const KINDS: [&str; 7] = ["jpg", "jpeg", "png", "webp", "bmp", "tif", "tiff"];

/// More points than any phone takes. Larger pictures are most likely a mistake or a trap.
const MOST: u64 = 250_000_000;

pub fn read(path: &Path) -> Result<Rgb, String> {
    let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
    let ending = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if ending == "heic" || ending == "heif" {
        return Err(format!("{name}: HEIC photos cannot be read. Save it as JPEG, or set the iPhone to Settings > Camera > Formats > Most Compatible"));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("{name}: {e}"))?;
    decode(&bytes).map_err(|e| format!("{name}: {e}"))
}

pub fn decode(bytes: &[u8]) -> Result<Rgb, String> {
    let told = |e: image::ImageError| match e {
        image::ImageError::Unsupported(_) => "this is not a picture that can be read".to_string(),
        e => format!("the picture is damaged ({e})"),
    };
    let reader = ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    let mut decoder = reader.into_decoder().map_err(told)?;
    let (w, h) = decoder.dimensions();
    if w as u64 * h as u64 > MOST {
        return Err(format!("{w} x {h} points are too many"));
    }
    if w < 16 || h < 16 {
        return Err(format!("{w} x {h} points are too few"));
    }
    // Phones store the picture as the sensor saw it, and a note how it was held.
    let held = decoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut picture = DynamicImage::from_decoder(decoder).map_err(told)?;
    picture.apply_orientation(held);
    Ok(flat(picture))
}

/// See-through parts become white, like paper.
fn flat(picture: DynamicImage) -> Rgb {
    let (w, h) = (picture.width() as usize, picture.height() as usize);
    if picture.color().has_alpha() {
        let p = picture.into_rgba8().into_raw();
        let over = |c: u8, a: u8| ((c as u32 * a as u32 + 255 * (255 - a as u32) + 127) / 255) as u8;
        return Grid { w, h, px: p.as_chunks::<4>().0.iter().map(|p| [over(p[0], p[3]), over(p[1], p[3]), over(p[2], p[3])]).collect() };
    }
    Grid { w, h, px: picture.into_rgb8().into_raw().as_chunks::<3>().0.to_vec() }
}

/// Numbers in names count as numbers, so scan_2 comes before scan_10.
pub fn by_name(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    let number = |c: &mut std::iter::Peekable<std::str::Chars>| {
        let mut s = String::new();
        while let Some(d) = c.next_if(char::is_ascii_digit) {
            s.push(d);
        }
        let short = s.trim_start_matches('0').to_string();
        (short.len(), short, s.len())
    };
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let order = number(&mut a).cmp(&number(&mut b));
                if order != Ordering::Equal {
                    return order;
                }
            }
            (Some(x), Some(y)) => {
                let order = x.to_lowercase().cmp(y.to_lowercase()).then(Ordering::Equal);
                if order != Ordering::Equal {
                    return order;
                }
                a.next();
                b.next();
            }
        }
    }
}

/// All photos that are meant by some files and folders. Files that are named stay, whatever their
/// ending is; folders give what looks like a photo. Sorted by name, each once.
pub fn gather(paths: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let mut out: Vec<PathBuf> = Vec::new();
    for p in paths {
        if p.is_dir() {
            let all = std::fs::read_dir(p).map_err(|e| format!("{}: {e}", p.display()))?;
            let photo = |f: &PathBuf| f.is_file() && f.extension().is_some_and(|e| KINDS.contains(&e.to_string_lossy().to_lowercase().as_str()));
            out.extend(all.filter_map(|e| Some(e.ok()?.path())).filter(photo));
        } else if p.exists() {
            out.push(p.clone());
        } else {
            return Err(format!("{} does not exist", p.display()));
        }
    }
    let text = |p: &PathBuf| p.to_string_lossy().into_owned();
    out.sort_by(|a, b| {
        let name = |p: &PathBuf| p.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let folder = |p: &PathBuf| p.parent().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        by_name(&folder(a), &folder(b)).then_with(|| by_name(&name(a), &name(b))).then_with(|| text(a).cmp(&text(b)))
    });
    out.dedup();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_with_numbers() {
        let mut all = vec!["scan_10", "scan_2", "Scan_1", "scan_02b", "scan", "IMG 9 (2)", "IMG 9 (10)", "img 10"];
        all.sort_by(|a, b| by_name(a, b));
        assert_eq!(all, ["IMG 9 (2)", "IMG 9 (10)", "img 10", "scan", "Scan_1", "scan_2", "scan_02b", "scan_10"]);
    }

    /// A small JPEG with the note "turned", as phones write it.
    fn turned(note: u8) -> Vec<u8> {
        let mut plain = Vec::new();
        let mut px = [[250u8; 3]; 32 * 16];
        // The upper left quarter is red.
        (0..8).for_each(|y| (0..16).for_each(|x| px[y * 32 + x] = [220, 20, 20]));
        let mut e = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut plain, 95);
        e.encode(px.as_flattened(), 32, 16, image::ExtendedColorType::Rgb8).unwrap();
        let mut exif = vec![0xff, 0xe1, 0, 34];
        exif.extend(b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0");
        exif.extend([note, 0, 0, 0, 0, 0, 0, 0]);
        plain.splice(2..2, exif);
        plain
    }

    #[test]
    fn a_photo_stands_as_the_phone_was_held() {
        let red = |g: &Rgb, x: usize, y: usize| g.at(x, y)[1] < 120;
        let g = decode(&turned(1)).unwrap();
        assert_eq!((g.w, g.h, red(&g, 3, 3)), (32, 16, true));
        // 6: turn it to the right to see it upright, so the red quarter comes to the upper right.
        let g = decode(&turned(6)).unwrap();
        assert_eq!((g.w, g.h), (16, 32));
        assert!(red(&g, 12, 3) && !red(&g, 3, 3));
        let g = decode(&turned(3)).unwrap();
        assert!(red(&g, 28, 13) && !red(&g, 3, 3));
    }

    #[test]
    fn what_is_no_photo_is_said() {
        assert!(decode(b"hello").unwrap_err().contains("not a picture"));
        let mut cut = turned(1);
        cut.truncate(120);
        assert!(decode(&cut).is_err());
        assert!(read(Path::new("IMG_1.HEIC")).unwrap_err().contains("JPEG"));
        assert!(gather(&["no such file.jpg".into()]).is_err());
    }
}
