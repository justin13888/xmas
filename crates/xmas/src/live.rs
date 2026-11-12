//! The live terminal loop: fixed 60 Hz simulation, rendering at `fps`, diffed output.

use engine::diff::DiffRenderer;
use engine::encode::{CellFrame, ColorDepth, Mode};
use engine::piece::{DT, Entry, Event, Sim};
use engine::term::{Input, Terminal};
use recorder::font::Font;
use recorder::raster::{CellSize, raster};
use std::io;
use std::time::{Duration, Instant};

pub const MIN_COLS: u16 = 20;
pub const MIN_ROWS: u16 = 10;

pub struct LiveOpts {
    pub seed: u64,
    pub fps: u32,
    pub mode: Option<Mode>,
    pub depth: ColorDepth,
    pub dither: bool,
}

fn too_small(cols: u16, rows: u16) -> CellFrame {
    let mut f = CellFrame::new(cols, rows, Mode::Ascii);
    let msg = [
        "a little larger, please",
        &format!("(at least {MIN_COLS}x{MIN_ROWS})"),
    ];
    let y0 = rows.saturating_sub(msg.len() as u16) / 2;
    for (i, m) in msg.iter().enumerate() {
        let len = m.chars().count() as u16;
        let x = cols.saturating_sub(len) / 2;
        // Truncate gracefully on very narrow terminals.
        let s: String = m.chars().take(cols as usize).collect();
        f.put_str(x, y0 + i as u16, &s, [200, 190, 170], [0, 0, 0]);
    }
    f
}

/// Run `entry` until the user quits. Returns the final tick.
pub fn run(entry: &Entry, o: &LiveOpts) -> io::Result<u64> {
    let mut term = Terminal::enter()?;
    let (mut cols, mut rows) = Terminal::size();
    let mut sim = Sim::new(
        entry,
        o.seed,
        cols.max(MIN_COLS),
        rows.max(MIN_ROWS),
        o.mode,
    );
    sim.set_depth(o.depth, o.dither);
    let mut out = DiffRenderer::new(o.depth);
    let frame_dt = Duration::from_secs_f64(1.0 / o.fps.clamp(1, 120) as f64);
    let tick_dt = Duration::from_secs_f64(DT as f64);
    let font = Font::new();

    let mut paused = false;
    let mut acc = Duration::ZERO;
    let mut last = Instant::now();
    let mut status: Option<(String, Instant)> = None;

    loop {
        let now = Instant::now();
        // Clamp so a suspended process doesn't fast-forward minutes on resume.
        acc += (now - last).min(Duration::from_millis(250));
        last = now;
        let small = cols < MIN_COLS || rows < MIN_ROWS;
        if paused || small {
            acc = Duration::ZERO;
        } else {
            while acc >= tick_dt {
                sim.step();
                acc -= tick_dt;
            }
        }

        let mut frame = if small {
            too_small(cols, rows)
        } else {
            sim.render().clone()
        };
        if let Some((msg, until)) = &status {
            if Instant::now() < *until {
                let y = frame.rows.saturating_sub(1);
                frame.put_str(1, y, msg, [170, 160, 140], [0, 0, 0]);
            } else {
                status = None;
            }
        } else if paused && !small {
            frame.put_str(
                1,
                frame.rows.saturating_sub(1),
                "paused",
                [170, 160, 140],
                [0, 0, 0],
            );
        }
        let bytes = out.render(&frame);
        term.write_frame(bytes)?;

        // Wait for input until the next frame is due.
        let deadline = now + frame_dt;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match term.poll(left)? {
                None => break,
                Some(Input::Quit) => return Ok(sim.tick),
                Some(Input::Resize(c, r)) => {
                    cols = c;
                    rows = r;
                    if cols >= MIN_COLS && rows >= MIN_ROWS {
                        sim.resize(cols, rows);
                    }
                    out.invalidate();
                }
                Some(Input::Char(' ')) => paused = !paused,
                Some(Input::Char('s')) if !small => {
                    let img = raster(&sim.render().clone(), CellSize::VIDEO, &font);
                    let name =
                        format!("xmas-{}-seed{}-t{:06}.png", sim.meta.name, o.seed, sim.tick);
                    let msg = match img.save_png(std::path::Path::new(&name)) {
                        Ok(()) => format!("saved {name}"),
                        Err(e) => format!("screenshot failed: {e}"),
                    };
                    status = Some((msg, Instant::now() + Duration::from_secs(2)));
                }
                Some(Input::Char(c)) => sim.event(&Event::Key(c)),
            }
            if Instant::now() >= deadline {
                break;
            }
        }
    }
}
