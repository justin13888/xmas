# LLM workflow: adding or refining a piece without seeing a terminal

You (an LLM agent) can't watch a live terminal. You *can* render the exact frames a terminal would show: every tool below goes through the same `Sim → Canvas → encode → CellFrame → raster` path as `xmas` and the video recorder. Trust the PNGs; that's what people will see.

## The taste brief (binding)

> A quiet Ghibli-style winter night; a cozy cabin window; a still northern sky. **Cozy, not kitsch.**
> - 5–7 colours declared up front in `Meta::palette`; slow motion; lots of dark negative space; soft glow via layered alpha. No rainbow, no emoji, no puns, no flashing.
> - Depth: parallax layers, subtle wind, gentle noise-driven variation. Nothing moves at a uniform speed or lands on a grid.
> - A payoff arc readable in 10 s (reveal, build, or rare event) **and** an idle state that's pleasant for hours.
> - Every run is seeded differently; `--seed N` reproduces it exactly. Portrait (9:16) first; landscape and resize must still look composed.
> - Minimal English text, warm and calm in tone; nothing mocking or edgy.

The numeric guard-rails are in `docs/taste.md` and enforced as warnings by `cargo xtask metrics`.

## The loop (≥ 3 rounds per attempt)

1. **Render frames:** `cargo xtask frames <piece> --seed 1 --times 0,1,2,4,8,15 --cell 6x12`
   Look at every PNG with your image viewer tool. At t = 0–2 s, does the arc start? At 8–15 s, has it paid off?
2. **Contact sheet:** `cargo xtask sheet <piece> --seeds 1..6 --times 0,2,4,8,12`
   Judge variety across seeds (rows) and the arc over time (columns). Six seeds that look alike is a failure.
3. **Metrics:** `cargo xtask metrics <piece> --seeds 1..3 --secs 20`
   Read the WARN lines: too bright, too saturated, too fast, flashing, off-palette, heavy output, CPU. Motion and flash report *which seed and second* was worst. Render exactly that moment (`frames --seed S --times T`) instead of guessing.
4. **Critique in writing.** Append a round to `pieces/<name>/attempts/vN/NOTES.md`:
   ```
   ## Round k
   Looked at: <files>
   Weak: <the 1–3 things that hurt the still frame / the 10 s clip most>
   Change: <the 1–3 targeted changes you will make>
   Metrics: <relevant numbers before → after>
   ```
   Be specific ("the moon is a flat disc with no halo; the snow layers all move at the same speed"), never generic ("make it nicer").
5. **Apply 1–3 targeted changes.** Small. Re-render. Compare against the last round:
   `cargo xtask diffsheet <piece>@vN <piece>@vN+1` if you forked a version, or just re-run `sheet`.
6. **Repeat.** Stop when the still frame is strong, the 10 s clip has a clear arc, and the metrics are clean. Then:
   - `xmas record <piece> --seed 1 --out out/<piece>.mp4` and check a few frames of it (`ffmpeg -ss 6 -i out/<piece>.mp4 -frames:v 1 /tmp/f.png`).
   - `cargo xtask bench <piece>`.
   - `cargo xtask golden --bless` (then say in the commit that the art changed on purpose).

Notes on the tools:
- `frames`, `sheet` and `diffsheet` replay the piece's `Meta::clip_events` (so a sheet shows what the 12 s clip shows). Use `--no-events` to see the unscripted run.
- `bench` measures thread CPU time and prints the host load. On a shared, busy machine, compare pieces *relative* to each other rather than trusting absolute numbers.
- For a cost breakdown, write a tiny `examples/split.rs` that times `update` vs `draw` (see `pieces/snowflake/examples/`), and profile with `perf record` on a build with `CARGO_PROFILE_RELEASE_STRIP=false CARGO_PROFILE_RELEASE_DEBUG=1`.
- `cargo xtask review` regenerates the whole review bundle (sheets, metrics, clips) in `out/review/`.

## Starting a new piece

1. `pieces/<name>/Cargo.toml` (copy an existing one) and `pieces/<name>/src/lib.rs`:
   ```rust
   #[path = "../attempts/v1/piece.rs"]
   pub mod v1;
   ```
2. `pieces/<name>/attempts/v1/piece.rs`: implement `engine::piece::Piece` (see the README walkthrough).
3. Register it in `crates/xmas/src/lib.rs` (`reg!(name::v1::Piece, "name@v1", "v1", Candidate)`) and add the crate to `crates/xmas/Cargo.toml`.
4. A new *attempt* (a real redesign, not a tweak) gets `attempts/v2/` and a new registry line. Older versions stay runnable as `name@v1`.

## Craft notes that keep paying off

- Size everything relative to `canvas.h()` (or `min(w, h)`). Braille has twice the resolution of half-block, and the same piece must work in both.
- Build the frame in layers, back to front: sky gradient → far glow → stars → far silhouettes → mid particles → near silhouettes → near particles → bloom. Parallax: speed ∝ depth, size ∝ depth, brightness ∝ depth.
- Glow is additive light (`Canvas::glow`, `add`, `bloom`) at low intensity, layered 2–3 times at different radii. One big bright blob reads as cheap.
- Motion: drive with `Noise::fbm3(x, y, t)` and slow springs (`ease::approach`). Avoid `sin(t)` alone; it reads mechanical.
- Rare events: an exponential wait (`Rng::exp(mean)`), and support `Event::Trigger(name)` so clips can force them. List the names in `Meta::triggers` and use `Meta::clip_events` for the default 12 s recording.
- Never read the clock or the environment inside a piece. Never keep state in `draw`.

## Lessons from the first six attempts

- **Do the flux arithmetic before tuning by eye.** Snowtree's reveal was "too sparse" for two rounds until a back-of-envelope estimate (≈ 6 hits/s vs ≈ 40 needed) showed the mechanism, not the constants, was wrong.
- **Overcorrection is common.** Change one thing by a moderate factor, re-render, compare.
- **Ask what an artefact *reads as*.** Snow highlights on tree tiers read as string lights. Hill crests read as fences. Outside-in melting read as rewinding. Naming the misreading points to the fix.
- **Scale by pixel area for densities, by `h` for sizes.** Units shrink in wide, short terminals, so per-unit densities flood landscape layouts.
- **Half-block beats braille wherever there's glow.** Braille's two colours per cell turn soft light into blocky mush; keep braille for fine structure (crystals).
- **Step-changing a blur radius pops braille dots.** Cross-fade between fixed-radius layers instead.
- **The metrics catch real problems** (flash bursts from particle clouds, 62 KB/frame output, CPU) but never taste: a frame can pass every number and still be dull.
