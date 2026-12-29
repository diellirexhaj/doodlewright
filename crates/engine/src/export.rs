//! Writes the finished frames: single pictures, a sheet with a list, and an animation for Godot.

use crate::img::{Grid, Rgba};
use crate::project::{Project, plain_name};
use crate::run::Lined;
use rayon::prelude::*;
use serde_json::{Map, json};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct What {
    /// One picture per frame
    pub frames: bool,
    /// One picture with all frames, and where they are as JSON
    pub sheet: bool,
    /// `SpriteFrames` for Godot 4. Needs the sheet.
    pub godot: bool,
}

impl Default for What {
    fn default() -> Self {
        Self { frames: true, sheet: true, godot: true }
    }
}

/// The longest side that Godot and most graphics cards take
pub const LARGEST: usize = 16384;
/// Between the frames on the sheet, so that smooth drawing does not pick up the neighbour
const GAP: usize = 2;

/// Rows and columns that come closest to a square.
fn columns(n: usize, w: usize, h: usize) -> usize {
    let long = |c: usize| (c * (w + GAP)).max(n.div_ceil(c) * (h + GAP));
    (1..=n).min_by_key(|c| (long(*c), n.div_ceil(*c) * c, *c)).unwrap_or(1)
}

fn store(path: &Path, g: &Rgba) -> Result<(), String> {
    use image::ImageEncoder;
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    let mut bytes = Vec::new();
    PngEncoder::new_with_quality(&mut bytes, CompressionType::Default, FilterType::Adaptive)
        .write_image(g.px.as_flattened(), g.w as u32, g.h as u32, image::ExtendedColorType::Rgba8)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// Files that will be written, in the same order as [`write`] gives them back.
pub fn plan(project: &Project, frames: usize, folder: &Path, what: What) -> Vec<PathBuf> {
    let name = plain_name(&project.name);
    let digits = frames.to_string().len().max(2);
    let mut out = Vec::new();
    if what.frames {
        out.extend((1..=frames).map(|i| folder.join(format!("{name}_{i:0digits$}.png"))));
    }
    if what.sheet || what.godot {
        out.push(folder.join(format!("{name}.png")));
    }
    if what.sheet {
        out.push(folder.join(format!("{name}.json")));
    }
    if what.godot {
        out.push(folder.join(format!("{name}.tres")));
    }
    out
}

pub fn write(project: &Project, lined: &Lined, folder: &Path, what: What) -> Result<Vec<PathBuf>, String> {
    let n = lined.sprites.len();
    if n == 0 {
        return Err("there is no drawing to write".into());
    }
    let [w, h] = lined.size(project);
    let cols = columns(n, w, h);
    let (sheet_w, sheet_h) = (cols * (w + GAP) - GAP, n.div_ceil(cols) * (h + GAP) - GAP);
    if (what.sheet || what.godot) && sheet_w.max(sheet_h) > LARGEST {
        return Err(format!("a sheet of {sheet_w} x {sheet_h} points is larger than the {LARGEST} that games can load. Choose a smaller height"));
    }
    let files = plan(project, n, folder, what);
    // A photo must never be lost because a frame has the same name.
    let same = |a: &Path, b: &Path| matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b);
    if let Some(f) = files.iter().find(|f| project.photos.iter().any(|p| same(f, &p.path))) {
        return Err(format!("{} is one of your photos and would be overwritten. Choose another folder or name", f.display()));
    }
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let all: Vec<Rgba> = (0..n).into_par_iter().map(|i| lined.finished(i, [w, h])).collect();
    let mut left = files.iter();
    if what.frames {
        let to: Vec<&PathBuf> = left.by_ref().take(n).collect();
        all.par_iter().zip(to).try_for_each(|(g, f)| store(f, g))?;
    }
    let name = plain_name(&project.name);
    let place = |i: usize| [i % cols * (w + GAP), i / cols * (h + GAP)];
    if what.sheet || what.godot {
        let mut sheet = Grid::new(sheet_w, sheet_h, [0u8; 4]);
        for (i, g) in all.iter().enumerate() {
            let [x, y] = place(i);
            for r in 0..h {
                sheet.px[(y + r) * sheet_w + x..][..w].copy_from_slice(&g.px[r * w..][..w]);
            }
        }
        store(left.next().ok_or("no name for the sheet")?, &sheet)?;
    }
    let text = |f: Option<&PathBuf>, t: String| {
        let f = f.ok_or("no name for a file")?;
        std::fs::write(f, t).map_err(|e| format!("{}: {e}", f.display()))
    };
    let holds: Vec<u32> = lined.frame.iter().map(|f| project.frames[*f].hold).collect();
    let fps = project.settings.fps;
    if what.sheet {
        let k = h as f32 / lined.strip.h.max(1) as f32;
        let pivot = lined.strip.pivot.map(|v| ((v as f32 * k) * 10.0).round() / 10.0);
        let mut frames = Map::new();
        let digits = n.to_string().len().max(2);
        for (i, hold) in holds.iter().enumerate() {
            let [x, y] = place(i);
            let whole = json!({"x": 0, "y": 0, "w": w, "h": h});
            let one = json!({
                "frame": {"x": x, "y": y, "w": w, "h": h},
                "rotated": false, "trimmed": false,
                "spriteSourceSize": whole, "sourceSize": {"w": w, "h": h},
                "duration": (1000.0 * *hold as f32 / fps).round() as u32,
            });
            frames.insert(format!("{name}_{:0digits$}", i + 1), one);
        }
        let list = json!({
            "frames": frames,
            "meta": {
                "app": "https://github.com/diellirexhaj/doodlewright", "version": env!("CARGO_PKG_VERSION"),
                "image": format!("{name}.png"), "format": "RGBA8888", "size": {"w": sheet_w, "h": sheet_h}, "scale": "1",
                "frameTags": [{"name": name, "from": 0, "to": n - 1, "direction": "forward"}],
                "pivot": {"x": pivot[0], "y": pivot[1]}, "loop": project.settings.looped,
            },
        });
        text(left.next(), serde_json::to_string_pretty(&list).map_err(|e| e.to_string())? + "\n")?;
    }
    if what.godot {
        text(left.next(), godot(&name, (0..n).map(place), [w, h], &holds, fps, project.settings.looped))?;
    }
    Ok(files)
}

/// An animation that points to the sheet. A path without `res://` is looked for next to the file, so
/// both can be anywhere in a project as long as they stay together.
fn godot(name: &str, places: impl Iterator<Item = [usize; 2]> + Clone, size: [usize; 2], holds: &[u32], fps: f32, looped: bool) -> String {
    use std::fmt::Write;
    let mut s = format!(
        "[gd_resource type=\"SpriteFrames\" load_steps={} format=3]\n\n[ext_resource type=\"Texture2D\" path=\"{name}.png\" id=\"1\"]\n",
        holds.len() + 2
    );
    for (i, [x, y]) in places.enumerate() {
        let _ = write!(
            s,
            "\n[sub_resource type=\"AtlasTexture\" id=\"frame_{}\"]\natlas = ExtResource(\"1\")\nregion = Rect2({x}, {y}, {}, {})\n",
            i + 1,
            size[0],
            size[1]
        );
    }
    let frames: Vec<String> =
        holds.iter().enumerate().map(|(i, h)| format!("{{\n\"duration\": {h}.0,\n\"texture\": SubResource(\"frame_{}\")\n}}", i + 1)).collect();
    let _ = write!(
        s,
        "\n[resource]\nanimations = [{{\n\"frames\": [{}],\n\"loop\": {looped},\n\"name\": &\"{name}\",\n\"speed\": {fps:?}\n}}]\n",
        frames.join(", ")
    );
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheets_are_nearly_square() {
        assert_eq!(columns(8, 256, 512), 4);
        assert_eq!(columns(1, 100, 100), 1);
        assert_eq!(columns(9, 100, 100), 3);
        assert_eq!(columns(2, 100, 400), 2);
    }

    #[test]
    fn an_animation_for_godot() {
        let t = godot("walk", [[0, 0], [66, 0]].into_iter(), [64, 96], &[1, 3], 8.0, true);
        assert!(t.starts_with("[gd_resource type=\"SpriteFrames\" load_steps=4 format=3]"));
        assert!(t.contains("region = Rect2(66, 0, 64, 96)") && t.contains("\"duration\": 3.0") && t.contains("\"speed\": 8.0"));
        assert_eq!(t.matches("ext_resource").count(), 1);
    }
}
