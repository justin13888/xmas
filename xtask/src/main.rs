//! `cargo xtask <cmd>`: the LLM-iteration toolbox. Everything renders through the exact
//! same `Sim → encode → CellFrame → raster` path as the terminal and the recorder.

mod metrics;

use engine::encode::Mode;
use engine::piece::{Entry, Sim, secs_to_tick};
use recorder::font::Font;
use recorder::image::RgbImage;
use recorder::raster::{CellSize, raster};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use xmas::{Status, registry, resolve};

const HELP: &str = "\
cargo xtask <command>

  (all rendering commands replay the piece's scripted clip events; --no-events to disable)
  frames <piece[@vN]> [--seed S] [--times 0,1,2,4,8,15] [--size 90x80] [--cell 6x12] [--mode M] [--out DIR]
  sheet <piece[@vN]> [--seeds 1..6] [--times 0,2,4,8,12] [--size 90x80] [--cell 3x6] [--mode M] [--out FILE]
  diffsheet <a> <b> [--seed S] [--times ..] [--size 90x80] [--cell 4x8] [--out FILE]
  metrics <piece[@vN]>|--all [--seeds 1..3] [--secs 20] [--size 90x80] [--mode M]
  bench [piece ...] [--size 100x60] [--secs 10]
  golden --check | --bless
  gallery                                 curated showcase stills → docs/gallery/
  review                                  sheets + metrics + clips for every candidate → out/review/
";

struct Args {
    pos: Vec<String>,
    kv: Vec<(String, Option<String>)>,
}

impl Args {
    fn parse() -> Args {
        let mut pos = Vec::new();
        let mut kv = Vec::new();
        let mut it = std::env::args().skip(1).peekable();
        while let Some(a) = it.next() {
            if let Some(k) = a.strip_prefix("--") {
                let v = match it.peek() {
                    Some(n) if !n.starts_with("--") => it.next(),
                    _ => None,
                };
                kv.push((k.to_string(), v));
            } else {
                pos.push(a);
            }
        }
        Args { pos, kv }
    }
    fn get(&self, k: &str) -> Option<&str> {
        self.kv
            .iter()
            .rev()
            .find(|(f, _)| f == k)
            .and_then(|(_, v)| v.as_deref())
    }
    fn has(&self, k: &str) -> bool {
        self.kv.iter().any(|(f, _)| f == k)
    }
}

fn parse_list_f32(s: &str) -> Vec<f32> {
    s.split(',').filter_map(|x| x.trim().parse().ok()).collect()
}

/// "1..6" (inclusive) or "1,4,9".
fn parse_seeds(s: &str) -> Vec<u64> {
    if let Some((a, b)) = s.split_once("..") {
        let a: u64 = a.parse().unwrap_or(1);
        let b: u64 = b.trim_start_matches('=').parse().unwrap_or(a);
        (a..=b).collect()
    } else {
        s.split(',').filter_map(|x| x.trim().parse().ok()).collect()
    }
}

fn parse_grid(s: &str) -> (u16, u16) {
    let (a, b) = s.split_once('x').unwrap_or(("90", "80"));
    (a.parse().unwrap_or(90), b.parse().unwrap_or(80))
}

fn entry_or_die(id: &str) -> Result<Entry, String> {
    resolve(id).ok_or_else(|| {
        let ids: Vec<_> = registry().iter().map(|r| r.entry.id).collect();
        format!("unknown piece {id:?}. Known: {}", ids.join(", "))
    })
}

/// Whether tooling replays the piece's scripted clip events (default yes: what you see
/// in a sheet is what the recorded clip shows). Disabled with `--no-events`.
static EVENTS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Step to `t` seconds, firing `Meta::clip_events` on their ticks along the way.
fn advance(sim: &mut Sim, t: f32) {
    let target = secs_to_tick(t as f64);
    if EVENTS.load(std::sync::atomic::Ordering::Relaxed) {
        for &(at, name) in sim.meta.clip_events {
            let et = secs_to_tick(at as f64);
            if et > sim.tick && et <= target {
                sim.step_to(et);
                sim.event(&engine::piece::Event::parse(name));
            }
        }
    }
    sim.step_to(target);
}

/// Render one frame at time `t` (seconds). Cheap enough for tooling.
fn frame_at(sim: &mut Sim, t: f32, cs: CellSize, font: &Font) -> RgbImage {
    advance(sim, t);
    let f = sim.render().clone();
    raster(&f, cs, font)
}

fn main() -> ExitCode {
    let args = Args::parse();
    if args.has("no-events") {
        EVENTS.store(false, std::sync::atomic::Ordering::Relaxed);
    }
    let r = match args.pos.first().map(String::as_str) {
        Some("frames") => frames(&args),
        Some("sheet") => sheet(&args),
        Some("diffsheet") => diffsheet(&args),
        Some("metrics") => metrics_cmd(&args),
        Some("bench") => bench_cmd(&args),
        Some("golden") => golden(&args),
        Some("gallery") => gallery(&args),
        Some("review") => review(&args),
        _ => {
            print!("{HELP}");
            Ok(())
        }
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("xtask: {e}");
            ExitCode::FAILURE
        }
    }
}

fn mode_arg(args: &Args) -> Option<Mode> {
    args.get("mode").and_then(Mode::parse)
}

fn frames(args: &Args) -> Result<(), String> {
    let id = args.pos.get(1).ok_or("frames <piece>")?;
    let e = entry_or_die(id)?;
    let seed: u64 = args.get("seed").and_then(|s| s.parse().ok()).unwrap_or(1);
    let times = parse_list_f32(args.get("times").unwrap_or("0,1,2,4,8,15"));
    let grid = parse_grid(args.get("size").unwrap_or("90x80"));
    let cs = args
        .get("cell")
        .and_then(CellSize::parse)
        .unwrap_or(CellSize::PREVIEW);
    let dir = PathBuf::from(args.get("out").unwrap_or("out/frames"));
    let font = Font::new();
    let mut sim = Sim::new(&e, seed, grid.0, grid.1, mode_arg(args));
    let mode = sim.mode.name();
    let mut sorted = times.clone();
    sorted.sort_by(f32::total_cmp);
    for t in sorted {
        let img = frame_at(&mut sim, t, cs, &font);
        let p = dir.join(format!(
            "{}_{mode}_s{seed}_t{t:05.1}.png",
            e.id.replace('@', "_")
        ));
        img.save_png(&p).map_err(|e| e.to_string())?;
        println!("{}", p.display());
    }
    Ok(())
}

const LABEL: [u8; 3] = [150, 140, 120];

/// Grid: rows = seeds, columns = times, with labels.
fn render_sheet(
    entries: &[(Entry, u64)],
    times: &[f32],
    grid: (u16, u16),
    cs: CellSize,
    mode: Option<Mode>,
    title: &str,
) -> RgbImage {
    let font = Font::new();
    let (tw, th) = (grid.0 as usize * cs.w, grid.1 as usize * cs.h);
    let (pad, head, left) = (8usize, 44usize, 150usize);
    let w = left + times.len() * (tw + pad) + pad;
    let h = head + entries.len() * (th + pad) + pad;
    let mut img = RgbImage::new(w, h, [16, 16, 18]);
    font.draw_text(&mut img, title, 12.0, 10.0, 20.0, [210, 200, 180], 1.0);
    for (j, t) in times.iter().enumerate() {
        let x = left + j * (tw + pad);
        font.draw_text(
            &mut img,
            &format!("t={t}s"),
            x as f32,
            30.0,
            12.0,
            LABEL,
            1.0,
        );
    }
    for (i, (e, seed)) in entries.iter().enumerate() {
        let y = head + i * (th + pad);
        font.draw_text(&mut img, e.id, 8.0, y as f32 + 4.0, 13.0, LABEL, 1.0);
        font.draw_text(
            &mut img,
            &format!("seed {seed}"),
            8.0,
            y as f32 + 22.0,
            13.0,
            LABEL,
            1.0,
        );
        let mut sim = Sim::new(e, *seed, grid.0, grid.1, mode);
        for (j, &t) in times.iter().enumerate() {
            let fr = frame_at(&mut sim, t, cs, &font);
            img.blit(&fr, left + j * (tw + pad), y);
        }
    }
    img
}

fn sheet(args: &Args) -> Result<(), String> {
    let id = args.pos.get(1).ok_or("sheet <piece>")?;
    let e = entry_or_die(id)?;
    let seeds = parse_seeds(args.get("seeds").unwrap_or("1..6"));
    let mut times = parse_list_f32(args.get("times").unwrap_or("0,2,4,8,12"));
    times.sort_by(f32::total_cmp);
    let grid = parse_grid(args.get("size").unwrap_or("90x80"));
    let cs = args
        .get("cell")
        .and_then(CellSize::parse)
        .unwrap_or(CellSize { w: 3, h: 6 });
    let rows: Vec<_> = seeds.iter().map(|&s| (e, s)).collect();
    let img = render_sheet(
        &rows,
        &times,
        grid,
        cs,
        mode_arg(args),
        &format!("{} — {}", e.id, e.meta.tagline),
    );
    let out = args
        .get("out")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("out/sheets/{}.png", e.id.replace('@', "_"))));
    img.save_png(&out).map_err(|e| e.to_string())?;
    println!("{}", out.display());
    Ok(())
}

fn diffsheet(args: &Args) -> Result<(), String> {
    let (a, b) = match (args.pos.get(1), args.pos.get(2)) {
        (Some(a), Some(b)) => (entry_or_die(a)?, entry_or_die(b)?),
        _ => return Err("diffsheet <a> <b>".into()),
    };
    let seed: u64 = args.get("seed").and_then(|s| s.parse().ok()).unwrap_or(1);
    let mut times = parse_list_f32(args.get("times").unwrap_or("0,2,4,8,12"));
    times.sort_by(f32::total_cmp);
    let grid = parse_grid(args.get("size").unwrap_or("90x80"));
    let cs = args
        .get("cell")
        .and_then(CellSize::parse)
        .unwrap_or(CellSize { w: 4, h: 8 });
    let img = render_sheet(
        &[(a, seed), (b, seed)],
        &times,
        grid,
        cs,
        mode_arg(args),
        &format!("{}  vs  {}", a.id, b.id),
    );
    let out = args.get("out").map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(format!(
            "out/sheets/diff_{}_vs_{}.png",
            a.id.replace('@', "_"),
            b.id.replace('@', "_")
        ))
    });
    img.save_png(&out).map_err(|e| e.to_string())?;
    println!("{}", out.display());
    Ok(())
}

fn metrics_cmd(args: &Args) -> Result<(), String> {
    let ids: Vec<String> = if args.has("all") {
        candidates().iter().map(|e| e.id.to_string()).collect()
    } else {
        vec![args.pos.get(1).ok_or("metrics <piece>|--all")?.clone()]
    };
    let seeds = parse_seeds(args.get("seeds").unwrap_or("1..3"));
    let secs: f32 = args
        .get("secs")
        .and_then(|s| s.parse().ok())
        .unwrap_or(20.0);
    let grid = parse_grid(args.get("size").unwrap_or("90x80"));
    for id in ids {
        let e = entry_or_die(&id)?;
        let s = metrics::measure(&e, &seeds, secs, grid, mode_arg(args));
        metrics::print(&s);
        let p = PathBuf::from(format!("out/metrics/{}.json", e.id.replace('@', "_")));
        std::fs::create_dir_all(p.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
        std::fs::write(&p, metrics::to_json(&s)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Latest version of every non-hidden piece.
fn candidates() -> Vec<Entry> {
    let mut v = xmas::latest_with(Status::Promoted);
    v.extend(xmas::latest_with(Status::Candidate));
    v.extend(xmas::latest_with(Status::Archived));
    v
}

fn bench_cmd(args: &Args) -> Result<(), String> {
    let grid = parse_grid(args.get("size").unwrap_or("100x60"));
    let secs: f32 = args
        .get("secs")
        .and_then(|s| s.parse().ok())
        .unwrap_or(10.0);
    let entries: Vec<Entry> = if args.pos.len() > 1 {
        args.pos[1..]
            .iter()
            .map(|p| entry_or_die(p))
            .collect::<Result<_, _>>()?
    } else {
        let mut v = candidates();
        v.push(entry_or_die("testcard")?);
        v
    };
    let mut md = String::from(
        "| piece | mode | ms/frame | CPU @30fps | bytes/frame mean | max |\n|---|---|---|---|---|---|\n",
    );
    println!(
        "{:<16} {:<8} {:>9} {:>10} {:>12} {:>9}",
        "piece", "mode", "ms/frame", "CPU@30fps", "B/frame", "max B"
    );
    for e in entries {
        let mode = mode_arg(args).unwrap_or(e.meta.mode);
        let (mean, max, ms) = metrics::bench(&e, 1, secs, grid, Some(mode));
        let cpu = ms * 3.0;
        println!(
            "{:<16} {:<8} {:>9.2} {:>9.1}% {:>12.0} {:>9}",
            e.id,
            mode.name(),
            ms,
            cpu,
            mean,
            max
        );
        md.push_str(&format!(
            "| {} | {} | {:.2} | {:.1}% | {:.0} | {} |\n",
            e.id,
            mode.name(),
            ms,
            cpu,
            mean,
            max
        ));
    }
    let load = std::fs::read_to_string("/proc/loadavg")
        .ok()
        .and_then(|l| l.split_whitespace().next().map(str::to_string))
        .unwrap_or_else(|| "n/a".into());
    let cores = std::thread::available_parallelism().map_or(0, |n| n.get());
    println!(
        "(grid {}x{} cells, {secs}s simulated, truecolor, thread CPU time; host load {load} on {cores} cores)",
        grid.0, grid.1
    );
    md.push_str(&format!(
        "\nthread CPU time; host load {load} on {cores} cores\n"
    ));
    std::fs::create_dir_all("out").map_err(|e| e.to_string())?;
    std::fs::write("out/bench.md", md).map_err(|e| e.to_string())?;
    Ok(())
}

// ── golden frames ─────────────────────────────────────────────────────────────

const GOLDEN_DIR: &str = "tests/golden";
const GOLDEN_GRID: (u16, u16) = (40, 30);
const GOLDEN_TIMES: [f32; 2] = [0.0, 3.0];

fn golden(args: &Args) -> Result<(), String> {
    let bless = args.has("bless");
    if !bless && !args.has("check") {
        return Err("golden --check | --bless".into());
    }
    let font = Font::new();
    let dir = Path::new(GOLDEN_DIR);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut failures = Vec::new();
    let mut seen = Vec::new();
    for r in registry() {
        let e = r.entry;
        let mut sim = Sim::new(&e, 7, GOLDEN_GRID.0, GOLDEN_GRID.1, None);
        for t in GOLDEN_TIMES {
            sim.step_to(secs_to_tick(t as f64));
            let frame = sim.render().clone();
            let img = raster(&frame, CellSize::EXACT, &font);
            let name = format!("{}_t{t}.png", e.id.replace('@', "_"));
            seen.push(name.clone());
            let path = dir.join(&name);
            if bless {
                img.save_png(&path).map_err(|e| e.to_string())?;
                println!("blessed {name}  hash {:016x}", frame.hash());
                continue;
            }
            match RgbImage::load_png(&path) {
                Err(_) => failures.push(format!(
                    "{name}: missing (run `cargo xtask golden --bless`)"
                )),
                Ok(want) => match compare(&want, &img) {
                    Ok(()) => println!("ok   {name}  hash {:016x}", frame.hash()),
                    Err(why) => failures.push(format!("{name}: {why}")),
                },
            }
        }
    }
    if bless {
        // Drop goldens for pieces that no longer exist.
        for f in std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
            let n = f.file_name().to_string_lossy().into_owned();
            if n.ends_with(".png") && !seen.contains(&n) {
                let _ = std::fs::remove_file(f.path());
            }
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        for f in &failures {
            eprintln!("FAIL {f}");
        }
        Err(format!("{} golden frame(s) differ", failures.len()))
    }
}

/// Tolerant comparison: ≤ 2/255 per channel, ≤ 0.1 % of pixels may exceed it.
fn compare(want: &RgbImage, got: &RgbImage) -> Result<(), String> {
    if (want.w, want.h) != (got.w, got.h) {
        return Err(format!("size {}x{} != {}x{}", got.w, got.h, want.w, want.h));
    }
    let n = want.w * want.h;
    let mut bad = 0;
    let mut worst = 0;
    for i in 0..n {
        let d = (0..3)
            .map(|k| (want.data[i * 3 + k] as i32 - got.data[i * 3 + k] as i32).abs())
            .max()
            .unwrap_or(0);
        worst = worst.max(d);
        if d > 2 {
            bad += 1;
        }
    }
    if bad as f32 > n as f32 * 0.001 {
        Err(format!("{bad} px differ (worst Δ{worst})"))
    } else {
        Ok(())
    }
}

// ── gallery + review bundle ───────────────────────────────────────────────────

/// Curated showcase stills: (piece, seed, seconds). Chosen from contact sheets.
const GALLERY: &[(&str, u64, f32)] = &[
    ("snowflake", 4, 12.0),
    ("snowflake", 7, 12.0),
    ("aurora", 3, 8.0),
    ("aurora", 1, 8.5),
    ("fireplace", 2, 12.0),
    ("snowtree", 1, 13.0),
];

fn gallery(_args: &Args) -> Result<(), String> {
    let font = Font::new();
    for &(name, seed, t) in GALLERY {
        let e = entry_or_die(name)?;
        let mut sim = Sim::new(&e, seed, 90, 80, None);
        let img = frame_at(&mut sim, t, CellSize::PREVIEW, &font);
        let p = PathBuf::from(format!("docs/gallery/{name}-seed{seed}.png"));
        img.save_png(&p).map_err(|e| e.to_string())?;
        println!("{}", p.display());
    }
    Ok(())
}

fn review(args: &Args) -> Result<(), String> {
    let dir = PathBuf::from("out/review");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut sum = String::from("# Review bundle\n\n");
    for e in candidates() {
        let name = e.id.replace('@', "_");
        let rows: Vec<_> = [1u64, 2, 3, 4].iter().map(|&s| (e, s)).collect();
        let img = render_sheet(
            &rows,
            &[0.0, 2.0, 5.0, 9.0, 30.0],
            (90, 80),
            CellSize { w: 3, h: 6 },
            None,
            e.id,
        );
        img.save_png(&dir.join(format!("{name}_sheet.png")))
            .map_err(|e| e.to_string())?;
        let s = metrics::measure(&e, &[1, 2, 3], 20.0, (90, 80), None);
        sum.push_str(&format!(
            "## {}\n\n![]({name}_sheet.png)\n\n```\n{}\n```\n\n",
            e.id,
            metrics::to_json(&s)
        ));
        if !args.has("no-clips") {
            let seq = recorder::single_clip(&e, e.id, 12.0, None);
            let out = dir.join(format!("{name}.mp4"));
            let (_rep, _fin) = recorder::record(&seq, &resolve, 1, &out, false, false)?;
        }
        println!("reviewed {}", e.id);
    }
    std::fs::write(dir.join("README.md"), sum).map_err(|e| e.to_string())?;
    Ok(())
}
