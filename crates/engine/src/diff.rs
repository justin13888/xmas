//! Flicker-free terminal output: diff a [`CellFrame`] against the previous one and
//! emit the minimal escape stream, in one buffer, wrapped in DEC 2026 synchronized output.

use crate::encode::{CellFrame, ColorDepth, nearest_256};
use std::io::Write as _;

pub struct DiffRenderer {
    prev: Option<CellFrame>,
    pub depth: ColorDepth,
    /// Wrap frames in `CSI ? 2026 h/l`. Unsupported terminals ignore it.
    pub sync: bool,
    /// Perceptual tolerance (max per-channel sRGB step) below which a changed cell is
    /// left as displayed and neighbouring cells may reuse the current colours. Compared
    /// against what is *on screen*, so slow drifts still land, in ≤ `tolerance` steps.
    pub tolerance: u8,
    buf: Vec<u8>,
}

#[inline]
fn near(a: [u8; 3], b: [u8; 3], tol: u8) -> bool {
    a[0].abs_diff(b[0]) <= tol && a[1].abs_diff(b[1]) <= tol && a[2].abs_diff(b[2]) <= tol
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Sgr {
    fg: [u8; 3],
    bg: [u8; 3],
}

impl DiffRenderer {
    pub fn new(depth: ColorDepth) -> Self {
        Self {
            prev: None,
            depth,
            sync: true,
            tolerance: 2,
            buf: Vec::with_capacity(64 * 1024),
        }
    }

    /// Force a full repaint on the next frame (after resize, or when the screen was disturbed).
    pub fn invalidate(&mut self) {
        self.prev = None;
    }

    /// Produce the bytes that turn the previous frame into `frame`. The returned slice is
    /// valid until the next call. Empty if nothing changed.
    pub fn render(&mut self, frame: &CellFrame) -> &[u8] {
        self.buf.clear();
        let full = match &self.prev {
            Some(p) => p.cols != frame.cols || p.rows != frame.rows,
            None => true,
        };
        let mut cursor: Option<(u16, u16)> = None;
        let mut sgr: Option<Sgr> = None;
        let mut any = false;

        if full {
            self.buf.extend_from_slice(b"\x1b[0m\x1b[2J");
            self.prev = Some(frame.clone());
        }
        let tol = self.tolerance;
        let prev = self.prev.as_mut().expect("prev set above");

        for y in 0..frame.rows {
            for x in 0..frame.cols {
                let c = frame.at(x, y);
                if !full {
                    let p = prev.at(x, y);
                    if p.ch == c.ch
                        && near(p.bg, c.bg, tol)
                        && (c.ch == ' ' || near(p.fg, c.fg, tol))
                    {
                        continue;
                    }
                }
                if !any {
                    any = true;
                    if self.sync {
                        self.buf.extend_from_slice(b"\x1b[?2026h");
                    }
                }
                let buf = &mut self.buf;
                // Cursor positioning: skip if already there, short forward-move if close.
                match cursor {
                    Some((cx, cy)) if cy == y && cx == x => {}
                    Some((cx, cy)) if cy == y && x > cx && x - cx <= 4 => {
                        let _ = write!(buf, "\x1b[{}C", x - cx);
                    }
                    _ => {
                        let _ = write!(buf, "\x1b[{};{}H", y + 1, x + 1);
                    }
                }
                // Colours. Blank cells only need a background; near-enough colours reuse
                // the current SGR state.
                let blank = c.ch == ' ';
                let fg_ok = |s: &Sgr| blank || near(s.fg, c.fg, tol);
                let bg_ok = |s: &Sgr| near(s.bg, c.bg, tol);
                let shown = match sgr {
                    Some(s) if fg_ok(&s) && bg_ok(&s) => s,
                    Some(s) if fg_ok(&s) => {
                        push_color(buf, self.depth, false, c.bg);
                        Sgr { fg: s.fg, bg: c.bg }
                    }
                    Some(s) if bg_ok(&s) => {
                        push_color(buf, self.depth, true, c.fg);
                        Sgr { fg: c.fg, bg: s.bg }
                    }
                    _ => {
                        let w = Sgr { fg: c.fg, bg: c.bg };
                        push_both(buf, self.depth, w);
                        w
                    }
                };
                sgr = Some(shown);
                let mut tmp = [0u8; 4];
                buf.extend_from_slice(c.ch.encode_utf8(&mut tmp).as_bytes());
                // Remember what is actually on screen.
                *prev.at_mut(x, y) = crate::encode::Cell {
                    ch: c.ch,
                    fg: if blank { c.fg } else { shown.fg },
                    bg: shown.bg,
                };
                cursor = Some((x + 1, y));
            }
        }
        if any {
            self.buf.extend_from_slice(b"\x1b[0m");
            if self.sync {
                self.buf.extend_from_slice(b"\x1b[?2026l");
            }
        }
        &self.buf
    }
}

fn color_params(depth: ColorDepth, fg: bool, c: [u8; 3], out: &mut Vec<u8>) {
    let base = if fg { 38 } else { 48 };
    match depth {
        ColorDepth::TrueColor => {
            let _ = write!(out, "{};2;{};{};{}", base, c[0], c[1], c[2]);
        }
        ColorDepth::Ansi256 => {
            let _ = write!(out, "{};5;{}", base, nearest_256(c));
        }
    }
}

fn push_color(buf: &mut Vec<u8>, depth: ColorDepth, fg: bool, c: [u8; 3]) {
    buf.extend_from_slice(b"\x1b[");
    color_params(depth, fg, c, buf);
    buf.push(b'm');
}

fn push_both(buf: &mut Vec<u8>, depth: ColorDepth, s: Sgr) {
    buf.extend_from_slice(b"\x1b[");
    color_params(depth, true, s.fg, buf);
    buf.push(b';');
    color_params(depth, false, s.bg, buf);
    buf.push(b'm');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encode::{Cell, Mode};

    #[test]
    fn unchanged_frame_emits_nothing() {
        let mut r = DiffRenderer::new(ColorDepth::TrueColor);
        let mut f = CellFrame::new(10, 4, Mode::Half);
        assert!(!r.render(&f).is_empty());
        assert!(r.render(&f).is_empty());
        *f.at_mut(3, 2) = Cell {
            ch: '▀',
            fg: [200, 10, 10],
            bg: [0, 0, 0],
        };
        let out = String::from_utf8(r.render(&f).to_vec()).unwrap();
        assert!(out.contains("\x1b[3;4H"), "{out:?}");
        assert!(out.contains('▀'));
        assert!(out.len() < 60, "{} bytes", out.len());
    }
}
