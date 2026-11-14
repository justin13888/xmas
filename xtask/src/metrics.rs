//! Taste guard-rails (see docs/taste.md) and the perf bench.

use engine::color::{Oklab, Rgb, luma_srgb8};
use engine::diff::DiffRenderer;
use engine::encode::{ColorDepth, Mode};
use engine::piece::{Entry, Sim, secs_to_tick};
use recorder::font::Font;
use recorder::image::RgbImage;
use recorder::raster::{CellSize, raster};
use std::time::Instant;

#[derive(Clone, Debug, Default)]
pub struct FrameStats {
    pub mean_luma: f32,
    pub lit: f32,
    pub p99_chroma: f32,
    pub mean_chroma_lit: f32,
    pub off_palette: f32,
}

pub fn frame_stats(img: &RgbImage, palette_hues: &[f32]) -> FrameStats {
    let n = img.w * img.h;
    let (mut sum_l, mut lit, mut chroma_lit_sum, mut colored, mut off) = (0.0f64, 0, 0.0f64, 0, 0);
    let mut hist = [0u32; 64]; // chroma histogram 0..0.32
    // Cache OKLab per distinct colour: images are blocky, this is a big win.
    let mut cache: std::collections::HashMap<[u8; 3], (f32, f32)> =
        std::collections::HashMap::new();
    for i in 0..n {
        let c = [img.data[i * 3], img.data[i * 3 + 1], img.data[i * 3 + 2]];
        let l = luma_srgb8(c);
        sum_l += l as f64;
        let (ch, hue) = *cache.entry(c).or_insert_with(|| {
            let ok = Oklab::from(Rgb::from_srgb8(c));
            (ok.chroma(), ok.hue_deg())
        });
        hist[((ch / 0.005) as usize).min(63)] += 1;
        if l > 0.25 {
            lit += 1;
            chroma_lit_sum += ch as f64;
        }
        if l > 0.06 && ch > 0.04 {
            colored += 1;
            let near = palette_hues.iter().any(|&h| {
                let d = (hue - h).abs() % 360.0;
                d.min(360.0 - d) <= 30.0
            });
            if !near {
                off += 1;
            }
        }
    }
    let mut acc = 0u32;
    let mut p99 = 0.0;
    for (b, &cnt) in hist.iter().enumerate() {
        acc += cnt;
        if acc as f32 >= 0.99 * n as f32 {
            p99 = (b as f32 + 1.0) * 0.005;
            break;
        }
    }
    FrameStats {
        mean_luma: (sum_l / n as f64) as f32,
        lit: lit as f32 / n as f32,
        p99_chroma: p99,
        mean_chroma_lit: if lit > 0 {
            (chroma_lit_sum / lit as f64) as f32
        } else {
            0.0
        },
        off_palette: if colored > 0 {
            off as f32 / colored as f32
        } else {
            0.0
        },
    }
}

/// Between frames 1/30 s apart: (mean per-pixel |ΔY| per second, flash share).
/// Flash is area-based like WCAG 2.3: luma is box-averaged over blocks ≈ 1/30 of the frame width first, so a
/// field of small moving flakes is "motion", while a region brightening at once is "flash".
pub fn motion(a: &RgbImage, b: &RgbImage) -> (f32, f32) {
    let n = a.w * a.h;
    let mut s = 0.0f64;
    for i in 0..n {
        let la = luma_srgb8([a.data[i * 3], a.data[i * 3 + 1], a.data[i * 3 + 2]]);
        let lb = luma_srgb8([b.data[i * 3], b.data[i * 3 + 1], b.data[i * 3 + 2]]);
        s += (la - lb).abs() as f64;
    }
    // Blocks ≈ 1/30 of the frame width (about 3 cells at 90 columns).
    let k = (a.w / 30).max(4);
    let (da, db) = (a.downscale(k), b.downscale(k));
    let m = da.w * da.h;
    let mut flash = 0usize;
    for i in 0..m {
        let la = luma_srgb8([da.data[i * 3], da.data[i * 3 + 1], da.data[i * 3 + 2]]);
        let lb = luma_srgb8([db.data[i * 3], db.data[i * 3 + 1], db.data[i * 3 + 2]]);
        if (la - lb).abs() > 0.10 {
            flash += 1;
        }
    }
    ((s / n as f64) as f32 * 30.0, flash as f32 / m.max(1) as f32)
}

pub fn palette_hues(entry: &Entry) -> Vec<f32> {
    entry
        .meta
        .palette
        .colors()
        .map(Oklab::from)
        .filter(|o| o.chroma() > 0.03)
        .map(|o| o.hue_deg())
        .collect()
}

#[derive(Debug, Default, Clone)]
pub struct Summary {
    pub id: String,
    pub seeds: Vec<u64>,
    pub mean_luma: (f32, f32),
    pub lit: (f32, f32),
    pub p99_chroma_max: f32,
    pub mean_chroma_lit: f32,
    pub motion: (f32, f32),
    pub flash_max: f32,
    /// (seed, seconds) of the worst motion / flash sample.
    pub worst_motion_at: (u64, f32),
    pub worst_flash_at: (u64, f32),
    pub off_palette: f32,
    pub bytes_mean: f32,
    pub bytes_max: usize,
    pub cpu_pct: f32,
    pub ms_per_frame: f32,
    pub warnings: Vec<String>,
}

/// Sample a piece over `secs` seconds for each seed.
pub fn measure(
    entry: &Entry,
    seeds: &[u64],
    secs: f32,
    grid: (u16, u16),
    mode: Option<Mode>,
) -> Summary {
    let font = Font::new();
    let hues = palette_hues(entry);
    let mut s = Summary {
        id: entry.id.into(),
        seeds: seeds.to_vec(),
        mean_luma: (f32::MAX, 0.0),
        lit: (f32::MAX, 0.0),
        motion: (0.0, 0.0),
        ..Default::default()
    };
    let (mut n, mut chroma_sum, mut off_sum, mut motion_sum) = (0, 0.0, 0.0, 0.0);
    for &seed in seeds {
        let mut sim = Sim::new(entry, seed, grid.0, grid.1, mode);
        let mut t = 0.25f32;
        while t < secs {
            sim.step_to(secs_to_tick(t as f64));
            let a = raster(&sim.render().clone(), CellSize::PREVIEW, &font);
            sim.step_to(secs_to_tick(t as f64) + 2);
            let b = raster(&sim.render().clone(), CellSize::PREVIEW, &font);
            let fs = frame_stats(&a, &hues);
            let (m, fl) = motion(&a, &b);
            s.mean_luma.0 = s.mean_luma.0.min(fs.mean_luma);
            s.mean_luma.1 = s.mean_luma.1.max(fs.mean_luma);
            // Ignore intros (fade from black) for the emptiness check.
            if t >= 3.0 {
                s.lit.0 = s.lit.0.min(fs.lit);
            }
            s.lit.1 = s.lit.1.max(fs.lit);
            s.p99_chroma_max = s.p99_chroma_max.max(fs.p99_chroma);
            chroma_sum += fs.mean_chroma_lit;
            off_sum += fs.off_palette;
            motion_sum += m;
            if m > s.motion.1 {
                s.motion.1 = m;
                s.worst_motion_at = (seed, t);
            }
            if fl > s.flash_max {
                s.flash_max = fl;
                s.worst_flash_at = (seed, t);
            }
            n += 1;
            t += 0.5;
        }
    }
    let n = n.max(1) as f32;
    s.mean_chroma_lit = chroma_sum / n;
    s.off_palette = off_sum / n;
    s.motion.0 = motion_sum / n;
    let b = bench(entry, seeds[0], secs.min(20.0), (100, 60), mode);
    s.bytes_mean = b.0;
    s.bytes_max = b.1;
    s.ms_per_frame = b.2;
    s.cpu_pct = b.2 * 30.0 / 10.0;
    s.warnings = warnings(&s);
    s
}

fn warnings(s: &Summary) -> Vec<String> {
    let mut w = Vec::new();
    let mut chk = |bad: bool, msg: String| {
        if bad {
            w.push(msg);
        }
    };
    chk(
        s.mean_luma.1 > 0.20,
        format!("too bright: mean luma up to {:.3} (≤ 0.20)", s.mean_luma.1),
    );
    chk(
        s.lit.1 > 0.35,
        format!("too much lit area: {:.1}% (≤ 35%)", s.lit.1 * 100.0),
    );
    chk(
        s.lit.0 < 0.005,
        format!("nearly empty frame: lit {:.2}% (≥ 0.5%)", s.lit.0 * 100.0),
    );
    chk(
        s.p99_chroma_max > 0.17,
        format!("too saturated: p99 chroma {:.3} (≤ 0.17)", s.p99_chroma_max),
    );
    chk(
        s.mean_chroma_lit > 0.09,
        format!("lit areas too saturated: {:.3} (≤ 0.09)", s.mean_chroma_lit),
    );
    chk(
        s.motion.1 > 0.35,
        format!("too fast: motion up to {:.3}/s (≤ 0.35)", s.motion.1),
    );
    chk(
        s.flash_max > 0.05,
        format!(
            "flashing: {:.1}% px jump in one frame (≤ 5%)",
            s.flash_max * 100.0
        ),
    );
    chk(
        s.off_palette > 0.08,
        format!("off-palette colour: {:.1}% (≤ 8%)", s.off_palette * 100.0),
    );
    chk(
        s.bytes_mean > 48.0 * 1024.0,
        format!("heavy output: {:.0} B/frame (≤ 48 KiB)", s.bytes_mean),
    );
    chk(
        s.cpu_pct > 10.0,
        format!("CPU {:.1}% of a core at 30 fps (≤ 10%)", s.cpu_pct),
    );
    w
}

/// CPU time consumed by this thread (immune to preemption on a busy machine).
/// Falls back to wall-clock where the thread clock is unavailable.
fn thread_cpu_secs() -> Option<f64> {
    #[cfg(unix)]
    unsafe {
        let mut ts = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        if libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) == 0 {
            return Some(ts.tv_sec as f64 + ts.tv_nsec as f64 * 1e-9);
        }
    }
    None
}

/// Live-equivalent loop without a terminal: returns (mean bytes/frame, max bytes, ms/frame).
/// Time is thread CPU time, so the figure is "share of one core" even on a loaded host.
pub fn bench(
    entry: &Entry,
    seed: u64,
    secs: f32,
    grid: (u16, u16),
    mode: Option<Mode>,
) -> (f32, usize, f32) {
    let mut sim = Sim::new(entry, seed, grid.0, grid.1, mode);
    let mut out = DiffRenderer::new(ColorDepth::TrueColor);
    let frames = (secs * 30.0) as usize;
    let (mut total, mut max) = (0usize, 0usize);
    // Warm up: first frame is a full repaint, measured separately by max.
    let start = Instant::now();
    let cpu0 = thread_cpu_secs();
    for _ in 0..frames {
        sim.step();
        sim.step();
        let f = sim.render();
        let n = out.render(f).len();
        std::hint::black_box(n);
        total += n;
        max = max.max(n);
    }
    let secs = match (cpu0, thread_cpu_secs()) {
        (Some(a), Some(b)) => (b - a) as f32,
        _ => start.elapsed().as_secs_f32(),
    };
    let ms = secs * 1000.0 / frames.max(1) as f32;
    (total as f32 / frames.max(1) as f32, max, ms)
}

pub fn to_json(s: &Summary) -> String {
    let warn = s
        .warnings
        .iter()
        .map(|w| format!("\"{}\"", w.replace('"', "'")))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "{{\n  \"id\": \"{}\",\n  \"seeds\": {:?},\n  \"mean_luma\": [{:.4}, {:.4}],\n  \"lit\": [{:.4}, {:.4}],\n  \"p99_chroma_max\": {:.4},\n  \"mean_chroma_lit\": {:.4},\n  \"motion\": [{:.4}, {:.4}],\n  \"flash_max\": {:.4},\n  \"off_palette\": {:.4},\n  \"bytes_mean\": {:.0},\n  \"bytes_max\": {},\n  \"ms_per_frame\": {:.3},\n  \"cpu_pct\": {:.2},\n  \"warnings\": [{}]\n}}\n",
        s.id,
        s.seeds,
        s.mean_luma.0,
        s.mean_luma.1,
        s.lit.0,
        s.lit.1,
        s.p99_chroma_max,
        s.mean_chroma_lit,
        s.motion.0,
        s.motion.1,
        s.flash_max,
        s.off_palette,
        s.bytes_mean,
        s.bytes_max,
        s.ms_per_frame,
        s.cpu_pct,
        warn
    )
}

pub fn print(s: &Summary) {
    println!("── metrics {} (seeds {:?})", s.id, s.seeds);
    println!(
        "  mean luma     {:.3} – {:.3}",
        s.mean_luma.0, s.mean_luma.1
    );
    println!(
        "  lit fraction  {:.1}% – {:.1}%",
        s.lit.0 * 100.0,
        s.lit.1 * 100.0
    );
    println!(
        "  chroma        p99 max {:.3}, lit mean {:.3}",
        s.p99_chroma_max, s.mean_chroma_lit
    );
    println!(
        "  motion        mean {:.3}/s, max {:.3}/s (seed {} t={}s); flash max {:.2}% (seed {} t={}s)",
        s.motion.0,
        s.motion.1,
        s.worst_motion_at.0,
        s.worst_motion_at.1,
        s.flash_max * 100.0,
        s.worst_flash_at.0,
        s.worst_flash_at.1
    );
    println!("  off-palette   {:.1}%", s.off_palette * 100.0);
    println!(
        "  output        {:.0} B/frame mean, {} B max (100x60 cells); {:.2} ms/frame ≈ {:.1}% CPU @30fps",
        s.bytes_mean, s.bytes_max, s.ms_per_frame, s.cpu_pct
    );
    if s.warnings.is_empty() {
        println!("  OK: within taste guard-rails");
    }
    for w in &s.warnings {
        println!("  WARN {w}");
    }
}
