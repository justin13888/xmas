//! The `Piece` contract, plus [`Sim`]: the one driver used live, headless and when recording.

use crate::canvas::Canvas;
use crate::color::Palette;
use crate::encode::{CellFrame, ColorDepth, EncodeOpts, Mode, encode};

/// Simulation rate. Fixed, independent of the render rate.
pub const TICK_HZ: u32 = 60;
pub const DT: f32 = 1.0 / TICK_HZ as f32;

/// Canvas size in square sub-pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub w: usize,
    pub h: usize,
}

impl Size {
    pub fn new(w: usize, h: usize) -> Self {
        Self { w, h }
    }
    pub fn aspect(self) -> f32 {
        self.w as f32 / self.h.max(1) as f32
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Tick {
    /// Ticks elapsed since `new` (the tick being simulated is `tick`).
    pub tick: u64,
    /// Always [`DT`]. Passed explicitly so pieces never invent their own.
    pub dt: f32,
}

impl Tick {
    pub fn secs(&self) -> f64 {
        self.tick as f64 / TICK_HZ as f64
    }
}

/// Inputs a piece may react to. Recordings can script these too.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Key(char),
    /// "Disturb the scene" (snow globe shake, wind gust...).
    Shake,
    /// Force a named rare event now (e.g. "shooting_star"), for clips and testing.
    Trigger(String),
}

impl Event {
    pub fn parse(s: &str) -> Event {
        match s {
            "shake" => Event::Shake,
            _ if s.chars().count() == 1 => Event::Key(s.chars().next().unwrap_or(' ')),
            _ => Event::Trigger(s.to_string()),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Meta {
    /// CLI name, kebab-case.
    pub name: &'static str,
    /// Human title (used in `xmas list`, sheets and optional overlays).
    pub title: &'static str,
    /// One line, calm.
    pub tagline: &'static str,
    pub mode: Mode,
    /// 5–7 colours; index 0 is the background.
    pub palette: Palette,
    /// Rare events this piece understands via `Event::Trigger`.
    pub triggers: &'static [&'static str],
    /// Default clip for `xmas record <piece>`: start offset into the simulation (s)…
    pub clip_offset: f32,
    /// …and scripted events (seconds into the clip, event name) so a 12 s clip shows the payoff.
    pub clip_events: &'static [(f32, &'static str)],
}

/// A generative piece. Deterministic: no clocks, no env, no global state.
pub trait Piece {
    fn meta() -> Meta
    where
        Self: Sized;
    fn new(seed: u64, size: Size) -> Self
    where
        Self: Sized;
    /// Terminal (and therefore canvas) size changed. Keep state; re-layout.
    fn resize(&mut self, size: Size);
    /// Advance exactly one fixed tick.
    fn update(&mut self, t: &Tick);
    /// Paint the current state. Must cover the whole canvas (it is not cleared for you
    /// beyond black). Must not change state.
    fn draw(&self, c: &mut Canvas);
    fn on_event(&mut self, _e: &Event) {}
}

pub type Ctor = fn(u64, Size) -> Box<dyn Piece>;

/// A registered piece variant (e.g. `aurora@v2`).
#[derive(Clone, Copy)]
pub struct Entry {
    pub meta: Meta,
    /// `name@vN`.
    pub id: &'static str,
    pub version: &'static str,
    pub make: Ctor,
}

/// Build an [`Entry`] for `P`.
#[macro_export]
macro_rules! entry {
    ($ty:ty, $id:expr, $ver:expr) => {
        $crate::piece::Entry {
            meta: <$ty as $crate::piece::Piece>::meta(),
            id: $id,
            version: $ver,
            make: |seed, size| Box::new(<$ty as $crate::piece::Piece>::new(seed, size)),
        }
    };
}

/// Owns a running piece, its canvas and encoder state. Same code path for live and headless.
pub struct Sim {
    pub piece: Box<dyn Piece>,
    pub meta: Meta,
    pub mode: Mode,
    pub canvas: Canvas,
    pub frame: CellFrame,
    pub tick: u64,
    cols: u16,
    rows: u16,
    pub opts: EncodeOpts,
}

impl Sim {
    pub fn new(entry: &Entry, seed: u64, cols: u16, rows: u16, mode: Option<Mode>) -> Self {
        let mode = mode.unwrap_or(entry.meta.mode);
        let (w, h) = mode.canvas_size(cols, rows);
        let mut opts = EncodeOpts::new(mode);
        opts.bg = entry.meta.palette.bg();
        Self {
            piece: (entry.make)(seed, Size::new(w, h)),
            meta: entry.meta,
            mode,
            canvas: Canvas::new(w, h),
            frame: CellFrame::new(cols, rows, mode),
            tick: 0,
            cols,
            rows,
            opts,
        }
    }

    pub fn set_depth(&mut self, depth: ColorDepth, dither: bool) {
        self.opts.depth = depth;
        self.opts.dither256 = dither;
    }

    pub fn cols(&self) -> u16 {
        self.cols
    }
    pub fn rows(&self) -> u16 {
        self.rows
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        if (cols, rows) == (self.cols, self.rows) {
            return;
        }
        self.cols = cols;
        self.rows = rows;
        let (w, h) = self.mode.canvas_size(cols, rows);
        self.canvas.resize(w, h);
        self.piece.resize(Size::new(w, h));
    }

    pub fn step(&mut self) {
        let t = Tick {
            tick: self.tick,
            dt: DT,
        };
        self.piece.update(&t);
        self.tick += 1;
    }

    /// Step until `tick` (no-op if already past).
    pub fn step_to(&mut self, tick: u64) {
        while self.tick < tick {
            self.step();
        }
    }

    pub fn secs(&self) -> f64 {
        self.tick as f64 / TICK_HZ as f64
    }

    /// Draw + encode the current state into `self.frame`.
    pub fn render(&mut self) -> &CellFrame {
        self.canvas.clear(crate::color::Rgb::BLACK);
        self.piece.draw(&mut self.canvas);
        encode(&self.canvas, &self.opts, &mut self.frame);
        &self.frame
    }

    pub fn event(&mut self, e: &Event) {
        self.piece.on_event(e);
    }
}

/// Seconds → tick (rounded).
pub fn secs_to_tick(s: f64) -> u64 {
    (s * TICK_HZ as f64).round().max(0.0) as u64
}
