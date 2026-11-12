//! Phase timelines for payoff arcs: a looping or one-shot sequence of named
//! phases with durations. Pieces own a `Timeline` and advance it with `dt`.

#[derive(Clone, Debug)]
pub struct Phase {
    pub name: &'static str,
    pub dur: f32,
}

#[derive(Clone, Debug)]
pub struct Timeline {
    phases: Vec<Phase>,
    idx: usize,
    local: f32,
    looping: bool,
    /// Number of completed full cycles.
    pub cycles: u32,
}

/// A snapshot of where the timeline is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct At {
    pub name: &'static str,
    pub index: usize,
    /// Seconds into the phase.
    pub secs: f32,
    /// 0..1 progress through the phase.
    pub t: f32,
}

impl Timeline {
    pub fn new(phases: &[(&'static str, f32)], looping: bool) -> Self {
        assert!(!phases.is_empty());
        Self {
            phases: phases
                .iter()
                .map(|&(name, dur)| Phase { name, dur })
                .collect(),
            idx: 0,
            local: 0.0,
            looping,
            cycles: 0,
        }
    }

    /// Advance by `dt`. Returns true if a phase boundary was crossed.
    pub fn advance(&mut self, dt: f32) -> bool {
        self.local += dt;
        let mut crossed = false;
        while self.local >= self.phases[self.idx].dur {
            if self.idx + 1 == self.phases.len() {
                if !self.looping {
                    self.local = self.phases[self.idx].dur;
                    return crossed;
                }
                self.cycles += 1;
            }
            self.local -= self.phases[self.idx].dur;
            self.idx = (self.idx + 1) % self.phases.len();
            crossed = true;
        }
        crossed
    }

    pub fn at(&self) -> At {
        let p = &self.phases[self.idx];
        At {
            name: p.name,
            index: self.idx,
            secs: self.local,
            t: if p.dur > 0.0 {
                (self.local / p.dur).min(1.0)
            } else {
                1.0
            },
        }
    }

    pub fn is(&self, name: &str) -> bool {
        self.phases[self.idx].name == name
    }

    /// Change the duration of a named phase (e.g. randomize per cycle).
    pub fn set_dur(&mut self, name: &str, dur: f32) {
        for p in &mut self.phases {
            if p.name == name {
                p.dur = dur;
            }
        }
    }

    /// Jump to the start of a named phase.
    pub fn jump(&mut self, name: &str) {
        if let Some(i) = self.phases.iter().position(|p| p.name == name) {
            self.idx = i;
            self.local = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advances_and_loops() {
        let mut tl = Timeline::new(&[("a", 1.0), ("b", 2.0)], true);
        tl.advance(0.5);
        assert_eq!(tl.at().name, "a");
        tl.advance(1.0);
        assert_eq!(tl.at().name, "b");
        assert!((tl.at().t - 0.25).abs() < 1e-5);
        tl.advance(2.0);
        assert_eq!(tl.at().name, "a");
        assert_eq!(tl.cycles, 1);
    }
}
