//! Flicker-free terminal output: diff a [`CellFrame`] against the previous one and
//! emit the minimal escape stream, in one buffer, wrapped in DEC 2026 synchronized output.

use crate::encode::{CellFrame, ColorDepth, nearest_256};
use std::io::Write as _;

pub struct DiffRenderer {
    prev: Option<CellFrame>,
    pub depth: ColorDepth,
    /// Wrap frames in `CSI ? 2026 h/l`. Unsupported terminals ignore it.
    pub sync: bool,
    buf: Vec<u8>,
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
        }

        for y in 0..frame.rows {
            for x in 0..frame.cols {
                let c = frame.at(x, y);
                if !full {
                    let p = self.prev.as_ref().expect("prev").at(x, y);
                    if p == c {
                        continue;
                    }
                    // A blank cell whose bg matches is visually equal even if fg differs.
                    if p.ch == ' ' && c.ch == ' ' && p.bg == c.bg {
                        continue;
                    }
                }
                if !any {
                    any = true;
                    if self.sync {
                        self.buf.extend_from_slice(b"\x1b[?2026h");
                    }
                }
                // Cursor positioning: skip if already there, short forward-move if close.
                match cursor {
                    Some((cx, cy)) if cy == y && cx == x => {}
                    Some((cx, cy)) if cy == y && x > cx && x - cx <= 4 => {
                        let _ = write!(self.buf, "\x1b[{}C", x - cx);
                    }
                    _ => {
                        let _ = write!(self.buf, "\x1b[{};{}H", y + 1, x + 1);
                    }
                }
                // Colours. Blank cells only need a background.
                let want = Sgr { fg: c.fg, bg: c.bg };
                let blank = c.ch == ' ';
                match sgr {
                    Some(s) if s == want => {}
                    Some(s) if blank && s.bg == want.bg => {}
                    Some(s) if s.fg == want.fg => {
                        self.push_color(false, want.bg);
                        sgr = Some(Sgr {
                            fg: s.fg,
                            bg: want.bg,
                        });
                    }
                    Some(s) if s.bg == want.bg => {
                        self.push_color(true, want.fg);
                        sgr = Some(Sgr {
                            fg: want.fg,
                            bg: s.bg,
                        });
                    }
                    _ => {
                        self.push_both(want);
                        sgr = Some(want);
                    }
                }
                let mut tmp = [0u8; 4];
                self.buf
                    .extend_from_slice(c.ch.encode_utf8(&mut tmp).as_bytes());
                cursor = Some((x + 1, y));
            }
        }
        if any {
            self.buf.extend_from_slice(b"\x1b[0m");
            if self.sync {
                self.buf.extend_from_slice(b"\x1b[?2026l");
            }
        }
        match &mut self.prev {
            Some(p) if !full => p.cells.copy_from_slice(&frame.cells),
            _ => self.prev = Some(frame.clone()),
        }
        &self.buf
    }

    fn color_params(&self, fg: bool, c: [u8; 3], out: &mut Vec<u8>) {
        let base = if fg { 38 } else { 48 };
        match self.depth {
            ColorDepth::TrueColor => {
                let _ = write!(out, "{};2;{};{};{}", base, c[0], c[1], c[2]);
            }
            ColorDepth::Ansi256 => {
                let _ = write!(out, "{};5;{}", base, nearest_256(c));
            }
        }
    }

    fn push_color(&mut self, fg: bool, c: [u8; 3]) {
        let mut tmp = Vec::with_capacity(24);
        tmp.extend_from_slice(b"\x1b[");
        self.color_params(fg, c, &mut tmp);
        tmp.push(b'm');
        self.buf.extend_from_slice(&tmp);
    }

    fn push_both(&mut self, s: Sgr) {
        let mut tmp = Vec::with_capacity(40);
        tmp.extend_from_slice(b"\x1b[");
        self.color_params(true, s.fg, &mut tmp);
        tmp.push(b';');
        self.color_params(false, s.bg, &mut tmp);
        tmp.push(b'm');
        self.buf.extend_from_slice(&tmp);
    }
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
