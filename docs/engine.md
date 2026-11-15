# Engine

`crates/engine` (lib name `engine`). Dependencies: crossterm and libc, only behind the default `term` feature. The recorder and the tooling use it with `default-features = false`.

## Data flow

```
Piece::update(&Tick)        fixed 60 Hz, deterministic
Piece::draw(&self, Canvas)  linear-light premultiplied RGBA f32, square sub-pixels
encode(Canvas) → CellFrame  half | braille | ascii; truecolor or xterm-256 (+ ordered dither)
   ├─ DiffRenderer → ANSI bytes → terminal       (live)
   └─ recorder::raster → RGB pixels → PNG / ffmpeg (headless)
```

`Sim` (in `piece.rs`) owns a piece, its canvas and its cell frame, and is the single driver for live runs, xtask, and the recorder. Live mode steps whole ticks from a wall-clock accumulator (clamped to 250 ms after a suspend). Headless code calls `step_to(tick)`. A test (`crates/xmas/tests/determinism.rs`) checks that pacing doesn't change pixels.

## Modules

| module | what |
|---|---|
| `color` | `Rgb` (linear), sRGB ↔ linear, OKLab/OKLCh, `mix_ok` perceptual lerp, `Palette` (index 0 = background) |
| `rng` | PCG32 seeded via SplitMix64 (integer core, bit-identical everywhere), `fork`, `exp`, stateless `hash2`/`hash_f32` |
| `noise` | seeded simplex 2D/3D, value 2D/3D, fBm, domain-warped fBm (`warp2`) |
| `ease` | easing curves, `smoothstep`, `remap`, `bump`, `Envelope` (attack/hold/release), `approach` (frame-rate-independent smoothing) |
| `timeline` | looping phases with durations (`advance`, `at`, `jump`, `set_dur`) for payoff arcs |
| `canvas` | `over`/`add`, bilinear `splat`, AA `stroke`/`disc`, additive `glow`, AA `hspan`/`fill_rect`, `vgradient`, layer `composite`, separable box `blur`, half-res `bloom` |
| `particles` | fixed-capacity `Pool<T>` with swap-remove `update` |
| `physics` | circles with gravity, walls/floor, restitution, positional correction, sleeping (stable stacking) |
| `field` | `Field` (2D scalar grid, bilinear sample, flood fill) and `Heightmap` (granular slumping) |
| `encode` | `Mode`, `ColorDepth`, `CellFrame`, encoders, xterm-256 quantizer |
| `diff` | `DiffRenderer`: minimal-change ANSI with cursor/SGR state tracking and a perceptual tolerance, wrapped in DEC 2026 |
| `term` | raw mode + alt screen + hidden cursor, input mapping, restoration on drop/panic/SIGTERM/SIGHUP/SIGINT |
| `testcard` | exercises every primitive; backs the golden frames |

## Encoders

- **half:** `▀` with fg = top sub-pixel and bg = bottom (1x2 per cell). Identical halves become a space. Best for gradients and glow.
- **braille:** 2x4 dots per cell. Dots are split into a bright set (fg) and a dark set (bg) around the mid-luma. Two colours per cell, so it's best for fine points and lines. Low-contrast cells become a space.
- **ascii:** 1x2 samples per cell; a sparse-to-dense ramp `.:-=+*#%@` with `'`/`.` for top- or bottom-heavy faint cells. The glyph colour is normalised by the ramp's ink coverage. Background = palette[0].

Every sub-pixel gets a static ±½-LSB interleaved-gradient-noise dither on its way to 8 bit. It's invisible in a terminal, and it stops banding in video.

## Diff renderer

For each frame, row by row: cells that are unchanged (within `tolerance`, default 2 sRGB steps, compared against what's *on screen*) are skipped. The cursor moves with `CSI n C` for short gaps and `CSI y;x H` otherwise. SGR is emitted only for colours that changed, and near-identical colours reuse the current state. The whole frame is one buffer, bracketed by `CSI ? 2026 h/l`. On aurora this is ~15 KB/frame at 100x60 cells versus ~200 KB for a full repaint.

## Performance

Measured by `cargo xtask bench` (thread CPU time, 100x60 cells, 30 fps). All promoted pieces were 1–10 % of one core on an idle host; see `out/bench.md` for the latest run and the host load it ran under.
