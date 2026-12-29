//! The program without a window, as a script calls it.

use doodlewright_sample::{photograph, walk, walk_shot};
use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn doodle(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_doodle")).args(args).output().unwrap();
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    (out.status.code().unwrap(), text(&out.stdout), text(&out.stderr))
}

fn take(folder: &Path, name: &str, step: usize) -> String {
    let p = photograph(&walk(step, 8), &walk_shot(step, 1500));
    let f = folder.join(name);
    std::fs::write(&f, p.jpeg()).unwrap();
    f.to_string_lossy().into_owned()
}

fn empty(folder: &Path) -> String {
    let f = folder.join("empty.png");
    image::RgbImage::from_pixel(900, 1200, image::Rgb([236, 233, 226])).save(&f).unwrap();
    f.to_string_lossy().into_owned()
}

#[test]
fn a_folder_becomes_an_animation() {
    let dir = tempfile::tempdir().unwrap();
    let photos = dir.path().join("in");
    std::fs::create_dir(&photos).unwrap();
    // Ten comes after two.
    for (name, step) in [("hop_10.jpg", 4), ("hop_2.jpg", 2), ("hop_1.jpg", 0)] {
        take(&photos, name, step);
    }
    let (out, project) = (dir.path().join("out"), dir.path().join("a.doodle"));
    let (out_name, project_name) = (out.to_string_lossy(), project.to_string_lossy());
    let (code, said, errors) = doodle(&["make", &photos.to_string_lossy(), "--out", &out_name, "--height", "200", "--save", &project_name, "--json"]);
    assert_eq!(code, 0, "{errors}");
    let v: Value = serde_json::from_str(&said).unwrap();
    assert_eq!((v["name"].as_str(), v["frames"].as_u64(), v["height"].as_u64()), (Some("hop"), Some(3), Some(200)));
    let order: Vec<&str> = v["photos"].as_array().unwrap().iter().map(|p| p["photo"].as_str().unwrap().rsplit(['/', '\\']).next().unwrap()).collect();
    assert_eq!(order, ["hop_1.jpg", "hop_2.jpg", "hop_10.jpg"]);
    assert!(v["photos"].as_array().unwrap().iter().all(|p| p["page"] == true && p["drawings"] == 1));
    for i in 1..=3 {
        let g = image::open(out.join(format!("hop_0{i}.png"))).unwrap().to_rgba8();
        assert_eq!((g.width() as u64, g.height()), (v["width"].as_u64().unwrap(), 200));
        assert!(g.get_pixel(0, 0)[3] == 0 && g.pixels().any(|p| p[3] == 255));
    }
    assert!(["hop.png", "hop.json", "hop.tres"].iter().all(|f| out.join(f).is_file()));

    // The project gives the same again, and an option on top of it counts.
    let again = dir.path().join("again");
    let (code, _, errors) = doodle(&["make", &project_name, "--out", &again.to_string_lossy(), "--only", "png", "--name", "../b c", "-q"]);
    assert_eq!((code, errors.as_str()), (0, ""));
    assert_eq!(std::fs::read(again.join("b_c_02.png")).unwrap(), std::fs::read(out.join("hop_02.png")).unwrap());
    assert_eq!(std::fs::read_dir(&again).unwrap().count(), 3);
}

#[test]
fn a_photo_without_a_drawing_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let (good, bare, out) = (take(dir.path(), "a_1.jpg", 1), empty(dir.path()), dir.path().join("out"));
    let (code, said, _) = doodle(&["make", &good, &bare, "--out", &out.to_string_lossy()]);
    assert_eq!(code, 1);
    assert!(said.contains("empty.png: no drawing, no page edge found") && said.contains("1 frame of"), "{said}");
    assert!(out.join("a_01.png").is_file());

    let nowhere = dir.path().join("nowhere");
    let (code, _, errors) = doodle(&["make", &bare, "--out", &nowhere.to_string_lossy()]);
    assert_eq!(code, 1);
    assert!(errors.contains("nothing was written") && !nowhere.exists());

    let (code, said, _) = doodle(&["check", &good, &bare, "--json"]);
    let v: Value = serde_json::from_str(&said).unwrap();
    assert_eq!(code, 1);
    assert_eq!(v[0]["page"].as_array().unwrap().len(), 4);
    assert_eq!(v[0]["drawings"].as_array().unwrap().len(), 1);
    assert!(v[1]["page"].is_null() && v[1]["drawings"].as_array().unwrap().is_empty());
}

#[test]
fn wrong_use_gives_two_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    let out_name = out.to_string_lossy().into_owned();
    let text = dir.path().join("a.jpg");
    std::fs::write(&text, "not a photo").unwrap();
    // The first bytes of a photo from an iPhone
    let heic = dir.path().join("b.heic");
    std::fs::write(&heic, b"\0\0\0\x18ftypheic\0\0\0\0mif1heic").unwrap();
    let bare = dir.path().join("bare");
    std::fs::create_dir(&bare).unwrap();
    let good = take(dir.path(), "c.jpg", 0);
    let at = |p: &Path| p.to_string_lossy().into_owned();
    let cases: [(Vec<&str>, &str); 7] = [
        (vec!["make", &at(&text), "--out", &out_name], "a.jpg"),
        (vec!["make", &good, &at(&text), "--out", &out_name], "a.jpg"),
        (vec!["make", &at(&heic), "--out", &out_name], "HEIC"),
        (vec!["make", &at(&bare), "--out", &out_name], "no photos"),
        (vec!["make", &at(&dir.path().join("gone.jpg")), "--out", &out_name], "does not exist"),
        (vec!["make", &good, "--fps", "0", "--out", &out_name], "a number from 1 to 60"),
        (vec!["make"], "required"),
    ]
    .map(|(a, b)| (a.into_iter().map(|s| &*s.to_string().leak()).collect(), b));
    for (args, why) in cases {
        let (code, _, errors) = doodle(&args);
        assert_eq!(code, 2, "{args:?} {errors}");
        assert!(errors.contains(why), "{args:?} {errors}");
        assert!(!out.exists(), "{args:?}");
    }
}
