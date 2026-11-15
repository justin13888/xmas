//! `xmas`: calm, generative winter animations for the terminal.

use engine::encode::{ColorDepth, Mode};
use recorder::sequence::Sequence;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use xmas::{Status, latest_with, live, resolve};

const HELP: &str = "\
xmas: calm, generative winter animations for your terminal

USAGE
  xmas <piece> [--seed N] [--fps N] [--mode half|braille|ascii] [--color auto|truecolor|256] [--dither]
  xmas list
  xmas record <piece|sequence.toml> [--seed N] [--duration S] [--offset S] [--out FILE.mp4]
              [--mode M] [--silent-audio] [--pngs]
  xmas record-all [--seed N] [--duration S] [--out-dir DIR] [--silent-audio]
  xmas --help | --version

CONTROLS
  q / Esc / Ctrl-C  quit        space  pause        s  save a PNG screenshot
  other keys are passed to the piece (e.g. any key shakes the snow globe)

Every run is seeded differently; the seed is printed on exit. Use --seed N to replay it.
Videos are 1080x1920, 30 fps, H.264 (yuv420p, +faststart): ready for Instagram Stories.
";

struct Args {
    pos: Vec<String>,
    flags: Vec<(String, Option<String>)>,
}

const VALUE_FLAGS: &[&str] = &[
    "--seed",
    "--fps",
    "--mode",
    "--color",
    "--duration",
    "--offset",
    "--out",
    "--out-dir",
];

impl Args {
    fn parse(raw: impl Iterator<Item = String>) -> Result<Args, String> {
        let mut pos = Vec::new();
        let mut flags = Vec::new();
        let mut it = raw.peekable();
        while let Some(a) = it.next() {
            if let Some((k, v)) = a.split_once('=').filter(|_| a.starts_with("--")) {
                flags.push((k.to_string(), Some(v.to_string())));
            } else if VALUE_FLAGS.contains(&a.as_str()) {
                let v = it.next().ok_or_else(|| format!("{a} needs a value"))?;
                flags.push((a, Some(v)));
            } else if a.starts_with('-') && a.len() > 1 {
                flags.push((a, None));
            } else {
                pos.push(a);
            }
        }
        Ok(Args { pos, flags })
    }
    fn has(&self, k: &str) -> bool {
        self.flags.iter().any(|(f, _)| f == k)
    }
    fn get(&self, k: &str) -> Option<&str> {
        self.flags
            .iter()
            .rev()
            .find(|(f, _)| f == k)
            .and_then(|(_, v)| v.as_deref())
    }
    fn num<T: std::str::FromStr>(&self, k: &str) -> Result<Option<T>, String> {
        self.get(k)
            .map(|v| {
                v.parse::<T>()
                    .map_err(|_| format!("{k}: invalid value {v:?}"))
            })
            .transpose()
    }
    fn check_known(&self, known: &[&str]) -> Result<(), String> {
        for (f, _) in &self.flags {
            if !known.contains(&f.as_str()) {
                return Err(format!("unknown option {f}\n\n{HELP}"));
            }
        }
        Ok(())
    }
}

/// A fresh seed per run (the CLI may read the clock; pieces never do).
fn fresh_seed() -> u64 {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    engine::rng::hash2(t, std::process::id() as u64) % 1_000_000
}

fn main() -> ExitCode {
    match real_main() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("xmas: {e}");
            ExitCode::FAILURE
        }
    }
}

fn real_main() -> Result<(), String> {
    let args = Args::parse(std::env::args().skip(1))?;
    if args.has("--version") || args.has("-V") {
        println!("xmas {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.has("--help") || args.has("-h") || args.pos.first().is_some_and(|p| p == "help") {
        print!("{HELP}");
        return Ok(());
    }
    match args.pos.first().map(String::as_str) {
        None => {
            print!("{HELP}\nPIECES\n");
            list();
            Ok(())
        }
        Some("list") => {
            list();
            Ok(())
        }
        Some("record") => record(&args),
        Some("record-all") => record_all(&args),
        Some(piece) => run_piece(piece, &args),
    }
}

fn list() {
    let promoted = latest_with(Status::Promoted);
    let shown = if promoted.is_empty() {
        latest_with(Status::Candidate)
    } else {
        promoted
    };
    for e in shown {
        println!("  {:<12} {}", e.meta.name, e.meta.tagline);
    }
    let archived = latest_with(Status::Archived);
    if !archived.is_empty() {
        let names: Vec<_> = archived.iter().map(|e| e.meta.name).collect();
        println!(
            "\n  archived attempts (still runnable): {}",
            names.join(", ")
        );
    }
}

fn parse_mode(args: &Args) -> Result<Option<Mode>, String> {
    args.get("--mode")
        .map(|m| Mode::parse(m).ok_or_else(|| format!("unknown mode {m:?} (half|braille|ascii)")))
        .transpose()
}

fn run_piece(piece: &str, args: &Args) -> Result<(), String> {
    args.check_known(&["--seed", "--fps", "--mode", "--color", "--dither"])?;
    let entry =
        resolve(piece).ok_or_else(|| format!("unknown piece {piece:?}; try `xmas list`"))?;
    let seed = args.num::<u64>("--seed")?.unwrap_or_else(fresh_seed);
    let depth = match args.get("--color").unwrap_or("auto") {
        "auto" => ColorDepth::detect_from(std::env::var("COLORTERM").ok().as_deref()),
        "truecolor" | "24bit" => ColorDepth::TrueColor,
        "256" => ColorDepth::Ansi256,
        c => return Err(format!("unknown --color {c:?}")),
    };
    let opts = live::LiveOpts {
        seed,
        fps: args.num::<u32>("--fps")?.unwrap_or(30).clamp(1, 120),
        mode: parse_mode(args)?,
        depth,
        dither: args.has("--dither"),
    };
    let tick = live::run(&entry, &opts).map_err(|e| e.to_string())?;
    eprintln!(
        "{}: seed {seed}, ran {:.0}s. Replay with: xmas {} --seed {seed}",
        entry.meta.title,
        tick as f64 / engine::piece::TICK_HZ as f64,
        entry.meta.name
    );
    Ok(())
}

fn record(args: &Args) -> Result<(), String> {
    args.check_known(&[
        "--seed",
        "--duration",
        "--offset",
        "--out",
        "--mode",
        "--silent-audio",
        "--pngs",
    ])?;
    let target = args
        .pos
        .get(1)
        .ok_or("record needs a piece name or a sequence .toml")?;
    let seed = args.num::<u64>("--seed")?.unwrap_or_else(fresh_seed);
    let (seq, stem, seed) = if target.ends_with(".toml") {
        let src = std::fs::read_to_string(target).map_err(|e| format!("{target}: {e}"))?;
        let mut seq = Sequence::from_toml(&src).map_err(|e| format!("{target}: {e}"))?;
        if let Some(d) = args.num::<f32>("--duration")? {
            // Scale the last clip so the whole file lasts `d` seconds.
            let extra = d - seq.total_len();
            if let Some(c) = seq.clips.last_mut() {
                c.duration = (c.duration + extra).max(0.5);
            }
        }
        let stem = Path::new(target)
            .file_stem()
            .map_or("sequence".into(), |s| s.to_string_lossy().into_owned());
        // A seed pinned in the file wins over the CLI/random one.
        let seed = seq.seed.unwrap_or(seed);
        (seq, stem, seed)
    } else {
        let entry = resolve(target).ok_or_else(|| format!("unknown piece {target:?}"))?;
        let dur = args.num::<f32>("--duration")?.unwrap_or(12.0);
        let mut seq = recorder::single_clip(&entry, target, dur, args.num::<f32>("--offset")?);
        if let Some(m) = parse_mode(args)? {
            seq.clips[0].mode = Some(m.name().into());
        }
        (seq, entry.meta.name.to_string(), seed)
    };
    let out = args
        .get("--out")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("out/{stem}-seed{seed}.mp4")));
    do_record(&seq, seed, &out, args)
}

fn do_record(seq: &Sequence, seed: u64, out: &Path, args: &Args) -> Result<(), String> {
    eprintln!(
        "recording {:.1}s at {}x{} {}fps → {}",
        seq.total_len(),
        seq.width,
        seq.height,
        seq.fps,
        out.display()
    );
    let (rep, fin) = recorder::record(
        seq,
        &resolve,
        seed,
        out,
        args.has("--silent-audio"),
        args.has("--pngs"),
    )?;
    match fin {
        recorder::Finished::Video(p) => {
            eprintln!(
                "wrote {} ({} frames, seed {seed}, frame hash {:016x})",
                p.display(),
                rep.frames,
                rep.hash
            );
            Ok(())
        }
        recorder::Finished::Frames { dir, command } => {
            if args.has("--pngs") {
                eprintln!(
                    "wrote {} frames to {}\nencode with:\n  {command}",
                    rep.frames,
                    dir.display()
                );
                Ok(())
            } else {
                Err(format!(
                    "ffmpeg not found on PATH. Wrote {} PNG frames to {} instead.\nInstall ffmpeg, or encode them with:\n  {command}",
                    rep.frames,
                    dir.display()
                ))
            }
        }
    }
}

fn record_all(args: &Args) -> Result<(), String> {
    args.check_known(&[
        "--seed",
        "--duration",
        "--out-dir",
        "--silent-audio",
        "--pngs",
    ])?;
    let seed = args.num::<u64>("--seed")?.unwrap_or(1);
    let dur = args.num::<f32>("--duration")?.unwrap_or(12.0);
    let dir = PathBuf::from(args.get("--out-dir").unwrap_or("out/clips"));
    let mut pieces = latest_with(Status::Promoted);
    if pieces.is_empty() {
        pieces = latest_with(Status::Candidate);
    }
    for e in pieces {
        let seq = recorder::single_clip(&e, e.meta.name, dur, None);
        let out = dir.join(format!("{}.mp4", e.meta.name));
        do_record(&seq, seed, &out, args)?;
    }
    Ok(())
}
