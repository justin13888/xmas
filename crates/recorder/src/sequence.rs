//! Sequence DSL: ordered clips with fades, cross-fades, a held final frame and an
//! optional title. Build it in Rust with the builder methods, or load the same
//! structure from TOML (`sequences/*.toml`).

use engine::piece::Event;
use serde::Deserialize;

/// Hard cap per output file.
pub const MAX_SECONDS: f32 = 60.0;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sequence {
    /// Output size in pixels (default 1080x1920).
    #[serde(default = "d_width")]
    pub width: usize,
    #[serde(default = "d_height")]
    pub height: usize,
    #[serde(default = "d_fps")]
    pub fps: u32,
    /// Terminal cell size in pixels (default 12x24 → 90x80 cells at 1080x1920).
    #[serde(default = "d_cell")]
    pub cell: [usize; 2],
    /// Seconds to hold the final frame.
    #[serde(default)]
    pub hold: f32,
    /// Base seed; clips without a seed derive one from it.
    #[serde(default)]
    pub seed: Option<u64>,
    #[serde(default)]
    pub title: Option<Title>,
    #[serde(rename = "clip")]
    pub clips: Vec<Clip>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clip {
    /// Piece id, `name` or `name@vN`.
    pub piece: String,
    #[serde(default)]
    pub seed: Option<u64>,
    /// Seconds of simulation to fast-forward before the clip starts.
    #[serde(default)]
    pub offset: f32,
    pub duration: f32,
    #[serde(default)]
    pub fade_in: f32,
    #[serde(default)]
    pub fade_out: f32,
    /// Overlap with the *next* clip, cross-fading (seconds).
    #[serde(default)]
    pub crossfade: f32,
    /// Output mode override: "half" | "braille" | "ascii".
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub camera: Option<Camera>,
    /// Scripted events, seconds into the clip.
    #[serde(default)]
    pub events: Vec<ClipEvent>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClipEvent {
    pub at: f32,
    /// "shake", a single key ("s"), or a trigger name ("shooting_star").
    pub event: String,
}

/// Viewport over a larger virtual terminal. Pan positions are fractions of the scroll range.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Camera {
    /// Virtual terminal size in cells; must be ≥ the output grid.
    pub cols: u16,
    pub rows: u16,
    #[serde(default = "d_half")]
    pub from: [f32; 2],
    #[serde(default = "d_half")]
    pub to: [f32; 2],
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Title {
    pub text: String,
    /// Start time (s) in the whole sequence.
    #[serde(default = "d_title_at")]
    pub at: f32,
    #[serde(default = "d_title_dur")]
    pub duration: f32,
    /// "top" | "center" | "bottom".
    #[serde(default = "d_pos")]
    pub position: String,
    /// sRGB hex, default warm white.
    #[serde(default = "d_title_color")]
    pub color: String,
}

fn d_width() -> usize {
    1080
}
fn d_height() -> usize {
    1920
}
fn d_fps() -> u32 {
    30
}
fn d_cell() -> [usize; 2] {
    [12, 24]
}
fn d_half() -> [f32; 2] {
    [0.5, 0.5]
}
fn d_title_at() -> f32 {
    1.0
}
fn d_title_dur() -> f32 {
    4.0
}
fn d_pos() -> String {
    "bottom".into()
}
fn d_title_color() -> String {
    "#e8dcc4".into()
}

impl Default for Sequence {
    fn default() -> Self {
        Self {
            width: d_width(),
            height: d_height(),
            fps: d_fps(),
            cell: d_cell(),
            hold: 0.0,
            seed: None,
            title: None,
            clips: Vec::new(),
        }
    }
}

impl Clip {
    pub fn new(piece: &str, duration: f32) -> Self {
        Self {
            piece: piece.into(),
            seed: None,
            offset: 0.0,
            duration,
            fade_in: 0.0,
            fade_out: 0.0,
            crossfade: 0.0,
            mode: None,
            camera: None,
            events: Vec::new(),
        }
    }
    pub fn seed(mut self, s: u64) -> Self {
        self.seed = Some(s);
        self
    }
    pub fn offset(mut self, s: f32) -> Self {
        self.offset = s;
        self
    }
    pub fn fades(mut self, fade_in: f32, fade_out: f32) -> Self {
        self.fade_in = fade_in;
        self.fade_out = fade_out;
        self
    }
    pub fn crossfade(mut self, s: f32) -> Self {
        self.crossfade = s;
        self
    }
    pub fn event(mut self, at: f32, name: &str) -> Self {
        self.events.push(ClipEvent {
            at,
            event: name.into(),
        });
        self
    }
    pub fn camera(mut self, cols: u16, rows: u16, from: [f32; 2], to: [f32; 2]) -> Self {
        self.camera = Some(Camera {
            cols,
            rows,
            from,
            to,
        });
        self
    }
    pub fn parsed_events(&self) -> Vec<(f32, Event)> {
        let mut v: Vec<_> = self
            .events
            .iter()
            .map(|e| (e.at, Event::parse(&e.event)))
            .collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v
    }
}

impl Sequence {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn clip(mut self, c: Clip) -> Self {
        self.clips.push(c);
        self
    }
    pub fn hold(mut self, s: f32) -> Self {
        self.hold = s;
        self
    }
    pub fn title(mut self, text: &str, at: f32, duration: f32) -> Self {
        self.title = Some(Title {
            text: text.into(),
            at,
            duration,
            position: d_pos(),
            color: d_title_color(),
        });
        self
    }

    pub fn from_toml(src: &str) -> Result<Self, String> {
        let s: Sequence = toml::from_str(src).map_err(|e| e.to_string())?;
        s.validate()?;
        Ok(s)
    }

    /// Start time of each clip in the output timeline.
    pub fn starts(&self) -> Vec<f32> {
        let mut t = 0.0;
        let mut v = Vec::with_capacity(self.clips.len());
        for (i, c) in self.clips.iter().enumerate() {
            v.push(t);
            let xf = if i + 1 < self.clips.len() {
                c.crossfade
            } else {
                0.0
            };
            t += c.duration - xf;
        }
        v
    }

    /// Length without the hold.
    pub fn body_len(&self) -> f32 {
        match (self.starts().last(), self.clips.last()) {
            (Some(s), Some(c)) => s + c.duration,
            _ => 0.0,
        }
    }

    pub fn total_len(&self) -> f32 {
        self.body_len() + self.hold
    }

    pub fn grid(&self) -> (u16, u16) {
        (
            (self.width / self.cell[0]) as u16,
            (self.height / self.cell[1]) as u16,
        )
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.clips.is_empty() {
            return Err("sequence has no [[clip]]".into());
        }
        if self.cell[0] == 0 || self.cell[1] == 0 {
            return Err("cell size must be non-zero".into());
        }
        if !self.width.is_multiple_of(self.cell[0]) || !self.height.is_multiple_of(self.cell[1]) {
            return Err(format!(
                "{}x{} is not a multiple of the {}x{} cell",
                self.width, self.height, self.cell[0], self.cell[1]
            ));
        }
        if !self.width.is_multiple_of(2) || !self.height.is_multiple_of(2) {
            return Err("yuv420p needs even width and height".into());
        }
        for (i, c) in self.clips.iter().enumerate() {
            if c.duration <= 0.0 {
                return Err(format!("clip {i}: duration must be > 0"));
            }
            if c.crossfade * 2.0 > c.duration {
                return Err(format!("clip {i}: crossfade longer than half the clip"));
            }
            if let Some(m) = &c.mode
                && engine::encode::Mode::parse(m).is_none()
            {
                return Err(format!("clip {i}: unknown mode {m:?}"));
            }
            if let Some(cam) = &c.camera {
                let (gc, gr) = self.grid();
                if cam.cols < gc || cam.rows < gr {
                    return Err(format!(
                        "clip {i}: camera {}x{} smaller than output grid {gc}x{gr}",
                        cam.cols, cam.rows
                    ));
                }
            }
        }
        let total = self.total_len();
        if total > MAX_SECONDS + 1e-3 {
            return Err(format!(
                "sequence is {total:.1}s; the cap is {MAX_SECONDS}s per file"
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_timing() {
        let s = Sequence::from_toml(
            r#"
            hold = 1.0
            [title]
            text = "winter"
            [[clip]]
            piece = "aurora"
            duration = 5
            crossfade = 1
            [[clip]]
            piece = "snowtree"
            duration = 4
            events = [{ at = 2.0, event = "shake" }]
            "#,
        )
        .unwrap();
        assert_eq!(s.starts(), vec![0.0, 4.0]);
        assert_eq!(s.total_len(), 9.0);
        assert_eq!(s.grid(), (90, 80));
        assert_eq!(s.clips[1].parsed_events()[0].1, Event::Shake);
    }

    #[test]
    fn cap_enforced() {
        let s = Sequence::new().clip(Clip::new("x", 61.0));
        assert!(s.validate().is_err());
    }
}
