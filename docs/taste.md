# Taste brief

Binding for every piece. The numbers at the bottom are enforced (as warnings) by `cargo xtask metrics`.

## Vibe
A quiet Ghibli-style winter night; a cozy cabin window; a still northern sky. **Cozy, not kitsch.** Warm and calm, never mocking or edgy.

## Rules
- **Restraint.** 5–7 colours per piece, declared up front in `Meta::palette`. Slow motion, lots of dark negative space, soft glow via layered alpha. No rainbow colours, no emoji, no puns, no flashing.
- **Depth.** Parallax layers, subtle wind, gentle noise-driven variation. Nothing moves at a uniform speed or lands on a grid.
- **Arc + idle.** Each piece has a *payoff arc* that reads within 10 s (reveal, build, or rare event) **and** a loopable idle state that's pleasant to leave running for hours.
- **Randomness.** Every run is seeded differently by default; `--seed N` reproduces it exactly.
- **Portrait first** (9:16), adapting gracefully to landscape and any terminal size. Resize is handled live.
- **Text.** English only, minimal, never a joke or a pun. No quizzes, generators, personal messages, or gift animations.

## Numeric guard-rails (`xtask metrics`)
Luma = Rec.709 weights on gamma-encoded sRGB, 0..1. Chroma = OKLCh C.

| metric | rule | why |
|---|---|---|
| mean luma | ≤ 0.20 | night scenes; negative space |
| lit fraction (luma > 0.25) | 0.5 % – 35 % | something to see, but mostly dark |
| p99 chroma | ≤ 0.17 | no neon |
| mean chroma of lit px | ≤ 0.09 | muted overall |
| motion (mean \|ΔY\| per second) | ≤ 0.35 | slow |
| flash (share of blocks (≈ 1/30 frame width, box-averaged) with \|ΔY\| > 0.10 in one 1/30 s frame) | ≤ 5 % | no flashing (area-based, WCAG 2.3 spirit) |
| off-palette (lit, C > 0.04, hue > 30° from every palette hue) | ≤ 8 % | palette discipline |
| bytes/frame at 100x60 cells | ≤ 48 KiB mean | flicker/perf proxy |
| CPU at 30 fps, 100x60 cells | ≤ 10 % of a core | leave running for hours |

The metrics are guard-rails, not goals. A piece can pass every number and still be dull; the critique loop in `docs/llm-workflow.md` is the real judge.
