//! Doodlewright in a window.

// Without this, Windows opens a console next to the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod shot;

use doodlewright_ui::desk::Desk;
use doodlewright_ui::theme;
use eframe::egui::{Context, IconData, Ui, ViewportBuilder};
use std::path::PathBuf;
use std::process::ExitCode;

const HELP: &str = "\
Doodlewright turns phone photos of paper drawings into clean, lined-up game sprites

doodlewright [photos, folders or a project]

  --version    print the version
  --help       print this text

The program \"doodle\" does the same without a window, for scripts.";

struct App(Desk);

impl eframe::App for App {
    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.0.tick(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.0.show(ui);
    }
}

fn icon() -> IconData {
    let read = || {
        let mut r = png::Decoder::new(std::io::Cursor::new(include_bytes!("../assets/icon.png"))).read_info().ok()?;
        let mut rgba = vec![0; r.output_buffer_size()?];
        let info = r.next_frame(&mut rgba).ok()?;
        Some(IconData { width: info.width, height: info.height, rgba })
    };
    read().unwrap_or_default()
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut files = Vec::new();
    match args.first().map(String::as_str) {
        None => {}
        Some("--version") => {
            println!("doodlewright {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Some("--help" | "-h") => {
            println!("{HELP}");
            return ExitCode::SUCCESS;
        }
        // For the pictures of this project and its tests. Not a part of what the program promises.
        Some("--script") => {
            return match shot::run(&args) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::FAILURE
                }
            };
        }
        Some(other) if other.starts_with("--") => {
            eprintln!("doodlewright does not know {other:?}.\n\n{HELP}");
            return ExitCode::from(2);
        }
        Some(_) => files.extend(args.iter().map(PathBuf::from)),
    }
    one_core_for_the_window();
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("Doodlewright")
            .with_app_id("io.github.diellirexhaj.doodlewright")
            .with_icon(icon())
            .with_inner_size([1360.0, 860.0])
            .with_min_inner_size([980.0, 620.0]),
        centered: true,
        ..Default::default()
    };
    let ran = eframe::run_native(
        "Doodlewright",
        options,
        Box::new(move |cc| {
            theme::install(&cc.egui_ctx);
            let mut desk = Desk::new(&cc.egui_ctx);
            if !files.is_empty() {
                desk.add(&files);
            }
            Ok(Box::new(App(desk)))
        }),
    );
    match ran {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("The window could not be opened: {e}");
            ExitCode::FAILURE
        }
    }
}

/// A long calculation leaves one core free, so that the pictures stay smooth.
fn one_core_for_the_window() {
    if std::env::var_os("RAYON_NUM_THREADS").is_none() {
        let n = std::thread::available_parallelism().map_or(2, |n| n.get());
        let _ = rayon::ThreadPoolBuilder::new().num_threads(n.saturating_sub(1).max(1)).build_global();
    }
}
