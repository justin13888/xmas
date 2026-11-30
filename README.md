# xmas

Calm, generative winter animations for your terminal, and a recorder that turns any of them into an upload-ready vertical video.

Every run is seeded differently, so it never looks the same twice. `--seed N` replays a run exactly, in the terminal or as a video.

```sh
cargo install --path crates/xmas     # or grab a release binary
xmas snowflake
```

## The pieces

| | |
|---|---|
| <img src="docs/gallery/snowflake-seed4.png" width="240"> <img src="docs/gallery/snowflake-seed7.png" width="240"> | **snowflake**: a six-fold ice crystal grown from a physical model (Reiter's cellular automaton on a hex grid). It turns slowly, melts, and the next one grows with new physics. Never the same twice.<br><br>`xmas snowflake` · `xmas record snowflake --seed 4` |
| <img src="docs/gallery/aurora-seed3.png" width="240"> <img src="docs/gallery/aurora-seed1.png" width="240"> | **aurora**: northern lights gather and surge over a snowy ridge under a phased moon. On some nights a hamlet keeps its windows lit and its chimneys smoking. Rare events: a shooting star, and (rarely) a sleigh crossing the moon.<br><br>`xmas aurora` · `xmas record aurora --seed 3` |
| <img src="docs/gallery/fireplace-seed2.png" width="240"> | **fireplace**: a stone hearth in a dark room. Flames kindle and catch, sparks pop, a log settles now and then, and snow falls past the window. Made to be left running for hours.<br><br>`xmas fireplace` · `xmas record fireplace --seed 2` |
| <img src="docs/gallery/snowtree-seed1.png" width="240"> | **snowtree**: snow falls in the dark but only settles on a tree that isn't there, until it is. Then lights bloom bottom-up, the star kindles, and a gust shakes it all off for a new tree.<br><br>`xmas snowtree` · `xmas record snowtree --seed 1` |

`xmas record-all` writes one 12 s clip per piece to `out/clips/<piece>.mp4`. The stills above are real frames, rendered by `cargo xtask gallery` through the same code path the terminal uses.

Archived attempts are still runnable: `xmas village` (a night village, folded into aurora) and `xmas globe` (an interactive snow globe; any key shakes it). The ranking and the reasons are in [docs/decisions.md](docs/decisions.md).

## Install

- **From source:** the latest stable Rust (rustup reads `rust-toolchain.toml`), then `cargo install --path crates/xmas`, or `cargo build --release` → `target/release/xmas`.
- **Release binaries:** Linux (x86_64, aarch64; static musl) and macOS (x86_64, arm64) from the GitHub release workflow.
- **Terminal:** any modern terminal. Truecolor is used when `COLORTERM=truecolor|24bit`; otherwise it falls back to the 256-colour palette (`--dither` adds ordered dithering). Synchronized output (DEC 2026) keeps frames tear-free where supported.
- **Windows:** best-effort. Windows Terminal works (crossterm backend); SIGTERM handling is Unix-only, so use `q`/Esc/Ctrl-C there.
- **Recording** needs `ffmpeg` on `PATH`. Without it, xmas writes a PNG sequence and prints the exact ffmpeg command to finish.

## Run

```
xmas <piece> [--seed N] [--fps N] [--mode half|braille|ascii] [--color auto|truecolor|256] [--dither]
xmas list
xmas --help
```

| key | |
|---|---|
| `q` / `Esc` / `Ctrl-C` | quit (the terminal is always restored, even on panic or SIGTERM) |
| `space` | pause |
| `s` | save a PNG screenshot of the current frame (`xmas-<piece>-seed<N>-t<tick>.png`) |
| any other key | passed to the piece: aurora and fireplace gust/pop, snowtree shakes its snow off |

The seed is printed on exit so you can replay a run you liked. Below 20x10 cells the piece pauses and asks politely for a larger window. Resizing is handled live.

## Record for Instagram Stories

```sh
xmas record aurora --seed 3 --duration 12 --out out/aurora.mp4
xmas record sequences/montage.toml --out out/montage.mp4
xmas record-all            # one clip per piece → out/clips/
```

Output spec: **1080x1920 (9:16), 30 fps, H.264 High, yuv420p, CRF 16, `-preset slow -tune film`, `+faststart`, no audio.** Pass `--silent-audio` to add a silent AAC track (some upload paths prefer one). The default length is 12 s, with a hard cap of 60 s per file. Output is deterministic: same seed → byte-identical frames.

The recorder runs the piece headlessly at the same fixed 60 Hz tick and draws each terminal cell as a 12x24 px block: 90x80 cells fill the frame exactly. You get the terminal's pixel-art look without a terminal. A static blue-noise dither keeps dark gradients from banding after Instagram re-encodes.

Sequences (`sequences/*.toml`) chain clips with fades, cross-fades, a held final frame, scripted events (e.g. force a shooting star at 4.5 s), an optional small title, and a panning camera over a larger virtual terminal. See [docs/recording.md](docs/recording.md).

## Write your own piece

A piece is a deterministic simulation plus a pure draw function:

```rust
pub trait Piece {
    fn meta() -> Meta;                       // name, mode, 5–7 colour palette, clip hints
    fn new(seed: u64, size: Size) -> Self;   // size in square sub-pixels
    fn resize(&mut self, size: Size);        // keep state, re-layout
    fn update(&mut self, t: &Tick);          // exactly one fixed 60 Hz tick
    fn draw(&self, c: &mut Canvas);          // paint the whole canvas; no state changes
    fn on_event(&mut self, e: &Event) {}     // keys, Shake, Trigger("shooting_star")
}
```

Rules: no clocks, no environment, no global RNG inside a piece. Use `Rng::new(seed)`, `Noise`, and `t.dt`. That's what makes live runs, screenshots and videos identical.

1. Copy [`crates/engine/examples/minimal_piece.rs`](crates/engine/examples/minimal_piece.rs) (≈ 90 lines of drifting snow) into `pieces/<name>/attempts/v1/piece.rs`, and add a crate like `pieces/aurora/` that includes it with `#[path]`.
2. Register it in `crates/xmas/src/lib.rs` (`reg!(name::v1::Thing, "name@v1", "v1", Candidate)`) and add the dependency to `crates/xmas/Cargo.toml`.
3. Iterate without a terminal, by looking at what the terminal would show:
   ```sh
   cargo xtask frames name --seed 1 --times 0,1,2,4,8,15   # PNGs
   cargo xtask sheet name --seeds 1..6                      # contact sheet: seeds × time
   cargo xtask metrics name                                  # brightness, saturation, motion, flashing, CPU
   cargo xtask diffsheet name@v1 name@v2                     # before/after
   cargo xtask bench name                                    # CPU and bytes/frame at 100x60
   cargo xtask golden --bless                                # after an intended art change
   ```
4. Read [docs/taste.md](docs/taste.md) (the brief: cosy, not kitsch) and follow the loop in [docs/llm-workflow.md](docs/llm-workflow.md).

Engine internals (canvas, encoders, diff renderer, noise, physics) are described in [docs/engine.md](docs/engine.md).

## Repository

```
crates/engine     canvas, colour, noise, RNG, easing, timeline, particles, physics, encoders, diff renderer, terminal
crates/recorder   headless rasterizer, embedded font, ffmpeg pipe, sequence DSL
crates/xmas       the CLI and the piece registry
pieces/<name>     one crate per piece; attempts/vN/{piece.rs, NOTES.md}
xtask             frames, sheets, metrics, bench, golden frames, gallery, review bundle
sequences/        example videos
experiments/zig   Zig feasibility spike (not built by default)
docs/             decisions, taste brief, engine, recording, LLM workflow, Zig verdict, gallery
```

## License

MIT (see [LICENSE](LICENSE)). The embedded JetBrains Mono font is under the SIL Open Font License 1.1 ([crates/recorder/assets/fonts/OFL.txt](crates/recorder/assets/fonts/OFL.txt)).
