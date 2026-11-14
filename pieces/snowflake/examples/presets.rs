//! Grow each parameter set headlessly and print an ASCII silhouette (dev aid).
use snowflake::v1::{Crystal, Params, R};

fn main() {
    let sets: Vec<(f32, f32, f32)> = std::env::args()
        .skip(1)
        .map(|a| {
            let v: Vec<f32> = a.split(',').map(|x| x.parse().unwrap()).collect();
            (v[0], v[1], v[2])
        })
        .collect();
    for (alpha, beta, gamma) in sets {
        let mut c = Crystal::new(Params { alpha, beta, gamma });
        let mut n = 0;
        let t0 = std::time::Instant::now();
        while c.radius < (R as f32 * 0.9) as i32 && n < 40000 {
            c.step();
            n += 1;
        }
        let ms = t0.elapsed().as_secs_f64() * 1e3;
        println!(
            "α={alpha} β={beta} γ={gamma}: {n} steps, radius {}, {ms:.0} ms",
            c.radius
        );
        if std::env::var_os("QUIET").is_some() {
            continue;
        }
        for r in (-R..=R).step_by(5) {
            let mut line = String::new();
            for q in (-R..=R).step_by(3) {
                let q2 = q - r / 2;
                line.push(if c.is_frozen(q2, r) { '#' } else { ' ' });
            }
            println!("{}", line.trim_end());
        }
    }
}
