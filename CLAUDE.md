# xmas — ground rules

Generative, calm winter animations for the terminal + a deterministic recorder. Taste brief: `docs/taste.md` (binding).

## Principles
- **Determinism**: pieces read no clocks, no env, no global RNG. State evolves only via `update(&Tick)` at a fixed 60 Hz; `draw(&self)` is pure. Same seed + tick ⇒ same frame, live or recorded.
- **WYSIWYG**: terminal and PNG/video share one path: `Canvas → encode → CellFrame`. Never judge art from anything else.
- **Restraint**: 5–7 colour palette declared in `Meta`, dark negative space, slow non-uniform motion, no flashing, minimal English text.
- **Dependencies**: engine = crossterm + libc only. New crates need a line in `docs/decisions.md`.
- **Decisions**: every non-obvious choice gets a dated entry in `docs/decisions.md`.

## Workflow (visual changes)
Follow `docs/llm-workflow.md`: `cargo xtask frames|sheet|metrics` → look at PNGs → written critique in the attempt's `NOTES.md` → 1–3 targeted changes → re-render. ≥3 rounds per attempt.

## Commands
- `cargo xtask frames <piece[@vN]> --seed S --times 0,1,2,4,8 --size 90x80`
- `cargo xtask sheet <piece> --seeds 1..6` · `cargo xtask diffsheet a@v1 a@v2` · `cargo xtask metrics <piece>` · `cargo xtask bench`
- `cargo xtask golden --check` (or `--bless` after an *intended* art change; say so in the commit).
- Gate before commit: `cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`.

## Git
Small commits on `master`, local only (do not push).
