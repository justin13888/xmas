//! Same seed ⇒ same pixels, regardless of how the simulation is paced.

use engine::piece::Sim;
use recorder::sequence::{Clip, Sequence};

fn every_entry() -> Vec<engine::piece::Entry> {
    xmas::registry().into_iter().map(|r| r.entry).collect()
}

#[test]
fn pacing_does_not_change_frames() {
    for e in every_entry() {
        // Live: one tick at a time, rendering in between (like a 60 fps terminal).
        let mut live = Sim::new(&e, 11, 40, 30, None);
        for _ in 0..180 {
            live.step();
            live.render();
        }
        // Headless: jump straight there.
        let mut head = Sim::new(&e, 11, 40, 30, None);
        head.step_to(180);
        assert_eq!(live.render().hash(), head.render().hash(), "{}", e.id);
    }
}

#[test]
fn recording_is_deterministic() {
    let seq = Sequence {
        width: 240,
        height: 320,
        cell: [6, 8],
        ..Sequence::new()
    }
    .clip(Clip::new("testcard", 1.0).fades(0.2, 0.2).crossfade(0.3))
    .clip(Clip::new("testcard", 1.0).seed(5))
    .hold(0.3);
    let run = || {
        recorder::render_sequence(&seq, &xmas::resolve, 42, |_, _| Ok(()))
            .unwrap()
            .hash
    };
    assert_eq!(run(), run());
}

#[test]
fn every_piece_survives_odd_sizes() {
    for e in every_entry() {
        for (c, r) in [(20u16, 10u16), (21, 11), (200, 12), (20, 90)] {
            let mut s = Sim::new(&e, 3, c, r, None);
            s.step_to(90);
            s.render();
            s.resize(c + 7, r + 3);
            s.step_to(120);
            s.render();
        }
    }
}
