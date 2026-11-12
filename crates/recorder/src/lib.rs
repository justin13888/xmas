//! Headless recording: run pieces at a fixed timestep with no terminal, rasterize
//! their cell frames, compose clips (fades, cross-fades, camera, hold, title) and
//! stream to ffmpeg (or a PNG sequence).

pub mod font;
pub mod image;
pub mod raster;
pub mod sequence;
pub mod video;

use engine::encode::Mode;
use engine::piece::{Entry, Event, Sim, TICK_HZ, secs_to_tick};
use engine::rng::hash2;
use font::Font;
use image::RgbImage;
use raster::{CellSize, raster_into};
use sequence::{Clip, Sequence};
use std::path::Path;

pub use video::{Finished, Sink, VideoSpec};

pub type Resolver<'a> = &'a dyn Fn(&str) -> Option<Entry>;

/// Seed for clip `i` when the clip does not pin one.
pub fn clip_seed(base: u64, i: usize, c: &Clip) -> u64 {
    c.seed
        .unwrap_or_else(|| if i == 0 { base } else { hash2(base, i as u64) })
}

struct ClipRun {
    sim: Sim,
    events: Vec<(f32, Event)>,
    next_event: usize,
    offset_tick: u64,
    cam: Option<sequence::Camera>,
    cell: CellSize,
    full: RgbImage,
    /// Cached output of the last rendered tick.
    last: Option<(u64, RgbImage)>,
}

impl ClipRun {
    fn new(entry: &Entry, seed: u64, clip: &Clip, grid: (u16, u16), cell: CellSize) -> Self {
        let (cols, rows) = clip
            .camera
            .as_ref()
            .map_or(grid, |c| (c.cols.max(grid.0), c.rows.max(grid.1)));
        let mode = clip.mode.as_deref().and_then(Mode::parse);
        let mut sim = Sim::new(entry, seed, cols, rows, mode);
        let offset_tick = secs_to_tick(clip.offset as f64);
        sim.step_to(offset_tick);
        Self {
            sim,
            events: clip.parsed_events(),
            next_event: 0,
            offset_tick,
            cam: clip.camera.clone(),
            cell,
            full: RgbImage::new(1, 1, [0; 3]),
            last: None,
        }
    }

    /// Image at `local` seconds into the clip (sim frozen past `freeze_at`).
    fn frame_at(
        &mut self,
        local: f32,
        freeze_at: f32,
        dur: f32,
        out: (usize, usize),
        font: &Font,
    ) -> RgbImage {
        let local = local.min(freeze_at);
        while self.next_event < self.events.len() && self.events[self.next_event].0 <= local {
            // Events fire on the tick they are scheduled for.
            let at = self.events[self.next_event].0;
            self.sim.step_to(self.offset_tick + secs_to_tick(at as f64));
            let e = self.events[self.next_event].1.clone();
            self.sim.event(&e);
            self.next_event += 1;
        }
        let tick = self.offset_tick + secs_to_tick(local as f64);
        self.sim.step_to(tick);
        if let Some((t, img)) = &self.last
            && *t == self.sim.tick
        {
            return img.clone();
        }
        let frame = self.sim.render().clone();
        raster_into(&frame, self.cell, font, &mut self.full);
        let img = match &self.cam {
            None if (self.full.w, self.full.h) == out => self.full.clone(),
            None => self.full.crop(0, 0, out.0, out.1),
            Some(cam) => {
                let e = engine::ease::in_out_sine(local / dur.max(1e-3));
                let fx = cam.from[0] + (cam.to[0] - cam.from[0]) * e;
                let fy = cam.from[1] + (cam.to[1] - cam.from[1]) * e;
                let mx = self.full.w.saturating_sub(out.0) as f32;
                let my = self.full.h.saturating_sub(out.1) as f32;
                self.full.crop(
                    (fx.clamp(0.0, 1.0) * mx).round() as usize,
                    (fy.clamp(0.0, 1.0) * my).round() as usize,
                    out.0,
                    out.1,
                )
            }
        };
        self.last = Some((self.sim.tick, img.clone()));
        img
    }
}

/// Summary of a finished render.
#[derive(Debug)]
pub struct Report {
    pub frames: usize,
    pub seconds: f32,
    /// FNV-1a over every output frame: equal hashes ⇒ byte-identical video input.
    pub hash: u64,
}

fn parse_hex(s: &str) -> [u8; 3] {
    let v = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0xe8dcc4);
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

/// Render every frame of `seq`, calling `sink` for each. Deterministic for a given `base_seed`.
pub fn render_sequence(
    seq: &Sequence,
    resolve: Resolver,
    base_seed: u64,
    mut sink: impl FnMut(usize, &RgbImage) -> std::io::Result<()>,
) -> Result<Report, String> {
    seq.validate()?;
    let font = Font::new();
    let grid = seq.grid();
    let cell = CellSize {
        w: seq.cell[0],
        h: seq.cell[1],
    };
    let out = (seq.width, seq.height);
    let base_seed = seq.seed.unwrap_or(base_seed);
    let mut runs = Vec::with_capacity(seq.clips.len());
    for (i, c) in seq.clips.iter().enumerate() {
        let entry = resolve(&c.piece).ok_or_else(|| format!("unknown piece {:?}", c.piece))?;
        runs.push(ClipRun::new(
            &entry,
            clip_seed(base_seed, i, c),
            c,
            grid,
            cell,
        ));
    }
    let starts = seq.starts();
    let body = seq.body_len();
    let total = seq.total_len();
    let n_frames = (total * seq.fps as f32).round() as usize;
    let last = seq.clips.len() - 1;
    let title_color = seq.title.as_ref().map(|t| parse_hex(&t.color));
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;

    for f in 0..n_frames {
        let t = f as f32 / seq.fps as f32;
        let mut img: Option<RgbImage> = None;
        for (i, c) in seq.clips.iter().enumerate() {
            let start = starts[i];
            // The last clip extends through the hold (sim frozen, fades still apply).
            let dur = if i == last {
                c.duration + seq.hold
            } else {
                c.duration
            };
            if t < start || t >= start + dur {
                continue;
            }
            let local = t - start;
            let freeze = if i == last {
                c.duration - 1.0 / seq.fps as f32
            } else {
                f32::MAX
            };
            let mut frame = runs[i].frame_at(local, freeze, c.duration, out, &font);
            let mut k = 1.0f32;
            if c.fade_in > 0.0 {
                k = k.min(local / c.fade_in);
            }
            if c.fade_out > 0.0 {
                k = k.min((dur - local) / c.fade_out);
            }
            if k < 1.0 {
                frame.fade(engine::ease::in_out_sine(k));
            }
            img = Some(match img {
                None => frame,
                Some(mut prev) => {
                    // Cross-fade from the previous clip into this one.
                    let xf = seq.clips[i - 1].crossfade.max(1e-3);
                    prev.mix(&frame, engine::ease::in_out_sine(local / xf));
                    prev
                }
            });
        }
        let mut img = img.unwrap_or_else(|| RgbImage::new(out.0, out.1, [0; 3]));
        if let (Some(title), Some(col)) = (&seq.title, title_color) {
            let a = title_alpha(t, title.at, title.duration);
            if a > 0.0 {
                let px = (seq.height as f32 * 0.022).max(10.0);
                let y = match title.position.as_str() {
                    "top" => seq.height as f32 * 0.08,
                    "center" => seq.height as f32 * 0.5 - px / 2.0,
                    _ => seq.height as f32 * 0.86,
                };
                font.draw_text_centered(
                    &mut img,
                    &title.text.to_lowercase(),
                    seq.width as f32 / 2.0,
                    y,
                    px,
                    px * 0.35,
                    col,
                    a * 0.85,
                );
            }
        }
        for b in &img.data {
            hash ^= *b as u64;
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        sink(f, &img).map_err(|e| format!("writing frame {f}: {e}"))?;
    }
    let _ = body;
    Ok(Report {
        frames: n_frames,
        seconds: total,
        hash,
    })
}

fn title_alpha(t: f32, at: f32, dur: f32) -> f32 {
    let fade = (dur * 0.25).min(1.0);
    if t < at || t > at + dur {
        0.0
    } else {
        let a = ((t - at) / fade).min((at + dur - t) / fade).min(1.0);
        engine::ease::in_out_sine(a)
    }
}

/// A single-piece sequence using the piece's own clip hints.
pub fn single_clip(entry: &Entry, id: &str, duration: f32, offset: Option<f32>) -> Sequence {
    let mut clip = Clip::new(id, duration)
        .offset(offset.unwrap_or(entry.meta.clip_offset))
        .fades(0.6, 0.8);
    for (at, ev) in entry.meta.clip_events {
        if *at < duration {
            clip = clip.event(*at, ev);
        }
    }
    Sequence::new().clip(clip)
}

/// Record `seq` to `out` (mp4 via ffmpeg, PNG sequence fallback).
pub fn record(
    seq: &Sequence,
    resolve: Resolver,
    base_seed: u64,
    out: &Path,
    silent_audio: bool,
    force_pngs: bool,
) -> Result<(Report, Finished), String> {
    let spec = VideoSpec {
        w: seq.width,
        h: seq.height,
        fps: seq.fps,
        silent_audio,
        ..VideoSpec::instagram_story()
    };
    let mut sink = Sink::open(out, &spec, force_pngs).map_err(|e| e.to_string())?;
    let report = render_sequence(seq, resolve, base_seed, |_, img| sink.push(img))?;
    let fin = sink.finish().map_err(|e| e.to_string())?;
    Ok((report, fin))
}

/// Ticks per output frame at `fps` (must divide 60 for exact determinism).
pub fn ticks_per_frame(fps: u32) -> f64 {
    TICK_HZ as f64 / fps as f64
}
