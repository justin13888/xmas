//! Dev aid: where does a snowflake frame spend its time (update vs draw)?
use engine::canvas::Canvas;
use engine::piece::{DT, Piece, Size, Tick};
use std::time::Instant;

fn main() {
    let size = Size::new(200, 240); // 100x60 cells, braille
    let mut p = snowflake::v1::Snowflake::new(1, size);
    let mut c = Canvas::new(size.w, size.h);
    let (mut tu, mut td) = (0.0, 0.0);
    let frames = 600;
    for f in 0..frames {
        let a = Instant::now();
        for k in 0..2 {
            p.update(&Tick {
                tick: f * 2 + k,
                dt: DT,
            });
        }
        let b = Instant::now();
        p.draw(&mut c);
        let e = Instant::now();
        tu += (b - a).as_secs_f64();
        td += (e - b).as_secs_f64();
    }
    println!(
        "update {:.3} ms/frame, draw {:.3} ms/frame",
        tu * 1e3 / frames as f64,
        td * 1e3 / frames as f64
    );
}
