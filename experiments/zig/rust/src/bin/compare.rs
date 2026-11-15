//! Rust vs Zig: identical output? speed? Run: `cargo run --release --bin compare`.
use snowflake::v1::{Crystal, Params, R, idx};
use std::time::Instant;
use xmas_zig_snowflake::ZigCrystal;

const SETS: [(f32, f32, f32); 4] = [
    (1.0, 0.40, 0.001),
    (1.0, 0.35, 0.001),
    (1.0, 0.50, 0.01),
    (2.0, 0.40, 0.0001),
];

fn main() {
    let steps = 1500;
    // `compare rust` / `compare zig`: run one implementation only (for `perf stat`).
    if let Some(which) = std::env::args().nth(1) {
        let mut total = 0u64;
        for (a, b, g) in SETS {
            if which == "rust" {
                let mut c = Crystal::new(Params { alpha: a, beta: b, gamma: g });
                for _ in 0..steps {
                    c.step();
                }
                total += c.radius as u64;
            } else {
                let mut c = ZigCrystal::new(a, b, g);
                c.step(steps);
                total += c.radius() as u64;
            }
        }
        println!("{which}: {total}");
        return;
    }
    println!("{:<22} {:>10} {:>10} {:>8} {:>10}", "params (α,β,γ)", "rust ms", "zig ms", "ratio", "identical");
    for (a, b, g) in SETS {
        let t = Instant::now();
        let mut rc = Crystal::new(Params { alpha: a, beta: b, gamma: g });
        for _ in 0..steps {
            rc.step();
        }
        let tr = t.elapsed().as_secs_f64() * 1e3;
        let t = Instant::now();
        let mut zc = ZigCrystal::new(a, b, g);
        zc.step(steps);
        let tz = t.elapsed().as_secs_f64() * 1e3;
        let mut same = rc.radius == zc.radius() && rc.steps == zc.steps();
        for q in -R..=R {
            for r in -R..=R {
                if snowflake::v1::inside(q, r) && rc.frozen_at[idx(q, r)] != zc.frozen_at(q, r) {
                    same = false;
                }
            }
        }
        println!(
            "{:<22} {:>10.1} {:>10.1} {:>8.2} {:>10}",
            format!("({a}, {b}, {g})"),
            tr,
            tz,
            tz / tr,
            same
        );
    }
}
