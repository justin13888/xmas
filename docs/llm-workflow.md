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
   Read the WARN lines. Too bright, too saturated, too fast, flashing, off-palette, heavy output, CPU.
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
