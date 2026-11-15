# aurora@v1 — notes

Concept: a still northern sky. Layered aurora curtains (domain-warped noise) over a two-layer pine ridge, a phased moon with a halo, twinkling stars, and three depth layers of wind-blown snow.
Arc: the night fades in (0–2.5 s), the aurora gathers, and a brightening surge travels along the ribbon (~3.5–9.5 s). A shooting star is scripted at 8.5 s in the default clip.
Idle: slow breathing, surges every 40–100 s, wind gusts every 25–70 s, a shooting star every ~3 min, a sleigh crossing the moon every ~8–10 min.

## Round 1
Looked at: out/aurora/r0/*.png (t = 0, 1, 2, 4, 6, 8, 15; seed 1).
Weak:
1. Snow and stars are equally dense and equally bright. Together they read as uniform static that flattens depth and competes with the aurora. You can't tell a star from a flake.
2. The aurora is a blurry horizontal smear, with no curtain structure (no crisp bright lower edge, no vertical rays). It sits flat across the frame instead of sweeping.
3. Blur + bloom soften everything; the moon halo is grey haze.
Change:
1. Snow count ÷2.5, far flakes much dimmer, near flakes rarer. Fewer, dimmer stars (only a few bright ones).
2. Aurora: drop the layer blur, add a sharp bright lower-edge term, sharpen the ray striations (squared), and give each ribbon a diagonal slant + a larger amplitude so it sweeps.
3. Raise the bloom threshold, shrink its radius.

## Round 2
Looked at: out/aurora/r1/strip.png, r1/aurora_v1_half_s1_t007.0.png; metrics (seeds 1..3).
Better: real curtains now. Crisp green lower edge, violet ray tops, and the ribbons sweep diagonally. Snow is quieter; the moon reads.
Metrics: mean luma ≤ 0.195, p99 chroma 0.115, motion ≤ 0.11/s. Bytes/frame were 62 KB → added a perceptual tolerance (±2 sRGB steps, compared against what's on screen) to the diff renderer: 18.7 KB.
Weak:
1. The moon's unlit side is a flat grey ball (earthshine far too strong).
2. Snow highlights on the tree tiers read as dashed horizontal stripes, almost like string lights. That's kitsch by accident.
3. Dead band between the aurora and the treeline: no mid-distance depth layer.
Change:
1. Unlit moon ≈ sky + a whisper (4 %).
2. Tree snow: only on the upper tiers' outer tips, much fainter.
3. A distant snowy mountain ridge (noise silhouette) faintly lit by the aurora, between the sky and the trees.

## Round 3
Looked at: out/aurora/r2/sheet.png (seeds 1–4 × t = 2, 7, 15), r2/…t007.png.
Better: the crescent moon is lovely now; the ridge gives a mid-distance layer; seeds differ in moon phase/position, ribbon shape and height.
Weak:
1. Arc: t = 7 and t = 15 look about the same. The surge isn't a climax because idle is as bright as the peak.
2. The mountain ridge is a soft, lumpy blob with no peaks.
3. The surge doesn't light the world: snow and ridge stay the same while the sky blazes.
Change:
1. Settled idle power ≈ 0.55–0.8 (breathing); the surge adds +1.4 brightness and +60 % ray height, peaking at ~7 s.
2. Ridged noise (1 − |n|) for sharper peaks.
3. Global "aurora light" term: ridge, snow ground and tree tips pick up a little green, proportional to the current power × surge.

## Round 4
Looked at: out/aurora/r3/sheet.png (t = 2, 5, 7, 9, 15, 40), a frame pulled from the recorded mp4 at 8.6 s, landscape 160x45, braille mode.
Better: the arc reads. It's dim at 2 s, the surge climaxes around 7 s (taller rays, ridge and snow pick up green), then settles to calmer breathing by 15–40 s. The scripted shooting star shows at 8.5 s in the clip.
Weak:
1. Landscape is flooded with snow and stars: density was per *unit²*, and units shrink in wide/short terminals.
2. Peak mean luma 0.218 > 0.20.
Change:
1. Snow and star counts per *pixel* area.
2. Curtain gain 0.55 → 0.46, surge 1.4 → 1.2.
Metrics after: all within guard-rails. Peak luma < 0.20, p99 chroma 0.12, motion ≤ 0.11/s, 15 KB/frame, ~4 % CPU (100x60).

Verdict: strong still frame, a clear 10 s arc, a calm idle. Variety across seeds comes from moon phase/position, ribbon shapes and slants, hue lean, and tree/ridge layout. Composition is similar across seeds (aurora always mid-sky); acceptable for a "still northern sky".

## Superseded (2026-11-14)
Replaced by aurora@v2 (same sky + an optional hamlet foreground folded in from the village attempt). Still runnable: `xmas aurora@v1`.
