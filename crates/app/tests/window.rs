//! The real window, drawn into memory, with a mouse and keys that follow a script. Needs a graphics
//! card or a program that acts as one. Without it, these tests say so and pass.

use std::path::Path;
use std::process::Command;

/// False when there was nothing to draw with.
fn play(folder: &Path, script: &str) -> bool {
    let file = folder.join("steps.txt");
    let place = folder.to_string_lossy().replace('\\', "/");
    std::fs::write(&file, script.replace("DIR", &place)).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_doodlewright")).arg("--script").arg(&file).output().unwrap();
    let (said, errors) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if !out.status.success() && said.is_empty() && !errors.contains("panicked") {
        assert!(std::env::var_os("DOODLEWRIGHT_NEEDS_WINDOW").is_none(), "{errors}");
        eprintln!("not tested, there is no graphics card: {errors}");
        return false;
    }
    assert!(out.status.success(), "{said}\n{errors}");
    true
}

#[test]
fn frames_are_corrected_by_hand() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("page.jpg"), doodlewright_sample::page_photo(3000).jpeg()).unwrap();
    // The places are those of the drawings on the page in a window of 1360 x 860.
    let drawn = play(
        dir.path(),
        "
        expect From paper to game
        drop DIR/page.jpg
        wait
        expect 8 frames
        press Step: Cut out
        wait
        click 438 258
        shift 620 280
        press Join (J)
        wait
        expect 7 frames
        key ctrl Z
        wait
        expect 8 frames
        key ctrl Y
        wait
        expect 7 frames
        key ctrl Z
        wait
        # The tree goes.
        click 804 280
        key Delete
        wait
        expect 7 frames
        # A cut through the house that starts well above it
        press Tool: Split
        drag 620 165 620 390
        wait
        expect 8 frames
        press Tool: New
        drag 700 440 1000 620
        wait
        expect 9 frames
        press Tool: White
        click 454 445
        press Tool: Pick
        click 454 440
        drag 512 500 540 500
        wait
        do save DIR/a.doodle
        expect Saved as
        without not saved
        press New
        expect From paper to game
        drop DIR/a.doodle
        wait
        expect 9 frames
        press Step: Cut out
        press Find the frames again
        wait
        expect 8 frames
        press New
        expect Save the changes first?
        press Cancel
        wait
        expect 8 frames
        press New
        press Do not save
        expect From paper to game
        ",
    );
    assert!(!drawn || dir.path().join("a.doodle").is_file());
}

#[test]
fn from_photos_to_files() {
    let dir = tempfile::tempdir().unwrap();
    for i in [0, 2, 4] {
        let p = doodlewright_sample::photograph(&doodlewright_sample::walk(i, 8), &doodlewright_sample::walk_shot(i, 1600));
        std::fs::write(dir.path().join(format!("hero_{}.jpg", i + 1)), p.jpeg()).unwrap();
    }
    std::fs::write(dir.path().join("zz.jpg"), "not a photo").unwrap();
    let drawn = play(
        dir.path(),
        "
        drop DIR
        wait
        expect 4 photos
        expect cannot be read
        expect 3 frames
        press Photo zz.jpg
        expect This photo cannot be used
        press Step: Cut out
        press Step: Line up
        press Frame 2
        wait
        key ArrowRight
        wait
        expect 1 across, 0 down
        press Back
        wait
        expect 0 across, 0 down
        press Leave this frame out
        wait
        press Step: Play
        wait
        expect / 2
        frames 30
        press Pause
        press Export
        expect Every frame
        press Cancel
        # Bad photos can go, also the last one that is left.
        press Photo zz.jpg
        press Remove zz.jpg
        wait
        expect 3 photos
        do export DIR/out
        wait
        expect files written to
        ",
    );
    let out = dir.path().join("out");
    if drawn {
        for f in ["hero_01.png", "hero_02.png", "hero.png", "hero.json", "hero.tres"] {
            assert!(out.join(f).is_file(), "{f}");
        }
        assert!(!out.join("hero_03.png").exists());
    }
}

#[test]
fn nothing_breaks_when_everything_goes() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.jpg"), "not a photo").unwrap();
    play(
        dir.path(),
        "
        drop DIR/a.jpg
        wait
        press Step: Play
        press Step: Line up
        press Step: Cut out
        press Step: Photo
        press Sheet: By hand
        press To the left
        wait
        move 100 110
        press Remove a.jpg
        expect From paper to game
        key ctrl Z
        wait
        expect a.jpg
        drop DIR/missing.jpg
        expect does not exist
        key Escape
        without does not exist
        size 980x620
        wait
        ",
    );
}
