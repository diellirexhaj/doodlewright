//! Doodlewright without a window, for scripts.

use clap::{Args, Parser, Subcommand, ValueEnum};
use doodlewright_engine::align::LineUp;
use doodlewright_engine::export::{self, What};
use doodlewright_engine::project::{ENDING, Project, Split, plain_name};
use doodlewright_engine::run::{self, Seen};
use doodlewright_engine::{page, photo};
use serde_json::json;
use std::io::IsTerminal as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Turns phone photos of paper drawings into clean, lined-up game sprites.
#[derive(Parser)]
#[command(
    name = "doodle",
    version,
    after_help = "Exit codes:\n  0  done\n  1  done, but at least one photo had no drawing on it\n  2  wrong use, or a file that cannot be read or written"
)]
struct Cli {
    #[command(subcommand)]
    what: Do,
}

#[derive(Subcommand)]
enum Do {
    /// Clean photos, cut out the drawings, line them up and write the files
    Make(Make),
    /// Only say what is on the photos. Writes nothing
    Check {
        /// Photos and folders
        #[arg(required = true)]
        photos: Vec<PathBuf>,
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
    /// Write made-up photos to try the program with
    Example { folder: PathBuf },
}

#[derive(Args)]
struct Make {
    /// Photos and folders, or one .doodle project
    #[arg(required = true)]
    photos: Vec<PathBuf>,
    /// Folder for the finished files
    #[arg(short, long, default_value = "sprites")]
    out: PathBuf,
    /// Name of the files and the animation. Without it: the name of the photos
    #[arg(short, long)]
    name: Option<String>,
    /// How many drawings are on a photo
    #[arg(long, value_enum)]
    frames: Option<Frames>,
    /// What stays at one place in all frames
    #[arg(long, value_enum)]
    line_up: Option<Line>,
    /// Height of the frames in pixels, 0 for as large as photographed [default: 512]
    #[arg(long, value_parser = clap::value_parser!(u32).range(0..=8000))]
    height: Option<u32>,
    /// Empty pixels around every frame [default: 2]
    #[arg(long, value_parser = clap::value_parser!(u32).range(0..=256))]
    room: Option<u32>,
    /// Pictures per second [default: 8]
    #[arg(long, value_parser = range::<1, 60>)]
    fps: Option<f32>,
    /// Play the animation only once
    #[arg(long)]
    once: bool,
    /// How faint a line may be, from 0 to 1 [default: 0.5]
    #[arg(long, value_parser = range::<0, 1>)]
    faint: Option<f32>,
    /// Size of spots that go, in thousandths of the page [default: 2.5]
    #[arg(long, value_parser = range::<0, 100>)]
    specks: Option<f32>,
    /// Outlines with gaps up to this size count as closed, in thousandths of the page [default: 6]
    #[arg(long, value_parser = range::<0, 100>)]
    gap: Option<f32>,
    /// Parts closer than this are one drawing, in thousandths of the page [default: 14]
    #[arg(long, value_parser = range::<0, 500>)]
    join: Option<f32>,
    /// Make colours stronger, from 0 to 1 [default: 0]
    #[arg(long, value_parser = range::<0, 1>)]
    stronger: Option<f32>,
    /// Leave the paper inside of outlines see-through
    #[arg(long)]
    no_fill: bool,
    /// Do not look for the sheet, use the photos as they are
    #[arg(long)]
    no_page: bool,
    /// Do not even out light and shadows
    #[arg(long)]
    no_light: bool,
    /// Which files to write. Can be given several times
    #[arg(long, value_enum)]
    only: Vec<Files>,
    /// Also save a project that the window can open
    #[arg(long, value_name = "FILE")]
    save: Option<PathBuf>,
    /// Print JSON
    #[arg(long)]
    json: bool,
    /// Print nothing but errors
    #[arg(short, long)]
    quiet: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum Frames {
    Auto,
    One,
    Many,
}

#[derive(Clone, Copy, ValueEnum)]
enum Line {
    Feet,
    Centre,
    Match,
    Paper,
}

#[derive(Clone, Copy, ValueEnum, PartialEq)]
enum Files {
    /// One PNG per frame
    Png,
    /// All frames on one PNG, and JSON with their places
    Sheet,
    /// SpriteFrames for Godot 4, and the sheet
    Godot,
}

fn range<const LO: i32, const HI: i32>(s: &str) -> Result<f32, String> {
    s.parse().ok().filter(|v: &f32| (LO as f32..=HI as f32).contains(v)).ok_or_else(|| format!("a number from {LO} to {HI}"))
}

fn name(p: &Path) -> String {
    p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned())
}

fn gathered(paths: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let all = photo::gather(paths)?;
    if all.is_empty() { Err("there are no photos in this folder".into()) } else { Ok(all) }
}

fn project(m: &Make) -> Result<Project, String> {
    let one = m.photos.iter().find(|p| p.extension().is_some_and(|e| e == ENDING));
    let mut p = match one {
        Some(f) if m.photos.len() == 1 => Project::open(f)?,
        Some(_) => return Err("a project has to stand alone, without more photos".into()),
        None => Project::new(gathered(&m.photos)?),
    };
    if let Some(n) = &m.name {
        p.name = plain_name(n);
    }
    let s = &mut p.settings;
    if let Some(f) = m.frames {
        s.split = [Split::Auto, Split::One, Split::Many][f as usize];
    }
    if let Some(l) = m.line_up {
        s.line_up = [LineUp::Feet, LineUp::Centre, LineUp::Match, LineUp::Paper][l as usize];
    }
    fn set<T: Copy>(to: &mut T, from: Option<T>) {
        *to = from.unwrap_or(*to);
    }
    set(&mut s.height, m.height);
    set(&mut s.room, m.room);
    set(&mut s.fps, m.fps);
    set(&mut s.join, m.join);
    set(&mut s.cleaning.faint, m.faint);
    set(&mut s.cleaning.specks, m.specks);
    set(&mut s.cleaning.gap, m.gap);
    set(&mut s.cleaning.stronger, m.stronger);
    s.looped &= !m.once;
    s.cleaning.fill &= !m.no_fill;
    s.cleaning.light &= !m.no_light;
    s.page &= !m.no_page;
    Ok(p)
}

fn make(m: &Make) -> Result<ExitCode, String> {
    let mut p = project(m)?;
    let say = |t: String| {
        if !m.quiet && !m.json {
            println!("{t}");
        }
    };
    // Not into a log file
    let moving = !m.quiet && !m.json && std::io::stderr().is_terminal();
    let done = run::all(&mut p, &|i, n, path| {
        if moving {
            eprint!("\r{}/{n} {}\x1b[K", i + 1, name(path));
        }
    })?;
    if moving {
        eprint!("\r\x1b[K");
    }
    let count = |i: usize| p.frames.iter().filter(|f| f.photo == i).count();
    let empty: Vec<usize> = (0..p.photos.len()).filter(|i| count(*i) == 0).collect();
    for (i, f) in p.photos.iter().enumerate() {
        let sheet = if p.settings.page && !done.flat[i] { ", no page edge found, used as it is" } else { "" };
        say(format!("{}: {}{sheet}", name(&f.path), counted(count(i), "drawing")));
    }
    let lined = run::line_up(&p, &|i| done.pages.get(i).cloned());
    if lined.sprites.is_empty() {
        eprintln!("There is no drawing on any photo, so nothing was written.");
        return Ok(ExitCode::from(1));
    }
    let what = if m.only.is_empty() {
        What::default()
    } else {
        What { frames: m.only.contains(&Files::Png), sheet: m.only.contains(&Files::Sheet), godot: m.only.contains(&Files::Godot) }
    };
    let files = export::write(&p, &lined, &m.out, what)?;
    if let Some(f) = &m.save {
        p.save(f)?;
    }
    let [w, h] = lined.size(&p);
    if m.json {
        let photos: Vec<_> = p.photos.iter().enumerate().map(|(i, f)| json!({"photo": f.path, "page": done.flat[i], "drawings": count(i)})).collect();
        let all = json!({"name": p.name, "frames": lined.sprites.len(), "width": w, "height": h, "photos": photos, "files": files});
        println!("{}", serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?);
    }
    say(format!("{} of {w} x {h} pixels, {} in {}", counted(lined.sprites.len(), "frame"), counted(files.len(), "file"), m.out.display()));
    Ok(ExitCode::from(u8::from(!empty.is_empty())))
}

fn counted(n: usize, what: &str) -> String {
    match n {
        0 => format!("no {what}"),
        1 => format!("1 {what}"),
        n => format!("{n} {what}s"),
    }
}

fn check(photos: &[PathBuf], as_json: bool) -> Result<ExitCode, String> {
    let p = Project::new(gathered(photos)?);
    let mut out = Vec::new();
    let mut empty = false;
    for f in &p.photos {
        let raw = run::load(&f.path, 0)?;
        let seen: Seen = run::look(&raw);
        let corners = run::corners(f, &seen, true);
        let size = corners.map_or([raw.w, raw.h], |c| page::flat_size(&c, seen.size, p.detail as usize));
        let done = run::cleaned(run::flat(&raw, corners.as_ref(), size), &p.settings.cleaning, &[], p.settings.join);
        empty |= done.many.is_empty();
        if as_json {
            let share = |v: u32, n: usize| (v as f64 / n as f64 * 1e4).round() / 1e4;
            let boxes: Vec<_> =
                done.many.iter().map(|d| json!([share(d.x0, size[0]), share(d.y0, size[1]), share(d.x1 + 1, size[0]), share(d.y1 + 1, size[1])])).collect();
            let q = corners.map(|c| c.map(|p| p.map(|v| (v * 10.0).round() / 10.0)));
            out.push(json!({"photo": f.path, "width": raw.w, "height": raw.h, "page": q, "drawings": boxes}));
        } else {
            let sheet = if corners.is_some() { "page found" } else { "no page edge" };
            println!("{}: {} x {}, {sheet}, {}", name(&f.path), raw.w, raw.h, counted(done.many.len(), "drawing"));
        }
    }
    if as_json {
        println!("{}", serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?);
    }
    Ok(ExitCode::from(u8::from(empty)))
}

fn example(folder: &Path) -> Result<ExitCode, String> {
    for f in doodlewright_sample::write_example(folder)? {
        println!("{}", f.display());
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    let done = match Cli::parse().what {
        Do::Make(m) => make(&m),
        Do::Check { photos, json } => check(&photos, json),
        Do::Example { folder } => example(&folder),
    };
    done.unwrap_or_else(|e| {
        eprintln!("doodle: {e}");
        ExitCode::from(2)
    })
}
