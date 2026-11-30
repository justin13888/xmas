# Decisions log

Newest at the bottom. Format: **date: decision.** Why.

## 2026-11-11: Scaffold

- **Attempts are versioned modules, not crates.** `pieces/<name>/attempts/vN/piece.rs` is included into the piece crate with `#[path]` and registered as `name@vN`. One crate per piece (as the brief asks) without N× compile units. Every attempt stays runnable and diffable (`xtask diffsheet aurora@v1 aurora@v2`).
- **Piece trait: `draw(&self)` and a fixed 60 Hz tick.** The brief's `update(fixed_dt)` is kept, but `dt` is a constant inside `Tick { tick, dt }`. Rendering at `--fps` uses an accumulator; the recorder steps exactly 2 ticks per 30 fps frame, so live and recorded output are the same function of the tick count. `draw(&self)` can't mutate state, so screenshots and re-renders are free of side effects. Added `resize(size)`, and `on_event(Event)` instead of a raw key, so recordings can script `Shake` / `Trigger("…")`.
- **One shared encoder (WYSIWYG).** `Canvas` (RGBA f32 sub-pixels) → `encode` (half / braille / ascii) → `CellFrame` (char, fg, bg). The terminal diff renderer and the headless rasterizer both consume `CellFrame`, so the PNGs used for critique are exactly what a terminal shows, including the 256-colour fallback.
- **Rasterizer draws block and braille cells geometrically.** It needs no font for those modes: crisp pixel-art look, identical on every machine. The embedded JetBrains Mono (OFL, licence at `crates/recorder/assets/fonts/OFL.txt`) is used only for ASCII-mode glyphs, contact-sheet labels, and title overlays.
- **Golden tests compare within a tolerance, not by exact hash.** `sin`/`exp`/`powf` come from the platform libm and differ in the last ulp between glibc and macOS, so exact hashes would make cross-OS CI flaky. Goldens are small 8-bit PNGs compared within ≤ 2/255 per channel and ≤ 0.1 % differing pixels; the exact hash is printed for same-machine refactor checks.
- **Dependencies.** crossterm (terminal), libc (SIGTERM/SIGHUP; already a transitive dependency of crossterm), png (instead of `image`, which pulls in a dozen codecs), fontdue (font rasterizing), and toml + serde for sequence files, in the recorder only (hand-parsing TOML isn't worth the bugs). CLI argument parsing is hand-rolled. No clap.
- **Anti-banding.** Dark gradients band badly after Instagram re-encodes. The rasterizer adds ±0.5 LSB blue-noise-like dither when quantizing to 8 bit. The x264 settings `-preset slow -crf 16 -profile:v high -pix_fmt yuv420p -movflags +faststart` keep enough bits for IG to start from.
- **Camera = viewport, no zoom.** Zooming breaks the cell grid and the pixel-art look. A clip can render the piece at a larger virtual size and pan an eased viewport over it.
- **Branch.** Work happens on `master` with local commits only (user decision).

## 2026-11-12: Engine/tooling decisions made during the attempts

- **Diff tolerance.** `DiffRenderer` skips cells whose colours moved ≤ 2 sRGB steps from what's *on screen*, and lets neighbouring cells reuse the current SGR colours within that tolerance. Slow drifts still land (in ≤ 2-step stairs, invisible). On aurora this cut output from 62 KB to 15 KB/frame.
- **Area-based flash metric.** Luma is box-averaged over blocks ≈ 1/30 of the frame width before thresholding, in the WCAG 2.3 spirit: a field of small moving snowflakes counts as motion, a region brightening at once counts as flash. The metrics also report *when* the worst sample happened.
- **Tooling replays clip events.** `frames`/`sheet`/`diffsheet` fire `Meta::clip_events` by default (`--no-events` opts out), so sheets show exactly what the recorded clip shows.
- **DEC 2026 always on.** Synchronized-output brackets are sent unconditionally; terminals without support ignore them. Querying with DECRQM would cost a round-trip and a timeout for no visible benefit.
- **Accepted exception: snowtree reveal motion.** Peak motion 0.42/s (> 0.35) during the 7.5 s reveal only. The "builder" snowfall *is* the reveal mechanism; idle is ~0.2/s.

## 2026-11-12: Ranking of the six attempts (pending human review)

Criteria, in order: (1) single still frame, (2) 10 s clip without interaction, (3) pleasant after 10 min idle, (4) variety across seeds, (5) CPU.

| rank | piece | still | 10 s clip | 10 min idle | variety | CPU (100x60) | verdict |
|---|---|---|---|---|---|---|---|
| 1 | snowflake | ★★★★★ | ★★★★★ grows from a dot | ★★★★ grow → melt → new crystal | ★★★★★ 8 physical presets | 9.9 % | **promote** |
| 2 | aurora | ★★★★★ | ★★★★ gathers, surges at ~7 s, meteor 8.5 s | ★★★★★ breathing, gusts, rare events | ★★★ moon/ribbons vary, layout similar | 2.9 % | **promote** |
| 3 | fireplace | ★★★★ | ★★★ kindles, pop at 6.5 s | ★★★★★ built for hours | ★★★ mantle objects, window, logs | 3.9 % | **promote** |
| 4 | snowtree | ★★★ | ★★★★★ the strongest *concept* arc | ★★★ 28 s glow, then a new tree | ★★★★ new tree every cycle | 0.6 % | **promote** (4th) |
| 5 | village | ★★★ | ★★★ windows light by 6–10 s | ★★★★ calm | ★★★★ layouts vary | 1.5 % | **fold into aurora** (proposed aurora@v2 foreground variant) |
| 6 | globe | ★★ | ★★★ drop + shake (fun once) | ★★ static pile, auto-shake jolts | ★★ colours only | 1.4 % | **archive** (fails the replay test; kitsch risk) |

Reasoning:
- **Snowflake** is the most original, an honest physical model, and the frame most likely to make someone stop scrolling. It's never the same twice by construction.
- **Aurora** is the brief's core vibe and the best idle piece with rare events. Its weakness is compositional sameness across seeds.
- **Fireplace** is the best "leave it running" piece. Its still frame is cosy but conventional.
- **Snowtree** has the best 10-second story (a tree made of snow, then light). Its glow phase is the most conventional image of the set, but the arc earns the slot.
- **Village** works mainly as a skyline (the brief anticipated this). Folding cabins, windows and chimney smoke into aurora as a per-seed foreground (instead of the pine ridge) adds variety exactly where aurora is weakest.
- **Globe** lost, as predicted: same structure every viewing, a static still life between shakes, and an automatic shake is a jolt.

## 2026-11-14: Selection applied (human-approved)

- **Promoted:** snowflake, aurora (v2), fireplace, snowtree. **Archived:** village (folded into aurora@v2), globe. Archived attempts stay registered and runnable by name.
- **aurora@v2** = v1 + a seeded hamlet foreground (≈ 50 % of seeds) with windows lighting during the arc and chimney smoke in the shared wind. v1 stays runnable as `aurora@v1`.
- **Half-resolution bloom** (engine): extract → blur → bilinear upsample at ½ res. Visually equivalent at terminal scale and much cheaper. Goldens re-blessed for this intended change.
- **Snowflake hot path:** inline rounding (`f32::round` is a libm call on baseline x86_64), no `powf` per sample, rows clipped to the crystal's disc. Snowflake frames ≈ 42 % cheaper in total.
- **Bench measures thread CPU time** (`CLOCK_THREAD_CPUTIME_ID`) and prints the host load. The final runs happened on a shared host at load ≈ 90 on 16 cores, where wall-clock timings were inflated 2–3×; even CPU time is inflated by contention. Idle-host numbers are noted in the README.
- **`record-all` default seed is 1** (deterministic, reproducible showcase). Live runs remain randomly seeded.
- **Sequences pin their own seed** when they set `seed = N`, overriding `--seed`.

## 2026-11-14: Zig spike

- **No-go for Zig as an effect language** (−8 % CPU on a ~1 ms kernel doesn't pay for a second toolchain, FFI, a 5-minute cold build, and a pre-1.0 manifest). **Go for `cargo-zigbuild`** for the static Linux release binaries (x86_64 + aarch64 musl from one runner, verified running, byte-identical output across architectures). Details: docs/zig.md.
- **ASCII threshold 0.05 → 0.11** so smooth background gradients stay blank in ASCII mode instead of filling with `-`.

## 2026-11-29: Toolchain

- **Rust floats on the latest stable** (`channel = "stable"`, CI on `dtolnay/rust-toolchain@stable`), replacing the 1.99.1 pin in four places. `rust-version` is dropped: xmas is an application, and the field held back dependency resolution and clippy suggestions. A lint or diagnostic a new release breaks is fixed here when it lands.
