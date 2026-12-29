//! What the window knows, and everything that can be done in it.

use crate::stage::Eye;
use crate::theme::*;
use crate::work::{Ask, Tell, Which, Worker, clear, opaque};
use doodlewright_engine::export::What;
use doodlewright_engine::photo::{self, KINDS};
use doodlewright_engine::project::{ENDING, Frame, Photo, Project, detail};
use doodlewright_engine::run::{self, Lined, Page, Seen};
use egui::{Color32, Context, Key, Modifiers, Rect, TextureHandle, TextureOptions, Ui, ViewportCommand, pos2, vec2};
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Photo,
    Cut,
    Line,
    Play,
}

pub const TABS: [(Tab, &str); 4] = [(Tab::Photo, "Photo"), (Tab::Cut, "Cut out"), (Tab::Line, "Line up"), (Tab::Play, "Play")];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Pick,
    Draw,
    Split,
    White,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Good,
    Bad,
}

pub struct Message {
    pub tone: Tone,
    pub text: String,
    pub since: Instant,
    /// A folder that can be opened from here
    pub folder: Option<PathBuf>,
}

/// What is on a photo, as far as it is known
pub struct Look {
    pub seen: Seen,
    pub picture: TextureHandle,
    pub thumb: TextureHandle,
}

pub struct Done {
    pub key: u64,
    pub page: Result<Arc<Page>, String>,
}

pub struct Shown {
    pub key: u64,
    pub lined: Arc<Lined>,
    pub pictures: Vec<TextureHandle>,
    /// How far every frame was moved by hand when it was drawn
    pub nudges: Vec<[f32; 2]>,
}

/// A question that has to be answered first
pub enum Sheet {
    Export {
        folder: PathBuf,
        what: What,
    },
    /// Work would be lost. What to do after the answer.
    Unsaved(After),
}

#[derive(Clone, PartialEq)]
pub enum After {
    Close,
    Open(PathBuf),
    New,
}

pub struct Play {
    pub on: bool,
    /// Counted in pictures of the animation
    pub at: f64,
    pub ground: usize,
}

pub struct Desk {
    pub ctx: Context,
    pub worker: Worker,
    todo: VecDeque<Ask>,
    pub project: Project,
    pub file: Option<PathBuf>,
    /// Changes since it was saved
    changed: i64,
    past: Vec<Project>,
    future: Vec<Project>,
    last: Option<(String, Instant)>,
    pub looks: HashMap<Which, Result<Look, String>>,
    pub pages: HashMap<Which, Done>,
    found: u64,
    pub shown: Option<Shown>,
    pub tab: Tab,
    pub tool: Tool,
    pub photo: usize,
    /// Numbers of the chosen frames in the project. The last one that was clicked is `frame`.
    pub chosen: BTreeSet<usize>,
    pub frame: usize,
    /// The picture of the page that is on the stage: which one, cut out or not
    pub on_stage: Option<(usize, bool, TextureHandle)>,
    pub paper: bool,
    pub onion: [bool; 2],
    pub play: Play,
    pub eye: Eye,
    /// A drag on the stage has begun, with what it needs to know.
    pub drag: Option<crate::stage::Drag>,
    pub message: Option<Message>,
    pub sheet: Option<Sheet>,
    /// Whether dialogs of the system may open
    pub dialogs: bool,
    pub start: Option<TextureHandle>,
    pub want_close: bool,
}

fn key_of(v: &impl std::fmt::Debug) -> u64 {
    let mut h = DefaultHasher::new();
    format!("{v:?}").hash(&mut h);
    h.finish()
}

impl Desk {
    pub fn new(ctx: &Context) -> Self {
        let mut d = Self {
            ctx: ctx.clone(),
            worker: Worker::new(ctx),
            todo: VecDeque::new(),
            project: Project::default(),
            file: None,
            changed: 0,
            past: Vec::new(),
            future: Vec::new(),
            last: None,
            looks: HashMap::new(),
            pages: HashMap::new(),
            found: 0,
            shown: None,
            tab: Tab::Photo,
            tool: Tool::Pick,
            photo: 0,
            chosen: BTreeSet::new(),
            frame: 0,
            on_stage: None,
            paper: false,
            onion: [true, false],
            play: Play { on: true, at: 0.0, ground: 0 },
            eye: Eye::default(),
            drag: None,
            message: None,
            sheet: None,
            dialogs: true,
            start: None,
            want_close: false,
        };
        if let Ok(g) = photo::decode(include_bytes!("../assets/start.jpg")) {
            d.start = Some(d.texture("start", opaque(&g)));
        }
        d
    }

    pub fn texture(&self, name: &str, picture: egui::ColorImage) -> TextureHandle {
        let o = TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR };
        self.ctx.load_texture(name, picture, o)
    }

    // ---- changes

    /// Has to be called before a change. Changes with the same tag that follow each other quickly,
    /// like those of a slider, are one step back.
    pub fn edit(&mut self, tag: &str) {
        let same = self.last.as_ref().is_some_and(|(t, at)| t == tag && at.elapsed() < Duration::from_millis(900));
        if !same {
            self.past.push(self.project.clone());
            if self.past.len() > 200 {
                self.past.remove(0);
            }
        }
        self.future.clear();
        self.changed += 1;
        self.last = Some((tag.into(), Instant::now()));
    }

    pub fn can(&self) -> [bool; 2] {
        [!self.past.is_empty(), !self.future.is_empty()]
    }

    pub fn step(&mut self, back: bool) {
        let from = if back { self.past.pop() } else { self.future.pop() };
        let Some(p) = from else { return };
        let old = std::mem::replace(&mut self.project, p);
        if back {
            self.future.push(old)
        } else {
            self.past.push(old)
        }
        self.changed += if back { -1 } else { 1 };
        // A saved state that is passed on the way back still counts as changed, which only asks once too often.
        self.changed = if self.changed == 0 { 1 } else { self.changed };
        self.last = None;
        self.drag = None;
        self.keep_in_range();
    }

    pub fn unsaved(&self) -> bool {
        self.changed != 0 && !self.project.photos.is_empty()
    }

    fn keep_in_range(&mut self) {
        let n = self.project.frames.len();
        self.photo = self.photo.min(self.project.photos.len().saturating_sub(1));
        self.chosen.retain(|i| *i < n);
        self.frame = self.frame.min(n.saturating_sub(1));
    }

    pub fn tell(&mut self, tone: Tone, text: impl Into<String>) {
        self.message = Some(Message { tone, text: text.into(), since: Instant::now(), folder: None });
    }

    pub fn show_tab(&mut self, t: Tab) {
        if self.tab != t {
            self.tab = t;
            self.eye = Eye::default();
            self.drag = None;
        }
    }

    pub fn show_photo(&mut self, i: usize) {
        if self.photo != i {
            self.photo = i;
            self.eye = Eye::default();
            self.drag = None;
            self.chosen.clear();
            if let Some(f) = self.project.frames.iter().position(|f| f.photo == i) {
                self.frame = f;
            }
        }
    }

    pub fn show_frame(&mut self, i: usize) {
        let Some(photo) = self.project.frames.get(i).map(|f| f.photo) else { return };
        self.show_photo(photo);
        self.frame = i;
        self.chosen = [i].into();
        if let Some(n) = self.shown.as_ref().and_then(|s| s.lined.frame.iter().position(|f| *f == i))
            && !self.play.on
        {
            self.play.at = self.start_of(n);
        }
    }

    // ---- photos and files

    pub fn which(&self, i: usize) -> Which {
        let p = &self.project.photos[i];
        (p.path.clone(), p.turn)
    }

    pub fn look(&self, i: usize) -> Option<&Result<Look, String>> {
        self.looks.get(&self.which(i))
    }

    pub fn seen(&self, i: usize) -> Option<&Seen> {
        self.look(i)?.as_ref().ok().map(|l| &l.seen)
    }

    pub fn page(&self, i: usize) -> Option<Arc<Page>> {
        self.pages.get(&self.which(i))?.page.as_ref().ok().cloned()
    }

    pub fn corners(&self, i: usize) -> Option<[[f64; 2]; 4]> {
        run::corners(&self.project.photos[i], self.seen(i)?, self.project.settings.page)
    }

    /// Why a photo gives nothing
    pub fn fault(&self, i: usize) -> Option<&str> {
        self.look(i)?.as_ref().err().map(String::as_str)
    }

    pub fn add(&mut self, paths: &[PathBuf]) {
        if let Some(p) = paths.iter().find(|p| p.extension().is_some_and(|e| e == ENDING)) {
            return self.first_save(After::Open(p.clone()));
        }
        let all = match photo::gather(paths) {
            Ok(a) if a.is_empty() => return self.tell(Tone::Bad, "There are no photos in this folder."),
            Ok(a) => a,
            Err(e) => return self.tell(Tone::Bad, e),
        };
        if self.project.photos.is_empty() {
            // Nothing that could be lost yet: the same photos give the same again.
            return self.reset(Project::new(all), None);
        }
        let known: BTreeSet<PathBuf> = self.project.photos.iter().map(|p| p.path.clone()).collect();
        let new: Vec<PathBuf> = all.into_iter().filter(|p| !known.contains(p)).collect();
        if new.is_empty() {
            return self.tell(Tone::Good, "These photos are already in the list.");
        }
        self.edit("add");
        let at = self.project.photos.len();
        self.project.photos.extend(new.into_iter().map(|path| Photo { path, ..Photo::default() }));
        // More photos have to share the same memory.
        self.project.detail = self.project.detail.min(detail(self.project.photos.len()));
        self.show_photo(at);
    }

    fn reset(&mut self, p: Project, file: Option<PathBuf>) {
        self.project = p;
        self.file = file;
        self.changed = 0;
        (self.past, self.future, self.last) = (Vec::new(), Vec::new(), None);
        self.looks.clear();
        self.pages.clear();
        (self.found, self.shown, self.on_stage, self.sheet) = (0, None, None, None);
        (self.photo, self.frame) = (0, 0);
        self.chosen.clear();
        self.eye = Eye::default();
        self.tab = Tab::Photo;
    }

    /// Asks about changes that would be lost, and goes on.
    pub fn first_save(&mut self, after: After) {
        if self.unsaved() { self.sheet = Some(Sheet::Unsaved(after)) } else { self.go_on(after) }
    }

    pub fn go_on(&mut self, after: After) {
        self.sheet = None;
        match after {
            After::New => self.reset(Project::default(), None),
            After::Open(f) => match Project::open(&f) {
                Ok(p) => self.reset(p, Some(f)),
                Err(e) => self.tell(Tone::Bad, e),
            },
            After::Close => {
                self.changed = 0;
                self.want_close = true;
                self.ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }

    pub fn ask_open(&mut self) {
        if !self.dialogs {
            return;
        }
        let mut all: Vec<&str> = KINDS.to_vec();
        all.push(ENDING);
        let d =
            rfd::FileDialog::new().set_title("Choose photos of drawings, or a project").add_filter("Photos and projects", &all).add_filter("All files", &["*"]);
        if let Some(f) = d.pick_files() {
            self.add(&f);
        }
    }

    /// True when it is saved.
    pub fn save(&mut self) -> bool {
        let file = self.file.clone().or_else(|| {
            let d = rfd::FileDialog::new().set_title("Save the project").add_filter("Doodlewright project", &[ENDING]);
            self.dialogs.then(|| d.set_file_name(format!("{}.{ENDING}", self.project.name)).save_file()).flatten()
        });
        file.is_some_and(|f| self.save_as(&f))
    }

    pub fn save_as(&mut self, file: &Path) -> bool {
        match self.project.save(file) {
            Ok(()) => {
                self.file = Some(file.into());
                self.changed = 0;
                self.last = None;
                self.tell(Tone::Good, format!("Saved as {}", file.display()));
                true
            }
            Err(e) => {
                self.tell(Tone::Bad, format!("Not saved. {e}"));
                false
            }
        }
    }

    pub fn ask_export(&mut self) {
        if self.shown.as_ref().is_none_or(|s| s.lined.sprites.is_empty()) {
            return;
        }
        let near = self.file.as_ref().or(self.project.photos.first().map(|p| &p.path)).and_then(|p| p.parent()).unwrap_or(Path::new("."));
        let mut folder = near.join("sprites");
        // What is written into the folder of the example would be cleared away some day.
        if folder.starts_with(std::env::temp_dir())
            && let Some(home) = std::env::home_dir()
        {
            folder = [home.join("Documents"), home].into_iter().find(|f| f.is_dir()).unwrap_or_default().join("Doodlewright");
        }
        self.sheet = Some(Sheet::Export { folder, what: What::default() });
    }

    pub fn export(&mut self, folder: PathBuf, what: What) {
        self.sheet = None;
        if let Some(s) = &self.shown {
            self.todo.push_back(Ask::Write { project: Box::new(self.project.clone()), lined: s.lined.clone(), folder, what });
        }
    }

    pub fn example(&mut self) {
        let folder = std::env::temp_dir().join("doodlewright-example");
        self.todo.push_back(Ask::Example(folder));
        self.tell(Tone::Good, "Drawing and photographing the example …");
    }

    // ---- frames

    /// Keeps the frames of a photo as they are from now on.
    fn by_hand(&mut self, photo: usize) {
        self.project.photos[photo].by_hand = true;
    }

    pub fn delete(&mut self) {
        if self.chosen.is_empty() {
            return;
        }
        self.edit("delete");
        for i in std::mem::take(&mut self.chosen).into_iter().rev() {
            let f = self.project.frames.remove(i);
            self.by_hand(f.photo);
        }
        self.keep_in_range();
    }

    pub fn can_join(&self) -> bool {
        let mut of = self.chosen.iter().filter_map(|i| self.project.frames.get(*i)).map(|f| f.photo);
        self.chosen.len() > 1 && of.next().is_some_and(|p| of.all(|q| q == p))
    }

    pub fn join(&mut self) {
        if !self.can_join() {
            return;
        }
        self.edit("join");
        let mut all = std::mem::take(&mut self.chosen).into_iter();
        let Some(first) = all.next() else { return };
        for i in all.rev() {
            let f = self.project.frames.remove(i);
            let to = &mut self.project.frames[first];
            to.rect = [to.rect[0].min(f.rect[0]), to.rect[1].min(f.rect[1]), to.rect[2].max(f.rect[2]), to.rect[3].max(f.rect[3])];
            to.parts = match (to.parts.take(), f.parts) {
                (Some(mut a), Some(b)) => {
                    a.extend(b);
                    Some(a)
                }
                _ => None,
            };
        }
        self.by_hand(self.project.frames[first].photo);
        self.frame = first;
        self.chosen = [first].into();
    }

    pub fn draw(&mut self, rect: [f32; 4]) {
        self.edit("draw");
        let f = Frame { photo: self.photo, rect, parts: None, nudge: [0.0; 2], hold: 1, hidden: false };
        // After the other frames of this photo
        let at = self.project.frames.iter().rposition(|f| f.photo <= self.photo).map_or(0, |i| i + 1);
        self.project.frames.insert(at, f);
        self.by_hand(self.photo);
        self.frame = at;
        self.chosen = [at].into();
        self.tool = Tool::Pick;
    }

    /// Cuts a frame in two. `across`: along a vertical line, else along a level one.
    pub fn split(&mut self, i: usize, across: bool, at: f32) {
        self.edit("split");
        let (a, b) = if across { (0, 2) } else { (1, 3) };
        let old = &mut self.project.frames[i];
        old.parts = None;
        let mut new = old.clone();
        (old.rect[b], new.rect[a]) = (at, at);
        let photo = old.photo;
        self.project.frames.insert(i + 1, new);
        self.by_hand(photo);
        self.chosen = [i, i + 1].into();
        self.tool = Tool::Pick;
    }

    pub fn move_frame(&mut self, from: usize, to: usize) {
        if from == to || to >= self.project.frames.len() {
            return;
        }
        self.edit("order");
        let f = self.project.frames.remove(from);
        self.project.frames.insert(to, f.clone());
        if self.project.frames.iter().filter(|g| g.photo == f.photo).count() > 1 {
            self.by_hand(f.photo);
        }
        self.frame = to;
        self.chosen = [to].into();
    }

    pub fn hide(&mut self) {
        let Some(f) = self.project.frames.get(self.frame) else { return };
        let to = !f.hidden;
        self.edit("hide");
        self.project.frames[self.frame].hidden = to;
    }

    pub fn remove_photo(&mut self, i: usize) {
        self.edit("remove");
        self.project.remove_photo(i);
        self.chosen.clear();
        self.found = 0;
        self.on_stage = None;
        self.keep_in_range();
    }

    /// Moves the chosen frame by finished points.
    pub fn nudge(&mut self, by: [f32; 2]) {
        let Some((long, k)) = self.measure(self.frame) else { return };
        self.edit("nudge");
        let n = &mut self.project.frames[self.frame].nudge;
        *n = [n[0] + by[0] / k / long, n[1] + by[1] / k / long];
    }

    /// The long side of the page of a frame, and how much smaller the finished frames are
    pub fn measure(&self, frame: usize) -> Option<(f32, f32)> {
        let f = self.project.frames.get(frame)?;
        let s = self.shown.as_ref()?;
        Some((self.page(f.photo)?.flat.long() as f32, run::scale(&self.project, s.lined.strip.h)))
    }

    // ---- the animation

    pub fn holds(&self) -> Vec<u32> {
        let frames = &self.project.frames;
        self.shown.as_ref().map_or_else(Vec::new, |s| s.lined.frame.iter().map(|i| frames.get(*i).map_or(1, |f| f.hold)).collect())
    }

    /// Which of the shown frames is to be seen now
    pub fn playing(&self) -> Option<usize> {
        let holds = self.holds();
        let all: u32 = holds.iter().sum();
        let mut at = if self.project.settings.looped { self.play.at.rem_euclid(all.max(1) as f64) } else { self.play.at.clamp(0.0, all.max(1) as f64 - 0.01) };
        for (i, h) in holds.iter().enumerate() {
            at -= *h as f64;
            if at < 0.0 {
                return Some(i);
            }
        }
        holds.len().checked_sub(1)
    }

    fn start_of(&self, n: usize) -> f64 {
        self.holds().iter().take(n).sum::<u32>() as f64
    }

    pub fn play_step(&mut self, by: i64) {
        self.play.on = false;
        let Some(now) = self.playing() else { return };
        let n = self.holds().len() as i64;
        self.play.at = self.start_of((now as i64 + by).rem_euclid(n) as usize);
    }

    pub fn toggle_play(&mut self) {
        self.play.on = !self.play.on;
        let all: u32 = self.holds().iter().sum();
        if self.play.on && !self.project.settings.looped && self.play.at >= all as f64 - 0.02 {
            self.play.at = 0.0;
        }
    }

    // ---- once for every picture of the window

    pub fn tick(&mut self, ctx: &Context) {
        while let Some(t) = self.worker.hear() {
            self.hear(t);
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !dropped.is_empty() && self.sheet.is_none() {
            self.add(&dropped);
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.want_close && self.unsaved() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.sheet = Some(Sheet::Unsaved(After::Close));
        }
        self.keys(ctx);
        if self.tab == Tab::Play && self.play.on && self.sheet.is_none() {
            let dt = ctx.input(|i| i.stable_dt).min(0.1) as f64;
            self.play.at += dt * self.project.settings.fps as f64;
            let all = self.holds().iter().sum::<u32>() as f64;
            if !self.project.settings.looped && self.play.at >= all {
                self.play.on = false;
                self.play.at = (all - 0.01).max(0.0);
            }
            ctx.request_repaint();
        }
        if let Some(m) = &self.message
            && m.tone == Tone::Good
        {
            let left = Duration::from_secs(if m.folder.is_some() { 12 } else { 5 }).saturating_sub(m.since.elapsed());
            if left.is_zero() { self.message = None } else { ctx.request_repaint_after(left) }
        }
        if !self.worker.busy
            && let Some(a) = self.next()
        {
            self.worker.ask(a);
        }
    }

    pub fn resting(&mut self) -> bool {
        !self.worker.busy && self.todo.is_empty() && self.next().is_none()
    }

    fn page_key(&self, i: usize, size: [usize; 2]) -> u64 {
        key_of(&(self.corners(i), size, &self.project.settings.cleaning, &self.project.photos[i].rooms, self.project.settings.join))
    }

    /// The most urgent thing that is not known yet
    fn next(&mut self) -> Option<Ask> {
        if let Some(a) = self.todo.pop_front() {
            return Some(a);
        }
        let n = self.project.photos.len();
        // The photo that is on the screen first
        let order: Vec<usize> = (0..n).map(|i| (i + self.photo) % n).collect();
        if let Some(i) = order.iter().find(|i| self.look(**i).is_none()) {
            return Some(Ask::Look(self.which(*i), self.project.detail as usize));
        }
        let seen: Vec<Option<Seen>> = (0..n).map(|i| self.seen(i).cloned()).collect();
        let sizes = run::sizes(&self.project, &seen);
        let mut keys = vec![0; n];
        for i in order {
            if seen[i].is_none() {
                continue;
            }
            keys[i] = self.page_key(i, sizes[i]);
            if self.pages.get(&self.which(i)).is_none_or(|d| d.key != keys[i]) {
                let (s, p) = (&self.project.settings, &self.project.photos[i]);
                return Some(Ask::Page {
                    key: keys[i],
                    which: self.which(i),
                    corners: self.corners(i),
                    size: sizes[i],
                    set: s.cleaning,
                    rooms: p.rooms.clone(),
                    join: s.join,
                });
            }
        }
        if n == 0 {
            return None;
        }
        let hands: Vec<bool> = self.project.photos.iter().map(|p| p.by_hand).collect();
        let found = key_of(&(&keys, self.project.settings.split, hands));
        if self.found != found {
            self.found = found;
            let pages: Vec<Option<Arc<Page>>> = (0..n).map(|i| self.page(i)).collect();
            let refs: Vec<Option<&Page>> = pages.iter().map(|p| p.as_deref()).collect();
            run::put_all(&mut self.project, &refs);
            self.keep_in_range();
        }
        // While a frame is dragged, the stage moves it by itself.
        if self.drag.is_some() {
            return None;
        }
        let mut p = self.project.clone();
        p.frames.iter_mut().for_each(|f| f.hold = 1);
        let s = &p.settings;
        let key = key_of(&(&keys, &p.frames, s.line_up, s.height, s.room));
        if self.shown.as_ref().is_some_and(|s| s.key == key) {
            return None;
        }
        Some(Ask::Line { key, project: Box::new(p), pages: (0..n).map(|i| self.page(i)).collect() })
    }

    fn hear(&mut self, t: Tell) {
        match t {
            Tell::Look(w, r) => {
                let l = r.map(|(seen, picture, small)| Look { seen, thumb: self.texture("thumb", small), picture: self.texture("photo", picture) });
                self.looks.insert(w, l);
            }
            Tell::Page(key, w, page) => {
                self.pages.insert(w, Done { key, page });
                // Pages of photos that were turned or removed only take up memory.
                let used: BTreeSet<Which> = (0..self.project.photos.len()).map(|i| self.which(i)).collect();
                self.pages.retain(|w, _| used.contains(w));
                self.on_stage = None;
            }
            Tell::Line(key, lined, pictures) => {
                let nudges = lined.frame.iter().map(|i| self.project.frames.get(*i).map_or([0.0; 2], |f| f.nudge)).collect();
                let pictures = pictures.into_iter().map(|p| self.texture("frame", p)).collect();
                self.shown = Some(Shown { key, lined, pictures, nudges });
            }
            Tell::Write(Ok(files)) => {
                let folder = files.first().and_then(|f| f.parent()).map(Path::to_path_buf);
                let n = files.len();
                self.tell(Tone::Good, format!("{} written to {}", crate::widgets::plural(n, "file"), folder.as_deref().unwrap_or(Path::new("")).display()));
                if let Some(m) = &mut self.message {
                    m.folder = folder;
                }
            }
            Tell::Write(Err(e)) => self.tell(Tone::Bad, format!("Nothing was exported. {e}")),
            Tell::Example(Ok(files)) => {
                self.message = None;
                let walk: Vec<PathBuf> = files.into_iter().filter(|f| f.parent().is_some_and(|p| p.ends_with("walk"))).collect();
                self.reset(Project::new(walk), None);
            }
            Tell::Example(Err(e)) => self.tell(Tone::Bad, format!("The example could not be written. {e}")),
        }
    }

    /// The page as a picture, cut out or as it was photographed
    pub fn stage_picture(&mut self) -> Option<TextureHandle> {
        if let Some((i, paper, t)) = &self.on_stage
            && (*i, *paper) == (self.photo, self.paper)
        {
            return Some(t.clone());
        }
        let p = self.page(self.photo)?;
        let t = self.texture("page", if self.paper { opaque(&p.flat) } else { clear(&p.clean.rgba) });
        self.on_stage = Some((self.photo, self.paper, t.clone()));
        Some(t)
    }

    fn keys(&mut self, ctx: &Context) {
        let pressed = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        if self.sheet.is_some() {
            if pressed(Modifiers::NONE, Key::Escape) {
                self.sheet = None;
            }
            return;
        }
        let ctrl = Modifiers::COMMAND;
        if pressed(ctrl, Key::O) {
            self.ask_open();
        }
        if pressed(ctrl, Key::S) {
            self.save();
        }
        if pressed(ctrl, Key::E) {
            self.ask_export();
        }
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        if pressed(ctrl | Modifiers::SHIFT, Key::Z) || pressed(ctrl, Key::Y) {
            self.step(false);
        }
        if pressed(ctrl, Key::Z) {
            self.step(true);
        }
        for (k, t) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4].into_iter().zip(TABS) {
            if pressed(Modifiers::NONE, k) {
                self.show_tab(t.0);
            }
        }
        if self.tab == Tab::Play && pressed(Modifiers::NONE, Key::Space) {
            self.toggle_play();
        }
        if pressed(Modifiers::NONE, Key::Escape) {
            (self.tool, self.drag, self.message) = (Tool::Pick, None, None);
            self.chosen.clear();
        }
        if self.tab == Tab::Cut {
            if pressed(Modifiers::NONE, Key::Delete) || pressed(Modifiers::NONE, Key::Backspace) {
                self.delete();
            }
            if pressed(Modifiers::NONE, Key::J) {
                self.join();
            }
            for (k, t) in [(Key::V, Tool::Pick), (Key::D, Tool::Draw), (Key::S, Tool::Split), (Key::W, Tool::White)] {
                if pressed(Modifiers::NONE, k) {
                    self.tool = t;
                }
            }
        }
        // A slider that was clicked keeps the arrows for itself.
        if ctx.memory(|m| m.focused().is_some()) {
            return;
        }
        for (k, by) in [(Key::ArrowLeft, [-1.0, 0.0]), (Key::ArrowRight, [1.0, 0.0]), (Key::ArrowUp, [0.0, -1.0]), (Key::ArrowDown, [0.0, 1.0])] {
            for (m, far) in [(Modifiers::SHIFT, 10.0), (Modifiers::NONE, 1.0)] {
                if !pressed(m, k) {
                    continue;
                }
                match self.tab {
                    Tab::Line => self.nudge(by.map(|v| v * far)),
                    Tab::Play if by[0] != 0.0 => self.play_step(by[0] as i64),
                    _ => {
                        let to = self.photo as f32 + by[0] + by[1];
                        if (0.0..self.project.photos.len() as f32).contains(&to) {
                            self.show_photo(to as usize);
                        }
                    }
                }
            }
        }
    }

    // ---- the window

    pub fn show(&mut self, ui: &mut Ui) {
        let all = ui.max_rect();
        ui.painter().rect_filled(all, 0.0, G0);
        ui.scope(|ui| {
            if self.sheet.is_some() {
                ui.disable();
            }
            let head = Rect::from_min_size(all.min, vec2(all.width(), 46.0));
            self.header(ui, head);
            let below = Rect::from_min_max(pos2(all.left(), head.bottom() + 1.0), all.max);
            if self.project.photos.is_empty() {
                return self.welcome(ui, below);
            }
            let left = Rect::from_min_max(below.min, pos2(below.left() + 212.0, below.bottom()));
            let right = Rect::from_min_max(pos2(below.right() - 276.0, below.top()), below.max);
            let film = Rect::from_min_max(pos2(left.right() + 1.0, below.bottom() - 132.0), pos2(right.left() - 1.0, below.bottom()));
            let stage = Rect::from_min_max(pos2(left.right() + 1.0, below.top()), pos2(right.left() - 1.0, film.top() - 1.0));
            self.photos(ui, left);
            // The last photo may just have been removed.
            if self.project.photos.is_empty() {
                return self.ctx.request_repaint();
            }
            self.stage(ui, stage);
            self.film(ui, film);
            self.panel(ui, right);
        });
        self.note(ui, all);
        if self.sheet.is_some() {
            ui.painter().rect_filled(all, 0.0, Color32::from_black_alpha(150));
            self.ask(ui, all);
        }
    }

    /// Commands for the pictures and tests of this project
    pub fn run(&mut self, line: &str) -> Result<(), String> {
        let (name, rest) = line.split_once(' ').unwrap_or((line, ""));
        let number = || rest.trim().parse::<usize>().map_err(|_| format!("{name} needs a number"));
        match name {
            "open" => self.add(&[rest.into()]),
            "example" => self.example(),
            "tab" => {
                let t = TABS.iter().find(|t| t.1.to_lowercase().starts_with(rest)).ok_or_else(|| format!("there is no tab {rest:?}"))?;
                self.show_tab(t.0);
            }
            "photo" => self.show_photo(number()?),
            "frame" => self.show_frame(number()?),
            "at" => {
                self.play.on = false;
                self.play.at = self.start_of(number()?);
            }
            "save" => {
                self.save_as(Path::new(rest));
            }
            "export" => self.export(rest.into(), What::default()),
            _ => return Err(format!("the window cannot {name:?}")),
        }
        Ok(())
    }
}
