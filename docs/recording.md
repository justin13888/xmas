# Recording

```sh
xmas record <piece[@vN]> [--seed N] [--duration 12] [--offset S] [--mode M] [--out out/x.mp4] [--silent-audio] [--pngs]
xmas record <sequence.toml> [--seed N] [--duration S] [--out …]
xmas record-all [--seed 1] [--duration 12] [--out-dir out/clips] [--silent-audio]
```

## Pipeline

1. Each clip gets its own `Sim` (same code as live), fast-forwarded by `offset` seconds.
2. Output frame `f` is at time `f / fps`. Clips step to `offset + local` ticks (exactly 2 ticks per frame at 30 fps), firing scripted events on their ticks.
3. `CellFrame` → pixels: each cell is a `cell[0] x cell[1]` block (default 12x24 → 90x80 cells = 1080x1920). Half blocks and braille dots are drawn geometrically; other glyphs use the embedded JetBrains Mono (OFL).
4. Compositing: fade to/from black, cross-fade between overlapping clips, camera crop, title overlay.
5. Raw RGB24 is piped to `ffmpeg -c:v libx264 -preset slow -tune film -profile:v high -pix_fmt yuv420p -crf 16 -movflags +faststart`. If ffmpeg is missing, a PNG sequence plus the exact ffmpeg command is written instead (exit code 1 unless `--pngs` was asked for).

Every run prints an FNV hash over all frames. Equal hashes mean byte-identical video input (`crates/xmas/tests/determinism.rs` checks this).

Single-piece clips use the piece's hints: `Meta::clip_offset` and `Meta::clip_events`, e.g. aurora forces a shooting star at 8.5 s and fireplace a spark pop at 6.5 s, so a 12 s clip shows the payoff that a live run might take minutes to reach.

## Sequence files

Rust builder (`recorder::sequence::{Sequence, Clip}`) or TOML with the same shape:

```toml
width = 1080          # default 1080
height = 1920         # default 1920
fps = 30              # default 30
cell = [12, 24]       # px per terminal cell; width/height must be multiples
seed = 7              # optional; pins the seed (overrides --seed)
hold = 1.0            # hold the last frame (s); the last clip's fade-out moves to the end

[title]               # optional, small, lower-cased, letter-spaced
text = "every one is different"
at = 6.5
duration = 5.0
position = "bottom"   # top | center | bottom
color = "#e8dcc4"

[[clip]]
piece = "aurora"      # name or name@vN
seed = 3              # optional; otherwise derived from the base seed and clip index
offset = 2.0          # seconds of simulation to skip
duration = 8.0
fade_in = 0.8
fade_out = 0.0
crossfade = 1.5       # overlap with the next clip
mode = "half"         # optional override
events = [{ at = 4.5, event = "shooting_star" }]   # "shake", a key "x", or a trigger name
camera = { cols = 90, rows = 120, from = [0.5, 0.0], to = [0.5, 1.0] }  # pan over a taller virtual terminal
```

Validation: at least one clip, durations > 0, cross-fade ≤ half a clip, even dimensions (yuv420p), dimensions divisible by the cell, camera ≥ output grid, total ≤ 60 s.

Examples: `sequences/snowflake.toml` (single clip + title), `sequences/montage.toml` (three pieces with cross-fades), `sequences/aurora-pan.toml` (camera pan).

## Instagram notes

- 1080x1920, 30 fps, H.264 High, yuv420p, faststart: the format Stories expects, so no client-side re-encode surprises.
- CRF 16 is generous on purpose. Instagram re-encodes everything; starting from more bits keeps dark gradients clean. The static dither in the encoder prevents the banding that otherwise appears in night skies.
- Stories accept files without audio. `--silent-audio` adds a silent stereo AAC track for tools that insist on one.
